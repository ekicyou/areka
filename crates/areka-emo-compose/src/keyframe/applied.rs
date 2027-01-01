//! サーフェスが参照するキーフレームの行を読み、ブレスごとに相手へまとめる。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::mem::discriminant;
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{
    Animation, AnimationRowKind, KeyframeBlock, KeyframeRow, KeyframeText, OptionWord, Shell,
};

use super::definition::{KeyframeDef, RowFault};
use super::fold::{ColumnBudget, Folded, KeyframeFold, ShellKeyframes};
use super::issue::{KeyframeFault, KeyframeIssue, names_in_record, one_per_kind};
use super::play::{PlayOptions, read_play_options, read_transform_origin};
use super::table::{KeyframeBody, KeyframeTable};
use super::values::Length;
use crate::method::is_implemented_name;

/// 自前のシェルの番号。
pub(super) const OWN_SHELL: SetId = SetId(0);

/// シェル 1 つ（借りた分も含む）の参照を定義に解くときに、見てよい名前の数の合計。
pub(super) const MAX_EXPANDED_NAMES: usize = 1 << 17;

/// シェル全部で見た名前の数。`MAX_EXPANDED_NAMES` を、それぞれの上限にする。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ExpandedNames {
    /// 使った行の分。
    accepted: usize,
    /// 断った行を断るまでの分。上限に届いたら、合成を参照する行を開かずに断る。
    refused: usize,
}

/// 参照 1 つ分。`option,shared` の定義では `options` は必ず空。
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedKeyframe {
    def: Arc<KeyframeDef>,
    options: PlayOptions,
}

impl AppliedKeyframe {
    /// `def.shared` なら `options` を捨てる。
    pub fn new(def: Arc<KeyframeDef>, options: &PlayOptions) -> Self {
        let options = if def.shared {
            PlayOptions::default()
        } else {
            options.clone()
        };
        Self { def, options }
    }

    /// 当てる定義。
    pub fn def(&self) -> &Arc<KeyframeDef> {
        &self.def
    }

    /// 当てる側に書かれた再生のオプション。
    pub fn options(&self) -> &PlayOptions {
        &self.options
    }
}

/// 相手 1 つに当てる物。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetKeyframes {
    /// 当てる順。同じ定義は 1 つだけ。
    pub applied: Vec<AppliedKeyframe>,
    /// 書かれていなければ `None`。
    pub transform_origin: Option<[Length; 2]>,
}

/// シェル 1 つの転記と、同じ文面から読んだ定義。
#[derive(Clone, Copy, Debug)]
pub struct KeyframeSource<'a> {
    pub text: &'a KeyframeText,
    pub shell: &'a Shell,
}

/// ブレスが書かれていた位置。`at` は、書いたシェルの同じ種類の並び（`surfaces` か `appends`）の添字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CopiedFrom {
    pub shell: SetId,
    pub at: usize,
}

/// 相手のシェルから写したブレスの、写した先から元への対応。
///
/// 鍵は、取り込んだ後の `Shell.surfaces`・`Shell.appends` の添字。自前のブレスと、
/// `surface<番号>.png` のために作ったブレスは載せない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CopiedBraces {
    pub surfaces: BTreeMap<usize, CopiedFrom>,
    pub appends: BTreeMap<usize, CopiedFrom>,
}

/// 面の表を組む前に済む読み取りの全部。
#[derive(Debug)]
pub struct KeyframeReading {
    /// 添字は `SetId`。0 は自前。
    tables: Vec<Arc<KeyframeTable>>,
    copied: CopiedBraces,
    /// 鍵は、書いたシェルでの位置。写しがいくつ在っても 1 つ。
    surfaces: BTreeMap<CopiedFrom, ReadBlock>,
    appends: BTreeMap<CopiedFrom, ReadBlock>,
    /// 見た名前の 2 つの合計。
    expanded: ExpandedNames,
    /// `expanded.accepted` のうち、自前の行の分。
    own_accepted: usize,
    issues: Vec<KeyframeIssue>,
}

