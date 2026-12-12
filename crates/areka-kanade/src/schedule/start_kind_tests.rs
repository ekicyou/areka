//! 再生の開始の種類の決定論テスト（`schedule/start_kind.rs` の兄弟）。
//!
//! 最上位の [`step`] を通し、どの台本も翻訳へ預けてから出る再生の開始の種類を見る。

use dola::time::testing::at_ms;

use super::super::sstp::{NOTIFY_ORIGIN, SstpAsk};
use super::super::{Action, Input, State, step};
use crate::change::ShioriMethod;
use crate::host_post::PostOptions;
use crate::msg::{ClickButton, MouseEventKind, MouseInput, ShioriOutcome};
use crate::schedule::translate::Translated;
use crate::schedule::translate_test_support::{active, config, steady, steady_none};
use crate::talk::{StartKind, TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;

const SCRIPT: &str = r"\0台本\e";

fn value(origin: &'static str) -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Value(SCRIPT.to_string(), SecurityLevel::Local),
        origin,
    }
}

fn reply(outcome: ShioriOutcome) -> Input {
    Input::ShioriReply {
        outcome,
        origin: "test",
    }
}

fn raise(id: &str) -> Input {
    Input::RaiseEvent {
        id: id.to_string(),
        references: Vec::new(),
        method: ShioriMethod::Get,
    }
}

fn mouse_up() -> Input {
    Input::Mouse(MouseInput {
        scope: 0,
        x: 1,
        y: 2,
        region: None,
        kind: MouseEventKind::ButtonUp {
            button: ClickButton::Left,
            second_of_double: true,
        },
    })
}

fn send(ask: SstpAsk) -> Input {
    Input::SstpSend {
        script: SCRIPT.to_string(),
        ask,
    }
}

/// 入力を順に通し、最後の入力が翻訳へ預けたことを確かめ、翻訳の結果で出た再生の開始の種類を返す。
fn kind_after_translation(mut state: State, inputs: Vec<Input>) -> StartKind {
    let config = config();
    let mut actions = Vec::new();
    for input in inputs {
        (state, actions) = step(state, input, &config);
    }
    assert!(
        matches!(actions.as_slice(), [Action::Translate(_)]),
        "台本は翻訳へ預けられる"
    );
    let done = Input::TranslateDone(Ok(Translated::local(r"\0訳した台本\e")));
    let (_, actions) = step(state, done, &config);
    actions
        .iter()
        .find_map(|action| match action {
            Action::StartTalk(start) => Some(start.kind),
            _ => None,
        })
        .expect("翻訳の結果で再生の開始が出るはず")
}

#[test]
fn second_change_reply_starts_only_when_idle() {
    let kind = kind_after_translation(
        steady_none(),
        vec![Input::Tick { now: at_ms(2_000) }, value("OnSecondChange")],
    );
    assert_eq!(kind, StartKind::WhenIdle);
}

#[test]
fn scaling_replies_start_only_when_idle() {
    for id in ["OnShellScaling", "OnBalloonScaling"] {
        let kind = kind_after_translation(steady_none(), vec![raise(id), value(id)]);
        assert_eq!(kind, StartKind::WhenIdle, "{id}");
    }
}

#[test]
fn head_of_wait_queue_starts_only_when_idle() {
    let nobreak = PostOptions {
        nobreak: true,
        ..PostOptions::default()
    };
    let kind = kind_after_translation(
        steady(active(3, "OnMouseUp")),
        vec![
            send(SstpAsk::post(nobreak, None, "SEND")),
            Input::TalkDone(TalkDone {
                talk_id: TalkId(3),
                reason: TalkEndReason::Ended,
                quit_reserved: false,
            }),
        ],
    );
    assert_eq!(kind, StartKind::WhenIdle);
}

#[test]
fn mouse_reply_replaces_whether_idle_or_talking() {
    for state in [steady_none(), steady(active(3, "OnSecondChange"))] {
        let kind = kind_after_translation(state, vec![mouse_up(), value("OnMouseUp")]);
        assert_eq!(kind, StartKind::Replacing);
    }
}

#[test]
fn raise_event_reply_replaces() {
    let notify = Input::SstpNotify {
        event: "OnTest".to_string(),
        references: Vec::new(),
        ask: SstpAsk::mcp_notify(None),
    };
    let kind = kind_after_translation(steady_none(), vec![notify, value(NOTIFY_ORIGIN)]);
    assert_eq!(kind, StartKind::Replacing);
}

#[test]
fn external_script_replaces() {
    let kind = kind_after_translation(steady_none(), vec![send(SstpAsk::mcp_send(None))]);
    assert_eq!(kind, StartKind::Replacing);
}

#[test]
fn boot_greeting_replaces() {
    let kind = kind_after_translation(
        State::initial(),
        vec![
            Input::Boot,
            reply(ShioriOutcome::Notified),
            reply(ShioriOutcome::NoContent),
            value("test"),
        ],
    );
    assert_eq!(kind, StartKind::Replacing);
}
