//! シェルの全部のサーフェスの動きに要る余白の見積もり。

use std::array::from_fn;
use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};
use areka_parsers::shell::{Animation, Interval, Pattern};

use super::issue::TargetKind;
use super::layer::Basis;
use super::place::center_of;
use super::span::{Span, Spans};
use crate::atlas_bind::asis_picture;
use crate::draw_plan::{Mix, mix_of};
use crate::fit::{Fit, drawn_size};
use crate::import::{ImportKey, ImportUse};
use crate::keyframe::{ElementKey, TargetKeyframes};
use crate::look::MIN_THICKNESS;
use crate::method::{ComposeMethod, CompositeRule, is_implemented_name};
use crate::nesting::ElementKind;
use crate::outline_walk::{Sides, merge};
use crate::pattern_word::{PatternWord, call_targets, pattern_word};
use crate::plan::surface_and_binding;
use crate::world::EmoWorld;

/// 原寸のピクセル。左・上・右・下。
pub type Margin = [u32; 4];

/// シェルの全部のサーフェスで足りる余白。1em は `em` 画素。
pub(crate) fn shell_margin(world: &EmoWorld, atlas: &AtlasTable, em: f64) -> Margin {
    let mut walk = Walk::new(world, atlas, em);
    let margins = world.surface_ids().filter_map(|surface| {
        let Reach { moved, .. } = walk.shown(surface)?;
        let extent = world.extent(surface);
        let outline = whole((extent.w, extent.h));
        Some(from_fn(|i| {
            let out = moved[i].map_or(0.0, |edge| outward(i) * (edge - outline[i] as f64));
            // 見えない薄さのはみ出しと、計算の端数では広げない。
            (out - MIN_THICKNESS).ceil().max(0.0) as u32
        }))
    });
    margins.fold([0; 4], |most, one: Margin| from_fn(|i| most[i].max(one[i])))
}

/// 辺（左・上・右・下）ごとの、在るかもしれない位置。
type Edges = [Option<f64>; 4];

/// 1 度だけ求める物。サーフェスの番号と、その中のアニメーションの添字（`None` ならサーフェスの中身）。
type Node = (u32, Option<usize>);

/// 描く物の全部を囲む矩形。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reach {
    /// 値を当てないときに描きうる物の全部。何も描かなければ `None`。
    rest: Option<Sides>,
    /// 描く物が 1 つでも在れば、必ず囲む矩形。その時に描いている物を囲む矩形の辺は、`rest` の辺との間に在る。
    /// 描く物が決まらなければ、左右や上下が入れ替わりうる。
    core: Option<Sides>,
    /// 着せ替えとコマに関わらず、いつも描くか。
    always: bool,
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

/// まとまりのコマ 1 つが描く物。位置はサーフェスの左上から。
enum Cel {
    Part(u32, ComposeMethod, (i64, i64)),
    /// 大きさ・いつも描くか・位置。
    Picture((u32, u32), bool, (i64, i64)),
    /// 差し込まれた、同じサーフェスのアニメーションの添字。
    Group(usize),
}

