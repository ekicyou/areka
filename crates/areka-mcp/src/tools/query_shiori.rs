//! `query_shiori` の入口（定義・引数の詰め替え・help の 1 行・答えの本文）。

use serde_json::{Map, Value, json};

use super::outcome::{self, SCRIPT_LINE_BREAK};
use crate::ToolOutcome;

/// このツールの定義。`ghost_name` の説明はほかのツールと同じ文。
#[cfg_attr(not(test), expect(dead_code))]
pub(super) const DEFINITION: &str = r##"{
    "name": "query_shiori",
    "title": "Query Ghost Data via SHIORI Event",
    "description": "areka's own tool (SSP does not have it). Sends a SHIORI event to a ghost like raise_event, and returns the data the ghost puts in its response headers. Each passthru pair is sent as a request header X-MCP-PassThru-<name>. The result starts with a status line, followed by one JSON line per X-MCP-PassThru-* response header. Only ghosts written to support X-MCP-PassThru-* answer with data; for other ghosts headers=0. If the ghost also returns a script, it is played and interrupts the current talk; a ghost that returns only headers stays silent. If this tool times out, the event may still have reached the ghost and it may talk later.",
    "inputSchema": {
        "type": "object",
        "properties": {
            "event": {
                "type": "string",
                "description": "SHIORI event ID that the ghost answers (e.g. OnAgentQuery)"
            },
            "references": {
                "type": "array",
                "items": {
                    "type": "string"
                },
                "description": "Optional: Reference0, Reference1, ... of the event"
            },
            "passthru": {
                "type": "object",
                "additionalProperties": {
                    "type": "string"
                },
                "description": "Optional: data for the ghost. Each key is the part of the header name after X-MCP-PassThru- (printable ASCII without spaces and colons); each value is a string without line breaks"
            },
            "ghost_name": {
                "type": "string",
                "description": "Optional: target ghost name or full path of its root folder"
            }
        },
        "required": [
            "event"
        ]
    }
}"##;

/// help のページに載せる日本語の 1 行。help は HTML へエスケープせずに埋め込むので、`<`・`>`・`&` を書かない。
#[cfg_attr(not(test), expect(dead_code))]
pub(super) const SUMMARY_JA: &str = "ゴーストへデータを添えてイベントを送り、応答のヘッダに入ったデータを受け取る（X-MCP-PassThru- に対応したゴーストだけが答える。台本が返ると再生する）";

/// 型の付いた引数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub event: String,
    pub references: Vec<String>,
    pub passthru: Vec<(String, String)>,
    pub ghost_name: Option<String>,
}

/// 検査を通った arguments を型の付いた引数へ詰め替える。`passthru` の省略と `null` は空の列。
#[cfg_attr(not(test), expect(dead_code))]
pub(super) fn args(args: &Map<String, Value>) -> Args {
    let passthru = args.get("passthru").and_then(Value::as_object);
    Args {
        event: super::required_string(args, "event"),
        references: super::string_list(args, "references"),
        passthru: passthru
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
        ghost_name: super::optional_string(args, "ghost_name"),
    }
}

/// 答えの本文を組む。`is_error` なら `NG:`・`isError: true`。
pub fn render(
    status: i32,
    headers: &[(String, String)],
    is_error: bool,
    script: Option<&str>,
) -> ToolOutcome {
    let summary = match (is_error, script) {
        (true, _) => "the ghost returned an error.",
        (false, Some(_)) => "the ghost returned a script and it is being played.",
        (false, None) => "the ghost returned no script.",
    };
    let mut lines = vec![format!(
        "status={status} headers={}; {summary}",
        headers.len()
    )];
    lines.extend(
        headers
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }).to_string()),
    );
    lines.extend(script.map(|script| format!("Script: {script}")));
    let text = lines.join(SCRIPT_LINE_BREAK);
    if is_error {
        outcome::ng(text)
    } else {
        outcome::ok(&text)
    }
}

#[cfg(test)]
#[path = "query_shiori_tests.rs"]
mod query_shiori_tests;
