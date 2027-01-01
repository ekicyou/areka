//! ゴーストの終了の手順（`shutdown`／`shutdown_leaving_makoto`／`shutdown_within`／分解の `into_parts` と、その結果の型）。

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use areka_actor::ActorHandle;
use areka_kanade::{KanadeMsg, ShioriCut, WaitBudget};
use areka_sylphya::{SylphyaPublisher, SylphyaReader};

use super::GhostRuntime;
use crate::dispatcher::DispatcherMsg;
use crate::outside_writes::OUTSIDE_WRITES_LIMIT;
use crate::ticker::TickerMsg;

/// `into_parts` が返す全 `ActorHandle`。`shutdown` を経ずに手動で join したいテスト向け。
pub struct GhostHandles {
    pub kanade: ActorHandle,
    pub dispatcher: ActorHandle,
    pub shiori: ActorHandle,
    pub start_relay: ActorHandle,
    pub down_relay: ActorHandle,
    /// 選択待ちの起こしの中継（kanade の起こしの頼みを刻み役へ写す）。`TickerMode::Real` 時のみ `Some`。
    /// kanade の停止で送り端が落ちて自然に終わる。畳むのは `down_relay` の後・刻み役の Close の前。
    pub choice_wake_relay: Option<ActorHandle>,
    /// `TickerMode::Real` 時のみ `Some`。
    pub ticker: Option<ActorHandle>,
    /// `\![set,property]` の書きの列。送信端が全部落ちる kanade・dispatcher の後、sylphya の前に join する。
    pub prop_writes: ActorHandle,
    /// sylphya アクターの join ハンドル（shutdown の最終段で join する）。
    pub sylphya: ActorHandle,
}

/// `into_parts` の分解結果。
///
/// shiori への投函端は無い（`GhostRuntime` は `shiori_tx` を保持しない）。shiori は kanade の
/// 終了系列の `ShioriMsg::Close` で止まり、kanade が panic したときは `shiori_tx` の drop による
/// 切断で止まる。
pub struct GhostParts {
    /// Close 送出・Tick 注入。
    pub kanade: Sender<KanadeMsg>,
    /// Close 送出・Tick 注入。
    pub dispatcher: Sender<DispatcherMsg>,
    /// `TickerMode::Real` 時のみ `Some`。
    pub ticker: Option<Sender<TickerMsg>>,
    /// sylphya 供給端（`Close` 送出）。
    pub sylphya: SylphyaPublisher,
    /// sylphya 読み口（provider と同じ番人へ聞く）。
    pub sylphya_reader: SylphyaReader,
    /// 全 `ActorHandle`。
    pub handles: GhostHandles,
}

/// 終了統括の失敗。
///
/// 各段の join で観測された panic（[`areka_actor::ActorError`]）を段名つきで収集する。
/// 最後まで走らせた結果、失敗が 1 つでもあったときだけ構築される。どの段がなぜ失敗したかを
/// 個別に保持する。
#[derive(Debug, thiserror::Error)]
#[error("ghost shutdown failed in stage(s): {failures:?}")]
pub struct GhostShutdownError {
    /// `(段名, 観測された ActorError)` の一覧（発生順）。
    pub failures: Vec<(&'static str, areka_actor::ActorError)>,
}

impl GhostRuntime {
    /// 期限つきの終了統括。見張りを `budget` で張ってから [`GhostRuntime::shutdown_leaving_makoto`] と
    /// 同じ手順を走らせ、降ろした結果と打ち切りの結果（上限で SHIORI の待ちを解いたときだけ `Some`）を返す。
    /// MAKOTO の応答を待つ期限は `budget.started` から数え、見張りを張る前に置く。
    pub fn shutdown_within(
        self,
        reason: areka_kanade::CloseReason,
        budget: WaitBudget,
    ) -> (Result<(), GhostShutdownError>, Option<ShioriCut>) {
        let grace = self.makoto.limits().teardown_grace.min(budget.limit);
        self.makoto.begin_teardown(budget.started + grace);
        let guard = self.shiori_probe.arm(budget);
        let result = self.close_down(reason, Some(budget));
        (result, guard.finish())
    }

    /// 終了統括。MAKOTO の DLL が降りるのを、最後に上限つきで待つ。
    ///
    /// 手順と失敗の扱いは [`GhostRuntime::shutdown_leaving_makoto`] のまま。降りなかった DLL は終わらせ、
    /// 失敗には数えない。
    pub fn shutdown(self, reason: areka_kanade::CloseReason) -> Result<(), GhostShutdownError> {
        let makoto = Arc::clone(&self.makoto);
        let result = self.shutdown_leaving_makoto(reason);
        makoto.wait_unloaded(Instant::now() + makoto.limits().unload_limit);
        result
    }