impl KeyframeReading {
    /// 自前のシェルの全部と、相手のシェルの定義と写したブレスを読む。
    ///
    /// `sources` の添字は `SetId`。合成シェルでなければ自前の 1 つと、空の `CopiedBraces`。
    pub fn new(sources: &[KeyframeSource<'_>], copied: CopiedBraces) -> KeyframeReading {
        let lent_surfaces: BTreeSet<_> = copied.surfaces.values().copied().collect();
        let lent_appends: BTreeSet<_> = copied.appends.values().copied().collect();
        let mut tables = Vec::new();
        let (mut surfaces, mut appends) = (BTreeMap::new(), BTreeMap::new());
        let mut expanded = ExpandedNames::default();
        let mut own_accepted = 0;
        let mut issues = Vec::new();
        for (shell, KeyframeSource { text, shell: defs }) in (0..).map(SetId).zip(sources) {
            let (table, found) = KeyframeTable::read(shell, &text.braces);
            issues.extend(found);
            let is_read = |lent: &BTreeSet<_>, from| shell == OWN_SHELL || lent.contains(&from);
            let mut faults = Vec::new();
            let mut read = |block, animations: &[Animation]| {
                read_block(block, animations, &table, &mut expanded, &mut faults)
            };
            for (&at, block) in &text.surfaces {
                let from = CopiedFrom { shell, at };
                if is_read(&lent_surfaces, from) {
                    let brace = defs.surfaces.get(at);
                    let animations = brace.map_or(&[][..], |brace| &brace.animations);
                    surfaces.insert(from, read(block, animations));
                }
            }
            for (&at, block) in &text.appends {
                let from = CopiedFrom { shell, at };
                if is_read(&lent_appends, from) {
                    let brace = defs.appends.get(at);
                    let animations = brace.map_or(&[][..], |brace| &brace.animations);
                    appends.insert(from, read(block, animations));
                }
            }
            if shell == OWN_SHELL {
                own_accepted = expanded.accepted;
            }
            for (rows, fault) in [
                (&text.balloon_rows, KeyframeFault::OnBalloon),
                (&text.miscased_rows, KeyframeFault::RowNotLowercase),
            ] {
                faults.extend(rows.iter().map(|row| (row.clone(), fault.clone())));
            }
            issues.extend(faults.into_iter().map(|(row, fault)| KeyframeIssue {
                shell,
                row,
                fault,
                surfaces: None,
            }));
            tables.push(Arc::new(table));
        }
        KeyframeReading {
            tables,
            copied,
            surfaces,
            appends,
            expanded,
            own_accepted,
            issues,
        }
    }

    /// 定義の表。添字は `SetId` で、0 は自前。
    pub fn tables(&self) -> &[Arc<KeyframeTable>] {
        &self.tables
    }

    /// 取り込んだ後の `Shell.surfaces` の添字から、ブレスが書かれていた位置と読み終えた行を引く。
    pub(super) fn surface(&self, at: usize) -> Option<(CopiedFrom, &ReadBlock)> {
        written_block(&self.copied.surfaces, &self.surfaces, at)
    }

    /// 取り込んだ後の `Shell.appends` の添字から、同じく引く。
    pub(super) fn append(&self, at: usize) -> Option<(CopiedFrom, &ReadBlock)> {
        written_block(&self.copied.appends, &self.appends, at)
    }

    /// 割り当てを始める。参照と名前の行がどのブレスにも無ければ `None`。
    pub(crate) fn fold(&self) -> Option<KeyframeFold<'_>> {
        let any = !(self.surfaces.is_empty() && self.appends.is_empty());
        let left = ColumnBudget {
            own: MAX_EXPANDED_NAMES - self.own_accepted,
            lent: MAX_EXPANDED_NAMES - self.expanded.accepted,
        };
        any.then(|| KeyframeFold::new(self, left))
    }

    /// 表・割り当てた結果・記録を 1 つにまとめる。`folded` が `None` でも、定義の記録は返る。
    ///
    /// 記録は、書いたシェル、ファイル、行の番号の順に並べる。
    pub(crate) fn finish(self, folded: Option<Folded>) -> (ShellKeyframes, Vec<KeyframeIssue>) {
        let mut issues = self.issues;
        let mut surfaces = BTreeMap::new();
        if let Some(folded) = folded {
            surfaces = folded.surfaces;
            let key = |issue: &KeyframeIssue| {
                let row = &issue.row;
                (issue.shell, row.file, row.line, discriminant(&issue.fault))
            };
            let read: HashMap<_, _> = issues
                .iter()
                .enumerate()
                .map(|(at, one)| (key(one), at))
                .collect();
            for issue in folded.issues {
                match read.get(&key(&issue)) {
                    Some(&at) => issues[at].fault = issue.fault,
                    None => issues.push(issue),
                }
            }
        }
        issues.sort_by_key(|issue| (issue.shell, issue.row.file, issue.row.line));
        let tables = self.tables;
        (ShellKeyframes { tables, surfaces }, issues)
    }
}

