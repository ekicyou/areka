//! 終了・切り替えの始まりと、送れない相での後始末の筋書き。`step` に入力を順に与えて確かめる。

use super::super::events::SourceEvent;
use super::super::host_complete::{Completion, PostResult};
use super::super::log_capture::{CapturedEvent, assert_not_logged, logged_once, step_capturing};
use super::super::sstp::SstpAsk;
use super::super::translate_test_support::{change_request, config, decided_completions, steady};
use super::super::{Action, Input, Phase, State, TermCause, current_talk_id, step};
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::{CloseReason, EventId, ShioriCall, ShioriDownKind, ShioriOutcome};
use crate::talk::{TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use tracing::Level;

fn send(tag: Option<&str>, nobreak: bool) -> Input {
    Input::SstpSend {
        script: "\\h頼まれた台本\\e".into(),
        ask: SstpAsk::post(
            PostOptions {
                nobreak,
                notranslate: true,
                strict: false,
            },
            tag.map(str::to_string),
            "SEND",
        ),
    }
}

fn notify(tag: &str) -> Input {
    Input::SstpNotify {
        event: "OnTestEvent".into(),
        references: Vec::new(),
        ask: SstpAsk::post(
            PostOptions {
                nobreak: true,
                notranslate: false,
                strict: false,
            },
            Some(tag.to_string()),
            "NOTIFY",
        ),
    }
}

fn done(talk_id: TalkId, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id,
        reason,
        quit_reserved: false,
    })
}

fn dropped(tag: &str) -> Completion {
    Completion {
        ticket: PostTicket {
            command: "SEND".into(),
            tag: tag.into(),
        },
        result: PostResult::Dropped,
    }
}

/// 定常で `t7` の付いた SEND のトークが流れ、列に `t9` の付いた `nobreak` の SEND と控えの無い台本が待つ。
fn playing_with_queue() -> (State, TalkId) {
    let cfg = config();
    let (s, _) = step(steady(None), send(Some("t7"), false), &cfg);
    let talk_id = current_talk_id(&s.phase).expect("SEND のトークが流れている");
    let (s, _) = step(s, send(Some("t9"), true), &cfg);
    let (s, _) = step(s, send(None, true), &cfg);
    assert_eq!(s.waits.entries().count(), 2);
    (s, talk_id)
}

/// 一括の綴り: `OnHostComplete` は `Tag`・`Status`・Reference、ほかはイベント名か行動の種類。
fn shape(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            Action::ShioriRequest(ShioriCall::Get { id, references, .. })
                if matches!(id, EventId::HostComplete(_)) =>
            {
                let extra: Vec<&str> = id
                    .extra_headers()
                    .iter()
                    .map(|(_, value)| value.as_str())
                    .collect();
                format!("HostComplete({}, {references:?})", extra.join(" "))
            }
            Action::ShioriRequest(ShioriCall::Get { id, .. }) => format!("Get({})", id.as_str()),
            Action::ShioriRequest(ShioriCall::Notify { id, .. }) => {
                format!("Notify({})", id.as_str())
            }
            Action::ShioriUnload => "Unload".to_string(),
            Action::Notice(_) => "Notice".to_string(),
            Action::StartTalk(_) => "StartTalk".to_string(),
            Action::Translate(_) => "Translate".to_string(),
            Action::StopSelf => "StopSelf".to_string(),
            other => format!("{:?}", std::mem::discriminant(other)),
        })
        .collect()
}

fn host_complete(tag: &str, status: &str, references: &[&str]) -> String {
    format!("HostComplete({tag} {status}, {references:?})")
}

fn completed_t7_dropped_t9() -> Vec<String> {
    vec![
        host_complete("t7", "200", &["SEND", "completed"]),
        host_complete("t9", "204", &["SEND"]),
    ]
}

fn interrupted_t7_dropped_t9() -> Vec<String> {
    vec![
        host_complete("t7", "200", &["SEND", "interrupted"]),
        host_complete("t9", "204", &["SEND"]),
    ]
}

fn with(mut head: Vec<String>, tail: &[&str]) -> Vec<String> {
    head.extend(tail.iter().map(|s| s.to_string()));
    head
}

