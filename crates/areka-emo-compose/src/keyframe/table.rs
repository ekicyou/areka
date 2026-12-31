//! キーフレームの定義の表と、合成の解き方。

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock};

use areka_emo_atlas::SetId;
use areka_parsers::shell::{KeyframeBrace, KeyframeRow, parse_all};

use super::definition::{BraceBody, KeyframeDef, RowFault, read_brace};
use super::issue::{KeyframeFault, KeyframeIssue, UnusableReason};
use crate::nesting::cycle_classes;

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
    /// 無い名前と使えない名前を除いた並び。自分に戻る名前は残す。中身は `expand` で求める。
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

/// 名前の並びを解いた結果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Expansion {
    /// 当てる順。同じ定義は最後の 1 つだけ。
    pub defs: Vec<Arc<KeyframeDef>>,
    pub missing: Vec<String>,
    pub unusable: Vec<String>,
    /// 後にも出てくるので使わなかった名前（書かれた名前か、合成の中の名前）。
    pub repeated: Vec<Arc<str>>,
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

    /// 名前の並びを、当てる定義の並びに解く。
    pub fn expand<S: AsRef<str>>(&self, names: &[S]) -> Expansion {
        self.expand_within(names, usize::MAX)
            .expect("見る名前の数は usize を越えない")
            .0
    }

    /// 見る名前が `limit` を越えるなら、越えさせる合成を開かずに止める。`Ok` の 2 つ目と `Err` は、それまでに見た名前の数。
    pub(crate) fn expand_within<S: AsRef<str>>(
        &self,
        names: &[S],
        limit: usize,
    ) -> Result<(Expansion, usize), usize> {
        enum Step<'a> {
            See(&'a str),
            Close(*const KeyframeEntry),
        }
        let mut found = Expansion::default();
        // 値が真なら、定義は出し終え、合成は解き終えている。偽は解いている途中の合成。
        // 名前は長さに限りが無いので、鍵は名前の全文でなく表の 1 件の在りかにする。
        let mut closed: HashMap<*const KeyframeEntry, bool> = HashMap::new();
        let mut seen = names.len();
        if seen > limit {
            return Err(0);
        }
        let mut steps: Vec<_> = names.iter().map(|name| Step::See(name.as_ref())).collect();
        while let Some(step) = steps.pop() {
            let name = match step {
                Step::See(name) => name,
                Step::Close(id) => {
                    closed.insert(id, true);
                    continue;
                }
            };
            let Some((key, entry)) = self.entries.get_key_value(name) else {
                found.missing.push(name.to_string());
                continue;
            };
            let id = std::ptr::from_ref(entry);
            match closed.get(&id) {
                Some(true) => {
                    found.repeated.push(key.clone());
                    continue;
                }
                Some(false) => continue,
                None => {}
            }
            match &entry.body {
                KeyframeBody::Unusable(_) => found.unusable.push(name.to_string()),
                KeyframeBody::Motion(def) => {
                    closed.insert(id, true);
                    found.defs.push(def.clone());
                }
                KeyframeBody::Composite(inner) => {
                    if inner.len() > limit - seen {
                        return Err(seen);
                    }
                    seen += inner.len();
                    closed.insert(id, false);
                    steps.push(Step::Close(id));
                    steps.extend(inner.iter().map(|name| Step::See(name)));
                }
            }
        }
        found.defs.reverse();
        found.missing.reverse();
        found.unusable.reverse();
        found.repeated.reverse();
        Ok((found, seen))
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
        let mut composites = Vec::new();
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
                        BraceBody::Composite(rows) => {
                            composites.push(Composite {
                                name: name.clone(),
                                head: &brace.head,
                                rows,
                            });
                            KeyframeBody::Unusable(UnusableReason::NoUsableNames)
                        }
                        BraceBody::Unusable(reason) => KeyframeBody::Unusable(reason),
                    };
                    self.entries.insert(name, KeyframeEntry { origin, body });
                    continue;
                }
            };
            faults.push((brace.head.clone(), fault));
        }
        faults.extend(self.resolve(origin, &composites));
        faults
    }

    /// 使える定義に届く合成を、使える物に直す。`composites` は使えない定義として載っていること。
    fn resolve(&mut self, origin: KeyframeOrigin, composites: &[Composite]) -> Vec<RowFault> {
        let numbers: HashMap<&str, u32> = (0..)
            .zip(composites)
            .map(|(number, composite)| (&*composite.name, number))
            .collect();
        let mut edges: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut holders = vec![Vec::new(); composites.len()];
        let mut reached = Vec::new();
        for (number, composite) in (0..).zip(composites) {
            for name in composite.rows.iter().flat_map(|(_, names)| names) {
                if let Some(&inner) = numbers.get(&**name) {
                    edges.entry(number).or_default().push(inner);
                    holders[inner as usize].push(number);
                } else if self.is_motion(name) {
                    reached.push(number);
                }
            }
        }
        let mut usable = vec![false; composites.len()];
        while let Some(number) = reached.pop() {
            if !std::mem::replace(&mut usable[number as usize], true) {
                reached.extend(&holders[number as usize]);
            }
        }

        let cycles = cycle_classes(&edges);
        let mut faults = Vec::new();
        for (number, composite) in (0..).zip(composites) {
            let mut kept: Vec<Arc<str>> = Vec::new();
            for (row, names) in &composite.rows {
                let (mut cycle, mut missing, mut unusable) = (Vec::new(), Vec::new(), Vec::new());
                for name in names {
                    let inner = numbers.get(&**name).copied();
                    if inner.is_some_and(|inner| cycles.closes(number, inner)) {
                        cycle.push(name.clone());
                        kept.push(name.as_str().into());
                    } else if self.get(name).is_none() {
                        missing.push(name.clone());
                    } else if inner.map_or_else(|| self.is_motion(name), |i| usable[i as usize]) {
                        kept.push(name.as_str().into());
                    } else {
                        unusable.push(name.clone());
                    }
                }
                let found = [
                    (!cycle.is_empty()).then_some(KeyframeFault::CompositeCycle(cycle)),
                    (!missing.is_empty()).then_some(KeyframeFault::MissingName(missing)),
                    (!unusable.is_empty()).then_some(KeyframeFault::UnusableName(unusable)),
                ];
                faults.extend(
                    found
                        .into_iter()
                        .flatten()
                        .map(|fault| (row.clone(), fault)),
                );
            }
            if usable[number as usize] {
                let body = KeyframeBody::Composite(kept);
                let entry = KeyframeEntry { origin, body };
                self.entries.insert(composite.name.clone(), entry);
            } else {
                let fault = KeyframeFault::Unusable(UnusableReason::NoUsableNames);
                faults.push((composite.head.clone(), fault));
            }
        }
        faults
    }

    fn is_motion(&self, name: &str) -> bool {
        matches!(
            self.get(name),
            Some(KeyframeEntry {
                body: KeyframeBody::Motion(_),
                ..
            })
        )
    }
}

/// 名前をまだ解いていない合成 1 つ。
struct Composite<'a> {
    name: Arc<str>,
    head: &'a Arc<KeyframeRow>,
    /// `keyframe` の行ごとの名前（書いた順）。
    rows: Vec<(Arc<KeyframeRow>, Vec<String>)>,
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