/// 写しの対応に無いブレスは、自前の同じ添字とみなす。
fn written_block<'a>(
    copied: &BTreeMap<usize, CopiedFrom>,
    blocks: &'a BTreeMap<CopiedFrom, ReadBlock>,
    at: usize,
) -> Option<(CopiedFrom, &'a ReadBlock)> {
    let own = CopiedFrom {
        shell: OWN_SHELL,
        at,
    };
    let from = copied.get(&at).copied().unwrap_or(own);
    Some((from, blocks.get(&from)?))
}

/// ブレス 1 つの、読み終えた行。
#[derive(Debug, Default)]
pub(crate) struct ReadBlock {
    pub(super) elements: Vec<ReadElement>,
    /// サーフェス自身の行。ブレスをまたいで並ぶので、まだまとめていない。
    pub(super) own: Vec<(Arc<KeyframeRow>, ReadRow)>,
    pub(super) animations: BTreeMap<u32, ReadAnimation>,
}

/// element の行 1 つ。
#[derive(Debug)]
pub(super) struct ReadElement {
    pub(super) number: u32,
    /// ブレスの中の、同じ番号の画像の行の何行目か。
    pub(super) nth: u32,
    pub(super) row: Arc<KeyframeRow>,
    pub(super) name: Option<Arc<str>>,
    pub(super) target: Arc<TargetKeyframes>,
}

/// ブレスの中のアニメーション 1 つ。
#[derive(Debug, Default)]
pub(super) struct ReadAnimation {
    /// 名前と、それを書いた行。
    pub(super) name: Option<(Arc<str>, Arc<KeyframeRow>)>,
    pub(super) target: Arc<TargetKeyframes>,
}

/// ブレス 1 つの行を全部読む。`animations` は、同じブレスから読んだ定義。
fn read_block(
    block: &KeyframeBlock,
    animations: &[Animation],
    table: &KeyframeTable,
    expanded: &mut ExpandedNames,
    faults: &mut Vec<RowFault>,
) -> ReadBlock {
    let mut found = ReadBlock::default();
    for element in &block.elements {
        if !is_implemented_name(&element.method) {
            continue;
        }
        if element.in_coordinates {
            faults.push((element.row.clone(), KeyframeFault::OptionInCoordinates));
        }
        let mut read = [read_row(&element.words, true, table, expanded)];
        let target = merge_read(&mut read);
        let [(row, reasons)] = read;
        faults.extend(on_row(&element.row, reasons));
        found.elements.push(ReadElement {
            number: element.number,
            nth: element.nth,
            row: element.row.clone(),
            name: row.name,
            target,
        });
    }
    for (words, written) in &block.own {
        let mut read = [read_row(words, false, table, expanded)];
        // どのサーフェスにも割り当たらないブレスでも、行の中の重なりは記録する。
        merge_read(&mut read);
        let [(row, reasons)] = read;
        faults.extend(on_row(written, reasons));
        found.own.push((written.clone(), row));
    }

    let drawn = animations.iter().filter(|one| !one.patterns.is_empty());
    let drawn: HashSet<u32> = drawn.map(|one| one.id).collect();
    let mut rows: BTreeMap<u32, (Vec<_>, Vec<_>)> = BTreeMap::new();
    for line in &block.animations {
        let known = drawn.contains(&line.animation);
        match &line.kind {
            AnimationRowKind::Name(name) if known && !name.is_empty() => {
                let animation = found.animations.entry(line.animation).or_default();
                animation.name = Some((name.as_str().into(), line.row.clone()));
            }
            AnimationRowKind::Name(_) => {}
            AnimationRowKind::Keyframe(words) if known => {
                let (written, read) = rows.entry(line.animation).or_default();
                written.push(&line.row);
                read.push(read_row(words, false, table, expanded));
            }
            AnimationRowKind::Keyframe(_) => {
                faults.push((line.row.clone(), KeyframeFault::NoPattern));
            }
        }
    }
    for (number, (written, mut read)) in rows {
        found.animations.entry(number).or_default().target = merge_read(&mut read);
        for (row, (_, reasons)) in written.into_iter().zip(read) {
            faults.extend(on_row(row, reasons));
        }
    }
    found
}

fn on_row(row: &Arc<KeyframeRow>, faults: Vec<KeyframeFault>) -> impl Iterator<Item = RowFault> {
    faults.into_iter().map(|fault| (row.clone(), fault))
}

