//! `wait_user_response` の入口（定義・型の付いた引数・詰め替え・値の検査・待つ時間の上限・help の 1 行）。

use std::time::Duration;

use serde_json::{Map, Value};

use super::ToolCall;

/// 待つ時間の上限。返事の待ち（[`super::REPLY_WAIT`]）より 2 秒以上短くして、待ちの期限が先に来るようにする。
pub const WAIT_CAP: Duration = Duration::from_secs(8);
const _: () = assert!(WAIT_CAP.as_millis() + 2_000 <= super::REPLY_WAIT.as_millis());

/// 読める種別の名前。本体の履歴の種別の名前と一致させる（このクレートは履歴を知らないので、一致は本体の試験で確かめる）。
pub const KIND_NAMES: [&str; 7] = [
    "choice",
    "anchor",
    "click",
    "double_click",
    "wheel",
    "drag",
    "move",
];

/// このツールの定義。
pub(super) const DEFINITION: &str = r##"{
    "name": "wait_user_response",
    "title": "Wait User Response",
    "description": "areka's own tool (SSP does not have it). Returns what the user did in response to the ghost, oldest first, and can wait for it. Readable kinds: choice and anchor (answers to \\q / \\_a choices) and the mouse operations click, double_click, wheel, drag and move on the ghost. One entry per line: \"#id time [kind] ghost : details\"; the first line is \"latest_id=N missed=true|false\" (missed=true means older entries were dropped from the history before you read them). Use since_id with the latest_id you have seen to read only new entries. wait_ms is how long to wait when nothing matches yet; it defaults to 8000 and is capped at 8000 (8 seconds). \\q[title,script:] shows a choice whose answer is only recorded here and is not sent to the ghost, so you can receive the answer without the ghost reacting. Times are UTC (get_log uses local time). Caution: when max_count cuts the result, the older entries are the ones left out, so do not pass latest_id as the next since_id blindly; you may skip them.",
    "inputSchema": {
        "type": "object",
        "properties": {
            "kinds": {
                "type": "array",
                "items": {
                    "type": "string"
                },
                "description": "Optional: kinds to read: choice / anchor / click / double_click / wheel / drag / move. All kinds when omitted or empty"
            },
            "ghost_name": {
                "type": "string",
                "description": "Optional: only entries of this ghost (ghost name or full path of its root folder). All ghosts when omitted"
            },
            "since_id": {
                "type": "integer",
                "description": "Optional: only entries with id greater than this. Default 0"
            },
            "max_count": {
                "type": "integer",
                "description": "Optional: maximum number of newest entries to return"
            },
            "wait_ms": {
                "type": "integer",
                "description": "Optional: milliseconds to wait when no entry matches yet. Default 8000; larger values are capped at 8000"
            }
        }
    }
}"##;

/// help のページに載せる日本語の 1 行。help は HTML へエスケープせずに埋め込むので、`<`・`>`・`&` を書かない。
pub(super) const SUMMARY_JA: &str = "利用者の選択・アンカーの答えとゴーストへのマウスの操作を since_id の続きから返し、最大 8 秒待てる（時刻は協定世界時）";

/// 型の付いた引数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub kinds: Vec<String>,
    pub ghost_name: Option<String>,
    pub since_id: Option<i64>,
    pub max_count: Option<i64>,
    pub wait_ms: Option<i64>,
}

impl Args {
    /// 待つ時間。省略は上限・上限を超える値は上限に丸める（負は検査で断るが、来ても 0）。
    pub fn wait(&self) -> Duration {
        self.wait_ms.map_or(WAIT_CAP, |ms| {
            Duration::from_millis(ms.max(0).unsigned_abs()).min(WAIT_CAP)
        })
    }
}

/// 検査を通った arguments を型の付いた引数へ詰め替える（検査の後なので失敗しない）。
pub(super) fn parse(args: &Map<String, Value>) -> ToolCall {
    ToolCall::WaitUserResponse(Args {
        kinds: super::string_list(args, "kinds"),
        ghost_name: super::optional_string(args, "ghost_name"),
        since_id: super::optional_integer(args, "since_id"),
        max_count: super::optional_integer(args, "max_count"),
        wait_ms: super::optional_integer(args, "wait_ms"),
    })
}

/// schema に `enum` を書かずに、知らない種別の名と負の数を断る。
pub(super) fn check_values(args: &Map<String, Value>) -> Result<(), String> {
    if !super::string_list(args, "kinds")
        .iter()
        .all(|name| KIND_NAMES.contains(&name.as_str()))
    {
        return Err(format!(
            "argument kinds items must be one of {}",
            KIND_NAMES.join(", ")
        ));
    }
    for key in ["since_id", "max_count", "wait_ms"] {
        if super::optional_integer(args, key).is_some_and(|n| n < 0) {
            return Err(format!("argument {key} must not be negative"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "wait_user_response_tests.rs"]
mod wait_user_response_tests;
