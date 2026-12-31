//! シェルの全部のサーフェスの動きに要る余白の見積もり。

use std::array::from_fn;
use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};

use super::issue::TargetKind;
use super::layer::Basis;
use super::place::center_of;
use super::span::{Span, Spans};
use crate::fit::{Fit, drawn_size};
use crate::keyframe::{ElementKey, TargetKeyframes};
use crate::look::MIN_THICKNESS;
use crate::method::ComposeMethod;
use crate::nesting::ElementKind;
use crate::outline_walk::{Sides, merge};
use crate::plan::surface_and_binding;
use crate::world::EmoWorld;

/// 辺（左・上・右・下）ごとの、在るかもしれない位置。
type Edges = [Option<f64>; 4];

/// 描く物の全部を囲む矩形。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reach {
    /// 値を当てないとき。何も描かなければ `None`。
    rest: Option<Sides>,
    /// 何も動かないときに、切り抜きの動きが開いて見せうる辺。これだけでは余白にならない。
    open: Edges,
    /// 辺ごとの、一番内側に在る絵の辺（左と上は一番大きい値、右と下は一番小さい値）。
    /// 黒い下地の辺と、外形で切る置き方の外形の辺も数える。
    deep: Edges,
    /// 動きが元の場所より外へ出した辺。外へ出ない辺は `None`。`rest` より内側にも在りうる。
    moved: Edges,
}

/// 相手 1 つの、値を当てる前の大きさと切り抜き。初めの 3 つは [`crate::PictureFacts`] と同じ決まり。
#[derive(Clone, Copy, Debug)]
struct Frame {
    size: (u32, u32),
    source: (u32, u32),
    /// 入れ子は、描きうる絵の全部で広げる（今の計画が描いている絵より広いことがある）。
    shown: Sides,
    fit: Option<Fit>,
    /// 絵 1 枚か（入れ子のサーフェスなら偽）。
    picture: bool,
}

/// サーフェスごとの答えを 1 度だけ求めて覚える歩き手。
struct Walk<'a> {
    world: &'a EmoWorld,
    atlas: &'a AtlasTable,
    em: f64,
    spans: Spans<'a>,
    /// サーフェスの中身。求めている途中なら `None`。サーフェス自身の動きは含まない。
    known: HashMap<u32, Option<Reach>>,
    /// 部品として置いた答え。鍵の 2 つ目は、外形を黒で塗ってから置くか。
    placed: HashMap<(u32, bool), Reach>,
}

impl<'a> Walk<'a> {
    fn new(world: &'a EmoWorld, atlas: &'a AtlasTable, em: f64) -> Self {
        Self {
            world,
            atlas,
            em,
            spans: Spans::default(),
            known: HashMap::new(),
            placed: HashMap::new(),
        }
    }

    /// サーフェス `root` の中身の矩形。自分へ戻る入れ子は、戻る枝を飛ばす。
    fn reach(&mut self, root: u32) -> Reach {
        let world = self.world;
        let mut stack = vec![root];
        while let Some(&surface) = stack.last() {
            match self.known.get(&surface) {
                Some(Some(_)) => drop(stack.pop()),
                Some(None) => {
                    let reach = self.contents(surface);
                    self.known.insert(surface, Some(reach));
                }
                None => {
                    self.known.insert(surface, None);
                    let elements = world.surface(surface).into_iter().flat_map(|s| &s.elements);
                    stack.extend(elements.filter_map(|element| match element.kind {
                        ElementKind::Surface(child) if world.surface(child).is_some() => {
                            (!self.known.contains_key(&child)).then_some(child)
                        }
                        _ => None,
                    }));
                }
            }
        }
        self.known.get(&root).copied().flatten().unwrap_or_default()
    }

    /// 置く先の答えがそろったサーフェスの、中身の矩形。
    fn contents(&mut self, surface: u32) -> Reach {
        let world = self.world;
        let mut all = Reach::default();
        let written = world.keyframes().surface(surface);
        let elements = world.surface(surface).into_iter().flat_map(|s| &s.elements);
        let (mut before, mut nth) = (None, 0);
        for (row, element) in elements.enumerate() {
            let number = element.layer;
            let repeated = before.replace(number) == Some(number);
            nth = if repeated { nth + 1 } else { 0 };
            let Some((frame, still)) = self.row(surface, row) else {
                continue;
            };
            let one = written.and_then(|written| written.elements.get(&ElementKey { number, nth }));
            let keyframes = one.map(|one| &*one.target);
            let reach = self.swing(TargetKind::Element, keyframes, &frame, still);
            all.add(reach, element.transform.offset());
        }
        all
    }

