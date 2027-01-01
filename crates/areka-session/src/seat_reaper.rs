//! 降ろした席の実行系と seriko の後始末を背景のスレッドで待つ降ろしの手。
//!
//! UI スレッドは [`GhostSession::detach_for_reap`](crate::ghost_session::GhostSession) までを済ませ、
//! 残り（[`SessionRemains`]）を [`SeatReaper::reap`] へ渡して待たずに戻る。アプリの終わりは
//! [`SeatReaper::wait`] が降ろし中の席を期限まで待つ。背景の仕事の門（`exit_wait`）とは別の口で、門は閉じない。

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

use areka_ghost::{GhostRuntime, GhostShutdownError, MAKOTO_TEARDOWN_GRACE, MakotoHost};
use areka_kanade::{CloseReason, KanadeMsg, KanadeNotice, ShioriCut, WaitBudget};
use areka_placement::seat::GhostSeatId;
use wintf::ecs::world::{WakingSender, waking_channel};

/// UI スレッドの段を済ませたセッションの残り（実行系と seriko の握り）。背景のスレッドへ渡せる。
///
/// **落としても何も起きない。降ろすのは必ず [`SessionRemains::finish`] を呼ぶこと。**
pub struct SessionRemains {
    pub(crate) ghost: Option<GhostRuntime>,
    pub(crate) seriko: Option<areka_actor::ActorHandle>,
    /// 降ろし終えるまで持つだけの欄（kanade への送出端の写しと知らせの受信端）。
    pub(crate) _kanade: Option<Sender<KanadeMsg>>,
    pub(crate) _notices: Receiver<KanadeNotice>,
}

const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<SessionRemains>();
};

impl SessionRemains {
    /// 残りを降ろす: ゴースト実行系の終了（`reason` を渡す・`budget` が在れば見張りつき）→ seriko の join。
    /// 無い段は飛ばし、失敗は `error!` の上で `Err` を返して以降を飛ばす。戻りの 2 つ目は上限で
    /// SHIORI の待ちを打ち切ったときだけ `Some`。
    pub fn finish(
        self,
        reason: CloseReason,
        budget: Option<WaitBudget>,
    ) -> (windows_core::Result<()>, Option<ShioriCut>) {
        let mut cut = None;
        let result = self.finish_with(|runtime| match budget {
            Some(budget) => {
                let (result, fired) = runtime.shutdown_within(reason, budget);
                cut = fired;
                result
            }
            None => runtime.shutdown(reason),
        });
        (result, cut)
    }

    /// 期限なしの [`SessionRemains::finish`] と同じ手順で降ろし、MAKOTO の DLL の降ろしは始めるだけで待たない。
    pub(crate) fn finish_leaving_makoto(self, reason: CloseReason) -> windows_core::Result<()> {
        self.finish_with(|runtime| runtime.shutdown_leaving_makoto(reason))
    }

    /// 降ろす手順の本体（実行系の終わらせ方は `down` が決める）。
    fn finish_with(
        self,
        down: impl FnOnce(GhostRuntime) -> Result<(), GhostShutdownError>,
    ) -> windows_core::Result<()> {
        // 終了握手: OnClose 応答の再生完了待ちは kanade の `ForceQuit` 終了系列内で処理される。
        if let Some(runtime) = self.ghost
            && let Err(err) = down(runtime)
        {
            tracing::error!(error = %err, "ghost 結線層の終了統括に失敗しました");
            return Err(windows_core::Error::from_hresult(crate::bindings::E_FAIL));
        }

        // seriko inbox への送信端は 4 本ある: (a) ghost 側の `SerikoSink`（上の `shutdown` が drop）、
        // (b) loop ticker closure の `tick_sink`、(c) セッションの複製、(d) 受け口の送出端の束の送り手
        // （(b)〜(d) は `detach_for_reap` が落とす）。全端が drop されて inbox が切断され seriko worker は
        // 自然終了するので、この join は速やかに戻る。
        if let Some(seriko) = self.seriko
            && let Err(err) = seriko.join()
        {
            tracing::error!(error = %err, "seriko アクターの join に失敗しました");
            return Err(windows_core::Error::from_hresult(crate::bindings::E_FAIL));
        }

        Ok(())
    }
}

/// 背景で降ろし終えた席。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReapedSeat {
    pub seat: GhostSeatId,
    pub ghost: String,
    /// 後始末が失敗せずに終わったか。
    pub ok: bool,
}

/// 期限までに降ろし終えず、待つのを打ち切った席。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutSeat {
    pub seat: GhostSeatId,
    pub ghost: String,
}

/// 降ろし中の席を期限まで待った結果。
#[derive(Debug, Default)]
pub struct ReapWait {
    pub finished: Vec<ReapedSeat>,
    pub cut: Vec<CutSeat>,
}

/// 降ろし中の席。
struct Reaping {
    seat: GhostSeatId,
    ghost: String,
    /// 実行系の在る席の、MAKOTO の鎖の写し。
    makoto: Option<Arc<MakotoHost>>,
}

/// 降ろしの手（UI スレッドが 1 つ持つ）。
pub struct SeatReaper {
    reaping: Vec<Reaping>,
    done_tx: WakingSender<ReapedSeat>,
    done_rx: Receiver<ReapedSeat>,
}

impl Default for SeatReaper {
    fn default() -> Self {
        let (done_tx, done_rx) = waking_channel();
        Self {
            reaping: Vec::new(),
            done_tx,
            done_rx,
        }
    }
}

