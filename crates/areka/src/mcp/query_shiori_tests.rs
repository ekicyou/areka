//! `query_shiori` の決定論テスト（偽の kanade との往復）。

use areka_kanade::sstp::QueryAnswer;
use areka_mcp::tools::{ToolCall, ToolRequest};
use log_capture_kit::capture;

use super::*;
use crate::mcp::kanade_fake_test_support::{answer, body_and_error, ghost, rig};
use crate::mcp::resolve::{CANNOT_FIND, NOT_ACTIVE};
use crate::mcp::{McpLater, dispatch, drain};
use crate::session_tests::warn_or_worse;

fn args(event: &str, references: &[&str], passthru: &[(&str, &str)]) -> Args {
    Args {
        event: event.to_owned(),
        references: references.iter().map(|r| r.to_string()).collect(),
        passthru: passthru
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect(),
        ghost_name: None,
    }
}

/// イベント名・Reference・組の誤りは kanade へ何も送らず、その場で決まった `NG:`。
#[test]
fn invalid_arguments_send_nothing() {
    const EVENT: &str = "OnAgentQuery";
    let unusable = |name: &str| {
        format!(
            "NG:passthru name {name} is not usable: use one or more printable ASCII characters without spaces and colons"
        )
    };
    let prefixed = |name: &str| {
        format!(
            "NG:passthru name {name} must not include the prefix X-MCP-PassThru-: pass only the part after it"
        )
    };
    let broken = |name: &str| format!("NG:passthru value of {name} contains CR, LF or NUL");
    let cases = [
        (args("", &[], &[]), "NG:event is empty".to_owned()),
        (
            args("  ", &[], &[("a b", "")]),
            "NG:event is empty".to_owned(),
        ),
        (
            args("On\rTest", &[], &[]),
            "NG:event or reference contains a control character".to_owned(),
        ),
        (
            args(EVENT, &["ok", "a\nb"], &[]),
            "NG:event or reference contains a control character".to_owned(),
        ),
        (args(EVENT, &[], &[("", "v")]), unusable(r#""""#)),
        (args(EVENT, &[], &[("a b", "v")]), unusable(r#""a b""#)),
        (args(EVENT, &[], &[("a:b", "v")]), unusable(r#""a:b""#)),
        (args(EVENT, &[], &[("a\tb", "v")]), unusable(r#""a\tb""#)),
        (
            args(EVENT, &[], &[("x-mcp-passthru-A", "v")]),
            prefixed(r#""x-mcp-passthru-A""#),
        ),
        (
            args(EVENT, &[], &[("Topic", "1"), ("tOPIC", "2")]),
            r#"NG:passthru names "Topic" and "tOPIC" are the same except for letter case"#
                .to_owned(),
        ),
        (args(EVENT, &[], &[("A", "x\ry")]), broken(r#""A""#)),
        (args(EVENT, &[], &[("A", "x\ny")]), broken(r#""A""#)),
        (args(EVENT, &[], &[("A", "x\0")]), broken(r#""A""#)),
    ];
    for (a, want) in cases {
        let label = format!("{a:?}");
        let (mut world, rx) = rig();
        let (request, pending) = ToolRequest::new(ToolCall::QueryShiori(a.clone()));
        let ((), events) = capture(|| handle(&mut world, &ghost(), a, request.reply));
        assert_eq!(body_and_error(&answer(&pending)), (want, true), "{label}");
        assert!(rx.try_recv().is_err(), "kanade に何も届かない・{label}");
        assert!(world.non_send::<McpLater>().0.is_empty(), "{label}");
        assert_eq!(warn_or_worse(&events).len(), 0, "{label}");
    }
}

/// kanade の返事の 4 種がそれぞれの答えになり、往復の失敗は宛先の名指しの有無で文が変わる。
#[test]
fn each_reply_kind_has_its_answer() {
    let error = SstpQueryOutcome::Answered(QueryAnswer {
        status: 500,
        headers: vec![],
        is_error: true,
        script: None,
    });
    let cases = [
        (
            None,
            error,
            "NG:status=500 headers=0; the ghost returned an error.".to_owned(),
        ),
        (
            None,
            SstpQueryOutcome::Unreadable,
            "NG:the ghost returned an unreadable response.".to_owned(),
        ),
        (
            None,
            SstpQueryOutcome::NotAccepted,
            "NG:the ghost cannot accept a script now".to_owned(),
        ),
        (
            Some("Emily/Phase4.5"),
            SstpQueryOutcome::Failed,
            format!("NG:{CANNOT_FIND}"),
        ),
        (None, SstpQueryOutcome::Failed, format!("NG:{NOT_ACTIVE}")),
    ];
    for (ghost_name, result, want) in cases {
        let label = format!("{ghost_name:?} {want}");
        let (mut world, rx) = rig();
        let mut a = args("OnAgentQuery", &[], &[]);
        a.ghost_name = ghost_name.map(str::to_owned);
        let (request, pending) = ToolRequest::new(ToolCall::QueryShiori(a.clone()));
        handle(&mut world, &ghost(), a, request.reply);
        let Ok(KanadeMsg::SstpQuery(query)) = rx.try_recv() else {
            panic!("問い合わせ 1 通が届いているはず・{label}");
        };
        query.reply.send(result).expect("返信端は生きている");
        drain(&mut world);
        assert_eq!(body_and_error(&answer(&pending)), (want, true), "{label}");
    }
}

/// 振り分けから入った問い合わせがイベント名・Reference・頭の付いた組をそのまま運び、返事の状態・データ・
/// 台本が 1 つの答えになる。
#[test]
fn a_query_carries_its_pairs_and_answers_with_status_data_and_script() {
    let (mut world, rx) = rig();
    let (request, pending) = ToolRequest::new(ToolCall::QueryShiori(Args {
        event: "OnAgentQuery".to_owned(),
        references: vec!["a".to_owned(), String::new()],
        passthru: vec![("Topic".to_owned(), "天気 ".to_owned())],
        ghost_name: None,
    }));
    dispatch(&mut world, &[ghost()], request);

    let Ok(KanadeMsg::SstpQuery(query)) = rx.try_recv() else {
        panic!("問い合わせ 1 通が届いているはず");
    };
    assert_eq!(query.event, "OnAgentQuery");
    assert_eq!(query.references, ["a", ""]);
    assert_eq!(
        query.pass_thru.headers(),
        [("X-MCP-PassThru-Topic".to_owned(), "天気 ".to_owned())]
    );
    assert!(rx.try_recv().is_err(), "知らせは 1 通だけ");

    query
        .reply
        .send(SstpQueryOutcome::Answered(QueryAnswer {
            status: 200,
            headers: vec![("X-MCP-PassThru-Mood".to_owned(), "happy".to_owned())],
            is_error: false,
            script: Some(r"\0hello\e".to_owned()),
        }))
        .expect("返信端は生きている");
    drain(&mut world);
    assert_eq!(
        body_and_error(&answer(&pending)),
        (
            concat!(
                "OK:status=200 headers=1; the ghost returned a script and it is being played.\r\n",
                r#"{"name":"X-MCP-PassThru-Mood","value":"happy"}"#,
                "\r\n",
                r"Script: \0hello\e"
            )
            .to_owned(),
            false
        )
    );
}