    /// MAKOTO の降ろしを始めるだけで待たない終了統括。
    ///
    /// 呼び手は [`GhostRuntime::makoto`] の写しを先に取り、後で待てる。待たなくても DLL は自分で降りる。
    ///
    /// 手順: MAKOTO の片付けに入る（応答を待つ期限を置く） → `KanadeMsg::ForceQuit(reason)` 送出 →
    /// kanade join → MAKOTO の降ろしを始める → `DispatcherMsg::Close`
    /// 送出 → dispatcher join → shiori join（kanade の終了系列が `ShioriMsg::Close` を送出済みなので
    /// 明示送出なし） → start-relay join → 本体の受け側の送り口を閉じる → down-relay join →（ticker 起動時のみ）
    /// choice-wake-relay join → `TickerMsg::Close` 送出 → ticker join → prop-write-queue join →
    /// 外からの書きの残りを上限つきで待つ → sylphya の barrier・close・join。relay は明示 Close を持たず
    /// 上流の停止で自然に終わる。起こしの中継は刻み役の送り端を持つが、kanade の停止で上流が先に
    /// 落ちるので、刻み役の Close の前に join しても詰まらない。書きの列は送信端を持つ kanade・
    /// dispatcher が止まると残りを書いてから終わり、その書きは sylphya の止まる前に済む。
    ///
    /// 冪等: 各段の送出失敗（対象が既に自発停止済み。例えば quit talk 経由の kanade 自己終了）は
    /// `debug!` の上で次段へ進む。join の `Err`（panic）は `error!` の上で失敗集合へ収集し、
    /// 最後まで続ける。失敗集合が空なら `Ok()`、非空なら [`GhostShutdownError`] を返す。
    pub fn shutdown_leaving_makoto(
        self,
        reason: areka_kanade::CloseReason,
    ) -> Result<(), GhostShutdownError> {
        let grace = self.makoto.limits().teardown_grace;
        self.makoto.begin_teardown(Instant::now() + grace);
        self.close_down(reason, None)
    }

    /// 終了統括の本体。呼び手は、先に MAKOTO の片付けに入っておく。
    /// `budget` が在れば、外からの書きもその残りの時間までしか待たない。
    fn close_down(
        self,
        reason: areka_kanade::CloseReason,
        budget: Option<WaitBudget>,
    ) -> Result<(), GhostShutdownError> {
        let GhostRuntime {
            kanade_tx,
            dispatcher_tx,
            ticker_tx,
            kanade_handle,
            dispatcher_handle,
            shiori_handle,
            start_relay_handle,
            down_relay_handle,
            choice_wake_relay_handle,
            ticker_handle,
            prop_writes_handle,
            sylphya_publisher,
            sylphya_reader: _,
            sylphya_handle,
            mount: _,
            shell_memory_root: _,
            shiori_probe: _,
            outside_writes,
            host_sink,
            makoto,
        } = self;

        let mut failures: Vec<(&'static str, areka_actor::ActorError)> = Vec::new();

        if kanade_tx.send(KanadeMsg::ForceQuit { reason }).is_err() {
            tracing::debug!(
                target: "ghost-shutdown",
                "kanade already stopped before ForceQuit send; treating as idempotent \
                 (its own termination sequence already ran Unload etc.)"
            );
        }

        if let Err(err) = kanade_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "kanade", error = %err, "kanade actor join failed");
            failures.push(("kanade", err));
        }

        // 最後の台詞の翻訳は kanade と一緒に終わっている。
        makoto.start_unload();

        if dispatcher_tx.send(DispatcherMsg::Close).is_err() {
            tracing::debug!(
                target: "ghost-shutdown",
                "dispatcher already stopped before Close send; treating as idempotent"
            );
        }

