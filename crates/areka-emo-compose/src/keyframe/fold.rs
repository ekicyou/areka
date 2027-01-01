//! キーフレームのサーフェスへの割り当てと、固有名の重なりの扱い。

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet, btree_map};
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{Element, KeyframeRow};

use super::applied::{
    CopiedFrom, KeyframeReading, OWN_SHELL, ReadBlock, ReadRow, TargetKeyframes, merge_rows,
};
use super::issue::{IssueSurfaces, KeyframeFault, KeyframeIssue, MergedKind, names_in_record};
use super::table::KeyframeTable;

/// サーフェスの中の element の行 1 つ。数え方は `PathStep::Element` と同じ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElementKey {
    pub number: u32,
    /// サーフェスの中の、同じ番号の行の何行目か（0 始まり・描かない行も数える）。
    pub nth: u32,
}

/// element 1 つの固有名と、当てる物。
#[derive(Clone, Debug, PartialEq)]
pub struct ElementKeyframes {
    pub name: Option<Arc<str>>,
    pub target: Arc<TargetKeyframes>,
}

/// アニメーションの番号ごとの、名前と当てる物。
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationKeyframes {
    pub name: Option<Arc<str>>,
    pub target: Arc<TargetKeyframes>,
}

/// サーフェス 1 つに割り当てたキーフレームと名前。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceKeyframes {
    /// サーフェス自身。
    pub own: Option<Arc<TargetKeyframes>>,
    pub elements: BTreeMap<ElementKey, ElementKeyframes>,
    pub animations: BTreeMap<u32, AnimationKeyframes>,
}

/// 名前から引いた、キーフレームの相手。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedTarget {
    Element(ElementKey),
    Animation(u32),
}

impl SurfaceKeyframes {
    /// 名前の相手。element が在ればそれだけ、無ければその名前のアニメーションを番号の小さい順に全部。
    pub fn named(&self, name: &str) -> impl Iterator<Item = NamedTarget> {
        let mut elements = self.elements.iter();
        let element = elements
            .find(|(_, element)| element.name.as_deref() == Some(name))
            .map(|(&key, _)| NamedTarget::Element(key));
        let animations = self.animations.iter().filter(move |(_, animation)| {
            element.is_none() && animation.name.as_deref() == Some(name)
        });
        let animations = animations.map(|(&number, _)| NamedTarget::Animation(number));
        element.into_iter().chain(animations)
    }
}

/// 読み込んだシェルのキーフレームの全部。`default()` は、最初から使える定義の表 1 つだけを持つ。
#[derive(Clone, Debug, PartialEq)]
pub struct ShellKeyframes {
    /// 添字は `SetId`。
    pub(super) tables: Vec<Arc<KeyframeTable>>,
    pub(super) surfaces: BTreeMap<u32, SurfaceKeyframes>,
}

impl Default for ShellKeyframes {
    fn default() -> Self {
        Self {
            tables: vec![Arc::default()],
            surfaces: BTreeMap::new(),
        }
    }
}

impl ShellKeyframes {
    /// 自前の表。
    pub fn table(&self) -> &KeyframeTable {
        &self.tables[0]
    }

    /// 書いたシェルの表。その番号のシェルが無ければ `None`。
    pub fn table_of(&self, shell: SetId) -> Option<&KeyframeTable> {
        self.tables.get(shell.0 as usize).map(|table| &**table)
    }

    /// サーフェス 1 つの分。何も書かれていなければ `None`。
    pub fn surface(&self, id: u32) -> Option<&SurfaceKeyframes> {
        self.surfaces.get(&id)
    }

    /// 何かが書かれているサーフェスの全部（番号の順）。
    pub fn surfaces(&self) -> impl Iterator<Item = (u32, &SurfaceKeyframes)> {
        self.surfaces.iter().map(|(&id, surface)| (id, surface))
    }
}

/// 面の表の畳み込みが今見ているブレス。中身は `Shell.surfaces` か `Shell.appends` の添字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BlockRef {
    Surface(usize),
    Append(usize),
}

