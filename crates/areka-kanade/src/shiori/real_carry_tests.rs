//! 組つきの GET の往復の檻: 置き場へ書く応答の事実・ほかの経路の見出しの記録・既定の手。

use std::sync::mpsc;

use areka_actor::reply_channel;
use areka_shiori_client::pass_thru::{MCP_PASS_THRU, SSTP_PASS_THRU};
use areka_talk::SecurityLevel;
use tracing::Level;

use super::*;
use crate::pass_thru::PassThruId;
use crate::schedule::log_capture::{CapturedEvent, capture};
use crate::status::{ExecutionSnapshot, ExecutionStatus};

type Extra = Vec<(String, String)>;

/// 決めた結果を 1 回だけ返し、渡った追加の見出しを残す偽物。組つきの GET 以外は 204 で答える。
struct Carrying {
    reply: Option<Result<CarriedReply, RequestError>>,
    seen: Extra,
}

impl Carrying {
    fn new(reply: Result<CarriedReply, RequestError>) -> Self {
        Self {
            reply: Some(reply),
            seen: Extra::new(),
        }
    }
}

impl ShioriBackend for Carrying {
    fn get(
        &mut self,
        _: &str,
        _: &[String],
        _: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        Ok(None)
    }
    fn notify(&mut self, _: &str, _: &[String], _: Option<&str>) -> Result<(), RequestError> {
        Ok(())
    }
    fn get_carrying(
        &mut self,
        _: &str,
        _: &[String],
        _: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError> {
        self.seen = headers.extra.to_vec();
        self.reply.take().expect("組つきの GET は 1 回だけ")
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

fn owned(pairs: &[(&str, &str)]) -> Extra {
    pairs
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

fn get(id: EventId) -> ShioriCall {
    ShioriCall::Get {
        id,
        references: Vec::new(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    }
}

fn query(prefix: &'static str) -> ShioriCall {
    let pass_thru = PassThru::new(prefix, owned(&[("Command", "status")])).expect("使える組");
    get(EventId::PassThru(PassThruId {
        name: "OnQuery".to_owned(),
        origin: RequestOrigin::MCP_NOTIFY,
        pass_thru,
    }))
}

fn status_error(status: u16) -> RequestError {
    RequestError::Shiori(ShioriError::Status {
        status,
        error_level: None,
        error_description: None,
    })
}

fn value(text: &str) -> Option<ValueReply> {
    Some(ValueReply {
        value: text.to_owned(),
        security_level: Some("external".to_owned()),
    })
}

fn stale() -> AnswerFacts {
    AnswerFacts::Answered {
        status: 299,
        headers: owned(&[("X-MCP-PassThru-Old", "old")]),
        is_error: false,
    }
}

/// 前の問いの事実が残った置き場で組つきの GET を 1 回回し、結果・事実・ログを返す。
fn carry(
    prefix: &'static str,
    reply: Result<CarriedReply, RequestError>,
) -> (ShioriOutcome, Option<AnswerFacts>, Vec<CapturedEvent>) {
    let probe = ShioriProbe::default();
    probe.set_answer(Some(stale()));
    let mut backend = Carrying::new(reply);
    let mut outcome = None;
    let events = capture(|| outcome = Some(handle_call(&mut backend, query(prefix), &probe)));
    assert_eq!(
        backend.seen,
        vec![(format!("{prefix}Command"), "status".to_owned())]
    );
    (outcome.expect("結果"), probe.take_answer(), events)
}

fn other_route(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.event.as_deref() == Some("pass_thru_other_route"))
        .collect()
}

#[test]
fn a_readable_reply_leaves_status_and_headers_and_the_usual_outcome() {
    let headers = owned(&[("x-mcp-passthru-B", "1"), ("X-MCP-PassThru-A", "")]);
    let (outcome, facts, events) = carry(
        MCP_PASS_THRU,
        Ok(CarriedReply {
            status: 200,
            pass_thru: headers.clone(),
            result: Ok(value("hello")),
        }),
    );
    assert!(matches!(
        outcome,
        ShioriOutcome::Value(ref text, SecurityLevel::External) if text == "hello"
    ));
    assert_eq!(
        facts,
        Some(AnswerFacts::Answered {
            status: 200,
            headers,
            is_error: false,
        })
    );
    assert!(other_route(&events).is_empty());
}

#[test]
fn an_error_reply_keeps_its_headers_and_is_marked_as_an_error() {
    let headers = owned(&[("X-MCP-PassThru-Reason", "x")]);
    let (outcome, facts, _) = carry(
        MCP_PASS_THRU,
        Ok(CarriedReply {
            status: 500,
            pass_thru: headers.clone(),
            result: Err(status_error(500)),
        }),
    );
    assert!(matches!(
        outcome,
        ShioriOutcome::Failed(ShioriFailure::Status { status: 500, .. })
    ));
    assert_eq!(
        facts,
        Some(AnswerFacts::Answered {
            status: 500,
            headers,
            is_error: true,
        })
    );
}

#[test]
fn a_negative_abi_status_is_an_error_answer_without_headers() {
    let (outcome, facts, _) = carry(
        MCP_PASS_THRU,
        Err(RequestError::Shiori(ShioriError::Abi { status: -3 })),
    );
    assert!(matches!(
        outcome,
        ShioriOutcome::Failed(ShioriFailure::Shiori(_))
    ));
    assert_eq!(
        facts,
        Some(AnswerFacts::Answered {
            status: -3,
            headers: Vec::new(),
            is_error: true,
        })
    );
}

#[test]
fn an_unreadable_reply_is_recorded_as_unreadable() {
    let (outcome, facts, _) = carry(MCP_PASS_THRU, Err(RequestError::Shiori(ShioriError::Parse)));
    assert!(matches!(
        outcome,
        ShioriOutcome::Failed(ShioriFailure::Shiori(_))
    ));
    assert_eq!(facts, Some(AnswerFacts::Unreadable));
}

#[test]
fn a_transport_failure_erases_the_previous_facts() {
    let (outcome, facts, _) = carry(MCP_PASS_THRU, Err(RequestError::Timeout));
    assert!(matches!(
        outcome,
        ShioriOutcome::Failed(ShioriFailure::Timeout(_))
    ));
    assert_eq!(facts, None);
}

#[test]
fn headers_of_another_route_are_only_named_in_one_debug_record() {
    let mcp = [
        ("X-MCP-PassThru-A", "secret-1"),
        ("X-MCP-PassThru-B", "secret-2"),
    ];
    let sstp = [
        ("X-SSTP-PassThru-A", "secret-3"),
        ("x-sstp-passthru-C", "secret-4"),
    ];
    for (prefix, own, other) in [(MCP_PASS_THRU, mcp, sstp), (SSTP_PASS_THRU, sstp, mcp)] {
        let (_, facts, events) = carry(
            prefix,
            Ok(CarriedReply {
                status: 204,
                pass_thru: owned(&[mcp[0], sstp[0], sstp[1], mcp[1]]),
                result: Ok(None),
            }),
        );
        assert_eq!(
            facts,
            Some(AnswerFacts::Answered {
                status: 204,
                headers: owned(&own),
                is_error: false,
            }),
            "{prefix}"
        );
        let records = other_route(&events);
        assert_eq!(records.len(), 1, "{prefix}");
        assert_eq!(records[0].level, Level::DEBUG);
        assert_eq!(records[0].fields["id"], "OnQuery");
        assert_eq!(
            records[0].fields["names"],
            format!("{:?}", other.map(|(name, _)| name))
        );
        assert!(
            !format!("{events:?}").contains("secret-"),
            "値は記録に載せない: {events:?}"
        );
    }
}

#[test]
fn requests_without_pairs_do_not_touch_the_facts() {
    let probe = ShioriProbe::default();
    probe.set_answer(Some(stale()));
    let mut backend = Carrying::new(Err(RequestError::Timeout));
    let raised = EventId::Sstp("OnQuery".to_owned(), RequestOrigin::MCP_NOTIFY);
    for call in [
        get(raised.clone()),
        get(EventId::Translate(RequestOrigin::MCP_NOTIFY)),
        ShioriCall::Notify {
            id: raised,
            references: Vec::new(),
            status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
        },
    ] {
        handle_call(&mut backend, call, &probe);
    }
    assert!(backend.reply.is_some(), "組つきの手は呼ばれない");
    assert_eq!(probe.take_answer(), Some(stale()));
    assert_eq!(probe.take_answer(), None, "取り出すと空になる");
}

#[test]
fn the_facts_are_readable_once_the_worker_has_replied() {
    let (on_down, _on_down_rx) = mpsc::channel::<KanadeMsg>();
    let (tx, handle, probe) = spawn_shiori_actor(
        || Ok(Box::new(Carrying::new(Err(RequestError::Shiori(ShioriError::Parse)))) as _),
        on_down,
    );
    let (reply, receiver) = reply_channel::<ShioriOutcome>();
    tx.send(ShioriMsg::Request {
        call: query(MCP_PASS_THRU),
        reply,
    })
    .expect("send Request");
    receiver.recv().expect("reply received");
    assert_eq!(probe.take_answer(), Some(AnswerFacts::Unreadable));
    tx.send(ShioriMsg::Close).expect("send Close");
    handle.join().expect("worker joins");
}

/// `get` だけを持ち、組つきの手は既定のままの偽物。
struct Plain(Option<Result<Option<String>, RequestError>>);

impl ShioriBackend for Plain {
    fn get(
        &mut self,
        _: &str,
        _: &[String],
        _: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.0.take().expect("get は 1 回だけ")
    }
    fn notify(&mut self, _: &str, _: &[String], _: Option<&str>) -> Result<(), RequestError> {
        panic!("notify は呼ばれてはならない")
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

#[test]
fn the_default_hand_derives_the_status_from_the_plain_get() {
    let answer = |reply| {
        let probe = ShioriProbe::default();
        handle_call(&mut Plain(Some(reply)), query(MCP_PASS_THRU), &probe);
        probe.take_answer()
    };
    let answered = |status, is_error| {
        Some(AnswerFacts::Answered {
            status,
            headers: Vec::new(),
            is_error,
        })
    };
    assert_eq!(answer(Ok(Some("hi".to_owned()))), answered(200, false));
    assert_eq!(answer(Ok(None)), answered(204, false));
    assert_eq!(answer(Err(status_error(400))), answered(400, true));
    assert_eq!(answer(Err(RequestError::Timeout)), None);
}
