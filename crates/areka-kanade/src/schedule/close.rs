//! close 握手の Phase 分岐（OnClose GET・期限判定・終了系列）。
//!
//! 本モジュールは close 各待ち点（[`Phase::ClosePending`] の OnClose 応答待ち・
//! [`Phase::CloseTalkWait`] の close talk 再生完了待ち／期限判定）の遷移本体を担う。
//! 握手の始め（[`begin_close`]）は「すべて」の値なら `OnCloseAll` の GET、そうでなければ
//! `OnClose` の GET を送る。切替の相（`change.rs`）が `OnGhostChanging` の 204 で
//! `ChangeClosePending` へ移るときにも `OnClose` は送られ（終了要求で `yield_to_close` が
//! `ClosePending` へ移す）、本モジュールはその応答（Value／NoContent）分岐から先を実装する。
//! `OnCloseAll` の返事待ち（`ClosePending { then: Some(..) }`）の捌きは [`close_all`] に置く。
//!
//! # close 握手の状態遷移
//! - `ClosePending` + `ShioriReply{Value(script)}` → 応答スクリプトを一意 talk_id
//!   で再生起動要求（StartTalk）として配送し、`CloseTalkWait` へ遷移して再生完了通知を
//!   待つ（運行保留）。
//! - `ClosePending` + `ShioriReply{NoContent}`（204）→ **応答なし＝無言終了**
//!   （204 は拒否ではない）。追加イベントを発行せず
//!   `Unloading{CloseSilent}` へ直行する。
//! - `ClosePending` + `ShioriReply{Value(パラレルの 1 本)}` → それを始め、204 と同じ
//!   `Unloading{CloseSilent}` へ直行する。
//! - `CloseTalkWait{talk_id}` + `TalkDone{talk_id, reason: Ended | Interrupted}` →
//!   **終了へ進む**。別れの台詞は末尾に `\-` が在るのと同じ結果として扱うため、
//!   最後まで再生されても中断されても `Unloading{Quit}`＋`ShioriUnload` になる。よって close 握手
//!   から `Steady` へ戻る経路は **0 本**である（`Quit` は横断アームが `Unloading{Quit}` へ送るため本層には届かない）。
//! - `CloseTalkWait` + `Tick` → 再生完了待ちに時刻基準の上限（deadline）を設け、上限超過を
//!   判定して超過なら `error!` の上で `Unloading{DeadlineExceeded}` へ進む。
//!   握手入口で `last_now` が None（Tick 未受領）だった場合は deadline を None のまま入り、
//!   CloseTalkWait 最初の Tick 受領時点を起点に上限を設定する。
//!
//! # ログ規律
//! すべての遷移・防御アームは `tracing` を発行する。沈黙の失敗経路は存在しない。

use super::{
    Action, Input, Phase, State, TermCause, close_all, events, events_close_all, to_unloading_quit,
};
use crate::msg::{CloseReason, KanadeConfig, ShioriOutcome};
use crate::talk::{StartTalk, TalkId, is_parallel_script};
use dola::{TimeDelta, TimePoint};

/// close 握手（ClosePending / CloseTalkWait）のフェーズ分岐。
///
/// mod.rs のルーティング契約:
/// - `ClosePending` の ShioriReply（非 Failed）→ 本 step。
/// - 既知 talk の `CloseTalkWait` + `TalkDone{reason: Ended | Interrupted}` → 本 step。
/// - `ClosePending` / `CloseTalkWait` の Tick → 本 step。
///
/// `TalkEndReason::Quit`・ForceQuit・ShioriDown・Failed は横断アームで捌かれ本層には届かない。
pub(crate) fn step(state: State, input: Input, config: &KanadeConfig) -> (State, Vec<Action>) {
    match state.phase {
        Phase::ClosePending { then: Some(one) } => close_all::step(state, input, config, one),
        Phase::ClosePending { then: None } => on_close_pending(state, input, config),
        Phase::CloseTalkWait { talk_id, deadline } => {
            on_close_talk_wait(state, input, config, talk_id, deadline)
        }
        // ルーティング上ここには ClosePending / CloseTalkWait 以外は届かない（防御アーム）。
        _ => {
            tracing::warn!(target: "kanade", event = "close_phase_unexpected", "close 以外の Phase への close 入力——現 Phase 維持で継続");
            (state, Vec::new())
        }
    }
}

