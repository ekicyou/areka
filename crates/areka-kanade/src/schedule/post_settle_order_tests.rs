//! 再生中の控えの決着（最後まで流れた・切られた）の筋書き。`step` に入力を順に与えて確かめる。

use super::super::host_complete::{Completion, PostResult};
use super::super::log_capture::{CapturedEvent, assert_not_logged, logged_once, step_capturing};
use super::super::sstp::SstpAsk;
use super::super::translate::Translated;
use super::super::translate_test_support::{config, steady};
use super::super::{Action, Input, State, current_talk_id, step};
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::{MouseButton, MouseEventKind, MouseInput, ShioriOutcome};
use crate::talk::{TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use tracing::Level;

fn send(tag: Option<&str>) -> Input {
    Input::SstpSend {
        script: "\\h頼まれた台本\\e".into(),
        ask: SstpAsk::post(
            PostOptions {
                nobreak: false,
                notranslate: true,
                strict: false,
            },
            tag.map(str::to_string),
            "SEND",
        ),
    }
}

fn ticket(tag: &str) -> PostTicket {
    PostTicket {
        command: "SEND".into(),
        tag: tag.into(),
    }
}

fn completion(tag: &str, result: PostResult) -> Completion {
    Completion {
        ticket: ticket(tag),
        result,
    }
}

fn pending(s: &State) -> Vec<Completion> {
    s.completes.pending.iter().cloned().collect()
}

fn done(talk_id: TalkId, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id,
        reason,
        quit_reserved: false,
    })
}

/// 定常で `tag` の付いた（`None` なら付かない）SEND のトークを始める。
fn playing(tag: Option<&str>) -> (State, TalkId) {
    let (s, _) = step(steady(None), send(tag), &config());
    let talk_id = current_talk_id(&s.phase).expect("SEND のトークが流れている");
    assert_eq!(s.completes.playing, tag.map(|tag| (talk_id, ticket(tag))));
    (s, talk_id)
}

fn assert_decided_once(events: &[CapturedEvent], outcome: &str) {
    let line = logged_once(events, Level::INFO, "host_complete_decided");
    assert_eq!(
        line.fields.get("outcome").map(String::as_str),
        Some(outcome)
    );
}

#[test]
fn tagged_talk_that_runs_to_the_end_is_completed() {
    for reason in [TalkEndReason::Ended, TalkEndReason::Quit] {
        let (s, talk_id) = playing(Some("t1"));
        let (s, _, events) = step_capturing(s, done(talk_id, reason), &config());
        assert_eq!(
            pending(&s),
            vec![completion("t1", PostResult::Completed)],
            "{reason:?}"
        );
        assert_eq!(s.completes.playing, None);
        assert_decided_once(&events, "completed");
    }
}

#[test]
fn tagged_talk_replaced_by_another_tagged_talk_is_interrupted() {
    let (s, old) = playing(Some("t1"));
    let (s, _, events) = step_capturing(s, send(Some("t2")), &config());
    let new = current_talk_id(&s.phase).expect("新しいトークが流れている");
    assert_ne!(new, old);
    assert_eq!(pending(&s), vec![completion("t1", PostResult::Interrupted)]);
    assert_eq!(s.completes.playing, Some((new, ticket("t2"))));
    assert_decided_once(&events, "interrupted");
}

#[test]
fn tagged_talk_cut_by_an_event_reply_is_interrupted() {
    let (s, talk_id) = playing(Some("t1"));
    let (s, actions) = step(
        s,
        Input::Mouse(MouseInput {
            scope: 0,
            x: 10,
            y: 20,
            region: None,
            kind: MouseEventKind::DoubleClick {
                button: MouseButton::Left,
            },
        }),
        &config(),
    );
    assert!(matches!(actions.as_slice(), [Action::ShioriRequest(_)]));
    assert!(pending(&s).is_empty(), "流れ続けている間は決めない");
    assert_eq!(s.completes.playing, Some((talk_id, ticket("t1"))));

    let (s, actions, events) = step_capturing(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Value("\\h答え\\e".into(), SecurityLevel::Local),
            origin: "OnMouseDoubleClick",
        },
        &config(),
    );
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    assert_eq!(pending(&s), vec![completion("t1", PostResult::Interrupted)]);
    assert_eq!(s.completes.playing, None);
    assert_decided_once(&events, "interrupted");

    let (s, _) = step(
        s,
        Input::TranslateDone(Ok(Translated::local("\\h答え\\e"))),
        &config(),
    );
    assert_eq!(pending(&s).len(), 1, "決まった結果は 1 度だけ");
}

#[test]
fn tagged_talk_broken_by_user_is_interrupted() {
    let (s, talk_id) = playing(Some("t1"));
    let (s, _) = step(
        s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk_id),
        },
        &config(),
    );
    assert!(pending(&s).is_empty(), "止まった知らせが来るまでは決めない");
    assert_eq!(s.completes.playing, Some((talk_id, ticket("t1"))));

    let (s, _, events) = step_capturing(s, done(talk_id, TalkEndReason::Interrupted), &config());
    assert_eq!(pending(&s), vec![completion("t1", PostResult::Interrupted)]);
    assert_eq!(s.completes.playing, None);
    assert_decided_once(&events, "interrupted");
}

#[test]
fn talk_without_a_note_notifies_nothing_when_cut_or_ended() {
    let (s, first) = playing(None);
    let (s, _, replaced) = step_capturing(s, send(None), &config());
    let second = current_talk_id(&s.phase).expect("新しいトークが流れている");
    assert_ne!(second, first);
    let (s, _, broken) = step_capturing(s, done(second, TalkEndReason::Interrupted), &config());
    assert!(pending(&s).is_empty());
    assert_eq!(s.completes.playing, None);
    assert_not_logged(&replaced, "host_complete_decided");
    assert_not_logged(&broken, "host_complete_decided");
}
