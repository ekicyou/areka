//! トークの完了の後の判断（表 B）の檻。
//!
//! 表 B の全行と、表 A の各腕（完了の振り分け）から表 B への到達を、最上位の `step` を直接駆動して
//! 固定する。時刻は `Tick` で注入する。B2 の「終了の要求を保留している」は完了の振り分けからは
//! 届かない（保留の終了は定常の完了が必ず消化する）ので、判断の入口を直に呼んで固定する。

use super::super::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use super::super::{ActiveTalk, Input, Phase};
use super::tests::{
    FINAL, ORIGINAL, accept_change, feed, reply_and_start, reply_value, start_translated, started,
    steady_none,
};
use super::{ShownTalk, after_talk_done};
use crate::change::{CancelReason, GapRaise, KanadeNotice, ShioriMethod};
use crate::msg::{CloseReason, ShioriCall, ShioriOutcome};
use crate::schedule::translate::ScriptSource;
use crate::schedule::{Action, State};
use areka_talk::{ScriptOrigin, TalkDone, TalkEndReason, TalkId};
use dola::time::testing::{at_ms, delta_ms};
use tracing::Level;

/// 完了の知らせを組む。
pub(super) fn done(talk_id: TalkId, reason: TalkEndReason, quit_reserved: bool) -> Input {
    Input::TalkDone(TalkDone::new(talk_id, reason, quit_reserved))
}

/// 中断で止まった完了の知らせを、中断位置つきで組む。
fn interrupted(talk_id: TalkId, break_position: Option<usize>) -> Input {
    Input::TalkDone(TalkDone {
        break_position,
        ..TalkDone::new(talk_id, TalkEndReason::Interrupted, false)
    })
}

/// 入力を捕捉つきで入れる。
pub(super) fn feed_capturing(s: &mut State, input: Input) -> (Vec<Action>, Vec<CapturedEvent>) {
    let mut out = Vec::new();
    let ev = capture(|| out = feed(s, input));
    (out, ev)
}

/// 指示の列の中の GET（ID と Reference）。
pub(super) fn gets(actions: &[Action]) -> Vec<(&str, &[String])> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::ShioriRequest(ShioriCall::Get { id, references, .. }) => {
                Some((id.as_str(), references.as_slice()))
            }
            _ => None,
        })
        .collect()
}

/// 3 つのイベントの GET が 1 本も無い。
pub(super) fn assert_no_balloon_event(actions: &[Action], at: &str) {
    assert!(
        gets(actions)
            .iter()
            .all(|(id, _)| !id.starts_with("OnBalloon")),
        "{at}: バルーンの 3 つのイベントは送らない"
    );
}

/// 記録のフィールドの値。
pub(super) fn field<'a>(line: &'a CapturedEvent, name: &str) -> Option<&'a str> {
    line.fields.get(name).map(String::as_str)
}

/// 送らなかった記録がちょうど 1 行あり、イベント名と理由と相が期待どおり。
pub(super) fn assert_not_sent(ev: &[CapturedEvent], id: &str, reason: &str, phase: &str) {
    let line = logged_once(ev, Level::INFO, "balloon_event_not_sent");
    assert_eq!(
        (
            field(line, "id"),
            field(line, "reason"),
            field(line, "phase")
        ),
        (Some(id), Some(reason), Some(phase)),
        "送らなかったイベント名・理由・完了の後の相を記録する（要件 7.2）。\n捕捉={ev:#?}"
    );
}

/// 定常でトークを再生し、中断を受け入れた状態（scope 付き）。
fn steady_broken(scope: u32) -> (State, TalkId) {
    let mut s = steady_none();
    let talk = start_translated(&mut s, 2_000, FINAL);
    let actions = feed(
        &mut s,
        Input::UserBreak {
            scope,
            talk_id: Some(talk),
        },
    );
    assert!(
        matches!(actions.as_slice(), [Action::CancelChoice { talk_id }] if *talk_id == talk),
        "前提: 中断は受け入れられている"
    );
    (s, talk)
}

// --- B3: 中断で止まって定常へ戻ったら OnBalloonBreak ---