/// `ClosePending`（OnClose GET 応答待ち）の遷移。
///
/// - `ShioriReply{Value(script)}` → StartTalk 配送＋`CloseTalkWait` へ（deadline を入口で計算）。
/// - `ShioriReply{Value(パラレルの 1 本)}` → それを始めて無言終了と同じ相へ。
/// - `ShioriReply{NoContent}`（204）→ 無言終了（`Unloading{CloseSilent}`・追加イベントなし）。
/// - `ShioriReply{Notified}` → 構造上あり得ない（OnClose は GET）・warn!＋維持。
/// - `Tick{now}` → `last_now` 更新のみ・ClosePending 維持（close 中は pump しない）。
/// - その他 → 防御アーム（warn!＋維持）。
fn on_close_pending(mut state: State, input: Input, config: &KanadeConfig) -> (State, Vec<Action>) {
    match input {
        Input::ShioriReply { outcome, .. } => match outcome {
            ShioriOutcome::Value(script, _) if is_parallel_script(&script) => {
                super::parallel::start_and_unload(state, script)
            }
            ShioriOutcome::Value(script, _) => start_close_talk(state, script, config),
            ShioriOutcome::NoContent => {
                tracing::info!(target: "kanade", event = "close_silent", "OnClose 応答なし（204）——追加イベントなしで無言終了へ");
                state.phase = Phase::Unloading {
                    cause: TermCause::CloseSilent,
                };
                (state, vec![Action::ShioriUnload])
            }
            ShioriOutcome::Notified => {
                tracing::warn!(target: "kanade", event = "close_notified_unexpected", "ClosePending で Notified——OnClose は GET・構造上想定外・維持");
                (state, Vec::new())
            }
            other => {
                // Value/NoContent/Notified 以外（Unloaded 等）は待ち点に不整合。
                tracing::warn!(target: "kanade", event = "close_reply_unexpected", reply = other.kind(), "ClosePending で想定外の SHIORI 応答——現 Phase 維持で継続");
                (state, Vec::new())
            }
        },
        Input::Tick { now } => {
            // close 中は pump しない（OnClose GET の応答はシェルの要求タイムアウトで律速）。
            state.last_now = Some(now);
            (state, Vec::new())
        }
        _ => {
            tracing::warn!(target: "kanade", event = "close_pending_input_ignored", "ClosePending に無関係な入力——現 Phase 維持で継続");
            (state, Vec::new())
        }
    }
}

/// 別れの台詞の再生を起こし `CloseTalkWait` へ移る（期限は入口で決める）。
pub(super) fn start_close_talk(
    mut state: State,
    script: String,
    config: &KanadeConfig,
) -> (State, Vec<Action>) {
    let talk_id = super::take_talk_id(&mut state);
    let deadline = deadline_from(state.last_now, config);
    tracing::info!(target: "kanade", event = "close_talk_start", talk_id = talk_id.0, "OnClose 応答スクリプト——close talk を再生起動し完了を待機");
    state.phase = Phase::CloseTalkWait { talk_id, deadline };
    (
        state,
        vec![Action::StartTalk(StartTalk::new(talk_id, script))],
    )
}

/// close 握手開始: 「すべて」の値なら `OnCloseAll`、そうでなければ `OnClose` の GET を送り
/// `ClosePending` へ遷移する。
pub(super) fn begin_close(mut state: State, reason: CloseReason) -> (State, Vec<Action>) {
    // close 系遷移の掃除点。`CloseRequest` の**受領**（active talk 中の保留記録）で帳簿だけを消すと、
    // 選択が棄却されてバリアが解けず、待っている `TalkDone` が来ない。受領の側で消すのは、
    // `CancelChoice` と組で行う `choice_carry::release_for_pending` だけである。
    super::clear_choice_ledger(&mut state, "close_handshake_begin");
    // 通常 close 握手は会話なしの作り方で行う（online と balloon だけ写しから残す）。
    let snapshot = state.snapshot_without_talk();
    let call = if reason.is_all() {
        tracing::info!(target: "kanade", event = "close_all_handshake_begin", reason = reason.as_ref_str(), "OnCloseAll GET を発行し握手を開始");
        state.phase = Phase::ClosePending {
            then: Some(reason.one()),
        };
        events_close_all::on_close_all(reason, &snapshot)
    } else {
        tracing::info!(target: "kanade", event = "close_handshake_begin", reason = reason.as_ref_str(), "OnClose GET を発行し握手を開始");
        state.phase = Phase::ClosePending { then: None };
        events::on_close(reason.one(), &snapshot)
    };
    (state, vec![Action::ShioriRequest(call)])
}

