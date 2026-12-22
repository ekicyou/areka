//! 命令の列と入れ子の印から計画の項を作る（最初の項の読み替え・`replace` の範囲・`asis` の別の絵・まとめ）。
//!
//! 層は面の根か、まとめの中。層の描くものが在る最初の項は透明の上に置くので `SOURCE_OVER` にする
//! （`asis` は `asis` 用の絵のまま）。入れ子の面は、中に `SOURCE_OVER` でない項が在るか、指す語が
//! `SOURCE_OVER` でないか、置いた行が大きさか不透明度を持つときだけまとめにし、ほかは `SOURCE_OVER` の
//! 結合則で答えが同じなので平らに並べる。
//! まとめの中の位置と範囲はまとめの左上から。

use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};

use crate::atlas_bind::AsisPictures;
use crate::draw_plan::{DrawPlan, IRect, Mix, PlanItem, mix_of};
use crate::fit::Fit;
use crate::method::{ComposeMethod, CompositeRule};
use crate::normalized::Transform;
use crate::origin::OriginId;
use crate::plan::BlitOp;
use crate::world::EmoWorld;

/// 入れ子の面を指す語の重ね方。`asis` は黒の塗りか `asis` 用の絵で描くので分けて持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NestWord {
    Mix(Mix),
    Asis,
    /// 土台を置き換える pattern定義の `base`（置き換えた先は `SOURCE_OVER` と同じに描く）。
    Base,
    /// 背面のある段の前面の層（まとめにするときは `SOURCE_OVER`）。
    Front,
}

impl NestWord {
    pub(crate) fn of(method: &ComposeMethod) -> NestWord {
        match method {
            ComposeMethod::Asis => NestWord::Asis,
            ComposeMethod::Base => NestWord::Base,
            // 描けない語（`auto`・未知の語・光る語）で指された子の面は、語で外さず中身を `SOURCE_OVER` で平らに重ねる。
            other => NestWord::Mix(mix_of(other).unwrap_or(Mix::SOURCE_OVER)),
        }
    }
}

/// 範囲の切り抜きを付ける重ね方（`replace` の写し先・`d2d-source-copy` には付けない）。
const COPY: Mix = Mix::Composite(CompositeRule::BoundedSourceCopy);

/// 入れ子の段の開き・閉じ。`at` は印より前に積んだ命令の数、`fit` と `opacity` は置いた element定義の行の
/// 大きさと不透明度、`origin` は置かれた面の出どころ。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mark {
    Open {
        at: usize,
        surface: u32,
        x: i64,
        y: i64,
        word: NestWord,
        fit: Option<Fit>,
        opacity: f32,
        origin: OriginId,
    },
    Close {
        at: usize,
    },
}

impl Mark {
    pub(crate) fn at(&self) -> usize {
        match *self {
            Mark::Open { at, .. } | Mark::Close { at } => at,
        }
    }
}

pub(crate) enum Event<'a> {
    Op(usize, &'a BlitOp),
    Mark(usize, Mark),
}

/// 命令と印を積んだ順に並べる。画素の上限で切った命令の後ろの印は読まない。
pub(crate) fn events<'a>(ops: &'a [BlitOp], marks: &'a [Mark]) -> impl Iterator<Item = Event<'a>> {
    let (mut i, mut k) = (0, 0);
    std::iter::from_fn(move || {
        if let Some(&mark) = marks.get(k)
            && mark.at() <= i
            && mark.at() <= ops.len()
        {
            k += 1;
            return Some(Event::Mark(k - 1, mark));
        }
        let op = ops.get(i)?;
        i += 1;
        Some(Event::Op(i - 1, op))
    })
}

/// 入れ子の段の中身（深さを問わない）。
#[derive(Debug, Clone, Copy, Default)]
struct Inner {
    /// 描くものが在る。
    drawn: bool,
    /// 平らに並べると層の答えが変わる項（`SOURCE_OVER` でない絵か、`SOURCE_OVER` でない語のまとめ）が在る。
    not_over: bool,
}

/// 命令が描く絵と重ね方（`asis` で描くなら `asis` 用の絵を `SOURCE_OVER` で）。描けない語と置き場の
/// 無い絵は `None`。
type Picture = Option<(ElementId, Mix)>;

/// 入れ子の段の描き方。
#[derive(Debug)]
struct Nest {
    /// まとめの外の層の左上。
    outer: (i64, i64),
    /// 開いたまとめの出どころ（外側＝置いた側の重ね方と値を運ぶ物、内側＝中身を隔てるだけの物）。
    groups: [Option<OriginId>; 2],
}

