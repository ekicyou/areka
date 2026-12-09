//! `get_active_ghost_list` の本物の処理。

use areka_mcp::tools::{ReplyTo, outcome};

use super::resolve::{ActiveGhost, listed_value};

/// 起動中のゴーストを一覧に出す値で、起きた順に 1 体 1 行で答える（行の区切りは CRLF・末尾の改行なし）。0 体なら空の本文。
pub(super) fn handle(actives: &[ActiveGhost], reply: ReplyTo) {
    let lines: Vec<String> = actives.iter().map(listed_value).collect();
    reply.send(outcome::value(lines.join("\r\n")));
}

#[cfg(test)]
#[path = "get_active_ghost_list_tests.rs"]
mod get_active_ghost_list_tests;