/// 定常のトークを中断して止まり終えたら、定常へ戻った同じ `step` で `OnBalloonBreak` を 1 本送る
/// （Reference0＝翻訳の後の最終の台本・Reference1＝scope・Reference2＝中断位置）。
#[test]
fn b3_break_then_steady_sends_balloon_break() {
    let (mut s, talk) = steady_broken(1);
    let (actions, ev) = feed_capturing(&mut s, interrupted(talk, Some(6)));
    assert!(
        matches!(s.phase, Phase::Steady { talk: None }),
        "定常へ戻る"
    );
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonBreak",
            &[FINAL.to_string(), "1".to_string(), "6".to_string()][..]
        )],
        "指示は OnBalloonBreak の GET 1 本だけ"
    );
    let line = logged_once(&ev, Level::INFO, "balloon_event_sent");
    assert_eq!(
        (
            field(line, "id"),
            field(line, "cause"),
            field(line, "scope"),
            field(line, "position"),
            field(line, "talk_id")
        ),
        (
            Some("OnBalloonBreak"),
            Some("break"),
            Some("1"),
            Some("6"),
            Some(talk.0.to_string().as_str())
        ),
        "イベント名・きっかけ・scope・中断位置・トークの番号を 1 行で記録する（要件 7.1）。\n捕捉={ev:#?}"
    );
    assert_not_logged(&ev, "balloon_event_not_sent");
    assert_not_logged(&ev, "break_position_unknown");
}

/// 完了に中断位置が無ければ、Reference2 を空にして 3 個のまま送り、警告を 1 行残す。
#[test]
fn b3_completion_without_a_position_sends_it_empty_with_a_warning() {
    let (mut s, talk) = steady_broken(1);
    let (actions, ev) = feed_capturing(&mut s, interrupted(talk, None));
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonBreak",
            &[FINAL.to_string(), "1".to_string(), String::new()][..]
        )]
    );
    let warned = logged_once(&ev, Level::WARN, "break_position_unknown");
    assert_eq!(
        field(warned, "talk_id"),
        Some(talk.0.to_string().as_str()),
        "捕捉={ev:#?}"
    );
    let sent = logged_once(&ev, Level::INFO, "balloon_event_sent");
    assert_eq!(field(sent, "position"), None);
    assert_not_logged(&ev, "balloon_event_script_missing");
}

/// 控えの台本が空文字列でも、控えが在れば中断位置を渡す（最初の刻みの前の `0` を含む）。
#[test]
fn b3_empty_shown_script_still_passes_the_position() {
    let (mut s, talk) = steady_broken(0);
    s.shown.as_mut().expect("控えがある").script.clear();
    let (actions, ev) = feed_capturing(&mut s, interrupted(talk, Some(0)));
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonBreak",
            &[String::new(), "0".to_string(), "0".to_string()][..]
        )]
    );
    assert_not_logged(&ev, "break_position_unknown");
    assert_not_logged(&ev, "balloon_event_script_missing");
}

/// 応答が台本なら翻訳を通って新しいトークが始まり、204 なら定常のまま何もしない。
#[test]
fn b3_reply_script_is_translated_and_204_stays_steady() {
    let (mut s, talk) = steady_broken(0);
    feed(&mut s, done(talk, TalkEndReason::Interrupted, false));
    let actions = reply_value(&mut s, ORIGINAL, "OnBalloonBreak");
    assert!(
        matches!(actions.as_slice(), [Action::Translate(req)]
            if matches!(&req.source, ScriptSource::Event(e) if e.id.as_str() == "OnBalloonBreak")),
        "台本の応答は元のイベント OnBalloonBreak として翻訳へ預ける"
    );
    let actions = feed(
        &mut s,
        Input::TranslateDone(Ok(crate::schedule::translate::Translated::local(FINAL))),
    );
    let (next, script) = started(&actions);
    assert_ne!(next, talk, "新しい番号のトークが始まる");
    assert_eq!(script, FINAL);
    assert!(matches!(s.phase, Phase::Steady { talk: Some(_) }));

    let (mut s, talk) = steady_broken(0);
    feed(&mut s, done(talk, TalkEndReason::Interrupted, false));
    let actions = feed(
        &mut s,
        Input::ShioriReply {
            outcome: ShioriOutcome::NoContent,
            origin: "OnBalloonBreak",
        },
    );
    assert!(actions.is_empty(), "204 は何も再生しない");
    assert!(
        matches!(s.phase, Phase::Steady { talk: None }),
        "定常のまま"
    );
}

// --- B4: 中断を出したがトークが自分で最後まで流れていた ---