/// サーフェスとまとまりごとの答えを 1 度だけ求めて覚える歩き手。
struct Walk<'a> {
    world: &'a EmoWorld,
    atlas: &'a AtlasTable,
    em: f64,
    spans: Spans<'a>,
    /// 描画メソッドの語の読み。描かれない語は `None`。語の表は長いので、コマごとには引かない。
    words: HashMap<&'a str, Option<ComposeMethod>>,
    /// 求めている途中なら `None`。サーフェスの中身はサーフェス自身の動きを含まず、まとまりはまとまりの動きを含む。
    known: HashMap<Node, Option<Reach>>,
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
            words: HashMap::new(),
            known: HashMap::new(),
            placed: HashMap::new(),
        }
    }

    /// 表示したサーフェス `root` の矩形（サーフェス自身の動きを含む）。表示できなければ `None`。
    fn shown(&mut self, root: u32) -> Option<Reach> {
        let extent = self.world.extent(root);
        if extent.w == 0 || extent.h == 0 || extent.exceeds_limit() {
            return None;
        }
        self.reach(root);
        self.with_own(TargetKind::ShownSurface, root, false)
    }

    /// サーフェス `root` の中身の矩形。自分へ戻る入れ子は、戻る枝を飛ばす。
    fn reach(&mut self, root: u32) -> Reach {
        let mut stack = vec![(root, None)];
        while let Some(&node) = stack.last() {
            match self.known.get(&node) {
                Some(Some(_)) => drop(stack.pop()),
                Some(None) => {
                    let reach = match node {
                        (surface, None) => self.contents(surface),
                        (surface, Some(index)) => self.group(surface, index),
                    };
                    self.known.insert(node, Some(reach));
                }
                None => {
                    self.known.insert(node, None);
                    let inside = self.inside(node);
                    stack.extend(
                        inside
                            .into_iter()
                            .filter(|one| !self.known.contains_key(one)),
                    );
                }
            }
        }
        self.answer((root, None)).unwrap_or_default()
    }

    /// 求め終えた答え。
    fn answer(&self, node: Node) -> Option<Reach> {
        self.known.get(&node).copied().flatten()
    }

    /// `node` の答えに要る、中の物。
    fn inside(&mut self, (surface, index): Node) -> Vec<Node> {
        let world = self.world;
        let Some(master) = world.surface(surface) else {
            return Vec::new();
        };
        let Some(index) = index else {
            let parts = master.elements.iter().filter_map(|element| {
                let ElementKind::Surface(child) = element.kind else {
                    return None;
                };
                Some((child, None))
            });
            let groups = (0..master.animations.len()).map(|index| (surface, Some(index)));
            return parts.chain(groups).collect();
        };
        let cels = self.cels(surface, &master.animations[index]);
        let nodes = cels.into_iter().filter_map(|cel| match cel {
            Cel::Part(child, ..) => Some((child, None)),
            Cel::Group(index) => Some((surface, Some(index))),
            Cel::Picture(..) => None,
        });
        nodes.collect()
    }

    /// 中の物の答えがそろったサーフェスの、中身の矩形。
    fn contents(&mut self, surface: u32) -> Reach {
        let world = self.world;
        let mut all = Reach::default();
        let Some(master) = world.surface(surface) else {
            return all;
        };
        // `base` のコマが出ている間は、element を描かない。
        let animations = master.animations.iter();
        let covered = animations
            .flat_map(|animation| self.cels(surface, animation))
            .any(|cel| matches!(cel, Cel::Part(_, ComposeMethod::Base, _)));
        let written = world.keyframes().surface(surface);
        let (mut before, mut nth) = (None, 0);
        for (row, element) in master.elements.iter().enumerate() {
            let number = element.layer;
            let repeated = before.replace(number) == Some(number);
            nth = if repeated { nth + 1 } else { 0 };
            let Some((frame, mut still)) = self.row(surface, row) else {
                continue;
            };
            still.always &= !covered;
            let one = written.and_then(|written| written.elements.get(&ElementKey { number, nth }));
            let keyframes = one.map(|one| &*one.target);
            let reach = self.swing(TargetKind::Element, keyframes, &frame, still);
            all.add(reach, element.transform.offset());
        }
        for index in 0..master.animations.len() {
            all.add(
                self.answer((surface, Some(index))).unwrap_or_default(),
                (0, 0),
            );
        }
        all
    }

    /// `animation` のコマの描く物。描かないコマは飛ばす。
    fn cels(&mut self, surface: u32, animation: &'a Animation) -> Vec<Cel> {
        let (world, atlas) = (self.world, self.atlas);
        let words = &mut self.words;
        let bind = matches!(animation.interval, Interval::Bind);
        let cel = |(position, pattern): (usize, &'a Pattern)| {
            let (method, at) = (pattern.method.as_str(), (pattern.x, pattern.y));
            match pattern_word(method) {
                PatternWord::Draw => {
                    let drawn =
                        || is_implemented_name(method).then(|| ComposeMethod::from_name(method));
                    let method = words.entry(method).or_insert_with(drawn).clone()?;
                    Some(Cel::Part(
                        u32::try_from(pattern.surface_id).ok()?,
                        method,
                        at,
                    ))
                }
                PatternWord::Insert if bind => {
                    let target = *call_targets(PatternWord::Insert, &pattern.target)
                        .ok()?
                        .first()?;
                    let mut animations = world.surface(surface)?.animations.iter();
                    let index = animations
                        .position(|a| a.id == target && matches!(a.interval, Interval::Bind))?;
                    Some(Cel::Group(index))
                }
                PatternWord::Import => {
                    let key = ImportKey {
                        surface,
                        animation: animation.id,
                        position,
                    };
                    let ImportUse::Sheet(parent) = world.import_table().row(key)? else {
                        return None;
                    };
                    let sheet = world.import_table().sheet(parent)?;
                    let always = always_drawn(world, atlas, &sheet.frames)?;
                    Some(Cel::Picture(sheet.original, always, at))
                }
                _ => None,
            }
        };
        let rows = animation.patterns.iter().enumerate();
        rows.filter_map(cel).collect()
    }

    /// コマの描く物の答えがそろった、`surface` の `index` 番目のアニメーションのまとまりの矩形。
    fn group(&mut self, surface: u32, index: usize) -> Reach {
        let world = self.world;
        let Some(master) = world.surface(surface) else {
            return Reach::default();
        };
        let animation = &master.animations[index];
        let written = world.keyframes().surface(surface);
        let own = written.and_then(|written| written.animations.get(&animation.id));
        let own = own.map(|one| &*one.target);
        // 着せ替えだけが、全部のコマを重ねて描く。
        let layered = matches!(animation.interval, Interval::Bind);
        let mut all = Reach::default();
        let mut ranges = Vec::new();
        for cel in self.cels(surface, animation) {
            let (one, at) = match cel {
                Cel::Part(child, method, at) => (self.laid(child, &method), at),
                Cel::Picture(size, always, at) => (Some(Reach::picture(size, always)), at),
                Cel::Group(index) => (self.answer((surface, Some(index))), (0, 0)),
            };
            let mut alone = Reach::default();
            alone.add(one.unwrap_or_default(), at);
            alone.always = false;
            let range = alone.rest.map(|rest| (alone.core.unwrap_or(rest), rest));
            if let (false, Some(own), Some(range)) = (layered, own, range) {
                // コマを 1 つずつ出すので、離れたコマを合わせた矩形には当てない。
                alone = self.shift(own, &[range], alone);
            }
            all.add(alone, (0, 0));
            ranges.extend(range);
        }
        let (true, Some(own), Some(rest)) = (layered, own, all.rest) else {
            return all;
        };
        ranges.push((rest, rest));
        self.shift(own, &ranges, all)
    }

    /// `still` に、まとまりに当てた動きを加える。`ranges` は、そのとき描いている物を囲みうる矩形の、
    /// いつも描く物だけのときと全部を描くときの組。
    fn shift(
        &mut self,
        keyframes: &'a TargetKeyframes,
        ranges: &[(Sides, Sides)],
        still: Reach,
    ) -> Reach {
        let kind = TargetKind::Animation;
        let origin = keyframes.transform_origin.as_ref();
        // 中心は、左上からの決まったずれと、大きさに比例するずれの和になる。
        let [fixed, unit] =
            [(0, 0), (1, 1)].map(|size| <[f64; 2]>::from(center_of(kind, origin, size)));
        let (mut sizes, mut centers) = ([None; 4], [None; 4]);
        for &(core, rest) in ranges {
            for side in [core, rest] {
                let size = from_fn(|k| (side[k + 2] as f64 - side[k] as f64).max(0.0));
                sizes = spread(sizes, size);
            }
            for (low, high) in [(core, core), (core, rest), (rest, core), (rest, rest)] {
                let center = from_fn(|k| {
                    let (low, high) = (low[k] as f64, high[k + 2] as f64);
                    low + fixed[k] + (unit[k] - fixed[k]) * (high - low)
                });
                centers = spread(centers, center);
            }
        }
        let [least_w, least_h, most_w, most_h] = sizes.map(|size| size.unwrap_or(0.0));
        let bases = [(least_w, least_h), (most_w, most_h)].map(|size| Basis {
            em: self.em,
            size,
            source: size,
            shown: [0.0, 0.0, size.0, size.1],
        });
        let centers = centers.map(|center| center.unwrap_or(0.0));
        self.sway(kind, keyframes, &bases, centers, None, still)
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
                let inner = self.laid(child, &element.method)?;
                let (part, _) = self.part(child, element.method == ComposeMethod::Asis)?;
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
                    core: inner.core.map(|core| fit.map_rect(core)),
                    always: inner.always,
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
        let always = match element.kind {
            ElementKind::Film(film) => {
                always_drawn(self.world, self.atlas, &self.world.film_sheet(film)?.frames)?
            }
            _ => always_drawn(self.world, self.atlas, &[id.0])?,
        };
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
        Some((frame, Reach::picture(size, always)))
    }

    /// サーフェス `child` を、描画メソッド `method` で部品として置いた矩形。
    fn laid(&mut self, child: u32, method: &ComposeMethod) -> Option<Reach> {
        let mut reach = self.placed(child, *method == ComposeMethod::Asis)?;
        if mix_of(method) == Some(Mix::Composite(CompositeRule::BoundedSourceCopy)) {
            // 外形の外を描かない置き方では、外形で切れた所が絵の辺になる。
            let extent = self.world.extent(child);
            reach.deep = hemmed(reach.deep, (extent.w, extent.h));
        }
        Some(reach)
    }

    /// サーフェス `child` を部品として置いた矩形（サーフェス自身の動きを含む）。
    fn placed(&mut self, child: u32, black: bool) -> Option<Reach> {
        if let Some(&reach) = self.placed.get(&(child, black)) {
            return Some(reach);
        }
        let reach = self.with_own(TargetKind::PlacedSurface, child, black)?;
        self.placed.insert((child, black), reach);
        Some(reach)
    }

    /// 求め終えたサーフェスの中身に、サーフェス自身の動きを加えた矩形。
    fn with_own(&mut self, kind: TargetKind, surface: u32, black: bool) -> Option<Reach> {
        let (frame, still) = self.part(surface, black)?;
        let written = self.world.keyframes().surface(surface);
        let keyframes = written.and_then(|written| written.own.as_deref());
        Some(self.swing(kind, keyframes, &frame, still))
    }

    /// 置いたサーフェス `child` の、自分の動きを当てる前の大きさと矩形。
    /// まだ求め終えていないか、面の表に無ければ `None`。
    fn part(&self, child: u32, black: bool) -> Option<(Frame, Reach)> {
        let mut still = self.answer((child, None))?;
        let extent = self.world.extent(child);
        let size = (extent.w, extent.h);
        let mut outline = Some(whole(size));
        if black {
            merge(&mut still.rest, outline, 0, 0);
            still.core = still.core.or(outline);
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
        let Some(keyframes) = keyframes else {
            return still;
        };
        let wide = |(width, height)| (f64::from(width), f64::from(height));
        let basis = Basis {
            em: self.em,
            size: wide(frame.size),
            source: wide(frame.source),
            shown: frame.shown.map(|edge| edge as f64),
        };
        let (x, y) = center_of(kind, keyframes.transform_origin.as_ref(), frame.size);
        let picture = frame.picture.then_some(frame);
        self.sway(kind, keyframes, &[basis; 2], [x, y, x, y], picture, still)
    }

    /// `still` に、大きさが `bases` の間で、変形の中心が矩形 `centers` の中で変わる相手の動きを加える。
    /// `still` と `centers` は同じ所から数える。`picture` は、相手が絵 1 枚のときのその絵。
    fn sway(
        &mut self,
        kind: TargetKind,
        keyframes: &'a TargetKeyframes,
        bases: &[Basis; 2],
        centers: [f64; 4],
        picture: Option<&Frame>,
        still: Reach,
    ) -> Reach {
        let Some(rest) = still.rest else {
            return still;
        };
        let span = self.spans.get(kind, keyframes, bases);
        let opened = picture.map_or([None; 4], |frame| frame.revealed(span));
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
        let [left, top, right, bottom] = centers;
        let enclose = |rect| span.enclose(rect, &[(left, top), (right, bottom)]);
        let moved = if turns && picture.is_none() {
            // 縦と横が混ざり、中の絵の 1 枚ずつは辺が入れ替わるので、全部を含む矩形を写して 4 辺とも採る。
            enclose(joined(base, still.moved)).map(Some)
        } else {
            let own = enclose(base);
            // 絵 1 枚は、切り抜きが開いた分も動いた物として数える。
            let before = if picture.is_some() { rest } else { base };
            let inside = enclose(from_fn(|i| still.moved[i].unwrap_or(rest[i])));
            let pulled = enclose(centers);
            from_fn(|i| {
                let out = outward(i);
                let own = (out * (own[i] - before[i]) >= MIN_THICKNESS).then_some(own[i]);
                // 縮むと、中の絵は中心へ寄る。全体が外へ出なくても、一番外に来る中心より内の絵の辺は、
                // その中心まで外へ出うる。
                let pulls = |deep| span.least.scale[i % 2] < 1.0 && out * (deep - centers[i]) < 0.0;
                let own =
                    own.or_else(|| still.deep[i].filter(|&deep| pulls(deep)).map(|_| pulled[i]));
                outer(i, own, still.moved[i].map(|_| inside[i]))
            })
        };
        Reach { moved, ..still }
    }
}