/// `CloseTalkWait`（close talk 再生完了待ち／期限判定）の遷移。
///
/// - `TalkDone{reason: Ended | Interrupted}` → **終了へ進む**・`Unloading{Quit}`＋`ShioriUnload`
///   （終わり方で振り分けない）。
/// - `Tick{now}` → 期限判定（注入時刻のみで決定的）:
///   - deadline 未設定（None）→ 本 Tick を起点に設定・維持。
///   - `now >= deadline` → error!＋`Unloading{DeadlineExceeded}`（終了系列継続）。
///   - `now < deadline` → `last_now` 更新のみ・維持。
/// - その他 → 防御アーム（warn!＋維持）。
fn on_close_talk_wait(
    mut state: State,
    input: Input,
    config: &KanadeConfig,
    talk_id: TalkId,
    deadline: Option<TimePoint>,
) -> (State, Vec<Action>) {
    match input {
        Input::TalkDone(done) => {
            // mod.rs は既知 talk の Ended／Interrupted のみを委譲する（Quit と「利用者の中断＋
            // 終了の予約」は横断アームが先に終了系列へ送る）。別れの台詞は末尾に `\-` が在るのと
            // 同じ結果として扱うので、どの終わり方で届いてもここで終了へ進む。
            // talk_id 突合は mod.rs 済み。
            tracing::info!(target: "kanade", event = "close_talk_done_quit", talk_id = talk_id.0, reason = ?done.reason, "別れの台詞の再生が終わった——終わり方によらず終了系列（Quit）へ");
            to_unloading_quit(state, "close_talk_done_quit")
        }
        Input::Tick { now } => {
            state.last_now = Some(now);
            match talk_wait_tick(deadline, now, config) {
                TalkWaitTick::Armed(d) => {
                    tracing::info!(target: "kanade", event = "close_deadline_armed", talk_id = talk_id.0, deadline = %d, "CloseTalkWait 最初の Tick——再生完了待ち上限を設定");
                    state.phase = Phase::CloseTalkWait {
                        talk_id,
                        deadline: Some(d),
                    };
                    (state, Vec::new())
                }
                TalkWaitTick::Exceeded { overshoot } => {
                    tracing::error!(target: "kanade", event = "close_deadline_exceeded", talk_id = talk_id.0, overshoot = %overshoot, "close talk 再生完了待ちが上限超過——終了系列を継続");
                    state.phase = Phase::Unloading {
                        cause: TermCause::DeadlineExceeded,
                    };
                    (state, vec![Action::ShioriUnload])
                }
                TalkWaitTick::Waiting => (state, Vec::new()),
            }
        }
        _ => {
            tracing::warn!(target: "kanade", event = "close_talk_wait_input_ignored", "CloseTalkWait に無関係な入力——現 Phase 維持で継続");
            (state, Vec::new())
        }
    }
}

/// CloseTalkWait 入口の deadline を計算する。
///
/// `last_now == Some(n)` なら `n + close_talk_deadline` を上限とする。`None`（Tick 未受領で
/// 握手に入った場合）は None のまま入り、CloseTalkWait 最初の Tick 受領時点で確定する。
pub(super) fn deadline_from(
    last_now: Option<TimePoint>,
    config: &KanadeConfig,
) -> Option<TimePoint> {
    last_now.map(|n| deadline_after(n, config))
}

/// `now` から再生完了待ちの上限（`now + close_talk_deadline`）を決める。
fn deadline_after(now: TimePoint, config: &KanadeConfig) -> TimePoint {
    now + config.close_talk_deadline
}