impl SeatReaper {
    /// セッションの残りを背景のスレッドで降ろし始め、待たずに戻る。
    pub fn reap(
        &mut self,
        seat: GhostSeatId,
        ghost: String,
        remains: SessionRemains,
        reason: CloseReason,
    ) {
        let makoto = remains
            .ghost
            .as_ref()
            .map(|runtime| Arc::clone(runtime.makoto()));
        self.reap_chained(seat, ghost, makoto, move || remains.finish(reason, None).0);
    }

    /// 後始末 `teardown` を背景のスレッドで走らせ、待たずに戻る。
    #[cfg(test)]
    pub(crate) fn reap_with(
        &mut self,
        seat: GhostSeatId,
        ghost: String,
        teardown: impl FnOnce() -> windows_core::Result<()> + Send + 'static,
    ) {
        self.reap_chained(seat, ghost, None, teardown);
    }

    fn reap_chained(
        &mut self,
        seat: GhostSeatId,
        ghost: String,
        makoto: Option<Arc<MakotoHost>>,
        teardown: impl FnOnce() -> windows_core::Result<()> + Send + 'static,
    ) {
        let done = self.done_tx.clone();
        let name = ghost.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("seat-reaper-{seat}"))
            .spawn(move || {
                let started = Instant::now();
                let ok = match catch_unwind(AssertUnwindSafe(teardown)) {
                    Ok(Ok(())) => {
                        tracing::info!(
                            event = "seat_down_ms",
                            seat = %seat,
                            ghost = name.as_str(),
                            ms = started.elapsed().as_millis() as u64,
                            "降ろした席の後始末を背景で終えた"
                        );
                        true
                    }
                    Ok(Err(err)) => {
                        tracing::error!(
                            event = "seat_down_failed",
                            seat = %seat,
                            ghost = name.as_str(),
                            error = %err,
                            "降ろした席の後始末が背景で失敗した"
                        );
                        false
                    }
                    Err(_) => {
                        tracing::error!(
                            event = "seat_down_failed",
                            seat = %seat,
                            ghost = name.as_str(),
                            error = "panic",
                            "降ろした席の後始末が背景で倒れた"
                        );
                        false
                    }
                };
                // 受け手（降ろしの手）が先に落ちていれば知らせる先が無い。結果は上の記録に残っている。
                let _ = done.send(ReapedSeat {
                    seat,
                    ghost: name,
                    ok,
                });
            });
        if let Err(err) = spawned {
            tracing::error!(
                event = "seat_down_failed",
                seat = %seat,
                ghost = ghost.as_str(),
                error = %err,
                "降ろしの手のスレッドを起こせず、席の後始末を走らせられなかった"
            );
            let _ = self.done_tx.send(ReapedSeat {
                seat,
                ghost: ghost.clone(),
                ok: false,
            });
        }
        self.reaping.push(Reaping {
            seat,
            ghost,
            makoto,
        });
    }

    /// 降ろし中の席（渡した順）。
    pub fn reaping(&self) -> Vec<GhostSeatId> {
        self.reaping.iter().map(|r| r.seat).collect()
    }

    /// 降ろし終えた席を待たずに汲む。
    pub fn take_finished(&mut self) -> Vec<ReapedSeat> {
        let mut finished = Vec::new();
        while let Ok(done) = self.done_rx.try_recv() {
            self.settle(done, &mut finished);
        }
        finished
    }

    /// 降ろし中の席を `budget` の残りの時間だけ待ち、降ろし終えた席と打ち切った席を返す。
    ///
    /// 待つ前に、残っている席の MAKOTO の期限を予算の中へ縮める。応答しない DLL だけが理由で席を打ち切らないため。
    /// 期限は `budget.started + budget.limit`（今から数え直さない）。打ち切った席は `warn!(seat_down_cut)` を
    /// 残して待ちから外す（その後始末が後から終わっても数えない）。
    pub fn wait(&mut self, budget: WaitBudget) -> ReapWait {
        let deadline = budget.started + budget.limit;
        let mut finished = self.take_finished();
        // 降ろしの期限も応答と同じ早さにすると、SHIORI が降りるのに時間のかかった席で、正常な DLL まで終わらせてしまう。
        let reply_until = budget.started + MAKOTO_TEARDOWN_GRACE;
        let unload_until = budget.started + budget.limit * 2 / 3;
        for makoto in self.reaping.iter().filter_map(|r| r.makoto.as_ref()) {
            makoto.hurry(reply_until, unload_until);
        }
        while !self.reaping.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.done_rx.recv_timeout(left) {
                Ok(done) => self.settle(done, &mut finished),
                Err(_) => break,
            }
        }
        let cut: Vec<CutSeat> = self
            .reaping
            .drain(..)
            .map(|Reaping { seat, ghost, .. }| CutSeat { seat, ghost })
            .collect();
        for CutSeat { seat, ghost } in &cut {
            tracing::warn!(
                event = "seat_down_cut",
                seat = %seat,
                ghost = ghost.as_str(),
                "期限までに席の後始末が終わらなかったので、待つのを打ち切った"
            );
        }
        ReapWait { finished, cut }
    }

    fn settle(&mut self, done: ReapedSeat, finished: &mut Vec<ReapedSeat>) {
        if let Some(at) = self.reaping.iter().position(|r| r.seat == done.seat) {
            self.reaping.remove(at);
            finished.push(done);
        }
    }
}

#[cfg(test)]
#[path = "seat_reaper_makoto_tests.rs"]
mod makoto_tests;

#[cfg(test)]
#[path = "seat_reaper_tests.rs"]
mod tests;