    /// `surface` の `row` 番目の element の、自分の動きを当てる前の大きさと矩形（element の左上から）。
    /// 描かない行と、自分へ戻る行は `None`。
    fn row(&mut self, surface: u32, row: usize) -> Option<(Frame, Reach)> {
        let (master, binding) = surface_and_binding(self.world, surface)?;
        let element = master.elements.get(row)?;
        let bound = binding.0.get(row).copied().flatten();
        let fit = self.world.element_fit(surface, row);
        let id = match element.kind {
            ElementKind::Surface(child) => {
                let black = element.method == ComposeMethod::Asis;
                let (part, _) = self.part(child, black)?;
                let mut inner = self.placed(child, black)?;
                if element.method == ComposeMethod::Replace {
                    // 外形の外を描かない置き方では、外形で切れた所が絵の辺になる。
                    inner.deep = hemmed(inner.deep, part.size);
                }
                let Some(fit) = fit else {
                    return Some((part, inner));
                };
                let frame = Frame {
                    size: fit.to,
                    source: fit.from,
                    fit: Some(fit),
                    ..part
                };
                let inner = Reach {
                    rest: inner.rest.map(|rest| fit.map_rect(rest)),
                    open: fitted(fit, inner.open),
                    deep: fitted(fit, inner.deep),
                    moved: fitted(fit, inner.moved),
                };
                return Some((frame, inner));
            }
            ElementKind::Film(film) => ElementId(film.0),
            ElementKind::Image | ElementKind::SurfaceOutOfRange => bound?,
        };
        let size = drawn_size(self.world, self.atlas, (surface, row), element.kind, bound)?;
        let original = |id| {
            let original = self.atlas.entry(id).original;
            (original.w, original.h)
        };
        let (picture, corner) = self.atlas.unclipped(id).unwrap_or((id, (0, 0)));
        let (left, top) = (i64::from(corner.0), i64::from(corner.1));
        let (width, height) = original(id);
        let frame = Frame {
            size,
            source: original(picture),
            shown: [left, top, left + i64::from(width), top + i64::from(height)],
            fit,
            picture: true,
        };
        let still = Reach {
            rest: Some(whole(size)),
            deep: whole(size).map(|edge| Some(edge as f64)),
            ..Reach::default()
        };
        Some((frame, still))
    }

    /// サーフェス `child` を部品として置いた矩形（サーフェス自身の動きを含む）。
    fn placed(&mut self, child: u32, black: bool) -> Option<Reach> {
        if let Some(&reach) = self.placed.get(&(child, black)) {
            return Some(reach);
        }
        let (frame, still) = self.part(child, black)?;
        let written = self.world.keyframes().surface(child);
        let keyframes = written.and_then(|written| written.own.as_deref());
        let reach = self.swing(TargetKind::PlacedSurface, keyframes, &frame, still);
        self.placed.insert((child, black), reach);
        Some(reach)
    }

    /// 部品として置いたサーフェス `child` の、自分の動きを当てる前の大きさと矩形。
    /// まだ求め終えていないか、面の表に無ければ `None`。
    fn part(&self, child: u32, black: bool) -> Option<(Frame, Reach)> {
        let mut still = self.known.get(&child).copied().flatten()?;
        let extent = self.world.extent(child);
        let size = (extent.w, extent.h);
        let mut outline = Some(whole(size));
        if black {
            merge(&mut still.rest, outline, 0, 0);
            still.deep = hemmed(still.deep, size);
        }
        merge(&mut outline, still.rest, 0, 0);
        let frame = Frame {
            size,
            source: size,
            shown: outline?,
            fit: None,
            picture: false,
        };
        Some((frame, still))
    }