impl Reach {
    /// 左上を原点に置いた、大きさ `size` の絵。
    fn picture(size: (u32, u32), always: bool) -> Self {
        Self {
            rest: Some(whole(size)),
            core: Some(whole(size)),
            always,
            deep: whole(size).map(|edge| Some(edge as f64)),
            ..Self::default()
        }
    }

    /// `other` を `(x, y)` ずらして足す。
    fn add(&mut self, other: Reach, (x, y): (i64, i64)) {
        merge(&mut self.rest, other.rest, x, y);
        let mut core = None;
        merge(&mut core, other.core, x, y);
        match (self.always, other.always) {
            (true, true) => merge(&mut self.core, core, 0, 0),
            (true, false) => {}
            (false, true) => self.core = core,
            (false, false) => {
                let common = |a: Sides, b: Sides| {
                    from_fn(|i| {
                        if i < 2 {
                            a[i].max(b[i])
                        } else {
                            a[i].min(b[i])
                        }
                    })
                };
                self.core = self.core.into_iter().chain(core).reduce(common);
            }
        }
        self.always |= other.always;
        let by = [x as f64, y as f64];
        let shifted = |edges: Edges, i: usize| edges[i].map(|edge| edge + by[i % 2]);
        self.open = from_fn(|i| outer(i, self.open[i], shifted(other.open, i)));
        self.deep = from_fn(|i| inner(i, self.deep[i], shifted(other.deep, i)));
        self.moved = from_fn(|i| outer(i, self.moved[i], shifted(other.moved, i)));
    }
}

