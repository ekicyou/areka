//! キャラクターの窓を作るスコープの集まりと番号の上限、`char<n>.` の鍵の番号の読み。

use std::collections::{BTreeMap, BTreeSet};

use tracing::warn;

/// 表示対象の番号（`2*scope+1`）が収まる最大のスコープ。
pub const MAX_WINDOW_SCOPE: u32 = i32::MAX as u32;

/// `char<n>.<残り>` の読み。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharKey<'a> {
    /// n≧2 で上限に収まる。
    Scope { scope: usize, rest: &'a str },
    /// 数だが上限を越える（`digits` は書かれたまま）。
    OverCap { digits: &'a str },
}

/// `char<n>.<残り>` を読む（n は 10 進・先頭の 0 なし・2 以上）。`charset`・`char0.`・`char1.`・`char02.` は None。
pub fn char_key_scope(key: &str) -> Option<CharKey<'_>> {
    let body = key.strip_prefix("char")?;
    let (digits, rest) = body.split_once('.')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.starts_with('0') {
        return None;
    }
    match digits.parse::<u64>() {
        Ok(n) if n < 2 => None,
        Ok(n) if n <= u64::from(MAX_WINDOW_SCOPE) => Some(CharKey::Scope {
            scope: n as usize,
            rest,
        }),
        _ => Some(CharKey::OverCap { digits }),
    }
}

/// ゴーストとシェルの descript からスコープの集まりを導く（昇順）。
/// 0 は常に・1 はゴーストの `kero.name` かシェルの `kero.` 始まりの鍵があるとき・n≧2 は `char<n>.` 始まりの鍵があるとき。
pub fn declared_scopes(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> BTreeSet<usize> {
    let mut set = BTreeSet::from([0usize]);
    if ghost_kv.contains_key("kero.name") || shell_kv.keys().any(|k| k.starts_with("kero.")) {
        set.insert(1);
    }
    let mut over_cap = BTreeSet::new();
    for key in ghost_kv.keys().chain(shell_kv.keys()) {
        match char_key_scope(key) {
            Some(CharKey::Scope { scope, .. }) => {
                set.insert(scope);
            }
            Some(CharKey::OverCap { digits }) => {
                over_cap.insert(digits);
            }
            None => {}
        }
    }
    for digits in over_cap {
        warn!(
            event = "scope_over_cap",
            %digits,
            max = MAX_WINDOW_SCOPE,
            "scope_over_cap: スコープの番号が上限を越える——この番号の窓は作らない"
        );
    }
    set
}

#[cfg(test)]
#[path = "scope_set_tests.rs"]
mod tests;