/// 終わった状態は列も完了の控えも空で、後から届いた待つ台本と NOTIFY は 204 になり列へ入らない。
/// 204 は、終了の握手の相なら出口でその場で送り、降ろす途中なら持ち越す。
fn assert_emptied_and_later_posts_dropped(s: State) {
    assert!(s.waits.is_empty(), "列は全部捨てた");
    assert!(s.completes.pending.is_empty(), "完了の控えは全部並べた");
    assert_eq!(s.completes.playing, None);
    assert_eq!(s.completes.awaiting, None, "並べた完了の答えは殻が捨てる");
    let holds = matches!(s.phase, Phase::Unloading { .. });
    let (s, actions) = step(s, send(Some("t10"), true), &config());
    assert!(s.waits.is_empty(), "生きていない相では列へ入れない");
    if matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Fault(_) | TermCause::HelperExitedWhileClosing
        } | Phase::Stopped
    ) {
        assert!(actions.is_empty());
        return;
    }
    let sent_t10 = if holds {
        Vec::new()
    } else {
        vec![host_complete("t10", "204", &["SEND"])]
    };
    assert_eq!(shape(&actions), sent_t10);
    assert_eq!(decided_completions(&s, &actions), vec![dropped("t10")]);
    let s = if holds {
        s
    } else {
        step(
            s,
            Input::ShioriReply {
                outcome: ShioriOutcome::NoContent,
                origin: "OnHostComplete",
            },
            &config(),
        )
        .0
    };
    let (s, actions) = step(s, notify("t11"), &config());
    assert!(s.waits.is_empty());
    let sent_t11 = if holds {
        Vec::new()
    } else {
        vec![host_complete("t11", "204", &["NOTIFY"])]
    };
    assert_eq!(shape(&actions), sent_t11, "NOTIFY も 204");
    assert_eq!(s.completes.pending.len(), if holds { 2 } else { 0 });
}

#[test]
fn close_after_the_talk_sends_completions_before_on_close() {
    let (s, talk_id) = playing_with_queue();
    let (s, actions) = step(
        s,
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        &config(),
    );
    assert!(actions.is_empty(), "要求を控えただけでは始まらない");
    assert_eq!(s.waits.entries().count(), 2, "控えの間は列を捨てない");
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Ended), &config());
    assert_eq!(
        shape(&actions),
        with(completed_t7_dropped_t9(), &["Get(OnClose)"])
    );
    assert!(matches!(s.phase, Phase::ClosePending { .. }));
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn switch_after_the_talk_sends_completions_before_on_ghost_changing() {
    let (s, talk_id) = playing_with_queue();
    let (s, _) = step(s, Input::ChangeGhost(change_request()), &config());
    assert_eq!(s.waits.entries().count(), 2, "控えの間は列を捨てない");
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Ended), &config());
    assert_eq!(
        shape(&actions),
        with(completed_t7_dropped_t9(), &["Get(OnGhostChanging)"])
    );
    assert!(matches!(s.phase, Phase::ChangePending));
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn silent_switch_sends_completions_before_the_unload() {
    let (s, talk_id) = playing_with_queue();
    let mut req = change_request();
    req.raise_event = false;
    let (s, _) = step(s, Input::ChangeGhost(req), &config());
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Ended), &config());
    assert_eq!(
        shape(&actions),
        with(completed_t7_dropped_t9(), &["Unload"])
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::CloseSilent
        }
    ));
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn force_quit_sends_completions_before_the_on_close_notify() {
    let (s, _) = playing_with_queue();
    let (s, actions) = step(
        s,
        Input::ForceQuit {
            reason: CloseReason::System,
        },
        &config(),
    );
    assert_eq!(
        shape(&actions),
        with(interrupted_t7_dropped_t9(), &["Notify(OnClose)", "Unload"])
    );
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn force_quit_before_boot_still_sends_the_held_completions() {
    let mut s = State::initial();
    s.completes.pending.push_back(dropped("t1"));
    let (s, actions) = step(
        s,
        Input::ForceQuit {
            reason: CloseReason::System,
        },
        &config(),
    );
    assert_eq!(
        shape(&actions),
        vec![
            host_complete("t1", "204", &["SEND"]),
            "Notify(OnClose)".to_string(),
            "Unload".to_string(),
        ]
    );
    assert!(s.completes.pending.is_empty());
}

#[test]
fn script_quit_sends_completions_before_the_unload() {
    let (s, talk_id) = playing_with_queue();
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Quit), &config());
    assert_eq!(
        shape(&actions),
        with(completed_t7_dropped_t9(), &["Unload"])
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Quit
        }
    ));
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn user_break_while_close_is_held_sends_completion_before_on_close_without_balloon_break() {
    let (s, talk_id) = playing_with_queue();
    let (s, _) = step(
        s,
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        &config(),
    );
    let (s, _) = step(
        s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk_id),
        },
        &config(),
    );
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Interrupted), &config());
    assert_eq!(
        shape(&actions),
        with(interrupted_t7_dropped_t9(), &["Get(OnClose)"])
    );
    assert_emptied_and_later_posts_dropped(s);
}

#[test]
fn completion_reply_arriving_after_the_live_phases_is_dropped() {
    let (s, talk_id) = playing_with_queue();
    let (s, _) = step(s, done(talk_id, TalkEndReason::Quit), &config());
    let mut s = s;
    s.completes.awaiting = Some(SourceEvent {
        id: EventId::HostComplete(Vec::new()),
        references: Vec::new(),
    });
    let (s, actions, events) = step_capturing(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Value("\\h返事\\e".into(), SecurityLevel::Local),
            origin: "OnHostComplete",
        },
        &config(),
    );
    assert!(actions.is_empty());
    assert!(s.waits.is_empty());
    logged_once(&events, Level::INFO, "host_complete_reply_dropped");
}

