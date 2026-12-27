//! `query_shiori` の決定論テスト（偽の kanade との往復）。

use areka_kanade::sstp::QueryAnswer;
use areka_mcp::tools::{ToolCall, ToolRequest};

use super::*;
use crate::mcp::kanade_fake_test_support::{answer, body_and_error, ghost, rig};
use crate::mcp::{dispatch, drain};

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