/// 面の表の畳み込みと同じ走査の中で、読み終えた行をサーフェスへ割り当てる。
pub(crate) struct KeyframeFold<'a> {
    reading: &'a KeyframeReading,
    /// サーフェス自身の参照をまとめるのに、あと何個の定義をつないでよいか。
    left: ColumnBudget,
    /// 今のブレスが書かれていた位置と、読み終えた行。
    block: Option<(CopiedFrom, &'a ReadBlock)>,
    /// 今のブレスの `own_blocks` の添字。
    own: Option<usize>,
    /// 今のブレスの、番号ごとの element の行の数。
    block_counts: HashMap<u32, u32>,
    /// サーフェス自身の行を持つブレス。写しがいくつ在っても 1 つ。
    own_blocks: Vec<OwnBlock<'a>>,
    /// 読み終えたブレスの実体から `own_blocks` の添字を引く。
    known: HashMap<*const ReadBlock, usize>,
    surfaces: BTreeMap<u32, SurfaceState<'a>>,
}

/// 定義をつないでよい残りの数。
#[derive(Clone, Copy, Debug)]
pub(super) struct ColumnBudget {
    /// 自前の行の残り。相手が使った分は引かない。
    pub(super) own: usize,
    /// 相手の行の残り。自前が使った分も引く。
    pub(super) lent: usize,
}

/// サーフェス自身の行 1 つ。
type OwnRow = (Arc<KeyframeRow>, ReadRow);

/// サーフェス自身の行を持つブレス 1 つ。
///
/// 1 つのブレスは何千ものサーフェスの列に入るので、列ごとに全部の行を見ないで済むようにする。
struct OwnBlock<'a> {
    shell: SetId,
    rows: &'a [OwnRow],
    /// 当てる定義の在る行だけ。
    applying: Vec<&'a OwnRow>,
    /// `applying` の定義の数の合計。
    defs: usize,
    /// 変形の中心の在る行だけ。
    centered: Vec<&'a OwnRow>,
    /// 当たるサーフェスと、そのうち上限のために参照を断ったサーフェス。
    surfaces: Option<IssueSurfaces>,
    refused: Option<IssueSurfaces>,
}

impl<'a> OwnBlock<'a> {
    fn new(shell: SetId, rows: &'a [OwnRow]) -> Self {
        let applying = rows.iter().filter(|(_, row)| !row.applied.is_empty());
        let applying: Vec<_> = applying.collect();
        let centered = rows
            .iter()
            .filter(|(_, row)| row.transform_origin.is_some());
        Self {
            shell,
            rows,
            defs: applying.iter().map(|(_, row)| row.applied.len()).sum(),
            applying,
            centered: centered.collect(),
            surfaces: None,
            refused: None,
        }
    }
}

/// 割り当ての途中の、サーフェス 1 つ。
#[derive(Default)]
struct SurfaceState<'a> {
    /// 番号ごとの、今までの element の行の数。
    counts: HashMap<u32, u32>,
    /// 固有名を採った行の、書いたシェル・ファイル・行の番号。
    takers: HashMap<Arc<str>, (SetId, usize, usize)>,
    /// 固有名を採られた element の行。見出しに同じ番号が 2 度在ると、同じ行が 2 度入る。
    losers: Vec<NamedRow<'a>>,
    /// 名前の在るアニメーションの `name` の行。
    animations: Vec<NamedRow<'a>>,
    /// サーフェス自身の行を持つブレス（読んだ順の `own_blocks` の添字）。
    own: Vec<usize>,
    keyframes: SurfaceKeyframes,
}

/// 名前を書いた行。
struct NamedRow<'a> {
    shell: SetId,
    row: &'a Arc<KeyframeRow>,
    name: &'a Arc<str>,
}

