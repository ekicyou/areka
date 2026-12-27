//! 借りたサーフェスの上書き。`シェル:番号` の見出しを、写した番号へ書き換える。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use areka_emo_compose::fold::expand_targets;
use areka_emo_compose::{ElementKind, element_kind};
use areka_parsers::shell::{
    Animation, AppendTarget, BoxDefinition, BoxSurfaceLines, DefRef, Element, LenderId, LenderName,
    LentTargets, LentText, PatternWord, Shell, pattern_word,
};

use super::copy::brace_of;
use super::log::{SELF_REFERENCE, written};
use super::picture::lent_fields;
use super::{Borrowed, Side, Traced, TracedLender};
use crate::shell_locator::LocateMiss;

/// 見出しに書かれた相手の名前の指す先。
pub(crate) enum OverrideTo {
    /// 見出しを書いたシェルが直に借りた、同じ相手の借り口の全部（`Traced.lenders` の添字）。使えない相手も並ぶ。
    Lent(Vec<usize>),
    /// 見出しを書いたシェル自身。
    Own,
    NotBorrowed,
    NotFound(LocateMiss),
}

/// 当てられなかった上書き 1 件。
pub(crate) struct OverrideNote {
    /// 見出しを書いた相手（`Traced.shells` の添字）。合成シェル自身なら `None`。
    pub(super) writer: Option<usize>,
    pub(super) heading: String,
    pub(super) name: LenderName,
    pub(super) kind: NoteKind,
}

#[derive(Debug)]
pub(super) enum NoteKind {
    Refused {
        text: String,
        reason: &'static str,
    },
    NotFound(LocateMiss),
    /// 相手に無い番号。
    Missing(BTreeSet<u32>),
    /// 相手には在るが、見出しを書いたシェルが使っていない番号。
    Unused(BTreeSet<u32>),
    /// 置き換える `surface` の見出しより前に書いたので、当たらない `surface.append` の番号。
    Early(BTreeSet<u32>),
    /// 先に在るアニメーションと番号が重なって捨てた行。
    Duplicate {
        surfaces: BTreeSet<u32>,
        animations: BTreeSet<u32>,
    },
}

/// 見出しを書き換えた結果。
#[derive(Default)]
pub(super) struct Overrides {
    /// 相手のブレスと画像を捨てて置き換える番号。
    pub replaced: BTreeSet<u32>,
    pub notes: Vec<OverrideNote>,
    /// 書き換える前の見出し（鍵は [`brace_key`]）。
    headings: HashMap<(bool, usize), String>,
}

/// 見出し 1 つと、その指すサーフェス。
struct Aim {
    brace: (bool, usize),
    heading: String,
    /// （借り口, 相手での番号）。使っていない番号も入る。
    hits: Vec<(LenderId, u32)>,
}

/// 相手が書いた上書きの行 1 つ（ブレスか、お座り位置）。
#[derive(Clone, Copy)]
pub(super) struct LentRow {
    /// 書いた相手の、上書きの行の持ち主の借り口。
    pub writer: LenderId,
    /// `Traced.shells` の添字。
    pub shell: usize,
    pub def: DefRef,
}

/// 借りたサーフェス 1 つに、それを借りた相手が書いた上書き。
#[derive(Default)]
pub(super) struct LentRows {
    /// 借りられた側のブレスと画像を捨てて置き換えるか。
    pub replaces: bool,
    pub rows: Vec<LentRow>,
}

/// 相手が書いた上書きの全部。
#[derive(Default)]
pub(super) struct LentWritten {
    /// 鍵は（借り口, 相手での番号）。
    pub rows: BTreeMap<(LenderId, u32), LentRows>,
    /// 行の持ち主。`Traced.lenders` の後ろに、この順に足す。
    pub owners: Vec<TracedLender>,
    pub notes: Vec<OverrideNote>,
}

/// 借りたサーフェスに書いた自前の行。
#[derive(Default)]
pub(super) struct OwnRows {
    /// `element0` を書いた番号。
    pub drawn: BTreeSet<u32>,
    /// 自前のアニメーション（番号, アニメーションの番号）。先に在るものと重なって捨てられる行は入らない。
    pub animations: BTreeSet<(u32, u32)>,
}

pub(super) fn brace_key(brace: DefRef) -> Option<(bool, usize)> {
    match brace {
        DefRef::Surface(at) => Some((true, at)),
        DefRef::Append(at) => Some((false, at)),
        _ => None,
    }
}

