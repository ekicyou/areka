//! tooltipブレスの定義リスト（スコープごとの、当たり判定名と表示する文字の並び）。
//!
//! 転記済みの tooltipブレスから作り、プロパティの SET で書き換える。ツールチップは文字をここから引く。

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

use areka_parsers::shell::TooltipBrace;
use tracing::warn;

use super::shell_cursor_table::heading_scope;

/// 定義リストの 1 件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipEntry {
    /// 書かれた綴り。
    pub name: String,
    /// 改行に直す前の文字。
    pub text: String,
}

/// SET を断った理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipSetError {
    EmptyName,
    IndexOutOfRange,
}

type Lists = BTreeMap<u32, Vec<TooltipEntry>>;

/// 定義リストの取っ手。複製は同じ表を指す。
#[derive(Clone, Default)]
pub struct ShellTooltipTable {
    lists: Arc<RwLock<Lists>>,
}

impl ShellTooltipTable {
    fn read<T>(&self, f: impl FnOnce(&Lists) -> T) -> T {
        f(&self.lists.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn write<T>(&self, f: impl FnOnce(&mut Lists) -> T) -> T {
        f(&mut self.lists.write().unwrap_or_else(PoisonError::into_inner))
    }

    /// スコープの定義の件数（定義の無いスコープは 0）。
    pub fn count(&self, scope: u32) -> usize {
        self.read(|lists| lists.get(&scope).map_or(0, Vec::len))
    }

    /// 番号（0 から）で引く。
    pub fn by_index(&self, scope: u32, index: u32) -> Option<TooltipEntry> {
        self.read(|lists| lists.get(&scope)?.get(index as usize).cloned())
    }

    /// 当たり判定名で引く（半角の英字の大小を区別しない）。
    pub fn by_name(&self, scope: u32, name: &str) -> Option<TooltipEntry> {
        self.read(|lists| {
            let list = lists.get(&scope)?;
            Some(list[position(list, name)?].clone())
        })
    }

    /// 名前の定義の文字を替え、無ければ末尾に足す。空の文字は定義を消す（無ければ何もしない）。
    pub fn set_by_name(&self, scope: u32, name: &str, text: &str) -> Result<(), TooltipSetError> {
        if name.is_empty() {
            return Err(TooltipSetError::EmptyName);
        }
        self.write(|lists| {
            let list = lists.entry(scope).or_default();
            match position(list, name) {
                Some(at) => put_text(list, at, text),
                None if text.is_empty() => {}
                None => list.push(TooltipEntry {
                    name: name.to_string(),
                    text: text.to_string(),
                }),
            }
        });
        Ok(())
    }

    /// 番号の定義の文字を替える。空の文字は定義を消す。
    pub fn set_by_index(&self, scope: u32, index: u32, text: &str) -> Result<(), TooltipSetError> {
        self.write(|lists| {
            let at = index as usize;
            let list = lists
                .get_mut(&scope)
                .filter(|list| at < list.len())
                .ok_or(TooltipSetError::IndexOutOfRange)?;
            put_text(list, at, text);
            Ok(())
        })
    }

    /// 中身を `other` の中身に入れ替える（取っ手はそのまま）。
    pub fn replace_from(&self, other: &ShellTooltipTable) {
        let next = other.read(Lists::clone);
        self.write(|lists| *lists = next);
    }
}

fn position(list: &[TooltipEntry], name: &str) -> Option<usize> {
    list.iter().position(|e| e.name.eq_ignore_ascii_case(name))
}

fn put_text(list: &mut Vec<TooltipEntry>, at: usize, text: &str) {
    if text.is_empty() {
        list.remove(at);
    } else {
        list[at].text = text.to_string();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TooltipIssue {
    HeadingUnreadable {
        heading: String,
    },
    RowUnreadable {
        heading: String,
        line: String,
        reason: RowReason,
    },
    RowReplaced {
        heading: String,
        line: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowReason {
    NoComma,
    EmptyName,
    EmptyText,
}

// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#_5f53_305f_308a_5224_5b9a_540d_2c_8868_793a_5185_5bb9:1
fn read_row(line: &str) -> Result<(&str, &str), RowReason> {
    let (name, text) = line.split_once(',').ok_or(RowReason::NoComma)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(RowReason::EmptyName);
    }
    if text.is_empty() {
        return Err(RowReason::EmptyText);
    }
    Ok((name, text))
}

fn read_tooltip_braces(braces: &[TooltipBrace]) -> (Lists, Vec<TooltipIssue>) {
    let mut lists = Lists::new();
    // `lists` と同じ並びの、今使っている行の見出しと原文（後の行に替わったときの報告用）。
    let mut origins: BTreeMap<u32, Vec<(&str, &str)>> = BTreeMap::new();
    let mut issues = Vec::new();
    for TooltipBrace { heading, lines } in braces {
        let Some(scope) = heading_scope(heading, ".tooltips") else {
            issues.push(TooltipIssue::HeadingUnreadable {
                heading: heading.clone(),
            });
            continue;
        };
        let list = lists.entry(scope).or_default();
        let origins = origins.entry(scope).or_default();
        for line in lines {
            let (name, text) = match read_row(line) {
                Ok(row) => row,
                Err(reason) => {
                    issues.push(TooltipIssue::RowUnreadable {
                        heading: heading.clone(),
                        line: line.clone(),
                        reason,
                    });
                    continue;
                }
            };
            if let Some(at) = position(list, name) {
                put_text(list, at, text);
                let (heading, line) = std::mem::replace(&mut origins[at], (heading, line));
                issues.push(TooltipIssue::RowReplaced {
                    heading: heading.to_string(),
                    line: line.to_string(),
                });
            } else {
                list.push(TooltipEntry {
                    name: name.to_string(),
                    text: text.to_string(),
                });
                origins.push((heading, line));
            }
        }
    }
    (lists, issues)
}

fn log_issue(issue: &TooltipIssue) {
    match issue {
        TooltipIssue::HeadingUnreadable { heading } => warn!(
            event = "shell_tooltip_heading_unreadable",
            heading, "tooltipブレスの見出しが読めないので、ブレスごと使わない"
        ),
        TooltipIssue::RowUnreadable {
            heading,
            line,
            reason,
        } => warn!(
            event = "shell_tooltip_row_unreadable",
            heading,
            line,
            ?reason,
            "tooltipブレスの行が読めないので使わない"
        ),
        TooltipIssue::RowReplaced { heading, line } => warn!(
            event = "shell_tooltip_row_replaced",
            heading, line, "同じ当たり判定名の後の行の文字を使うので、この行の文字は使わない"
        ),
    }
}

/// 転記から表を作り、読めない所を警告に残す（失敗しない）。
pub(crate) fn build_shell_tooltips(braces: &[TooltipBrace]) -> ShellTooltipTable {
    let (lists, issues) = read_tooltip_braces(braces);
    issues.iter().for_each(log_issue);
    ShellTooltipTable {
        lists: Arc::new(RwLock::new(lists)),
    }
}

#[cfg(test)]
#[path = "shell_tooltip_table_tests.rs"]
mod tests;