/// 計画の項を作る作業の入れ物（合成器が持ち、空にして使い回す）。
#[derive(Debug, Default)]
pub(crate) struct MixScratch {
    inner: Vec<Inner>,
    pictures: Vec<Picture>,
    open: Vec<usize>,
    nests: Vec<Nest>,
}

impl MixScratch {
    /// 入れ物の容量（テスト用・繰り返しの合成で増えないことを見る）。
    #[cfg(test)]
    pub(crate) fn capacities(&self) -> [(&'static str, usize); 4] {
        [
            ("mix.inner", self.inner.capacity()),
            ("mix.pictures", self.pictures.capacity()),
            ("mix.open", self.open.capacity()),
            ("mix.nests", self.nests.capacity()),
        ]
    }
}

/// 命令の列 `ops` と入れ子の印 `marks` から計画の項と項ごとの出どころを `out` へ足す（描けない語の命令は
/// 入れない）。`out` の出どころの表は `ops` と `marks` の番号が指すもの。
pub(crate) fn push_items(
    out: &mut DrawPlan,
    scratch: &mut MixScratch,
    ops: &[BlitOp],
    marks: &[Mark],
    world: &EmoWorld,
    atlas: &AtlasTable,
) {
    let has_rows = |surface| has_element_rows(world, surface);
    let empty = HashMap::new();
    let asis = world
        .world()
        .get_resource::<AsisPictures>()
        .map_or(&empty, |a| &a.0);
    walk(scratch, ops, marks, &has_rows, asis, atlas);
    let MixScratch {
        inner,
        pictures,
        nests: stack,
        ..
    } = scratch;
    stack.clear();

    let (mut origin, mut first) = ((0i64, 0i64), true);
    for event in events(ops, marks) {
        match event {
            Event::Op(i, op) => {
                let Some((element, mut mix)) = pictures[i] else {
                    continue;
                };
                if std::mem::take(&mut first) {
                    mix = Mix::SOURCE_OVER;
                }
                let (x, y) = op.transform.offset();
                let (x, y) = (x.saturating_sub(origin.0), y.saturating_sub(origin.1));
                let original = atlas.entry(op.element).original;
                let (w, h) = op.fit.map_or((original.w, original.h), |fit| fit.to);
                let image = PlanItem::Image {
                    element,
                    fit: op.fit,
                    transform: Transform::translate(x, y),
                    opacity: op.opacity,
                    mix,
                    range: (mix == COPY).then_some(IRect { x, y, w, h }),
                };
                push(out, image, op.origin);
            }
            Event::Mark(
                k,
                Mark::Open {
                    surface,
                    x,
                    y,
                    word,
                    fit,
                    opacity,
                    origin: placed,
                    ..
                },
            ) => {
                let extent = world.extent(surface);
                let size = (extent.w, extent.h);
                let (from, to) = fit.map_or((size, size), |fit| (fit.from, fit.to));
                let outline = |origin: (i64, i64), (w, h)| IRect {
                    x: x.saturating_sub(origin.0),
                    y: y.saturating_sub(origin.1),
                    w,
                    h,
                };
                let fill = word == NestWord::Asis && has_rows(surface);
                let Inner { drawn, not_over } = inner[k];
                let (by_word, mix) = match word {
                    NestWord::Mix(mix) if !first => (true, mix),
                    NestWord::Mix(_) => (true, Mix::SOURCE_OVER),
                    NestWord::Asis | NestWord::Base | NestWord::Front => (false, Mix::SOURCE_OVER),
                };
                let mut nest = Nest {
                    outer: origin,
                    groups: [None; 2],
                };
                let valued = fit.is_some() || opacity < 1.0;
                if (drawn || fill) && (valued || by_word && (mix != Mix::SOURCE_OVER || not_over)) {
                    let at = outline(origin, to);
                    let group = PlanItem::GroupBegin {
                        fit,
                        transform: Transform::translate(at.x, at.y),
                        opacity,
                        mix,
                        range: (mix == COPY).then_some(at),
                        crop: None,
                    };
                    let placer = placed.parent(&out.origins);
                    push(out, group, placer);
                    nest.groups[0] = Some(placer);
                    (origin, first) = ((x, y), true);
                }
                let at = outline(origin, from);
                if fill {
                    push(out, PlanItem::Fill { rect: at }, placed);
                }
                if !by_word && (fill || not_over) {
                    let group = PlanItem::GroupBegin {
                        fit: None,
                        transform: Transform::translate(at.x, at.y),
                        opacity: 1.0,
                        mix: Mix::SOURCE_OVER,
                        range: None,
                        crop: None,
                    };
                    push(out, group, placed);
                    nest.groups[1] = Some(placed);
                    (origin, first) = ((x, y), true);
                }
                stack.push(nest);
            }
            Event::Mark(_, Mark::Close { .. }) => {
                if let Some(nest) = stack.pop() {
                    close(out, &nest, &mut origin, &mut first);
                }
            }
        }
    }
    while let Some(nest) = stack.pop() {
        close(out, &nest, &mut origin, &mut first);
    }
}

fn push(out: &mut DrawPlan, item: PlanItem, origin: OriginId) {
    out.items.push(item);
    out.item_origins.push(origin);
}

fn close(out: &mut DrawPlan, nest: &Nest, origin: &mut (i64, i64), first: &mut bool) {
    for group in nest.groups.into_iter().rev().flatten() {
        push(out, PlanItem::GroupEnd, group);
        (*origin, *first) = (nest.outer, false);
    }
}

/// 入れ子の段ごと（`marks` の添字）の中身と、命令ごとの描く絵。中身は開きの印の欄だけが意味を持つ。
/// element定義を持たない面を `asis` で置く段では、直に置く絵を `asis` 用の絵にする。
fn walk(
    scratch: &mut MixScratch,
    ops: &[BlitOp],
    marks: &[Mark],
    has_rows: &impl Fn(u32) -> bool,
    asis: &HashMap<ElementId, ElementId>,
    atlas: &AtlasTable,
) {
    let MixScratch {
        inner,
        pictures,
        open: stack,
        ..
    } = scratch;
    inner.clear();
    inner.resize(marks.len(), Inner::default());
    pictures.clear();
    pictures.resize(ops.len(), None);
    stack.clear();
    let asis_face = |k: usize| match marks[k] {
        Mark::Open { surface, word, .. } => word == NestWord::Asis && !has_rows(surface),
        Mark::Close { .. } => false,
    };
    let leave = |inner: &mut [Inner], stack: &mut Vec<usize>| {
        let Some(child) = stack.pop() else {
            return;
        };
        let Some(&parent) = stack.last() else {
            return;
        };
        let Mark::Open { surface, word, .. } = marks[child] else {
            return;
        };
        let c = inner[child];
        let fill = word == NestWord::Asis && has_rows(surface);
        inner[parent].drawn |= c.drawn || fill;
        inner[parent].not_over |=
            c.drawn && matches!(word, NestWord::Mix(m) if m != Mix::SOURCE_OVER);
    };
    for event in events(ops, marks) {
        match event {
            Event::Op(i, op) => {
                let Some(mut mix) = mix_of(&op.method) else {
                    // 組むたびの知らせなので debug（`BlitOp` は surface id を持たない）。
                    tracing::debug!(
                        target: "areka_emo_compose",
                        method = ?op.method,
                        element = op.element.0,
                        "描けない合成メソッドの命令を計画に入れない"
                    );
                    continue;
                };
                let mut element = op.element;
                if op.method == ComposeMethod::Asis || stack.last().is_some_and(|&k| asis_face(k)) {
                    mix = Mix::SOURCE_OVER;
                    match asis.get(&op.element) {
                        Some(&picture) => element = picture,
                        None => tracing::debug!(
                            target: "areka_emo_compose",
                            element = op.element.0,
                            "asis 用の絵が無い: 通常の絵で描く"
                        ),
                    }
                }
                if atlas.entry(element).placement.is_none() {
                    continue;
                }
                pictures[i] = Some((element, mix));
                if let Some(&top) = stack.last() {
                    inner[top].drawn = true;
                    inner[top].not_over |= mix != Mix::SOURCE_OVER;
                }
            }
            Event::Mark(k, Mark::Open { .. }) => stack.push(k),
            Event::Mark(_, Mark::Close { .. }) => leave(inner, stack),
        }
    }
    while !stack.is_empty() {
        leave(inner, stack);
    }
}

/// element定義の行を 1 行以上持つ面か（ファイル名の慣習で置いた土台の絵は行に数えない）。
fn has_element_rows(world: &EmoWorld, surface: u32) -> bool {
    let base = world.base_images().used.contains_key(&surface);
    world
        .surface(surface)
        .is_some_and(|m| m.elements.len() > usize::from(base))
}

#[cfg(test)]
#[path = "plan_mix_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plan_nest_fit_tests.rs"]
mod nest_fit_tests;