fn targets_of(shell: &Shell, brace: DefRef) -> Option<&[AppendTarget]> {
    match brace {
        DefRef::Surface(at) => Some(&shell.surfaces[at].targets),
        DefRef::Append(at) => Some(&shell.appends[at].targets),
        _ => None,
    }
}

fn targets_mut(shell: &mut Shell, brace: DefRef) -> Option<&mut Vec<AppendTarget>> {
    match brace {
        DefRef::Surface(at) => Some(&mut shell.surfaces[at].targets),
        DefRef::Append(at) => Some(&mut shell.appends[at].targets),
        _ => None,
    }
}

/// 見出し 1 つの、指す先ごとの（書かれた名前, 番号の並び）。
type Aimed<'a> = BTreeMap<&'a [usize], (&'a LenderName, Vec<AppendTarget>)>;

/// 見出し `row` の項目を、指す借り口の組ごとに分ける。除外は組の中だけに効く。
fn aimed<'a>(row: &'a LentTargets, borrower: &Side, traced: &'a Traced) -> Aimed<'a> {
    let mut aimed = Aimed::new();
    for (name, target) in &row.targets {
        let to = traced.overrides.get(&(borrower.clone(), name.clone()));
        if let Some(OverrideTo::Lent(ats)) = to {
            let items = &mut aimed.entry(ats).or_insert((name, Vec::new())).1;
            items.push(target.clone());
        }
    }
    aimed
}

/// シェル 1 つが、相手のサーフェス 1 つに書いた行。
#[derive(Default)]
pub(super) struct Written {
    /// 相手のブレスと画像を捨てて置き換えるか。
    pub replaces: bool,
    /// 効く行（書いた順）。
    pub defs: Vec<DefRef>,
}

/// （相手のフォルダの字, 相手での番号）→ 書いた行。相手に無い番号も入る。
pub(super) type WrittenOn = BTreeMap<(String, u32), Written>;

/// `shell`・`lent` が書いた上書きの全部。`folder_of` は見出しの名前の指すフォルダの字。
pub(super) fn written_on(
    shell: &Shell,
    lent: &LentText,
    folder_of: impl Fn(&LenderName) -> Option<String>,
) -> WrittenOn {
    let mut hits: HashMap<(bool, usize), Vec<(String, u32)>> = HashMap::new();
    for row in &lent.overrides {
        let Some(brace) = brace_key(row.brace) else {
            continue;
        };
        let mut items: BTreeMap<String, Vec<AppendTarget>> = BTreeMap::new();
        for (name, target) in &row.targets {
            if let Some(folder) = folder_of(name) {
                items.entry(folder).or_default().push(target.clone());
            }
        }
        for (folder, items) in items {
            let ids = expand_targets(&items).into_iter();
            let hits = hits.entry(brace).or_default();
            hits.extend(ids.map(|id| (folder.clone(), id)));
        }
    }
    let mut out = WrittenOn::new();
    for &def in &shell.definitions {
        let hits = brace_key(brace_of(def)).and_then(|brace| hits.get(&brace));
        for hit in hits.into_iter().flatten() {
            let written = out.entry(hit.clone()).or_default();
            // 置き換える番号は、`surface` の見出しが来るまで在らないので、前の追記は当たらない。
            if matches!(def, DefRef::Surface(_)) && !written.replaces {
                written.replaces = true;
                written.defs.clear();
            }
            written.defs.push(def);
        }
    }
    out
}

/// `borrower` の側で読む `shell`・`lent` の、相手を指す見出しの指すサーフェスを、書いた順に並べる。
///
/// 除外は相手ごとに分けて引く。当てられない分は `notes` へ足す（`writer` は [`OverrideNote`] の欄）。
fn aims(
    (writer, borrower): (Option<usize>, &Side),
    shell: &Shell,
    lent: &LentText,
    traced: &Traced,
    notes: &mut Vec<OverrideNote>,
) -> Vec<Aim> {
    let mut out = Vec::new();
    let mut unfound: BTreeSet<String> = BTreeSet::new();
    for row in &lent.overrides {
        let Some((brace, targets)) = brace_key(row.brace).zip(targets_of(shell, row.brace)) else {
            continue;
        };
        let heading = heading(brace.0, targets, &row.targets);
        let mut note = |name: &LenderName, kind| {
            notes.push(OverrideNote {
                writer,
                heading: heading.clone(),
                name: name.clone(),
                kind,
            });
        };
        let mut unaimed: BTreeMap<&LenderName, (&OverrideTo, Vec<String>)> = BTreeMap::new();
        for (name, target) in &row.targets {
            match traced.overrides.get(&(borrower.clone(), name.clone())) {
                Some(OverrideTo::Lent(_)) | None => {}
                Some(to) => {
                    let items = &mut unaimed.entry(name).or_insert((to, Vec::new())).1;
                    items.push(lent_item(name, target));
                }
            }
        }

        let mut hits = Vec::new();
        for (ats, (name, items)) in aimed(row, borrower, traced) {
            let found = ats.iter().filter_map(|&at| {
                let borrowed = traced.lenders[at].found.as_ref().ok()?;
                Some((LenderId(at as u32 + 1), borrowed))
            });
            let found: Vec<_> = found.collect();
            let Some((_, first)) = found.first() else {
                continue;
            };
            let uses = &traced.shells[first.shell].uses;
            let (mut missing, mut unused) = (BTreeSet::new(), BTreeSet::new());
            for id in expand_targets(&items) {
                if !uses.contains_key(&id) {
                    missing.insert(id);
                    continue;
                }
                if found.iter().all(|(_, b)| !b.used.contains(&id)) {
                    unused.insert(id);
                }
                hits.extend(found.iter().map(|&(lender, _)| (lender, id)));
            }
            for (ids, kind) in [
                (missing, NoteKind::Missing as fn(_) -> _),
                (unused, NoteKind::Unused),
            ] {
                if !ids.is_empty() {
                    note(name, kind(ids));
                }
            }
        }
        for (name, (to, items)) in unaimed {
            let refused = |reason| NoteKind::Refused {
                text: items.join(","),
                reason,
            };
            let kind = match to {
                OverrideTo::Lent(_) => continue,
                OverrideTo::Own => refused(SELF_REFERENCE),
                OverrideTo::NotBorrowed => refused(match writer {
                    None => "見出しの相手を、見出しを書いたシェルが直に借りていない",
                    Some(_) => {
                        "見出しの相手を、見出しを書いたシェルが、取り込んだ側で直に借りていない"
                    }
                }),
                OverrideTo::NotFound(miss) => {
                    if !unfound.insert(written(name).to_lowercase()) {
                        continue;
                    }
                    NoteKind::NotFound(miss.clone())
                }
            };
            note(name, kind);
        }
        out.push(Aim {
            brace,
            heading,
            hits,
        });
    }
    out
}

/// ブレス 1 つの `element` とコマが指すサーフェスの番号と、別のシェルを指す `element` の欄。
pub(super) fn lines_in(shell: &Shell, brace: (bool, usize)) -> (Vec<u32>, Vec<String>) {
    let (elements, animations) = match brace {
        (true, at) => (&shell.surfaces[at].elements, &shell.surfaces[at].animations),
        (false, at) => (&shell.appends[at].elements, &shell.appends[at].animations),
    };
    let nested = elements.iter().filter_map(|e| match element_kind(&e.path) {
        ElementKind::Surface(id) => Some(id),
        _ => None,
    });
    let patterns = animations.iter().flat_map(|a| &a.patterns);
    let drawn = patterns
        .filter(|p| pattern_word(p.method.as_str()) == PatternWord::Draw)
        .filter_map(|p| u32::try_from(p.surface_id).ok());
    (nested.chain(drawn).collect(), lent_fields(elements))
}

/// 借りた相手が、その相手の直に借りたサーフェスへ書いた上書きを集める。
///
/// 上書きを書いた相手ごとに、行の持ち主を 1 つ作る。相手を借りた借り口を持ち主にすると、相手への合成シェルの
/// 上書きと、借りたシェルの着せ替えの既定が、別の借り口から見たときにも出てしまう。
///
/// `written` は書いたシェルのフォルダの字ごとの上書き、`owned` は書いた側ごとの、行の使う自分のサーフェス。
pub(super) fn lent_rows(
    traced: &Traced,
    written: &BTreeMap<String, Rc<WrittenOn>>,
    mut owned: BTreeMap<Side, BTreeSet<u32>>,
) -> LentWritten {
    let mut out = LentWritten::default();
    for (side, &at) in &traced.borrowing {
        // 合成シェルを相手が借り返すと、直に借りた写しを共有する。その上書きは自前の行として当てる。
        if *side == (traced.own.clone(), 0) {
            continue;
        }
        let Ok(borrowed) = &traced.lenders[at].found else {
            continue;
        };
        let read = &traced.shells[borrowed.shell];
        let owner = LenderId((traced.lenders.len() + out.owners.len()) as u32 + 1);
        let writer = (Some(borrowed.shell), side);
        aims(writer, &read.shell, &read.lent, traced, &mut out.notes);
        let Some(written) = written.get(&side.0) else {
            continue;
        };
        let mut hit = false;
        for (k, lender) in traced.lenders.iter().enumerate() {
            let Ok(theirs) = &lender.found else {
                continue;
            };
            if lender.borrower != *side {
                continue;
            }
            for &id in &theirs.used {
                let Some(written) = written.get(&(theirs.located.key.clone(), id)) else {
                    continue;
                };
                hit = true;
                let rows = written.defs.iter().map(|&def| LentRow {
                    writer: owner,
                    shell: borrowed.shell,
                    def,
                });
                let rows = LentRows {
                    replaces: written.replaces,
                    rows: rows.collect(),
                };
                out.rows.insert((LenderId(k as u32 + 1), id), rows);
            }
        }
        if hit {
            out.owners.push(TracedLender {
                borrower: side.clone(),
                name: traced.lenders[at].name.clone(),
                side: side.1,
                direct: false,
                found: Ok(Borrowed {
                    located: borrowed.located.clone(),
                    shell: borrowed.shell,
                    used: owned.remove(side).unwrap_or_default(),
                    missing: BTreeSet::new(),
                }),
            });
        }
    }
    out
}

impl Overrides {
    /// 合成シェルの相手を指す見出しを、`numbers` の番号だけの見出しへ書き換える。
    ///
    /// 自前の番号も広げるのは、自前の除外が割り当てた番号に届かないようにするため。
    pub fn write(
        shell: &mut Shell,
        lent: &LentText,
        traced: &Traced,
        numbers: &BTreeMap<(LenderId, u32), u32>,
    ) -> Self {
        let mut out = Self::default();
        let borrower = (traced.own.clone(), 0);
        let aims = aims((None, &borrower), shell, lent, traced, &mut out.notes);
        for aim in aims {
            let (replaces, at) = aim.brace;
            let targets = match replaces {
                true => &mut shell.surfaces[at].targets,
                false => &mut shell.appends[at].targets,
            };
            let own = expand_targets(targets);
            let copies: Vec<u32> = (aim.hits.iter())
                .filter_map(|hit| numbers.get(hit).copied())
                .collect();
            if replaces {
                out.replaced.extend(&copies);
            }
            let ids = own.into_iter().chain(copies);
            *targets = ids.map(AppendTarget::Single).collect();
            out.headings.insert(aim.brace, aim.heading);
        }
        out
    }

    /// 書かれたままの見出し。`targets` は書き換えた後の番号。
    pub fn heading_of(&self, brace: (bool, usize), targets: &[AppendTarget]) -> String {
        let written = self.headings.get(&brace).cloned();
        written.unwrap_or_else(|| heading(brace.0, targets, &[]))
    }

    /// 上限で断った番号を、書き換えた見出しから除く（残すと、在らない番号への追記として記録される）。
    pub fn forget(&self, shell: &mut Shell, lent: &LentText, refused: &BTreeSet<u32>) {
        if refused.is_empty() {
            return;
        }
        for row in &lent.overrides {
            if let Some(targets) = targets_mut(shell, row.brace) {
                targets.retain(|t| !matches!(t, AppendTarget::Single(id) if refused.contains(id)));
            }
        }
    }

    /// 自前の定義だけの `shell` を書いた順に見て、借りたサーフェスに書いた行を集める。
    /// 割り当てた番号を直に書いた見出しの行も入る。`animations_of` は、相手がその番号に書いたアニメーション。
    pub fn own_rows(
        &mut self,
        shell: &Shell,
        traced: &Traced,
        numbers: &BTreeMap<(LenderId, u32), u32>,
        animations_of: impl Fn(LenderId, u32) -> BTreeSet<u32>,
    ) -> OwnRows {
        let origins: BTreeMap<u32, (LenderId, u32)> = numbers
            .iter()
            .map(|(&from, &number)| (number, from))
            .collect();
        let mut rows = OwnRows::default();
        let mut present: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for &def in &shell.definitions {
            let (targets, elements, animations): (_, &[Element], &[Animation]) = match def {
                DefRef::Surface(at) => {
                    let s = &shell.surfaces[at];
                    (&s.targets, &s.elements, &s.animations)
                }
                DefRef::Append(at) => {
                    let a = &shell.appends[at];
                    (&a.targets, &a.elements, &a.animations)
                }
                _ => continue,
            };
            let drawn = elements.iter().any(|e| e.layer == 0);
            let mut early: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
            let mut twice: BTreeMap<usize, (BTreeSet<u32>, BTreeSet<u32>)> = BTreeMap::new();
            for number in expand_targets(targets) {
                let Some(&(lender, id)) = origins.get(&number) else {
                    continue;
                };
                let Ok(borrowed) = &traced.lenders[lender.0 as usize - 1].found else {
                    continue;
                };
                let present = if self.replaced.contains(&number) {
                    // 置き換える番号は、`surface` の見出しが来るまで在らない。
                    if matches!(def, DefRef::Surface(_)) {
                        present.entry(number).or_default()
                    } else if let Some(present) = present.get_mut(&number) {
                        present
                    } else {
                        early.entry(borrowed.shell).or_default().insert(id);
                        continue;
                    }
                } else {
                    let theirs = || animations_of(lender, id);
                    present.entry(number).or_insert_with(theirs)
                };
                if drawn {
                    rows.drawn.insert(number);
                }
                for animation in animations {
                    if present.insert(animation.id) {
                        rows.animations.insert((number, animation.id));
                    } else {
                        let twice = twice.entry(borrowed.shell).or_default();
                        twice.0.insert(id);
                        twice.1.insert(animation.id);
                    }
                }
            }
            let early = early
                .into_iter()
                .map(|(at, ids)| (at, NoteKind::Early(ids)));
            let twice = twice.into_iter().map(|(at, (surfaces, animations))| {
                let kind = NoteKind::Duplicate {
                    surfaces,
                    animations,
                };
                (at, kind)
            });
            for (at, kind) in early.chain(twice) {
                let key = brace_key(def).unwrap_or_default();
                let heading = self.heading_of(key, targets);
                let of_shell = |found: &Borrowed| found.shell == at;
                let mut lenders = traced.lenders.iter();
                let Some(lender) = lenders.find(|l| l.found.as_ref().is_ok_and(of_shell)) else {
                    continue;
                };
                self.notes.push(OverrideNote {
                    writer: None,
                    heading,
                    name: lender.name.clone(),
                    kind,
                });
            }
        }
        rows
    }
}

fn number_item(target: &AppendTarget) -> String {
    match target {
        AppendTarget::Single(id) => id.to_string(),
        AppendTarget::Range { start, end } => format!("{start}-{end}"),
        AppendTarget::Exclude(id) => format!("!{id}"),
        AppendTarget::ExcludeRange { start, end } => format!("!{start}-{end}"),
        other => format!("{other:?}"),
    }
}

fn lent_item(name: &LenderName, target: &AppendTarget) -> String {
    format!("{}:{}", written(name), number_item(target))
}

/// 見出しの字。自前の番号を先に並べる。
fn heading(replaces: bool, own: &[AppendTarget], lent: &[(LenderName, AppendTarget)]) -> String {
    let word = if replaces {
        "surface"
    } else {
        "surface.append"
    };
    let mut items: Vec<String> = own.iter().map(number_item).collect();
    if items.is_empty() {
        items.push(String::new());
    }
    items.extend(lent.iter().map(|(name, target)| lent_item(name, target)));
    format!("{word}{}", items.join(","))
}

/// 箱の並びの見出しを、取り込んだ `shell` の番号へ合わせる。`own` は自前の `surfaces`・`appends` の数。
///
/// 先頭に、写したサーフェスを箱の無いブレスとして置く。無いと、そこへの `surface.append` の箱が捨てられる。
pub(crate) fn aim_boxes(boxes: &mut Vec<BoxDefinition>, shell: &Shell, own: (usize, usize)) {
    let mut surfaces = shell.surfaces[..own.0].iter().map(|s| &s.targets);
    let mut appends = shell.appends[..own.1].iter().map(|a| &a.targets);
    for definition in boxes.iter_mut() {
        let (lines, targets) = match definition {
            BoxDefinition::Surface(lines) => (lines, surfaces.next()),
            BoxDefinition::Append(lines) => (lines, appends.next()),
            _ => continue,
        };
        if let Some(targets) = targets {
            lines.targets.clone_from(targets);
        }
    }
    let copied = shell.surfaces[own.0..].iter().flat_map(|s| &s.targets);
    let copied = BoxSurfaceLines {
        targets: copied.cloned().collect(),
        elements: Vec::new(),
    };
    boxes.insert(0, BoxDefinition::Surface(copied));
}

#[cfg(test)]
#[path = "shell_weave_override_tests.rs"]
mod tests;
