//! キーフレームのサーフェスへの割り当てと、固有名の重なりの扱い。

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{Element, KeyframeRow};

use super::applied::{KeyframeReading, TargetKeyframes};
use super::issue::MergedKind;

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

/// 面の表の畳み込みが今見ているブレス。中身は `Shell.surfaces` か `Shell.appends` の添字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BlockRef {
    Surface(usize),
    Append(usize),
}

/// 面の表の畳み込みと同じ走査の中で、読み終えた行をサーフェスへ割り当てる。
pub(crate) struct KeyframeFold<'a> {
    reading: &'a KeyframeReading,
    block: Option<BlockRef>,
    /// 今のブレスの、番号ごとの element の行の数。
    block_counts: HashMap<u32, u32>,
    surfaces: BTreeMap<u32, SurfaceState>,
    /// 鍵は（書いたシェル, 行の番号, 間違いの種類）。
    merged: BTreeMap<(SetId, usize, MergedKind), MergedIssue>,
}

/// 割り当ての途中の、サーフェス 1 つ。
#[derive(Default)]
struct SurfaceState {
    /// 番号ごとの、今までの element の行の数。
    counts: HashMap<u32, u32>,
    /// 固有名を採った行の、書いたシェルと行の番号。
    takers: HashMap<Arc<str>, (SetId, usize)>,
    keyframes: SurfaceKeyframes,
}

/// サーフェスへ広げてから分かった、行 1 つの同じ種類の間違い。
struct MergedIssue {
    row: Arc<KeyframeRow>,
    names: Vec<Arc<str>>,
    surfaces: BTreeSet<u32>,
}

impl<'a> KeyframeFold<'a> {
    pub(super) fn new(reading: &'a KeyframeReading) -> Self {
        Self {
            reading,
            block: None,
            block_counts: HashMap::new(),
            surfaces: BTreeMap::new(),
            merged: BTreeMap::new(),
        }
    }

    /// ブレス 1 つの割り当てを始める。`elements` は、そのブレスの element の行の全部。
    pub(crate) fn begin(&mut self, block: BlockRef, elements: &[Element]) {
        self.block = Some(block);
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
        let read = self.block.and_then(|block| match block {
            BlockRef::Surface(at) => self.reading.surface(at),
            BlockRef::Append(at) => self.reading.append(at),
        });
        if let Some((from, block)) = read {
            for element in &block.elements {
                let written = (from.shell, element.row.line);
                let mut name = element.name.clone();
                if let Some(wanted) = &element.name {
                    match state.takers.entry(wanted.clone()) {
                        Entry::Vacant(free) => {
                            free.insert(written);
                        }
                        Entry::Occupied(taker) => {
                            name = None;
                            // 見出しに同じ番号が 2 度在ると、同じ行がもう 1 度来る。
                            if *taker.get() != written {
                                let key = (written.0, written.1, MergedKind::NameTaken);
                                let issue = self.merged.entry(key).or_insert_with(|| MergedIssue {
                                    row: element.row.clone(),
                                    names: vec![wanted.clone()],
                                    surfaces: BTreeSet::new(),
                                });
                                issue.surfaces.insert(id);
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
                if fresh(number) {
                    let animation = AnimationKeyframes {
                        name: animation.name.as_ref().map(|(name, _)| name.clone()),
                        target: animation.target.clone(),
                    };
                    state.keyframes.animations.insert(number, animation);
                }
            }
        }
        for (&number, count) in &self.block_counts {
            *state.counts.entry(number).or_default() += count;
        }
    }
}

#[cfg(test)]
#[path = "fold_tests.rs"]
mod tests;