/// 台詞の完了待ちの Tick の判定（終了の別れの台詞と切替の送り出しの台詞が共有する）。
pub(super) enum TalkWaitTick {
    /// 期限がまだ無かった——この Tick を起点に決めた期限。
    Armed(TimePoint),
    /// 期限を過ぎた——降ろす。
    Exceeded { overshoot: TimeDelta },
    /// 期限の前——待ち続ける。
    Waiting,
}

/// 「最初の Tick で期限を決める→過ぎたら降ろす→過ぎていなければ待つ」の判定を 1 か所に置く。
pub(super) fn talk_wait_tick(
    deadline: Option<TimePoint>,
    now: TimePoint,
    config: &KanadeConfig,
) -> TalkWaitTick {
    match deadline {
        None => TalkWaitTick::Armed(deadline_after(now, config)),
        Some(d) if now >= d => TalkWaitTick::Exceeded { overshoot: now - d },
        Some(_) => TalkWaitTick::Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msg::EventId;
    use crate::schedule::events::SourceEvent;
    use crate::schedule::log_capture::{capture, logged_once};
    use crate::schedule::step;
    use crate::schedule::translate_test_support::{config, pass_translate};
    use crate::talk::{TalkDone, TalkEndReason};
    use dola::TimeSpan;
    use dola::time::testing::at_ms;
    use tracing::Level;

    /// `close_talk_deadline` を任意に差し替えた config（期限判定を小さな値で回す）。
    fn config_with_deadline(deadline_ms: u32) -> KanadeConfig {
        let mut c = config();
        c.close_talk_deadline = TimeSpan::from_millis(deadline_ms);
        c
    }

    /// ClosePending 状態を任意の last_now で構築する（次のトークは 5 番）。`OnClose` を送った後の状態
    /// なので、応答の元のイベントの控え（`reply_source`）も `OnClose` にしておく（台詞の応答は翻訳を経る）。
    fn close_pending(last_now: Option<TimePoint>) -> State {
        State {
            phase: Phase::ClosePending { then: None },
            last_now,
            next_talk_id: 5,
            reply_source: Some(SourceEvent {
                id: EventId::Static("OnClose"),
                references: vec!["user".to_string()],
            }),
            ..State::initial()
        }
    }

    /// ClosePending に台詞の応答を入れ、翻訳（`Translate` → `TranslateDone`）を経た続きを返す。
    fn close_value(state: State, script: &str) -> (State, Vec<Action>) {
        let replied = step(
            state,
            Input::ShioriReply {
                outcome: ShioriOutcome::Value(script.to_string(), areka_talk::SecurityLevel::Local),
                origin: "test",
            },
            &config(),
        );
        assert!(
            matches!(replied.1.as_slice(), [Action::Translate(_)]),
            "OnClose の台詞は翻訳を経る（元のイベントが分かる）"
        );
        pass_translate(replied, &config())
    }

    /// CloseTalkWait 状態を任意の talk_id / deadline で構築する。
    fn close_talk_wait(talk_id: TalkId, deadline: Option<TimePoint>) -> State {
        State {
            phase: Phase::CloseTalkWait { talk_id, deadline },
            ..State::initial()
        }
    }

    // === 分岐1: 応答スクリプトあり（reason=Quit） ===
    // ClosePending + Value → StartTalk + CloseTalkWait（deadline = last_now + D）。
    // 続く TalkDone{reason:Quit} は横断アームで Unloading{Quit} + ShioriUnload。

    #[test]
    fn value_starts_close_talk_then_quit_unloads() {
        let d = 30_000;
        let (s1, actions1) = close_value(close_pending(Some(at_ms(1_000))), "bye");
        match s1.phase {
            Phase::CloseTalkWait { talk_id, deadline } => {
                assert_eq!(talk_id, TalkId(5));
                assert_eq!(
                    deadline,
                    Some(at_ms(1_000 + d)),
                    "deadline は入口で last_now + D"
                );
            }
            _ => panic!("expected CloseTalkWait"),
        }
        assert_eq!(s1.next_talk_id, 6, "talk_id 採番カウンタが進む");
        assert_eq!(actions1.len(), 1);
        match &actions1[0] {
            Action::StartTalk(StartTalk {
                talk_id, script, ..
            }) => {
                assert_eq!(*talk_id, TalkId(5));
                assert_eq!(script, "bye");
            }
            _ => panic!("expected StartTalk"),
        }

        let (s2, actions2) = step(
            s1,
            Input::TalkDone(TalkDone {
                talk_id: TalkId(5),
                reason: TalkEndReason::Quit,
                quit_reserved: false,
            }),
            &config(),
        );
        assert!(matches!(
            s2.phase,
            Phase::Unloading {
                cause: TermCause::Quit
            }
        ));
        assert!(matches!(actions2.as_slice(), [Action::ShioriUnload]));
    }

    // === 分岐2: 応答スクリプトあり（reason=Ended／Interrupted）→ 終了へ進む ===
    // 別れの台詞は末尾に `\-` が在るのと同じ結果として扱う。台本が最後まで再生されても、
    // 中断で終わっても終了へ進み（終わり方で振り分けない）、終了の握手から定常運転へ戻る経路は 1 本も無い。

    #[test]
    fn value_then_ended_or_interrupted_proceeds_to_quit() {
        for reason in [TalkEndReason::Ended, TalkEndReason::Interrupted] {
            let (s1, _a1) = close_value(close_pending(Some(at_ms(1_000))), "stay");
            let talk_id = match s1.phase {
                Phase::CloseTalkWait { talk_id, .. } => talk_id,
                _ => panic!("expected CloseTalkWait"),
            };

            let mut out = None;
            let ev = capture(|| {
                out = Some(step(
                    s1,
                    Input::TalkDone(TalkDone {
                        talk_id,
                        reason,
                        quit_reserved: false,
                    }),
                    &config(),
                ));
            });
            let (s2, actions2) = out.expect("step は必ず結果を返す");
            assert!(
                matches!(
                    s2.phase,
                    Phase::Unloading {
                        cause: TermCause::Quit
                    }
                ),
                "{reason:?} で終わっても終了へ進む（要件 3.6・3.7）"
            );
            assert!(
                matches!(actions2.as_slice(), [Action::ShioriUnload]),
                "終了の要求が出る"
            );

            let logged = logged_once(&ev, Level::INFO, "close_talk_done_quit");
            assert_eq!(
                logged.fields.get("talk_id").map(String::as_str),
                Some("5"),
                "記録は別れの台詞の talk_id を持つ。\n捕捉={ev:#?}"
            );
            assert_eq!(
                logged.fields.get("reason").map(String::as_str),
                Some(format!("{reason:?}").as_str()),
                "記録はどの終わり方で来たかを持つ。\n捕捉={ev:#?}"
            );
        }
    }

    // === 分岐3: 応答なし（204）→ 無言終了 ===

    #[test]
    fn no_content_causes_silent_close() {
        let (next, actions) = step(
            close_pending(Some(at_ms(1_000))),
            Input::ShioriReply {
                outcome: ShioriOutcome::NoContent,
                origin: "test",
            },
            &config(),
        );
        assert!(
            matches!(
                next.phase,
                Phase::Unloading {
                    cause: TermCause::CloseSilent
                }
            ),
            "204 は無言終了（DD-11）"
        );
        assert_eq!(
            next.next_talk_id, 5,
            "無言終了は talk 起動しない・採番しない"
        );
        assert!(
            matches!(actions.as_slice(), [Action::ShioriUnload]),
            "OnClose の 204 は追加のイベントを出さない"
        );
    }

    // === 分岐4: 待ち時間超過 → Unloading{DeadlineExceeded} ===

    #[test]
    fn deadline_exceeded_continues_termination() {
        let d = 30_000;
        let s = close_talk_wait(TalkId(7), Some(at_ms(1_000 + d)));
        let (next, actions) = step(
            s,
            Input::Tick {
                now: at_ms(1_000 + d),
            },
            &config(),
        );
        assert!(
            matches!(
                next.phase,
                Phase::Unloading {
                    cause: TermCause::DeadlineExceeded
                }
            ),
            "上限超過で終了系列（DeadlineExceeded）へ"
        );
        assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    }

    // === deadline: 入口 last_now None → 最初の Tick で確定 ===

    #[test]
    fn deadline_armed_on_first_tick_when_entered_without_now() {
        let small = 100;
        let s = close_talk_wait(TalkId(2), None);
        let (s1, a1) = step(
            s,
            Input::Tick { now: at_ms(500) },
            &config_with_deadline(small),
        );
        match s1.phase {
            Phase::CloseTalkWait { talk_id, deadline } => {
                assert_eq!(talk_id, TalkId(2));
                assert_eq!(deadline, Some(at_ms(600)), "最初の Tick を起点に上限を設定");
            }
            _ => panic!("expected CloseTalkWait with armed deadline"),
        }
        assert_eq!(s1.last_now, Some(at_ms(500)));
        assert!(a1.is_empty(), "起点設定のみ・発行なし");

        let (s2, a2) = step(
            s1,
            Input::Tick { now: at_ms(600) },
            &config_with_deadline(small),
        );
        assert!(matches!(
            s2.phase,
            Phase::Unloading {
                cause: TermCause::DeadlineExceeded
            }
        ));
        assert!(matches!(a2.as_slice(), [Action::ShioriUnload]));
    }

    // === deadline: 未超過 Tick → 維持・last_now 更新・発行なし ===

    #[test]
    fn tick_before_deadline_stays_and_updates_last_now() {
        let d = 30_000;
        let s = close_talk_wait(TalkId(4), Some(at_ms(1_000 + d)));
        let now = at_ms(1_000 + d - 1);
        let (next, actions) = step(s, Input::Tick { now }, &config());
        match next.phase {
            Phase::CloseTalkWait { talk_id, deadline } => {
                assert_eq!(talk_id, TalkId(4), "維持");
                assert_eq!(deadline, Some(at_ms(1_000 + d)), "deadline 不変");
            }
            _ => panic!("expected CloseTalkWait preserved"),
        }
        assert_eq!(next.last_now, Some(now), "last_now は更新される");
        assert!(actions.is_empty(), "未超過は発行なし");
    }

    // === ClosePending + Tick → last_now 更新・ClosePending 維持 ===

    #[test]
    fn close_pending_tick_updates_last_now_and_stays() {
        let (next, actions) = step(
            close_pending(Some(at_ms(1_000))),
            Input::Tick { now: at_ms(2_000) },
            &config(),
        );
        assert!(
            matches!(next.phase, Phase::ClosePending { .. }),
            "ClosePending を維持"
        );
        assert_eq!(next.last_now, Some(at_ms(2_000)), "last_now は更新される");
        assert!(actions.is_empty(), "close 中は pump しない");
    }

    // === ClosePending + Value で last_now None のとき deadline は None ===

    #[test]
    fn value_with_no_prior_tick_enters_wait_with_none_deadline() {
        let (next, actions) = close_value(close_pending(None), "hi");
        match next.phase {
            Phase::CloseTalkWait { talk_id, deadline } => {
                assert_eq!(talk_id, TalkId(5));
                assert_eq!(deadline, None, "Tick 未受領で握手に入ると deadline は None");
            }
            _ => panic!("expected CloseTalkWait with None deadline"),
        }
        assert!(matches!(actions.as_slice(), [Action::StartTalk(_)]));
    }

    // === 防御: ClosePending で Notified（構造上あり得ない）→ 維持・発行なし ===

    #[test]
    fn close_pending_notified_is_defensive_and_stays() {
        let (next, actions) = step(
            close_pending(Some(at_ms(1_000))),
            Input::ShioriReply {
                outcome: ShioriOutcome::Notified,
                origin: "test",
            },
            &config(),
        );
        assert!(matches!(next.phase, Phase::ClosePending { .. }));
        assert!(actions.is_empty());
    }

    // === 防御: CloseTalkWait で予期しない ShioriReply → 維持・発行なし ===

    #[test]
    fn close_talk_wait_unexpected_reply_is_defensive() {
        let s = close_talk_wait(TalkId(2), Some(at_ms(5_000)));
        // CloseTalkWait は応答待ちではない（awaits_reply に含まれない）ため、mod.rs の
        // unexpected_reply アームで握り潰される想定だが、直接 close::step に渡した場合の
        // 防御も確認する（発行なし・維持）。
        let (next, actions) = super::step(
            s,
            Input::ShioriReply {
                outcome: ShioriOutcome::Notified,
                origin: "test",
            },
            &config(),
        );
        assert!(matches!(
            next.phase,
            Phase::CloseTalkWait {
                talk_id: TalkId(2),
                ..
            }
        ));
        assert!(actions.is_empty());
    }
}
