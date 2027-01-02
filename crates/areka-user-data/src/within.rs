//! フォルダが別のフォルダと同じか、その下かの比べ。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// `dir` が `outer` と同じか、その下か。どちらも在らなくてよい。
pub fn is_same_or_below(dir: &Path, outer: &Path) -> bool {
    is_within(&resolved(dir), &resolved(outer))
}

/// 絶対にし、在るいちばん深い親までを本当の場所（リンクと短い名前を解いた綴り）にする。
pub fn resolved(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let real = path.ancestors().find_map(|existing| {
        let rest = path.strip_prefix(existing).ok()?;
        Some(existing.canonicalize().ok()?.join(rest))
    });
    without_verbatim_head(&real.unwrap_or(path))
}

fn without_verbatim_head(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{share}").into()
    } else if let Some(plain) = text.strip_prefix(r"\\?\") {
        plain.into()
    } else {
        path.to_path_buf()
    }
}

/// 大文字と小文字をそろえた綴り。1 字を 1 字の大文字へ畳む
/// （NTFS と同じ・`areka-ghost` の `catalog_roots::fold_key` と同じ規則）。
/// `to_lowercase` は語末の Σ を ς にし σ と分けてしまう。
pub fn fold_case(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .map(|c| {
            let mut up = c.to_uppercase();
            match (up.next(), up.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        })
        .collect()
}

/// `outer` が `inner` の前置きか（部品ごとに大文字小文字を区別せずに比べる・Windows の名前の決まり）。
pub(crate) fn is_within(inner: &Path, outer: &Path) -> bool {
    let (mut inner, outer) = (inner.components(), outer.components());
    outer.into_iter().all(|o| {
        inner
            .next()
            .is_some_and(|i| fold_case(i.as_os_str()) == fold_case(o.as_os_str()))
    })
}

#[cfg(test)]
#[path = "within_tests.rs"]
mod tests;