        if let Err(err) = dispatcher_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "dispatcher", error = %err, "dispatcher actor join failed");
            failures.push(("dispatcher", err));
        }

        // shiori は join だけ（`GhostRuntime` は `shiori_tx` を保持しない）。
        if let Err(err) = shiori_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "shiori", error = %err, "shiori actor join failed");
            failures.push(("shiori", err));
        }

        // relay は自然終了する。start-relay は kanade 停止による start_tx の drop で、down-relay は
        // shiori 停止による down_tx の drop と受け側の close で、上流が切れる。
        if let Err(err) = start_relay_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "start-relay", error = %err, "start-relay actor join failed");
            failures.push(("start-relay", err));
        }

        if let Some(sink) = &host_sink {
            sink.close();
        }
        if let Err(err) = down_relay_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "down-relay", error = %err, "down-relay actor join failed");
            failures.push(("down-relay", err));
        }

        // 起こしの中継は `TickerMode::Real` 時のみ。kanade 停止で起こしの線の送り端が落ちて終わる。
        if let Some(handle) = choice_wake_relay_handle
            && let Err(err) = handle.join()
        {
            tracing::error!(target: "ghost-shutdown", stage = "choice-wake-relay", error = %err, "choice-wake-relay actor join failed");
            failures.push(("choice-wake-relay", err));
        }

        // ticker は `TickerMode::Real` 時のみ起動されている。
        if let Some(ticker_tx) = ticker_tx
            && ticker_tx.send(TickerMsg::Close).is_err()
        {
            tracing::debug!(
                target: "ghost-shutdown",
                "ticker already stopped before Close send; treating as idempotent"
            );
        }
        if let Some(ticker_handle) = ticker_handle
            && let Err(err) = ticker_handle.join()
        {
            tracing::error!(target: "ghost-shutdown", stage = "ticker", error = %err, "ticker actor join failed");
            failures.push(("ticker", err));
        }

        if let Err(err) = prop_writes_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "prop-write-queue", error = %err, "prop-write-queue actor join failed");
            failures.push(("prop-write-queue", err));
        }

        let limit = budget.map_or(OUTSIDE_WRITES_LIMIT, |budget| {
            budget
                .limit
                .saturating_sub(budget.started.elapsed())
                .min(OUTSIDE_WRITES_LIMIT)
        });
        let left = outside_writes.wait(limit);
        if left > 0 {
            tracing::warn!(
                target: "ghost-shutdown",
                event = "outside_writes_abandoned",
                left,
                limit_ms = limit.as_millis() as u64,
                "外から積まれた書きが上限までに済まないので、待たずに記憶を閉じる（残りの書きは失敗になる）"
            );
        }

        // 供給者が全て止まった後に sylphya を畳む。停止済みへの再送は SylphyaPublisher が warn して
        // 縮退する。
        //
        // DragEnd の永続書込は FIFO で投函済みで、FIFO の close がそれを保証する。それでも close の
        // 前に barrier を置き、終了直前までの永続 put が反映されてからストアを畳む。失敗しても
        // warn して続行する。
        match sylphya_publisher.barrier() {
            Ok(()) => {
                tracing::info!(target: "ghost-shutdown", "persist flush confirmed");
            }
            Err(err) => {
                tracing::warn!(
                    target: "ghost-shutdown",
                    error = %err,
                    "persist flush barrier failed before sylphya close; continuing \
                     (write-through via FIFO close is the primary guarantee)"
                );
            }
        }
        sylphya_publisher.close();
        if let Err(err) = sylphya_handle.join() {
            tracing::error!(target: "ghost-shutdown", stage = "sylphya", error = %err, "sylphya actor join failed");
            failures.push(("sylphya", err));
        }

        if failures.is_empty() {
            tracing::info!(target: "ghost-shutdown", "ghost shutdown sequence completed");
            Ok(())
        } else {
            Err(GhostShutdownError { failures })
        }
    }

    /// 分解結線用（テストが手動で解体する）。通常は [`GhostRuntime::shutdown`] を使う。
    /// メッセージ送出・join は行わず、保持している全 `Sender`／`ActorHandle` を呼び出し側へ渡す
    /// （`mount` は破棄する。MAKOTO の DLL は、kanade が止まって鎖が落ちると自分で降りる）。
    pub fn into_parts(self) -> GhostParts {
        let GhostRuntime {
            kanade_tx,
            dispatcher_tx,
            ticker_tx,
            kanade_handle,
            dispatcher_handle,
            shiori_handle,
            start_relay_handle,
            down_relay_handle,
            choice_wake_relay_handle,
            ticker_handle,
            prop_writes_handle,
            sylphya_publisher,
            sylphya_reader,
            sylphya_handle,
            mount: _,
            shell_memory_root: _,
            shiori_probe: _,
            outside_writes: _,
            host_sink,
            makoto: _,
        } = self;
        if let Some(sink) = host_sink {
            sink.close();
        }

        GhostParts {
            kanade: kanade_tx,
            dispatcher: dispatcher_tx,
            ticker: ticker_tx,
            sylphya: sylphya_publisher,
            sylphya_reader,
            handles: GhostHandles {
                kanade: kanade_handle,
                dispatcher: dispatcher_handle,
                shiori: shiori_handle,
                start_relay: start_relay_handle,
                down_relay: down_relay_handle,
                choice_wake_relay: choice_wake_relay_handle,
                ticker: ticker_handle,
                prop_writes: prop_writes_handle,
                sylphya: sylphya_handle,
            },
        }
    }
}
