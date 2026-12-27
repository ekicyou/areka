//! `query_shiori` の入口の決定論テスト（定義・詰め替え・型の検査・答えの本文）。

use serde_json::{Map, Value, json};

use super::*;
use crate::ToolContent;
use crate::check::check_arguments;
use crate::tools::spec_from_definition;

fn object(value: Value) -> Map<String, Value> {
    value.as_object().expect("object").clone()
}

#[test]
fn definition_is_the_fixed_english_text() {
    let spec = spec_from_definition(DEFINITION).expect("定義が読める");
    assert_eq!(spec.name, "query_shiori");
    assert_eq!(
        spec.title.as_deref(),
        Some("Query Ghost Data via SHIORI Event")
    );
    assert_eq!(
        spec.description.as_deref(),
        Some(
            "areka's own tool (SSP does not have it). Sends a SHIORI event to a ghost like raise_event, and returns the data the ghost puts in its response headers. Each passthru pair is sent as a request header X-MCP-PassThru-<name>. The result starts with a status line, followed by one JSON line per X-MCP-PassThru-* response header. Only ghosts written to support X-MCP-PassThru-* answer with data; for other ghosts headers=0. If the ghost also returns a script, it is played and interrupts the current talk; a ghost that returns only headers stays silent. If this tool times out, the event may still have reached the ghost and it may talk later."
        )
    );
    assert_eq!(
        Value::Object(spec.input_schema),
        json!({
            "type": "object",
            "properties": {
                "event": {
                    "type": "string",
                    "description": "SHIORI event ID that the ghost answers (e.g. OnAgentQuery)"
                },
                "references": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Optional: Reference0, Reference1, ... of the event"
                },
                "passthru": {
                    "type": "object",
                    "additionalProperties": { "type": "string" },
                    "description": "Optional: data for the ghost. Each key is the part of the header name after X-MCP-PassThru- (printable ASCII without spaces and colons); each value is a string without line breaks"
                },
                "ghost_name": {
                    "type": "string",
                    "description": "Optional: target ghost name or full path of its root folder"
                }
            },
            "required": ["event"]
        })
    );
    assert_eq!(
        SUMMARY_JA,
        "ゴーストへデータを添えてイベントを送り、応答のヘッダに入ったデータを受け取る（X-MCP-PassThru- に対応したゴーストだけが答える。台本が返ると再生する）"
    );
}

#[test]
fn args_reads_every_field_and_defaults_the_omitted_ones() {
    let full = object(json!({
        "event": "OnAgentQuery",
        "references": ["a", ""],
        "passthru": { "Command": "status", "Empty": "" },
        "ghost_name": "emo"
    }));
    assert_eq!(
        parse(&full),
        ToolCall::QueryShiori(Args {
            event: "OnAgentQuery".into(),
            references: vec!["a".into(), String::new()],
            passthru: vec![
                ("Command".into(), "status".into()),
                ("Empty".into(), String::new())
            ],
            ghost_name: Some("emo".into()),
        })
    );
    let omitted = ToolCall::QueryShiori(Args {
        event: "OnAgentQuery".into(),
        references: vec![],
        passthru: vec![],
        ghost_name: None,
    });
    assert_eq!(parse(&object(json!({ "event": "OnAgentQuery" }))), omitted);
    assert_eq!(
        parse(&object(json!({
            "event": "OnAgentQuery", "references": null, "passthru": null, "ghost_name": null
        }))),
        omitted
    );
}

#[test]
fn passthru_that_is_not_an_object_of_strings_is_rejected() {
    let schema = spec_from_definition(DEFINITION).unwrap().input_schema;
    let check = |passthru: Value| {
        check_arguments(
            &schema,
            &object(json!({ "event": "e", "passthru": passthru })),
        )
    };
    assert_eq!(
        check(json!("x")),
        Err("argument passthru must be object".into())
    );
    assert_eq!(
        check(json!({ "a": 1 })),
        Err("argument passthru must be object of string".into())
    );
    assert_eq!(check(json!({ "a": "1" })), Ok(()));
}

fn body(outcome: ToolOutcome) -> (String, bool) {
    match <[ToolContent; 1]>::try_from(outcome.content) {
        Ok([ToolContent::Text(text)]) => (text, outcome.is_error),
        other => panic!("文字列 1 つでない: {other:?}"),
    }
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.into(), value.into())
}

#[test]
fn headers_only_reply_says_no_script() {
    let headers = [pair("X-MCP-PassThru-Result", "好感度=80")];
    assert_eq!(
        body(render(204, &headers, false, None)),
        (
            "OK:status=204 headers=1; the ghost returned no script.\r\n\
             {\"name\":\"X-MCP-PassThru-Result\",\"value\":\"好感度=80\"}"
                .into(),
            false
        )
    );
}

#[test]
fn script_line_follows_the_header_lines_in_their_order() {
    let headers = [pair("x-mcp-passthru-B", "2"), pair("X-MCP-PassThru-A", "1")];
    assert_eq!(
        body(render(200, &headers, false, Some(r"\0hi\e"))),
        (
            "OK:status=200 headers=2; the ghost returned a script and it is being played.\r\n\
             {\"name\":\"x-mcp-passthru-B\",\"value\":\"2\"}\r\n\
             {\"name\":\"X-MCP-PassThru-A\",\"value\":\"1\"}\r\n\
             Script: \\0hi\\e"
                .into(),
            false
        )
    );
}

#[test]
fn error_reply_keeps_the_headers() {
    let headers = [pair("X-MCP-PassThru-Reason", "no")];
    assert_eq!(
        body(render(400, &headers, true, None)),
        (
            "NG:status=400 headers=1; the ghost returned an error.\r\n\
             {\"name\":\"X-MCP-PassThru-Reason\",\"value\":\"no\"}"
                .into(),
            true
        )
    );
}

#[test]
fn line_breaks_quotes_and_colons_stay_inside_one_json_line() {
    let headers = [pair("X-MCP-PassThru-V", "a\r\n\"b\": \u{1}")];
    assert_eq!(
        body(render(200, &headers, false, None)).0,
        "OK:status=200 headers=1; the ghost returned no script.\r\n\
         {\"name\":\"X-MCP-PassThru-V\",\"value\":\"a\\r\\n\\\"b\\\": \\u0001\"}"
    );
}

#[test]
fn no_headers_is_the_status_line_alone() {
    assert_eq!(
        body(render(204, &[], false, None)),
        (
            "OK:status=204 headers=0; the ghost returned no script.".into(),
            false
        )
    );
    assert_eq!(
        body(render(-1, &[], true, None)),
        (
            "NG:status=-1 headers=0; the ghost returned an error.".into(),
            true
        )
    );
}