fn assert_undelivered_once(events: &[CapturedEvent], count: &str) {
    let line = logged_once(events, Level::WARN, "host_complete_undelivered");
    assert_eq!(line.fields.get("count").map(String::as_str), Some(count));
}

#[test]
fn fault_unload_sends_nothing_and_warns_the_count_once() {
    let (s, _) = playing_with_queue();
    let (s, actions, events) = step_capturing(
        s,
        Input::ShioriDown {
            kind: ShioriDownKind::HelperExited,
            reason: "test".into(),
        },
        &config(),
    );
    assert_eq!(shape(&actions), vec!["Unload".to_string()]);
    assert_undelivered_once(&events, "2");
    assert!(s.waits.is_empty());
    assert!(s.completes.pending.is_empty());
    assert_eq!(s.completes.playing, None);

    let (s, actions, events) = step_capturing(s, send(Some("t10"), false), &config());
    assert!(actions.is_empty());
    assert_undelivered_once(&events, "1");
    assert!(s.completes.pending.is_empty(), "毎回の step で捨てる");

    let (s, _, events) = step_capturing(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Unloaded,
            origin: "Unload",
        },
        &config(),
    );
    assert!(matches!(s.phase, Phase::Stopped));
    assert_not_logged(&events, "host_complete_undelivered");
}

#[test]
fn helper_exit_unload_sends_nothing_and_warns_the_count_once() {
    let (mut s, _) = playing_with_queue();
    s.phase = Phase::Unloading {
        cause: TermCause::HelperExitedWhileClosing,
    };
    let (s, actions, events) = step_capturing(s, send(Some("t10"), false), &config());
    assert!(actions.is_empty());
    assert_undelivered_once(&events, "3");
    assert!(s.completes.pending.is_empty());
}

#[test]
fn completions_left_after_a_quit_unload_are_counted_when_stopped() {
    let (s, talk_id) = playing_with_queue();
    let (s, _) = step(s, done(talk_id, TalkEndReason::Quit), &config());
    let (s, _) = step(s, send(Some("t10"), false), &config());
    assert_eq!(s.completes.pending.len(), 1, "降ろす往復の間は持ち越す");
    let (s, actions, events) = step_capturing(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Unloaded,
            origin: "Unload",
        },
        &config(),
    );
    assert_eq!(shape(&actions), vec!["StopSelf".to_string()]);
    assert!(matches!(s.phase, Phase::Stopped));
    assert_undelivered_once(&events, "1");
    assert!(s.completes.pending.is_empty());
}

/// 送り出しの台詞を待つ相（`CloseTalkWait`・`ChangeTalkWait`）まで実の `step` で進める。
fn talk_wait_states() -> Vec<(&'static str, State)> {
    let cfg = config();
    let enter = |s: State, input: Input, event: &str| {
        let (s, actions) = step(s, input, &cfg);
        assert_eq!(shape(&actions), [format!("Get({event})")]);
        let (s, actions) = step(
            s,
            Input::ShioriReply {
                outcome: ShioriOutcome::Value("\\h送り出し\\e".into(), SecurityLevel::Local),
                origin: "test",
            },
            &cfg,
        );
        assert_eq!(shape(&actions), ["Translate"]);
        step(
            s,
            Input::TranslateDone(Ok(super::super::translate::Translated::local(
                "\\h送り出し\\e",
            ))),
            &cfg,
        )
        .0
    };
    let close = enter(
        steady(None),
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        "OnClose",
    );
    assert!(matches!(close.phase, Phase::CloseTalkWait { .. }));
    let change = enter(
        steady(None),
        Input::ChangeGhost(change_request()),
        "OnGhostChanging",
    );
    assert!(matches!(change.phase, Phase::ChangeTalkWait { .. }));
    vec![("CloseTalkWait", close), ("ChangeTalkWait", change)]
}

#[test]
fn failed_completion_round_trip_during_a_talk_wait_warns_the_remaining_count() {
    for (label, mut s) in talk_wait_states() {
        // 先に決まって送る番を待つ完了（`t9`）の後に、`t10` の 204 が決まる。
        s.completes.pending.push_back(dropped("t9"));
        let (s, actions) = step(s, send(Some("t10"), false), &config());
        assert_eq!(
            shape(&actions),
            [host_complete("t9", "204", &["SEND"])],
            "{label}: 送れる相なので先頭を 1 つ送る"
        );
        assert_eq!(s.completes.pending.len(), 1, "{label}");
        let (s, actions, events) = step_capturing(
            s,
            Input::ShioriReply {
                outcome: ShioriOutcome::Failed(crate::msg::ShioriFailure::Ipc("test".into())),
                origin: "OnHostComplete",
            },
            &config(),
        );
        assert_eq!(shape(&actions), ["Unload"], "{label}");
        logged_once(&events, Level::WARN, "host_complete_failed");
        assert_undelivered_once(&events, "1");
        assert!(s.completes.pending.is_empty(), "{label}");
    }
}
