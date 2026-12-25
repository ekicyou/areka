//! `use` の木を、波かっこを開いて項目ごとに分ける。

use super::cursor::{Cursor, Vis};

/// `use` が引く項目 1 つ。`as _` の `alias` は `_`、`line` は項目の名前の行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseItem {
    pub vis: Vis,
    /// 道が `::` で始まる。
    pub absolute: bool,
    pub segments: Vec<String>,
    /// `*`。`segments` は `*` の前まで。
    pub glob: bool,
    pub alias: Option<String>,
    pub line: u32,
    pub test: bool,
    /// 関数などのブロックの中に在る。
    pub in_block: bool,
}

/// `at` から始まる木を `out` へ足し、木の次の番号を返す。`item` は、囲む木の道までを持つ。
pub(super) fn read(
    cursor: Cursor<'_, '_>,
    mut at: usize,
    mut item: UseItem,
    out: &mut Vec<UseItem>,
) -> usize {
    if cursor.text(at) == "::" {
        item.absolute = true;
        at += 1;
    }
    loop {
        item.line = cursor.line(at);
        let name = cursor.text(at);
        match name {
            "{" => {
                let close = cursor.mate(at);
                at += 1;
                while at < close {
                    at = read(cursor, at, item.clone(), out);
                    at += usize::from(cursor.text(at) == ",");
                }
                return close + 1;
            }
            "*" => {
                item.glob = true;
                out.push(item);
                return at + 1;
            }
            // `a::{self}` は `a` を指す。
            "self" if !item.segments.is_empty() => {}
            _ => item.segments.push(name.to_owned()),
        }
        at += 1;
        if cursor.text(at) != "::" {
            break;
        }
        at += 1;
    }
    if cursor.text(at) == "as" {
        item.alias = Some(cursor.text(at + 1).to_owned());
        at += 2;
    }
    out.push(item);
    at
}

#[cfg(test)]
#[path = "use_tree_tests.rs"]
mod tests;