impl<'a> KeyframeFold<'a> {
    pub(super) fn new(reading: &'a KeyframeReading, left: ColumnBudget) -> Self {
        Self {
            reading,
            left,
            block: None,
            own: None,
            block_counts: HashMap::new(),
            own_blocks: Vec::new(),
            known: HashMap::new(),
            surfaces: BTreeMap::new(),
        }
    }

    /// ブレス 1 つの割り当てを始める。`elements` は、そのブレスの element の行の全部。
    pub(crate) fn begin(&mut self, block: BlockRef, elements: &[Element]) {
        self.block = match block {
            BlockRef::Surface(at) => self.reading.surface(at),
            BlockRef::Append(at) => self.reading.append(at),
        };
        let with_own = self.block.filter(|(_, block)| !block.own.is_empty());
        self.own = with_own.map(|(from, block)| {
            *self.known.entry(block).or_insert_with(|| {
                self.own_blocks.push(OwnBlock::new(from.shell, &block.own));
                self.own_blocks.len() - 1
            })
        });
        self.block_counts = HashMap::new();
        for element in elements {
            *self.block_counts.entry(element.layer).or_default() += 1;
        }
    }

    /// 今のブレスの行を、サーフェス `id` へ足す。
    ///
    /// `fresh` は、その番号のアニメーションがこのサーフェスにまだ無いか。
    pub(crate) fn apply(&mut self, id: u32, fresh: impl Fn(u32) -> bool) {
        let state = self.surfaces.entry(id).or_default();
        if let Some((CopiedFrom { shell, .. }, block)) = self.block {
            for element in &block.elements {
                let row = &element.row;
                let mut name = element.name.clone();
                if let Some(wanted) = &element.name {
                    match state.takers.entry(wanted.clone()) {
                        Entry::Vacant(free) => {
                            free.insert((shell, row.file, row.line));
                        }
                        Entry::Occupied(taker) => {
                            name = None;
                            // 見出しに同じ番号が 2 度在ると、同じ行がもう 1 度来る。
                            if *taker.get() != (shell, row.file, row.line) {
                                let name = wanted;
                                state.losers.push(NamedRow { shell, row, name });
                            }
                        }
                    }
                }
                if name.is_none() && *element.target == TargetKeyframes::default() {
                    continue;
                }
                let before = state.counts.get(&element.number).copied();
                let key = ElementKey {
                    number: element.number,
                    nth: before.unwrap_or_default() + element.nth,
                };
                let target = element.target.clone();
                let element = ElementKeyframes { name, target };
                state.keyframes.elements.insert(key, element);
            }
            for (&number, animation) in &block.animations {
                let nothing =
                    animation.name.is_none() && *animation.target == TargetKeyframes::default();
                if nothing || !fresh(number) {
                    continue;
                }
                let name = animation.name.as_ref();
                state
                    .animations
                    .extend(name.map(|(name, row)| NamedRow { shell, row, name }));
                let animation = AnimationKeyframes {
                    name: name.map(|(name, _)| name.clone()),
                    target: animation.target.clone(),
                };
                state.keyframes.animations.insert(number, animation);
            }
        }
        // 見出しに同じ番号が 2 度在るブレスは続けて来る。借りたときは、写しが 2 つ並んで来る。
        if let Some(own) = self.own
            && state.own.last() != Some(&own)
        {
            state.own.push(own);
        }
        for (&number, count) in &self.block_counts {
            *state.counts.entry(number).or_default() += count;
        }
    }