/// 中断の控えがあって `Ended` で終わったら `OnBalloonClose`（Reference0＝控えの台本）を 1 本送り、
/// 送り済みの印を立てる。印が既に立っていれば送らず理由を記録する。
#[test]
fn b4_break_but_ended_sends_balloon_close_once() {
    let (mut s, talk) = steady_broken(0);
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert_eq!(
        gets(&actions),
        vec![("OnBalloonClose", &[FINAL.to_string()][..])]
    );
    assert!(s.shown.as_ref().is_some_and(|shown| shown.close_sent));
    let line = logged_once(&ev, Level::INFO, "balloon_event_sent");
    assert_eq!(field(line, "cause"), Some("close"), "捕捉={ev:#?}");
    assert_eq!(field(line, "scope"), None, "scope は中断のときだけ載せる");
    assert_eq!(field(line, "position"), None, "中断位置も同じ");

    let (mut s, talk) = steady_broken(0);
    s.shown.as_mut().expect("控えがある").close_sent = true;
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert_no_balloon_event(&actions, "送り済み");
    assert_not_sent(&ev, "OnBalloonClose", "already_sent", "Steady");
}

// --- B5: 預かった時間切れの知らせ ---

/// 預かりがあれば完了で `OnBalloonTimeout`（Reference1＝`0`）を 1 本送り、送り済みの印を立てて
/// 預かりを下ろす。送り済みなら送らず理由を記録する。
#[test]
fn b5_pending_timeout_is_sent_on_completion_once() {
    let mut s = steady_none();
    let talk = start_translated(&mut s, 2_000, FINAL);
    s.shown.as_mut().expect("控えがある").timeout_pending = true;
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonTimeout",
            &[FINAL.to_string(), "0".to_string()][..]
        )]
    );
    let shown = s.shown.as_ref().expect("控えは残る");
    assert!(shown.timeout_sent && !shown.timeout_pending);
    let line = logged_once(&ev, Level::INFO, "balloon_event_sent");
    assert_eq!(field(line, "cause"), Some("timeout"), "捕捉={ev:#?}");

    let mut s = steady_none();
    let talk = start_translated(&mut s, 2_000, FINAL);
    let shown = s.shown.as_mut().expect("控えがある");
    shown.timeout_pending = true;
    shown.timeout_sent = true;
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert_no_balloon_event(&actions, "送り済み");
    assert_not_sent(&ev, "OnBalloonTimeout", "already_sent", "Steady");
    assert!(
        !s.shown.as_ref().expect("控えは残る").timeout_pending,
        "預かりは下ろす"
    );
}

/// B3 と B5 が同時なら B3 を採り、預かりを捨てたことを記録する（`talk_gone` とは取り違えない）。
#[test]
fn b3_wins_over_b5_and_drops_the_pending_timeout() {
    let (mut s, talk) = steady_broken(1);
    s.shown.as_mut().expect("控えがある").timeout_pending = true;
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert_eq!(
        gets(&actions).iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        vec!["OnBalloonBreak"]
    );
    assert_not_sent(&ev, "OnBalloonTimeout", "superseded_by_break", "Steady");
    let shown = s.shown.as_ref().expect("控えは残る");
    assert!(!shown.timeout_pending && !shown.timeout_sent);
}

// --- B1: 控えも預かりも無い ---

/// 普通の完了は何もせず、3 つのイベントの記録も出さない。
#[test]
fn b1_plain_completion_does_nothing() {
    let mut s = steady_none();
    let talk = start_translated(&mut s, 2_000, FINAL);
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert!(actions.is_empty());
    assert_not_logged(&ev, "balloon_event_sent");
    assert_not_logged(&ev, "balloon_event_not_sent");
}

/// 選択肢の時間切れの解除で終わったトークは中断の控えが無いので B1 に落ち、`OnBalloonBreak` は
/// 出ない。
#[test]
fn b1_choice_timeout_release_sends_no_balloon_break() {
    let mut s = steady_none();
    let talk = start_translated(&mut s, 2_000, FINAL);
    feed(
        &mut s,
        Input::ChoiceWaiting {
            talk_id: talk,
            choice_ids: vec!["OnMenu".to_string()],
            display_end: at_ms(3_000),
            timeout_directive: Some(delta_ms(1_000)),
        },
    );
    let actions = feed(&mut s, Input::Tick { now: at_ms(10_000) });
    assert_eq!(
        gets(&actions).iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        vec!["OnChoiceTimeout"],
        "前提: 選択肢の時間切れを送る"
    );
    let actions = feed(
        &mut s,
        Input::ShioriReply {
            outcome: ShioriOutcome::NoContent,
            origin: "OnChoiceTimeout",
        },
    );
    assert!(
        matches!(actions.as_slice(), [Action::CancelChoice { talk_id }] if *talk_id == talk),
        "前提: 204 で選択待ちを解除してトークを止める"
    );
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert!(matches!(s.phase, Phase::Steady { talk: None }));
    assert_no_balloon_event(&actions, "選択肢の時間切れの解除");
    assert_not_logged(&ev, "balloon_event_sent");
}

