//! キーフレームの定義の表と、合成の解き方。

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock};

use areka_emo_atlas::SetId;
use areka_parsers::shell::{KeyframeBrace, parse_all};

use super::definition::{BraceBody, KeyframeDef, RowFault, read_brace};
use super::issue::{KeyframeFault, KeyframeIssue, UnusableReason};

/// 定義の出どころ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyframeOrigin {
    Builtin,
    Shell,
}

/// 名前 1 つの中身。
#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeBody {
    Motion(Arc<KeyframeDef>),
    /// 合成が並べる名前（書いた順）。
    Composite(Vec<Arc<str>>),
    Unusable(UnusableReason),
}

/// 表の 1 件。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeEntry {
    pub origin: KeyframeOrigin,
    pub body: KeyframeBody,
}

/// 1 つのシェルの定義の表。`default()` は `hop` と `swing` だけ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeTable {
    entries: BTreeMap<Arc<str>, KeyframeEntry>,
}

/// 最初から使える定義。
const BUILTIN_TEXT: &str = "\
keyframe.hop
{
target,translate-y
time,300ms
frame,0%,0,ease-out
frame,50%,-0.3em,ease-in
frame,100%,0
}

keyframe.swing
{
target,rotate
time,300ms
easing,ease-in-out
frame,0%,0deg
frame,12.5%,13deg
frame,37.5%,-9deg
frame,62.5%,6deg
frame,87.5%,-2deg
frame,100%,0deg
}
";

static BUILTIN: LazyLock<KeyframeTable> = LazyLock::new(|| {
    let mut table = KeyframeTable {
        entries: BTreeMap::new(),
    };
    let faults = table.add(None, &parse_all(BUILTIN_TEXT).keyframes.braces);
    debug_assert_eq!(faults, []);
    table
});

impl Default for KeyframeTable {
    fn default() -> Self {
        BUILTIN.clone()
    }
}

impl KeyframeTable {
    /// `braces` は読んだ順。`surfaces.txt` のほかの文面から作った物でもよい。`shell` は定義と記録に付ける。
    pub fn read(shell: SetId, braces: &[KeyframeBrace]) -> (KeyframeTable, Vec<KeyframeIssue>) {
        let mut table = KeyframeTable::default();
        let issues = table
            .add(Some(shell), braces)
            .into_iter()
            .map(|(row, fault)| KeyframeIssue {
                shell,
                row,
                fault,
                surfaces: None,
            })
            .collect();
        (table, issues)
    }

    /// `None` は無い名前。使えない定義は `Unusable` で返る。
    pub fn get(&self, name: &str) -> Option<&KeyframeEntry> {
        self.entries.get(name)
    }

    /// 参照されていない物も含む全部（名前の順）。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &KeyframeEntry)> {
        self.entries.iter().map(|(name, entry)| (&**name, entry))
    }

    /// ブレスを読んで足す。`shell` の `None` は最初から使える定義。
    fn add(&mut self, shell: Option<SetId>, braces: &[KeyframeBrace]) -> Vec<RowFault> {
        let origin = match shell {
            None => KeyframeOrigin::Builtin,
            Some(_) => KeyframeOrigin::Shell,
        };
        let names: Vec<_> = braces.iter().map(|b| heading_name(&b.head.text)).collect();
        let mut last = HashMap::new();
        for (at, name) in names.iter().enumerate() {
            if let Ok(name) = name {
                last.insert(*name, at);
            }
        }

        let mut faults = Vec::new();
        for (at, (brace, name)) in braces.iter().zip(&names).enumerate() {
            let fault = match name {
                Err(fault) => fault.clone(),
                Ok(name) if last[name] != at => KeyframeFault::Replaced,
                Ok(name) => {
                    let name: Arc<str> = (*name).into();
                    let (body, found) = read_brace(shell, name.clone(), brace);
                    faults.extend(found);
                    let body = match body {
                        BraceBody::Motion(def) => KeyframeBody::Motion(Arc::new(def)),
                        BraceBody::Composite(rows) => KeyframeBody::Composite(
                            rows.into_iter()
                                .flat_map(|(_, names)| names)
                                .map(Arc::from)
                                .collect(),
                        ),
                        BraceBody::Unusable(reason) => KeyframeBody::Unusable(reason),
                    };
                    self.entries.insert(name, KeyframeEntry { origin, body });
                    continue;
                }
            };
            faults.push((brace.head.clone(), fault));
        }
        faults
    }
}

/// 見出しの行の原文から定義の名前を取り出す。
fn heading_name(text: &str) -> Result<&str, KeyframeFault> {
    const PREFIX: &str = "keyframe.";
    let (prefix, name) = text
        .split_at_checked(PREFIX.len())
        .filter(|(prefix, _)| prefix.eq_ignore_ascii_case(PREFIX))
        .ok_or(KeyframeFault::HeadingWithoutName)?;
    let name = name.trim_start();
    if prefix != PREFIX {
        Err(KeyframeFault::HeadingNotLowercase)
    } else if name.is_empty() {
        Err(KeyframeFault::EmptyName)
    } else if name.contains(',') {
        Err(KeyframeFault::NameHasComma)
    } else if name.starts_with("--") {
        Err(KeyframeFault::NameStartsWithDashes)
    } else {
        Ok(name)
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
