//! SHIORI の要求と応答で運ぶ見出し（`X-MCP-PassThru-*`・`X-SSTP-PassThru-*`）の頭の一覧と、頭の一致。

/// MCP の経路の見出しの頭（正典に無い areka の独自拡張）。
pub const MCP_PASS_THRU: &str = "X-MCP-PassThru-";
/// SSTP の経路の見出しの頭（正典）。
pub const SSTP_PASS_THRU: &str = "X-SSTP-PassThru-";
/// 応答から集める頭の一覧。経路を足すときは、ここに 1 行足す。
pub const PASS_THRU_PREFIXES: [&str; 2] = [MCP_PASS_THRU, SSTP_PASS_THRU];

/// `name` が `prefix` で始まるか（ASCII の大文字と小文字を区別しない）。
#[must_use]
pub fn has_prefix(name: &str, prefix: &str) -> bool {
    name.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

#[cfg(test)]
#[path = "pass_thru_tests.rs"]
mod tests;