    /// サーフェス自身の参照をまとめ、割り当てて分かった間違いを 1 行の同じ種類につき 1 件にする。
    pub(crate) fn into_folded(mut self) -> Folded {
        let mut merged = Merged::default();
        let mut columns: HashMap<Vec<usize>, Vec<u32>> = HashMap::new();
        for (&id, state) in &mut self.surfaces {
            let one = IssueSurfaces {
                first: id,
                count: 1,
            };
            let shared = state.animations.iter();
            let shared = shared.filter(|animation| state.takers.contains_key(animation.name));
            let losers = state.losers.iter().map(|row| (MergedKind::NameTaken, row));
            let shared = shared.map(|row| (MergedKind::NameSharedWithAnimation, row));
            for (kind, named) in losers.chain(shared) {
                let names = merged.add(named.shell, named.row, kind, one);
                names.push(named.name.clone());
            }
            let column = std::mem::take(&mut state.own);
            if !column.is_empty() {
                columns.entry(column).or_default().push(id);
            }
        }
        let mut columns: Vec<_> = columns.into_iter().collect();
        columns.sort_by_key(|(_, ids)| ids[0]);
        // 相手の行に使い切られないように、自前の行の分を全部の列で先に取る。
        let own_fits: Vec<_> = columns
            .iter()
            .map(|(column, _)| {
                let defs = self.defs_in(column, true);
                let fits = defs <= self.left.own;
                if fits {
                    self.left.own -= defs;
                    self.left.lent = self.left.lent.saturating_sub(defs);
                }
                fits
            })
            .collect();
        for ((column, ids), own_fits) in columns.into_iter().zip(own_fits) {
            let own = self.merge_column(&column, &ids, own_fits, &mut merged);
            if own == TargetKeyframes::default() {
                continue;
            }
            let own = Arc::new(own);
            for id in ids {
                let state = self.surfaces.entry(id).or_default();
                state.keyframes.own = Some(own.clone());
            }
        }
        for block in &self.own_blocks {
            let overridden = block
                .centered
                .split_last()
                .map_or(&[][..], |(_, rows)| rows);
            if let Some(surfaces) = block.surfaces {
                for (row, _) in overridden {
                    merged.add(block.shell, row, MergedKind::OriginOverridden, surfaces);
                }
            }
            if let Some(surfaces) = block.refused {
                for (row, _) in block.rows {
                    merged.add(block.shell, row, MergedKind::TooManyApplied, surfaces);
                }
            }
        }
        let surfaces = self.surfaces.into_iter();
        let surfaces = surfaces.map(|(id, state)| (id, state.keyframes));
        Folded {
            surfaces: surfaces
                .filter(|(_, keyframes)| *keyframes != SurfaceKeyframes::default())
                .collect(),
            issues: merged.into_issues(),
        }
    }

    /// ブレスの列の、自前の行か相手の行が当てる定義の数の合計。
    fn defs_in(&self, column: &[usize], own: bool) -> usize {
        let blocks = column.iter().map(|&at| &self.own_blocks[at]);
        let blocks = blocks.filter(|block| (block.shell == OWN_SHELL) == own);
        blocks.map(|block| block.defs).sum()
    }

    /// 同じブレスの列を持つサーフェス `ids` の、サーフェス自身に当てる物。
    ///
    /// `own_fits` は、自前の行の参照が残りに収まるか。
    fn merge_column(
        &mut self,
        column: &[usize],
        ids: &[u32],
        own_fits: bool,
        merged: &mut Merged<'a>,
    ) -> TargetKeyframes {
        let surfaces = IssueSurfaces {
            first: ids[0],
            count: ids.len() as u32,
        };
        let lent_defs = self.defs_in(column, false);
        let lent_fits = lent_defs <= self.left.lent;
        if lent_fits {
            self.left.lent -= lent_defs;
        }
        let fits = |shell| {
            if shell == OWN_SHELL {
                own_fits
            } else {
                lent_fits
            }
        };
        let mut transform_origin = None;
        for &at in column.iter().rev() {
            let block = &mut self.own_blocks[at];
            widen(&mut block.surfaces, surfaces);
            if !fits(block.shell) {
                widen(&mut block.refused, surfaces);
            }
            if let Some((row, read)) = block.centered.last() {
                if transform_origin.is_some() {
                    merged.add(block.shell, row, MergedKind::OriginOverridden, surfaces);
                } else {
                    transform_origin = read.transform_origin;
                }
            }
        }
        let blocks = column.iter().map(|&at| &self.own_blocks[at]);
        let rows: Vec<_> = blocks
            .filter(|block| fits(block.shell))
            .flat_map(|block| block.applying.iter().map(|row| (block.shell, *row)))
            .collect();
        let (mut target, lost) =
            merge_rows(&rows.iter().map(|(_, (_, read))| read).collect::<Vec<_>>());
        for ((shell, (row, read)), lost) in rows.into_iter().zip(lost) {
            if lost.defs.is_empty() {
                continue;
            }
            let names = merged.add(shell, row, MergedKind::AppliedTwice, surfaces);
            if names.is_empty() {
                names.extend_from_slice(&read.repeated);
            }
            names.extend(lost.defs);
        }
        target.transform_origin = transform_origin;
        target
    }
}

