//! post から起きた要求の 4 つのヘッダを、post の NOTIFY・`OnHostComplete`・2 つの翻訳で見比べる
//! （`schedule/sstp.rs` の兄弟）。

use super::{NOTIFY_ORIGIN, SstpAsk};
use crate::host_post::{COMPLETE_EVENT, PostOptions};
use crate::msg::{EventId, ShioriCall, ShioriOutcome};
use crate::request_origin::{OriginWire, RequestOrigin};
use crate::schedule::events::{on_translate, on_translate_sstp};
use crate::schedule::translate::{ScriptSource, Translated};
use crate::schedule::translate_test_support::{active, config, steady};
use crate::schedule::{Action, Input, State, step};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use areka_talk::SecurityLevel;

fn options(nobreak: bool) -> PostOptions {
    PostOptions {
        nobreak,
        notranslate: false,
        strict: false,
    }
}

fn post_wire() -> OriginWire {
    OriginWire {
        security_level: "local",
        security_origin: "null",
        sender: "areka".into(),
        sender_type: "internal".to_string(),
    }
}

/// 一括の往復 1 つから、殻が線に書く 4 つのヘッダと `ID` を読む。
fn wire_of(action: &Action) -> (String, OriginWire) {
    let status = ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE);
    let call = match action {
        Action::ShioriRequest(call) => call,
        Action::Translate(request) => &match &request.source {
            ScriptSource::Event(source) => on_translate(&request.script, source, status),
            ScriptSource::SstpSend(origin) => {
                on_translate_sstp(&request.script, origin.clone(), status)
            }
        },
        _ => panic!("往復の行動のはず"),
    };
    let (ShioriCall::Get { id, .. } | ShioriCall::Notify { id, .. }) = call;
    (id.as_str().to_string(), RequestOrigin::of_event(id).wire())
}

fn only(actions: &[Action]) -> &Action {
    assert_eq!(actions.len(), 1, "往復 1 つだけのはず");
    &actions[0]
}

fn tagged_notify(nobreak: bool) -> Input {
    Input::SstpNotify {
        event: "OnTestEvent".into(),
        references: Vec::new(),
        ask: SstpAsk::post(options(nobreak), Some("t1".into()), "NOTIFY"),
    }
}

fn notify_reply(state: State) -> (State, Vec<Action>) {
    step(
        state,
        Input::ShioriReply {
            outcome: ShioriOutcome::Value("\\h返事\\e".into(), SecurityLevel::Local),
            origin: NOTIFY_ORIGIN,
        },
        &config(),
    )
}

#[test]
fn post_notify_completion_and_both_translations_carry_areka_internal_local() {
    let cfg = config();
    let (s, actions) = step(steady(None), tagged_notify(false), &cfg);
    let (id, notify) = wire_of(only(&actions));
    assert_eq!((id.as_str(), notify), ("OnTestEvent", post_wire()));

    let (s, actions) = notify_reply(s);
    let (id, reply_translate) = wire_of(only(&actions));
    assert_eq!((id.as_str(), reply_translate), ("OnTranslate", post_wire()));

    let (_, actions) = step(
        s,
        Input::TranslateDone(Ok(Translated::local("\\h返事\\e"))),
        &cfg,
    );
    let completion = actions
        .iter()
        .find(|a| {
            matches!(
                a,
                Action::ShioriRequest(ShioriCall::Get {
                    id: EventId::HostComplete(_),
                    ..
                })
            )
        })
        .expect("OnHostComplete を送る");
    let (id, complete) = wire_of(completion);
    assert_eq!((id.as_str(), complete), (COMPLETE_EVENT, post_wire()));

    let (_, actions) = step(
        steady(active(3, "OnSecondChange")),
        Input::SstpSend {
            script: "\\h頼まれた台本\\e".into(),
            ask: SstpAsk::post(options(false), Some("t2".into()), "SEND"),
        },
        &cfg,
    );
    let (id, send_translate) = wire_of(only(&actions));
    assert_eq!((id.as_str(), send_translate), ("OnTranslate", post_wire()));
}

#[test]
fn queued_notify_reply_translates_with_the_same_headers() {
    let cfg = config();
    let (s, _) = step(steady(None), tagged_notify(true), &cfg);
    let (_, actions) = notify_reply(s);
    let translate = actions
        .iter()
        .find(|a| matches!(a, Action::Translate(_)))
        .expect("列が空なのでその場で翻訳へ");
    let (id, wire) = wire_of(translate);
    assert_eq!((id.as_str(), wire), ("OnTranslate", post_wire()));
}

#[test]
fn mcp_requests_keep_their_own_headers() {
    let cfg = config();
    let (_, actions) = step(
        steady(None),
        Input::SstpNotify {
            event: "OnTestEvent".into(),
            references: Vec::new(),
            ask: SstpAsk::mcp_notify(None),
        },
        &cfg,
    );
    let (_, wire) = wire_of(only(&actions));
    assert_eq!(
        (wire.sender.as_ref(), wire.sender_type.as_str()),
        ("MCP", "external,sstp")
    );
}