impl Frame {
    /// 切り抜きの動きで見えうる、絵 1 枚の範囲（相手の範囲の左上から）。入れ子の切り抜きは隠すだけなので数えない。
    fn revealed(&self, span: &Span) -> Edges {
        if !span.most.clipped {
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

/// 絵のコマの列 `frames` を、いつも描くか。どのコマも描かなければ `None`。
fn always_drawn(world: &EmoWorld, atlas: &AtlasTable, frames: &[u32]) -> Option<bool> {
    let opaque = |&id: &u32| atlas.entry(ElementId(id)).placement.is_some();
    let drawn = |id: &u32| opaque(id) || asis_picture(world.world(), ElementId(*id)).is_some();
    frames.iter().any(drawn).then(|| frames.iter().all(opaque))
}

/// `i` 番目の辺の、外へ向かう符号。
fn outward(i: usize) -> f64 {
    if i < 2 { -1.0 } else { 1.0 }
}

/// 点 `at` も含むように、最小（横・縦）と最大（横・縦）を広げる。
fn spread(edges: Edges, at: [f64; 2]) -> Edges {
    from_fn(|i| outer(i, edges[i], Some(at[i % 2])))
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

#[cfg(test)]
#[path = "margin_shell_tests.rs"]
mod shell_tests;