// --- 表 A の各腕から: 送る（切替の中止の知らせが GET より先） ---

/// 中断して止まり終えた結果が「切替の中止の知らせ → OnBalloonBreak」の順であることを確かめる。
fn assert_cancelled_then_break(s: &mut State, talk: TalkId, scope: u32) {
    feed(
        s,
        Input::UserBreak {
            scope,
            talk_id: Some(talk),
        },
    );
    let actions = feed(s, done(talk, TalkEndReason::Interrupted, true));
    assert!(
        matches!(s.phase, Phase::Steady { talk: None }),
        "定常へ戻る"
    );
    match actions.as_slice() {
        [
            Action::Notice(KanadeNotice::ChangeCancelled {
                reason: CancelReason::UserBreak,
            }),
            Action::ShioriRequest(ShioriCall::Get { id, references, .. }),
        ] => {
            assert_eq!(id.as_str(), "OnBalloonBreak");
            assert_eq!(
                references,
                &vec![FINAL.to_string(), scope.to_string(), String::new()]
            );
        }
        _ => panic!("切替の中止の知らせが GET より先に並ぶはず（要件 1.1）"),
    }
}

/// ゴーストの切替の送り出しの台詞（`OnGhostChanging`）を中断したら、切替を中止して定常へ戻り
/// `OnBalloonBreak` を送る（終了の予約は切替の相では効かない）。
#[test]
fn a4_ghost_changing_talk_break_sends_after_cancel_notice() {
    let mut s = steady_none();
    accept_change(&mut s);
    let talk = reply_and_start(&mut s, "OnGhostChanging", FINAL);
    assert!(matches!(s.phase, Phase::ChangeTalkWait { .. }));
    assert_cancelled_then_break(&mut s, talk, 0);
}

/// 切替の `OnClose` の別れの台詞を中断しても、切替の中止で定常へ戻るので送る。
#[test]
fn a4_change_farewell_talk_break_sends_after_cancel_notice() {
    let mut s = steady_none();
    accept_change(&mut s);
    feed(
        &mut s,
        Input::ShioriReply {
            outcome: ShioriOutcome::NoContent,
            origin: "OnGhostChanging",
        },
    );
    let talk = reply_and_start(&mut s, "OnClose", FINAL);
    assert!(matches!(s.phase, Phase::ChangeCloseTalkWait { .. }));
    assert_cancelled_then_break(&mut s, talk, 1);
}

/// シェルの切替の台詞（`OnShellChanging`）の中断は、終了の予約があっても定常へ戻るので送る
/// （A2 は印の中断で外れる）。
#[test]
fn a4_shell_changing_talk_break_sends() {
    let mut s = steady_none();
    feed(
        &mut s,
        Input::AwaitTalkGap {
            raise: Some(GapRaise {
                id: "OnShellChanging".to_string(),
                references: vec!["次のシェル".to_string()],
                method: ShioriMethod::Get,
            }),
        },
    );
    let talk = reply_and_start(&mut s, "OnShellChanging", FINAL);
    feed(
        &mut s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk),
        },
    );
    let actions = feed(&mut s, done(talk, TalkEndReason::Interrupted, true));
    assert!(matches!(s.phase, Phase::Steady { talk: None }));
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonBreak",
            &[FINAL.to_string(), "0".to_string(), String::new()][..]
        )]
    );
}

// --- 表 A の各腕から: 送らない（理由が残る） ---

/// 止めた台本が終了を予約していたら終了へ進み、送らない（A2）。
#[test]
fn a2_break_quit_sends_nothing_and_records_why() {
    let (mut s, talk) = steady_broken(0);
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, true));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    assert_not_sent(&ev, "OnBalloonBreak", "not_steady", "Unloading");
}