/// 同じ相手の行をまとめ、負けた物をそれぞれの行の間違いに足す。
fn merge_read(read: &mut [(ReadRow, Vec<KeyframeFault>)]) -> Arc<TargetKeyframes> {
    let rows: Vec<_> = read.iter().map(|(row, _)| row).collect();
    let (target, lost) = merge_rows(&rows);
    for ((row, faults), lost) in read.iter_mut().zip(lost) {
        if !lost.defs.is_empty() {
            let names = [&row.repeated[..], &lost.defs].concat();
            let fault = KeyframeFault::AppliedTwice(names_in_record(&names));
            let mut known = faults.iter_mut();
            match known.find(|fault| matches!(fault, KeyframeFault::AppliedTwice(_))) {
                Some(known) => *known = fault,
                None => faults.push(fault),
            }
        }
        faults.extend(lost.origin.then_some(KeyframeFault::OriginOverridden));
    }
    Arc::new(target)
}

/// 行 1 つの、後に負けて使わなかった物。
#[derive(Debug, Default, PartialEq)]
pub(super) struct LostInRow {
    /// 定義の名前（書いた順。同じ名前が何度も入ることがある）。
    pub(super) defs: Vec<Arc<str>>,
    pub(super) origin: bool,
}

/// 同じ相手の行を書いた順につなぎ、同じ定義と変形の中心は後の物を残す。負けた物は行ごとに返す。
pub(super) fn merge_rows(rows: &[&ReadRow]) -> (TargetKeyframes, Vec<LostInRow>) {
    let mut target = TargetKeyframes::default();
    let mut lost: Vec<_> = rows.iter().map(|_| LostInRow::default()).collect();
    let mut seen = HashSet::new();
    for (row, lost) in rows.iter().zip(&mut lost).rev() {
        for applied in row.applied.iter().rev() {
            let def = applied.def();
            // 1 つの読み取りの中では、シェルと名前が同じ定義は 1 つの実体を分け合う。
            if seen.insert(Arc::as_ptr(def)) {
                target.applied.push(applied.clone());
            } else {
                lost.defs.push(def.name.clone());
            }
        }
        lost.defs.reverse();
        if target.transform_origin.is_none() {
            target.transform_origin = row.transform_origin;
        } else {
            lost.origin = row.transform_origin.is_some();
        }
    }
    target.applied.reverse();
    (target, lost)
}

/// 参照の行 1 つの中身。
#[derive(Debug, Default, PartialEq)]
pub(super) struct ReadRow {
    /// 固有名。element の行だけが持つ。
    pub(super) name: Option<Arc<str>>,
    /// 全部の組を書いた順につないだ物。違う組の同じ定義は、まだ 1 つにしていない。
    pub(super) applied: Vec<AppliedKeyframe>,
    /// 組か合成の中で後にも出てきた名前。行の `AppliedTwice` に、切る前の名前で足すために持つ。
    pub(super) repeated: Vec<Arc<str>>,
    pub(super) transform_origin: Option<[Length; 2]>,
}