    /// 相手の範囲の左上から数えた `still` に、相手に当てた動きを加える。
    fn swing(
        &mut self,
        kind: TargetKind,
        keyframes: Option<&'a TargetKeyframes>,
        frame: &Frame,
        still: Reach,
    ) -> Reach {
        let (Some(keyframes), Some(rest)) = (keyframes, still.rest) else {
            return still;
        };
        let wide = |(width, height)| (f64::from(width), f64::from(height));
        let basis = Basis {
            em: self.em,
            size: wide(frame.size),
            source: wide(frame.source),
            shown: frame.shown.map(|edge| edge as f64),
        };
        let span = self.spans.get(kind, keyframes, &[basis; 2]);
        let opened = frame.revealed(span);
        let still = Reach {
            open: from_fn(|i| outer(i, still.open[i], opened[i])),
            ..still
        };
        let ends = [&span.least, &span.most];
        let turns = ends.iter().any(|end| {
            end.rotate != 0.0 || end.skew != [0.0; 2] || end.scale.iter().any(|&scale| scale < 0.0)
        });
        let mut ends = ends.iter();
        if !turns && ends.all(|end| end.translate == [0.0; 2] && end.scale == [1.0; 2]) {
            return still;
        }

        let rest = rest.map(|edge| edge as f64);
        let base = joined(rest, still.open);
        let center = center_of(kind, keyframes.transform_origin.as_ref(), frame.size);
        let enclose = |rect| span.enclose(rect, &[center; 2]);
        let moved = if turns && !frame.picture {
            // 縦と横が混ざり、中の絵の 1 枚ずつは辺が入れ替わるので、全部を含む矩形を写して 4 辺とも採る。
            enclose(joined(base, still.moved)).map(Some)
        } else {
            let own = enclose(base);
            // 絵 1 枚は、切り抜きが開いた分も動いた物として数える。
            let before = if frame.picture { rest } else { base };
            let inside = enclose(from_fn(|i| still.moved[i].unwrap_or(rest[i])));
            let centers = [center.0, center.1, center.0, center.1];
            let pulled = enclose(centers);
            from_fn(|i| {
                let out = if i < 2 { -1.0 } else { 1.0 };
                let own = (out * (own[i] - before[i]) >= MIN_THICKNESS).then_some(own[i]);
                // 縮むと、中の絵は中心へ寄る。中心が、一番外の辺と一番内の絵の辺の間に在る側では、
                // 中心より内の絵の辺が、中心まで外へ出うる。
                let pulled = still.deep[i].and_then(|deep| {
                    let between =
                        out * (base[i] - centers[i]) >= 0.0 && out * (deep - centers[i]) < 0.0;
                    (span.least.scale[i % 2] < 1.0 && between).then_some(pulled[i])
                });
                let inside = still.moved[i].map(|_| inside[i]);
                outer(i, outer(i, own, pulled), inside)
            })
        };
        Reach { moved, ..still }
    }
}

impl Reach {
    /// `other` を `(x, y)` ずらして足す。
    fn add(&mut self, other: Reach, (x, y): (i64, i64)) {
        merge(&mut self.rest, other.rest, x, y);
        let by = [x as f64, y as f64];
        let shifted = |edges: Edges, i: usize| edges[i].map(|edge| edge + by[i % 2]);
        self.open = from_fn(|i| outer(i, self.open[i], shifted(other.open, i)));
        self.deep = from_fn(|i| inner(i, self.deep[i], shifted(other.deep, i)));
        self.moved = from_fn(|i| outer(i, self.moved[i], shifted(other.moved, i)));
    }
}

impl Frame {
    /// 切り抜きの動きで見えうる範囲（相手の範囲の左上から）。入れ子の切り抜きは隠すだけなので数えない。
    fn revealed(&self, span: &Span) -> Edges {
        if !self.picture || !span.most.clipped {
            return [None; 4];
        }
        let source = [self.source.0, self.source.1];
        let edges = from_fn(|i| {
            let end = if i < 2 { &span.least } else { &span.most };
            let edge = end.clipping[i].clamp(0.0, source[i % 2].into());
            Some(edge - self.shown[i % 2] as f64)
        });
        self.fit.map_or(edges, |fit| fitted(fit, edges))
    }
}

/// 左上を原点に置いた、大きさ `size` の矩形。
fn whole((width, height): (u32, u32)) -> Sides {
    [0, 0, width.into(), height.into()]
}

/// 大きさ `size` の外形の辺も数えた、一番内側の辺。
fn hemmed(deep: Edges, size: (u32, u32)) -> Edges {
    from_fn(|i| inner(i, deep[i], Some(whole(size)[i] as f64)))
}

/// 辺を `fit` で写す。裏返す向きの辺は入れ替わる。
fn fitted(fit: Fit, edges: Edges) -> Edges {
    let axes = fit.axes();
    from_fn(|i| {
        let (scale, shift) = axes[i % 2];
        let from = if scale < 0.0 { (i + 2) % 4 } else { i };
        edges[from].map(|edge| scale * edge + shift)
    })
}

/// `i` 番目の辺の、外側の方。
fn outer(i: usize, a: Option<f64>, b: Option<f64>) -> Option<f64> {
    let pick = if i < 2 { f64::min } else { f64::max };
    a.into_iter().chain(b).reduce(pick)
}

/// `i` 番目の辺の、内側の方。
fn inner(i: usize, a: Option<f64>, b: Option<f64>) -> Option<f64> {
    outer((i + 2) % 4, a, b)
}

/// `rect` を、`edges` も収まるように広げた矩形。
fn joined(rect: [f64; 4], edges: Edges) -> [f64; 4] {
    from_fn(|i| outer(i, Some(rect[i]), edges[i]).unwrap_or(rect[i]))
}

#[cfg(test)]
#[path = "margin_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "margin_playback_tests.rs"]
mod playback_tests;