/// 終了の握手の別れの台詞を中断したら終了へ進み、送らない。
#[test]
fn a4_close_farewell_break_sends_nothing() {
    let mut s = steady_none();
    feed(
        &mut s,
        Input::CloseRequest {
            reason: CloseReason::System,
        },
    );
    let talk = reply_and_start(&mut s, "OnClose", FINAL);
    assert!(matches!(s.phase, Phase::CloseTalkWait { .. }));
    feed(
        &mut s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk),
        },
    );
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    assert_not_sent(&ev, "OnBalloonBreak", "not_steady", "Unloading");
}

/// 保留の終了があれば終了の握手へ進み、送らない。
#[test]
fn a4_pending_close_sends_nothing() {
    let (mut s, talk) = steady_broken(0);
    feed(
        &mut s,
        Input::CloseRequest {
            reason: CloseReason::System,
        },
    );
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert_no_balloon_event(&actions, "保留の終了");
    assert_not_sent(&ev, "OnBalloonBreak", "not_steady", "ClosePending");
}

/// 保留の切替があれば切替を始め、送らない（A3）。
#[test]
fn a3_pending_change_sends_nothing() {
    let (mut s, talk) = steady_broken(0);
    accept_change(&mut s);
    assert!(s.pending_change.is_some(), "前提: 再生中の切替は保留される");
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert_no_balloon_event(&actions, "保留の切替");
    assert_not_sent(&ev, "OnBalloonBreak", "not_steady", "ChangePending");
}

/// 起動の途中の相のまま挨拶の完了が届いたら起動の途中のままで、送らない（守りの腕）。
#[test]
fn a4_boot_greeting_break_sends_nothing() {
    let mut s = State {
        phase: Phase::BootVersion {
            talk: Some(ActiveTalk {
                talk_id: TalkId(3),
                origin: "OnBoot",
                script: FINAL.to_string(),
            }),
        },
        next_talk_id: 4,
        ..steady_none()
    };
    s.shown = Some(ShownTalk {
        talk_id: TalkId(3),
        script: FINAL.to_string(),
        origin: ScriptOrigin::GHOST,
        sender: areka_talk::TalkSender::Runner,
        close_sent: false,
        timeout_sent: false,
        timeout_pending: false,
    });
    feed(
        &mut s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(TalkId(3)),
        },
    );
    let (actions, ev) = feed_capturing(&mut s, done(TalkId(3), TalkEndReason::Interrupted, false));
    assert!(matches!(s.phase, Phase::BootVersion { talk: None }));
    assert_no_balloon_event(&actions, "起動の途中");
    assert_not_sent(&ev, "OnBalloonBreak", "not_steady", "BootVersion");
}

/// B2 の後段: 完了の後が再生中のトークの無い定常でも、終了の要求を保留していれば送らない。
/// 完了の振り分けからは届かない組なので、判断の入口を直に呼ぶ。きっかけごとに理由を残す。
#[test]
fn b2_close_pending_sends_nothing_for_each_cause() {
    let mut s = steady_none();
    s.pending_close = Some(CloseReason::System);
    s.shown = Some(ShownTalk {
        talk_id: TalkId(3),
        script: FINAL.to_string(),
        origin: ScriptOrigin::GHOST,
        sender: areka_talk::TalkSender::Runner,
        close_sent: false,
        timeout_sent: false,
        timeout_pending: true,
    });
    let note = super::BreakNote {
        talk_id: TalkId(3),
        scope: 0,
    };
    let completed = TalkDone::new(TalkId(3), TalkEndReason::Interrupted, false);
    let mut out = None;
    let ev = capture(|| out = Some(after_talk_done(s, Vec::new(), &completed, Some(note))));
    let (s, actions) = out.expect("結果を返す");
    assert!(actions.is_empty());
    let lines: Vec<_> = ev
        .iter()
        .filter(|e| e.event.as_deref() == Some("balloon_event_not_sent"))
        .map(|e| (field(e, "id"), field(e, "reason")))
        .collect();
    assert_eq!(
        lines,
        vec![
            (Some("OnBalloonBreak"), Some("close_pending")),
            (Some("OnBalloonTimeout"), Some("close_pending")),
        ],
        "きっかけごとに理由を 1 行ずつ。\n捕捉={ev:#?}"
    );
    assert!(
        !s.shown.expect("控えは残る").timeout_pending,
        "預かりは下ろす"
    );
}

// --- 控えが無い・番号が食い違う（構造上は起きない） ---