/// 参照の行 1 つを読む。間違いは、行を付けずに理由だけを返す。
///
/// `takes_name` は `--name` を受ける element の行か。`expanded` は、
/// 今までに読んだ全部の行で見た名前の数。
fn read_row(
    words: &[OptionWord],
    takes_name: bool,
    table: &KeyframeTable,
    expanded: &mut ExpandedNames,
) -> (ReadRow, Vec<KeyframeFault>) {
    let mut row = ReadRow::default();
    let mut faults = Vec::new();
    let mut extra = false;
    let mut in_group = false;
    for (at, word) in words.iter().enumerate() {
        let written = || vec![word.name.clone()];
        let repeated = || {
            let mut later = words[at + 1..].iter();
            later.any(|later| later.name.eq_ignore_ascii_case(&word.name))
        };
        match word.name.to_ascii_lowercase().as_str() {
            "--keyframe" => in_group = true,
            "--name" if takes_name => {
                if repeated() {
                    faults.push(KeyframeFault::RepeatedOption(written()));
                    continue;
                }
                match word.values.first().map_or("", String::as_str) {
                    "" => faults.push(KeyframeFault::EmptyElementName),
                    "balloon" => faults.push(KeyframeFault::ReservedName),
                    name => {
                        row.name = Some(name.into());
                        extra |= word.values.len() > 1;
                    }
                }
            }
            "--transform-origin" => {
                if repeated() {
                    faults.push(KeyframeFault::RepeatedOption(written()));
                    continue;
                }
                match read_transform_origin(&word.values) {
                    Err(_) => faults.push(KeyframeFault::OptionUnreadable(written())),
                    Ok(origin) => {
                        row.transform_origin = Some(origin);
                        extra |= word.values.len() > 2;
                    }
                }
            }
            "--time" | "--rate" | "--delay" | "--iteration-count" | "--iteration-delay"
            | "--fill-mode" => {
                if !in_group {
                    faults.push(KeyframeFault::OptionBeforeKeyframe(written()));
                }
            }
            "--easing" | "--composition" | "--option" | "--target" => {
                faults.push(KeyframeFault::OptionNotOverridable(written()));
            }
            _ => faults.push(KeyframeFault::UnknownOption(written())),
        }
    }

    let is_keyframe = |word: &OptionWord| word.name.eq_ignore_ascii_case("--keyframe");
    let (mut empty_field, mut nameless) = (false, false);
    let mut groups = Vec::new();
    for group in words.chunk_by(|_, next| !is_keyframe(next)) {
        if !is_keyframe(&group[0]) {
            continue;
        }
        let mut names = group[0].values.clone();
        names.retain(|name| !name.is_empty());
        empty_field |= names.len() < group[0].values.len();
        if names.is_empty() {
            nameless = true;
            continue;
        }
        let (options, found) = read_play_options(group);
        for fault in found {
            match fault {
                KeyframeFault::ExtraFields => extra = true,
                fault => faults.push(fault),
            }
        }
        groups.push((names, options));
    }
    faults.extend(empty_field.then_some(KeyframeFault::EmptyNameField));
    faults.extend(nameless.then_some(KeyframeFault::NamelessKeyframe));
    faults.extend(extra.then_some(KeyframeFault::ExtraFields));
    match expand_groups(&groups, table, expanded, &mut row) {
        Some(found) => faults.extend(found),
        None => faults.push(KeyframeFault::TooManyApplied),
    }
    (row, one_per_kind(faults))
}

/// 組の名前を定義に解いて `row` に入れる。`None` は上限のために断った行で、`row` は変えない。
fn expand_groups(
    groups: &[(Vec<String>, PlayOptions)],
    table: &KeyframeTable,
    expanded: &mut ExpandedNames,
    row: &mut ReadRow,
) -> Option<Vec<KeyframeFault>> {
    let is_composite = |name: &String| {
        let entry = table.get(name);
        entry.is_some_and(|entry| matches!(entry.body, KeyframeBody::Composite(_)))
    };
    if expanded.refused >= MAX_EXPANDED_NAMES
        && groups.iter().flat_map(|(names, _)| names).any(is_composite)
    {
        return None;
    }
    let mut used = expanded.accepted;
    let mut applied = Vec::new();
    let (mut missing, mut unusable, mut repeated) = (Vec::new(), Vec::new(), Vec::new());
    let mut shared = Vec::new();
    for (names, options) in groups {
        let (found, seen) = match table.expand_within(names, MAX_EXPANDED_NAMES - used) {
            Ok(found) => found,
            Err(seen) => {
                expanded.refused += used - expanded.accepted + seen;
                return None;
            }
        };
        used += seen;
        missing.extend(found.missing);
        unusable.extend(found.unusable);
        repeated.extend(found.repeated);
        if *options != PlayOptions::default() {
            let names = found.defs.iter().filter(|def| def.shared);
            shared.extend(names.map(|def| def.name.clone()));
        }
        let defs = found.defs.into_iter();
        applied.extend(defs.map(|def| AppliedKeyframe::new(def, options)));
    }
    expanded.accepted = used;
    let faults = [
        (
            names_in_record(&missing),
            KeyframeFault::MissingName as fn(_) -> _,
        ),
        (names_in_record(&unusable), KeyframeFault::UnusableName),
        (names_in_record(&repeated), KeyframeFault::AppliedTwice),
        (names_in_record(&shared), KeyframeFault::SharedPlayOptions),
    ]
    .into_iter()
    .filter(|(names, _)| !names.is_empty())
    .map(|(names, fault)| fault(names))
    .collect();
    row.applied = applied;
    row.repeated = repeated;
    Some(faults)
}

#[cfg(test)]
#[path = "applied_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "lent_tests.rs"]
mod lent_tests;