/// `slot` に、重ならないサーフェスを番号の小さい順に足す。
fn widen(slot: &mut Option<IssueSurfaces>, surfaces: IssueSurfaces) {
    match slot {
        Some(found) => found.count += surfaces.count,
        None => *slot = Some(surfaces),
    }
}

/// サーフェスへ広げてから分かった間違い。鍵は（書いたシェル, ファイル, 行の番号, 種類）。
#[derive(Default)]
struct Merged<'a>(BTreeMap<(SetId, usize, usize, MergedKind), MergedIssue<'a>>);

struct MergedIssue<'a> {
    row: &'a Arc<KeyframeRow>,
    /// 切る前の名前。
    names: Vec<Arc<str>>,
    surfaces: IssueSurfaces,
    /// 最後に足した `IssueSurfaces::first`。
    last: u32,
}

impl<'a> Merged<'a> {
    /// `surfaces` は番号の小さい順に足す。すぐ前と同じサーフェスは 2 度数えない。返すのは記録に載せる名前。
    fn add(
        &mut self,
        shell: SetId,
        row: &'a Arc<KeyframeRow>,
        kind: MergedKind,
        surfaces: IssueSurfaces,
    ) -> &mut Vec<Arc<str>> {
        let issue = match self.0.entry((shell, row.file, row.line, kind)) {
            btree_map::Entry::Vacant(free) => free.insert(MergedIssue {
                row,
                names: Vec::new(),
                surfaces,
                last: surfaces.first,
            }),
            btree_map::Entry::Occupied(known) => {
                let issue = known.into_mut();
                if std::mem::replace(&mut issue.last, surfaces.first) != surfaces.first {
                    issue.surfaces.count += surfaces.count;
                }
                issue
            }
        };
        &mut issue.names
    }

    fn into_issues(self) -> Vec<KeyframeIssue> {
        let issues = self.0.into_iter();
        issues
            .map(|((shell, .., kind), mut issue)| {
                // 同じ実体を先に除くと、長い名前を何度も読まずに済む。
                let mut seen = HashSet::new();
                issue.names.retain(|name| seen.insert(Arc::as_ptr(name)));
                let name = || issue.names[0].to_string();
                let fault = match kind {
                    MergedKind::AppliedTwice => {
                        KeyframeFault::AppliedTwice(names_in_record(&issue.names))
                    }
                    MergedKind::OriginOverridden => KeyframeFault::OriginOverridden,
                    MergedKind::NameTaken => KeyframeFault::NameTaken(name()),
                    MergedKind::NameSharedWithAnimation => {
                        KeyframeFault::NameSharedWithAnimation(name())
                    }
                    MergedKind::TooManyApplied => KeyframeFault::TooManyApplied,
                };
                KeyframeIssue {
                    shell,
                    row: issue.row.clone(),
                    fault,
                    surfaces: Some(issue.surfaces),
                }
            })
            .collect()
    }
}

/// 割り当てた結果（読み取りを借りない）。
pub(crate) struct Folded {
    pub(super) surfaces: BTreeMap<u32, SurfaceKeyframes>,
    /// 名前は、行を読む段の同じ種類の記録の分も含む。
    pub(super) issues: Vec<KeyframeIssue>,
}

#[cfg(test)]
#[path = "fold_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "fold_own_tests.rs"]
mod own_tests;