/// 控えが無ければ Reference0 を空で送り、警告を残す。番号が食い違えば同じく空で送り、誤りを残す。
/// どちらも、完了に中断位置が在っても数える相手の台本が無いので、Reference2 を空にして警告を足す。
#[test]
fn missing_or_mismatched_shown_sends_empty_script_with_a_warning() {
    for (label, shown, level) in [
        ("控えなし", None, Level::WARN),
        (
            "番号の食い違い",
            Some(ShownTalk {
                talk_id: TalkId(2),
                script: "\\0別のトーク\\e".to_string(),
                origin: ScriptOrigin::GHOST,
                sender: areka_talk::TalkSender::Runner,
                close_sent: false,
                timeout_sent: false,
                timeout_pending: false,
            }),
            Level::ERROR,
        ),
    ] {
        let mut s = State {
            phase: Phase::Steady {
                talk: Some(ActiveTalk {
                    talk_id: TalkId(3),
                    origin: "OnSecondChange",
                    script: FINAL.to_string(),
                }),
            },
            ..steady_none()
        };
        s.shown = shown;
        feed(
            &mut s,
            Input::UserBreak {
                scope: 0,
                talk_id: Some(TalkId(3)),
            },
        );
        let (actions, ev) = feed_capturing(&mut s, interrupted(TalkId(3), Some(6)));
        assert_eq!(
            gets(&actions),
            vec![(
                "OnBalloonBreak",
                &[String::new(), "0".to_string(), String::new()][..]
            )],
            "{label}: Reference0 と Reference2 を空で送る"
        );
        let line = logged_once(&ev, level, "balloon_event_script_missing");
        assert_eq!(field(line, "id"), Some("OnBalloonBreak"), "{label}");
        logged_once(&ev, Level::WARN, "break_position_unknown");
    }
}

// --- 中断の側が預かりより勝つ・受け入れられない合図・`\-` への到達 ---

/// B4 と B5 が同時（中断を出したがトークは自分で終わり、時間切れの知らせも預かっていた）なら、
/// 上の行の B4 を採って `OnBalloonClose` を 1 本だけ送り、預かりを捨てた記録を 1 行残す。
#[test]
fn b4_wins_over_b5_and_drops_the_pending_timeout() {
    let (mut s, talk) = steady_broken(0);
    s.shown.as_mut().expect("控えがある").timeout_pending = true;
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Ended, false));
    assert_eq!(
        gets(&actions),
        vec![("OnBalloonClose", &[FINAL.to_string()][..])],
        "GET は OnBalloonClose の 1 本だけ"
    );
    assert_not_sent(&ev, "OnBalloonTimeout", "superseded_by_break", "Steady");
    let shown = s.shown.as_ref().expect("控えは残る");
    assert!(!shown.timeout_pending && !shown.timeout_sent && shown.close_sent);
}

/// 同じトークへの 2 回目の中断の合図は控えを増やさず、完了で `OnBalloonBreak` は 1 本だけ。
#[test]
fn second_break_signal_still_sends_one_balloon_break() {
    let (mut s, talk) = steady_broken(1);
    let actions = feed(
        &mut s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk),
        },
    );
    assert!(actions.is_empty(), "2 回目の合図は何も出さない");
    assert_eq!(
        s.user_break_talk,
        Some(super::BreakNote {
            talk_id: talk,
            scope: 1
        }),
        "控えは 1 回目のまま（scope も書き換えない）"
    );
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Interrupted, false));
    assert_eq!(
        gets(&actions),
        vec![(
            "OnBalloonBreak",
            &[FINAL.to_string(), "1".to_string(), String::new()][..]
        )],
        "OnBalloonBreak は 1 本だけ"
    );
    logged_once(&ev, Level::INFO, "balloon_event_sent");
}

/// 中断を出したがトークが `\-` に辿り着いて終わった（`Quit`）なら、終了へ進むので送らない。
/// 中断で止まったのではないので、記録のイベント名は `OnBalloonClose` 側に載る。
#[test]
fn break_note_with_quit_completion_sends_nothing() {
    let (mut s, talk) = steady_broken(0);
    let (actions, ev) = feed_capturing(&mut s, done(talk, TalkEndReason::Quit, false));
    assert!(matches!(s.phase, Phase::Unloading { .. }), "終了へ進む");
    assert!(gets(&actions).is_empty(), "GET は 1 本も無い");
    assert_not_sent(&ev, "OnBalloonClose", "not_steady", "Unloading");
}
