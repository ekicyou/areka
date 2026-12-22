//! 描く列の比べの項。描く列と描画面の変換から COM を持たない項の列を作り、
//! 前と今の列を比べる。項は描く列の Pop 以外の命令と 1 対 1（同じ順）。

use super::super::MixMode;
use super::command::*;
use super::emit::{DrawMethod, draw_method};
use crate::bindings::{D2D1_BLEND_MODE_DISSOLVE, D2D1_COMPOSITE_MODE_SOURCE_OVER};
use crate::bindings::{
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
};
use crate::numerics::*;
use bevy_ecs::prelude::Entity;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};

/// 物理ピクセルの整数の矩形（右と下は含まない）。空は `right <= left` か `bottom <= top`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// 交わり。交わらなければ `PxRect::default()`（空の形は 1 つにそろえる）。
    pub fn intersect(self, other: PxRect) -> PxRect {
        let r = PxRect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        if r.is_empty() { PxRect::default() } else { r }
    }

    /// 外接矩形。空の矩形は数えない（両方空なら `PxRect::default()`）。
    pub fn union(self, other: PxRect) -> PxRect {
        match (self.is_empty(), other.is_empty()) {
            (true, true) => PxRect::default(),
            (true, false) => other,
            (false, true) => self,
            (false, false) => PxRect {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }

    pub fn area(self) -> u64 {
        if self.is_empty() {
            return 0;
        }
        (self.right as i64 - self.left as i64) as u64
            * (self.bottom as i64 - self.top as i64) as u64
    }

    /// 平行移動。i32 の端では飽和する（項の値は i32 に収まり、ずらしは描画面の大きさより小さい）。
    pub fn offset(self, dx: i32, dy: i32) -> PxRect {
        PxRect {
            left: self.left.saturating_add(dx),
            top: self.top.saturating_add(dy),
            right: self.right.saturating_add(dx),
            bottom: self.bottom.saturating_add(dy),
        }
    }
}

/// 項の種類。`Draw { unbounded }` は重ね方が `SOURCE_OVER` でない件（絵を切り抜きまで広げて合成する）と、
/// 縮める `HIGH_QUALITY_CUBIC` の件（答えが描く範囲で変わる）。どちらも範囲は矩形の切り抜きか全面。
/// `Draw { unscrollable }` は `DISSOLVE` の件（模様が描き先の座標で決まり、画素を写して動かせない）。
/// `Group { unbounded }` はまとめ（1 枚を節の変換で描く件と同じ範囲・`unbounded` の決まりも `Draw` と同じ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Draw { unbounded: bool, unscrollable: bool },
    ClipRect,
    ClipGeometry,
    Opacity,
    Group { unbounded: bool },
}

/// 比べの項。件 1 つ、または層を積む命令 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DamageEntry {
    /// 同一性の鍵（親の `id` を含む）。
    pub id: u64,
    /// 平行移動を除いた鍵（位置と大きさを含まない・親の `shape` を含む）。
    pub shape: u64,
    pub kind: EntryKind,
    /// 囲む層の項の番号。
    pub parent: Option<u32>,
    /// 自分の部分木の終わり（含まない）。件は自分の番号 + 1。`entries` が埋める（規則の関数は 0）。
    pub end: u32,
    /// 画素を変えうる範囲（物理・整数・外向き）。
    pub bounds: PxRect,
    /// left, top, right, bottom（物理・丸め前）。
    pub exact: [f32; 4],
    /// m11, m12, m21, m22（物理）。
    pub linear: [f32; 4],
    /// m31, m32（物理）。
    pub origin: [f32; 2],
    /// 答えが描く範囲に依らない件（宣言あり・1:1・`SOURCE_OVER`・縮める `HIGH_QUALITY_CUBIC` でない）。
    /// 範囲だけの描き直しは描く矩形をこの件の範囲まで広げない。`id`・`shape` には入れない。
    pub range_free: bool,
}

/// 項を囲む層の鎖を外から内へ畳んだもの。根の直下は `Parent::default()`。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Parent {
    /// 囲む層の項の番号。
    pub index: Option<u32>,
    /// 囲む層の項の `(id, shape)`。
    pub key: Option<(u64, u64)>,
    /// 鎖の矩形の切り抜きと図形の切り抜きの `bounds` の交わり。
    pub clip: Option<PxRect>,
    /// 鎖の矩形の切り抜きの `bounds` の交わり。
    pub rect_clip: Option<PxRect>,
}

impl Parent {
    /// 番号 `index` の層の項 `layer` の内側。不透明度の層の範囲では切らない。まとめの中は 1 枚の外へ
    /// 出ないので、まとめの範囲で両方を切る。
    pub fn inner(&self, index: u32, layer: &DamageEntry) -> Parent {
        let cut = |c: Option<PxRect>| Some(c.map_or(layer.bounds, |c| c.intersect(layer.bounds)));
        let (clip, rect_clip) = match layer.kind {
            EntryKind::ClipRect | EntryKind::Group { .. } => (cut(self.clip), cut(self.rect_clip)),
            EntryKind::ClipGeometry => (cut(self.clip), self.rect_clip),
            EntryKind::Opacity | EntryKind::Draw { .. } => (self.clip, self.rect_clip),
        };
        Parent {
            index: Some(index),
            key: Some((layer.id, layer.shape)),
            clip,
            rect_clip,
        }
    }
}

/// 層の種類と、種類ごとの材料。
#[derive(Clone, Copy, Debug)]
pub(crate) enum Layer {
    ClipRect,
    /// 図形の局所→世界（DIP）の変換。
    ClipGeometry(Matrix3x2),
    Opacity(f32),
}

const TAG_DRAW: u8 = 0;
const TAG_CLIP_RECT: u8 = 1;
const TAG_CLIP_GEOMETRY: u8 = 2;
const TAG_OPACITY: u8 = 3;
const TAG_GROUP: u8 = 4;

fn hasher(tag: u8) -> DefaultHasher {
    // `DefaultHasher::new()` は鍵が固定なので回をまたいで同じ値になる。
    let mut h = DefaultHasher::new();
    tag.hash(&mut h);
    h
}

fn finish(mut h: DefaultHasher, parent: Option<u64>) -> u64 {
    parent.hash(&mut h);
    h.finish()
}

/// `i32` に収まる値だけ（有限でない値もここで落ちる）。
fn to_i32(v: f32) -> Option<i32> {
    (v >= i32::MIN as f32 && v < i32::MAX as f32).then_some(v as i32)
}

/// 外向きに丸めた整数の矩形。
fn outward(exact: [f32; 4]) -> Option<PxRect> {
    Some(PxRect {
        left: to_i32(exact[0].floor())?,
        top: to_i32(exact[1].floor())?,
        right: to_i32(exact[2].ceil())?,
        bottom: to_i32(exact[3].ceil())?,
    })
}

/// 世界の外接矩形と行列を描画面の変換 `root` で物理へ写す（`emit` が D2D に渡すのと同じ f32 の掛け算）。
/// 返すのは `exact`・`linear`・`origin`。有限でない値が 1 つでもあれば `None`。
fn physical(
    world_aabb: Aabb,
    world_mat: Matrix3x2,
    root: Matrix3x2,
) -> Option<([f32; 4], [f32; 4], [f32; 2])> {
    let b = world_aabb.transform(root).0;
    let m = world_mat * root;
    let exact = [b.left, b.top, b.right, b.bottom];
    let linear = [m.m11, m.m12, m.m21, m.m22];
    let origin = [m.m31, m.m32];
    let finite = exact
        .iter()
        .chain(&linear)
        .chain(&origin)
        .all(|v| v.is_finite());
    finite.then_some((exact, linear, origin))
}

/// 重ね方が `SOURCE_OVER` でない `DrawImage` の件（D2D は絵を軸に沿う切り抜きまで広げて合成する）。
/// ブレンドと範囲の外の値は絵の外を変えないので含めない。
fn unbounded(mix: MixMode) -> bool {
    matches!(draw_method(mix, true), DrawMethod::Image(c) if c != D2D1_COMPOSITE_MODE_SOURCE_OVER)
}

/// `DISSOLVE` の件（模様が描き先の画素の座標で決まるので、写して動かした画素と描き直した画素が違う）。
fn unscrollable(mix: MixMode) -> bool {
    matches!(
        draw_method(mix, true),
        DrawMethod::Blend(D2D1_BLEND_MODE_DISSOLVE)
            | DrawMethod::BlendAtop(D2D1_BLEND_MODE_DISSOLVE)
    )
}

/// 縮める `HIGH_QUALITY_CUBIC` の件（D2D は先に縮めた絵を作り、その答えが描く範囲で変わる・WARP で測った）。
/// `linear` の小さい方の特異値が 1 未満。拡大 1 の回転を縮めない扱いにするため 1e-4 の幅を取る。
fn downscaling_hqc(linear: [f32; 4], interpolation: D2D1_INTERPOLATION_MODE) -> bool {
    if interpolation != D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC {
        return false;
    }
    let [a, b, c, d] = linear.map(f64::from);
    let sum = a * a + b * b + c * c + d * d;
    let det = a * d - b * c;
    let min_sq = (sum - (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0;
    min_sq.sqrt() < 1.0 - 1e-4
}

/// 件が画素を変えうる範囲（物理・整数・外向き）。有限でない値・`i32` に収まらない値は `None`。
///
/// - `SOURCE_OVER` で描く件: `exact` を外向きに丸め、補間が最近傍でなければ各辺に `ceil(2 × s)`
///   （`s`＝`linear` の列の長さの大きい方・1 未満なら 1）を足し、親の鎖の切り抜きで切る。
/// - 重ね方が `SOURCE_OVER` でない件と、縮める `HIGH_QUALITY_CUBIC` の件: 親の鎖の矩形の切り抜き。
///   無ければ描画面の全面。
pub(crate) fn item_bounds(
    exact: [f32; 4],
    linear: [f32; 4],
    interpolation: D2D1_INTERPOLATION_MODE,
    mix: MixMode,
    parent: &Parent,
    surface: (u32, u32),
) -> Option<PxRect> {
    if !exact.iter().chain(&linear).all(|v| v.is_finite()) {
        return None;
    }
    if unbounded(mix) || downscaling_hqc(linear, interpolation) {
        let full = PxRect {
            left: 0,
            top: 0,
            right: i32::try_from(surface.0).ok()?,
            bottom: i32::try_from(surface.1).ok()?,
        };
        return Some(parent.rect_clip.unwrap_or(full));
    }
    let r = outward(exact)?;
    let margin = if interpolation == D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR {
        0
    } else {
        let s = f32::hypot(linear[0], linear[2])
            .max(f32::hypot(linear[1], linear[3]))
            .max(1.0);
        to_i32((2.0 * s).ceil())?
    };
    let r = PxRect {
        left: r.left.checked_sub(margin)?,
        top: r.top.checked_sub(margin)?,
        right: r.right.checked_add(margin)?,
        bottom: r.bottom.checked_add(margin)?,
    };
    Some(parent.clip.map_or(r, |c| c.intersect(r)))
}

/// 件 1 つの項。`id` は `hash` と親の `id`、`shape` は実体・版・補間・混ぜ方と親の `shape`
/// （位置と大きさを含めない）。値が決められなければ `None`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_entry(
    hash: u64,
    entity: Entity,
    version: u64,
    world_mat: Matrix3x2,
    world_aabb: Aabb,
    interpolation: D2D1_INTERPOLATION_MODE,
    mix: MixMode,
    root: Matrix3x2,
    parent: &Parent,
    surface: (u32, u32),
    range_independent: bool,
) -> Option<DamageEntry> {
    let (exact, linear, origin) = physical(world_aabb, world_mat, root)?;
    let bounds = item_bounds(exact, linear, interpolation, mix, parent, surface)?;
    let mut id = hasher(TAG_DRAW);
    hash.hash(&mut id);
    let mut shape = hasher(TAG_DRAW);
    entity.hash(&mut shape);
    version.hash(&mut shape);
    interpolation.hash(&mut shape);
    hash_mix(mix, &mut shape);
    Some(DamageEntry {
        id: finish(id, parent.key.map(|k| k.0)),
        shape: finish(shape, parent.key.map(|k| k.1)),
        kind: EntryKind::Draw {
            unbounded: unbounded(mix) || downscaling_hqc(linear, interpolation),
            unscrollable: unscrollable(mix),
        },
        parent: parent.index,
        end: 0,
        bounds,
        exact,
        linear,
        origin,
        range_free: range_independent
            && matches!(draw_method(mix, true), DrawMethod::Image(c) if c == D2D1_COMPOSITE_MODE_SOURCE_OVER)
            && !unscrollable(mix)
            && !downscaling_hqc(linear, interpolation)
            && linear.map(f32::to_bits) == [1.0f32, 0.0, 0.0, 1.0].map(f32::to_bits)
            && origin.iter().all(|v| v.fract() == 0.0),
    })
}

/// 種類を先に混ぜる（重ね方とブレンドは同じ数値を持ち得る・`hash_draw` と同じ）。
fn hash_mix(mix: MixMode, h: &mut DefaultHasher) {
    match mix {
        MixMode::Composite(c) => (0u8, c).hash(h),
        MixMode::Blend(b) => (1u8, b).hash(h),
        MixMode::BlendAtop(b) => (2u8, b).hash(h),
    }
}

/// まとめ 1 つの項。範囲は 1 枚（`local_aabb`）を節の変換で `sampling`（無ければ `LINEAR`）・`mix` で描く件と
/// 同じ（`SOURCE_OVER` なら 1 枚の外接矩形とにじみの余白、ほかの重ね方と縮める `HIGH_QUALITY_CUBIC` は
/// 親の鎖の矩形の切り抜きか全面）。
pub(crate) fn group_entry(
    group: &GroupLayer,
    root: Matrix3x2,
    parent: &Parent,
    surface: (u32, u32),
) -> Option<DamageEntry> {
    let sheet = group.local_aabb.transform(group.world_mat);
    let (exact, linear, origin) = physical(sheet, group.world_mat, root)?;
    let interpolation = group.interpolation();
    let bounds = item_bounds(exact, linear, interpolation, group.mix, parent, surface)?;
    let mut id = hasher(TAG_GROUP);
    let mut shape = hasher(TAG_GROUP);
    for h in [&mut id, &mut shape] {
        group.entity.hash(h);
        group.version.hash(h);
        hash_mix(group.mix, h);
        group.opacity.calc_hash(h);
        group.sampling.hash(h);
        group.crop.unwrap_or(Aabb::EMPTY).calc_hash(h);
    }
    group.world_mat.calc_hash(&mut id);
    group.local_aabb.calc_hash(&mut id);
    group.world_aabb.calc_hash(&mut id);
    Some(DamageEntry {
        id: finish(id, parent.key.map(|k| k.0)),
        shape: finish(shape, parent.key.map(|k| k.1)),
        kind: EntryKind::Group {
            unbounded: unbounded(group.mix) || downscaling_hqc(linear, interpolation),
        },
        parent: parent.index,
        end: 0,
        bounds,
        exact,
        linear,
        origin,
        range_free: false,
    })
}

/// 層を積む命令 1 つの項。`bounds` は自分の矩形を外向きに丸めたもの（余白は足さない）。
/// `linear`・`origin` は図形の切り抜きが `world_mat × root`、ほかは恒等と `exact` の左上。
pub(crate) fn layer_entry(
    layer: Layer,
    entity: Entity,
    version: u64,
    world_aabb: Aabb,
    root: Matrix3x2,
    parent: &Parent,
) -> Option<DamageEntry> {
    let (tag, kind) = match layer {
        Layer::ClipRect => (TAG_CLIP_RECT, EntryKind::ClipRect),
        Layer::ClipGeometry(_) => (TAG_CLIP_GEOMETRY, EntryKind::ClipGeometry),
        Layer::Opacity(_) => (TAG_OPACITY, EntryKind::Opacity),
    };
    let mat = match layer {
        Layer::ClipGeometry(m) => m,
        Layer::ClipRect | Layer::Opacity(_) => Matrix3x2::identity(),
    };
    let (exact, mut linear, mut origin) = physical(world_aabb, mat, root)?;
    if !matches!(layer, Layer::ClipGeometry(_)) {
        linear = [1.0, 0.0, 0.0, 1.0];
        origin = [exact[0], exact[1]];
    }
    let bounds = outward(exact)?;
    let mut id = hasher(tag);
    let mut shape = hasher(tag);
    for h in [&mut id, &mut shape] {
        entity.hash(h);
        version.hash(h);
    }
    world_aabb.calc_hash(&mut id);
    match layer {
        Layer::ClipRect => {}
        Layer::ClipGeometry(m) => m.calc_hash(&mut id),
        Layer::Opacity(o) => {
            if !o.is_finite() {
                return None;
            }
            o.calc_hash(&mut id);
            o.calc_hash(&mut shape);
        }
    }
    Some(DamageEntry {
        id: finish(id, parent.key.map(|k| k.0)),
        shape: finish(shape, parent.key.map(|k| k.1)),
        kind,
        parent: parent.index,
        end: 0,
        bounds,
        exact,
        linear,
        origin,
        range_free: false,
    })
}

/// 描く列 `commands`（`build` の出した列）と描画面の変換・大きさから比べの項の列を作る。
/// 項は Pop 以外の命令と 1 対 1（同じ順）。決められない値が 1 つでもあれば `None`。
/// 同じ入力からはいつも同じ列。COM を呼ばない。
pub(crate) fn entries(
    commands: &[DrawCommand],
    root: Matrix3x2,
    surface: (u32, u32),
) -> Option<Vec<DamageEntry>> {
    let mut out: Vec<DamageEntry> = Vec::with_capacity(commands.len());
    let mut stack: Vec<Parent> = Vec::new();
    for command in commands {
        let parent = stack.last().copied().unwrap_or_default();
        let index = u32::try_from(out.len()).ok()?;
        let layer = |l, entity, version, aabb| layer_entry(l, entity, version, aabb, root, &parent);
        let entry = match command {
            DrawCommand::Draw(i) => {
                let mut e = item_entry(
                    i.hash,
                    i.entity,
                    i.version,
                    i.world_mat,
                    i.world_aabb,
                    i.interpolation_mode,
                    i.mix_mode,
                    root,
                    &parent,
                    surface,
                    i.range_independent,
                )?;
                e.end = index + 1;
                out.push(e);
                continue;
            }
            DrawCommand::PushClipRect(c) => {
                layer(Layer::ClipRect, c.entity, c.version, c.world_aabb)?
            }
            DrawCommand::PushClipGeometry(c) => layer(
                Layer::ClipGeometry(c.world_mat),
                c.entity,
                c.version,
                c.world_aabb,
            )?,
            DrawCommand::PushOpacity(l) => {
                layer(Layer::Opacity(l.opacity), l.entity, l.version, l.world_aabb)?
            }
            DrawCommand::PushGroup(g) => group_entry(g, root, &parent, surface)?,
            DrawCommand::PopClipRect
            | DrawCommand::PopClipGeometry
            | DrawCommand::PopOpacity
            | DrawCommand::PopGroup => {
                let open = stack.pop()?.index?;
                out[open as usize].end = index;
                continue;
            }
        };
        stack.push(parent.inner(index, &entry));
        out.push(entry);
    }
    // push と pop が対でない列は決められない
    stack.is_empty().then_some(out)
}

/// 前と今の項の列の比べ。番号はどれも昇順。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Diff {
    /// 前の番号。
    pub removed: Vec<u32>,
    /// 今の番号。
    pub added: Vec<u32>,
    /// 今の番号。
    pub moved: Vec<u32>,
    /// (前, 今)・動かなかった。
    pub kept: Vec<(u32, u32)>,
}

impl Diff {
    /// 消えた・足された・動いた項が無い（計画は件ごとに見るのでテストだけが使う）。
    #[cfg(test)]
    pub fn is_unchanged(&self) -> bool {
        self.removed.is_empty() && self.added.is_empty() && self.moved.is_empty()
    }
}

/// 前と今の項の列を `id` で比べる。同じ `id` が何度も在るときは前の k 番目と今の k 番目を対にし、
/// 余りを消えた・足されたにする。対の取れた今の項の前の番号の列（今の順）の最長増加部分列に
/// 入らない項が動いた。表は引くだけに使い、答えは列の番号の順。
pub(crate) fn diff(prev: &[DamageEntry], now: &[DamageEntry]) -> Diff {
    // 番号は `entries` が u32 に収まる長さしか作らない
    let mut by_id: HashMap<u64, VecDeque<u32>> = HashMap::new();
    for (i, e) in prev.iter().enumerate() {
        by_id.entry(e.id).or_default().push_back(i as u32);
    }
    let mut paired = vec![false; prev.len()];
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut out = Diff::default();
    for (j, e) in now.iter().enumerate() {
        match by_id.get_mut(&e.id).and_then(VecDeque::pop_front) {
            Some(i) => {
                paired[i as usize] = true;
                pairs.push((i, j as u32));
            }
            None => out.added.push(j as u32),
        }
    }
    out.removed = (0..prev.len() as u32)
        .filter(|&i| !paired[i as usize])
        .collect();
    let seq: Vec<u32> = pairs.iter().map(|p| p.0).collect();
    for (pair, keep) in pairs.into_iter().zip(lis_mask(&seq)) {
        if keep {
            out.kept.push(pair);
        } else {
            out.moved.push(pair.1);
        }
    }
    out
}

/// `seq`（相異なる値）の最長増加部分列に入る位置の印。O(n log n) の忍耐の並べ方で、末尾の積みと
/// 前の印から最後の積みの末尾を辿る（同じ入力からはいつも同じ答え）。
pub(crate) fn lis_mask(seq: &[u32]) -> Vec<bool> {
    // tails[k]: 長さ k + 1 の増加部分列の末尾で値の最も小さい位置
    let mut tails: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; seq.len()];
    for (i, &v) in seq.iter().enumerate() {
        let k = tails.partition_point(|&t| seq[t] < v);
        before[i] = k.checked_sub(1).map(|k| tails[k]);
        if k == tails.len() {
            tails.push(i);
        } else {
            tails[k] = i;
        }
    }
    let mut mask = vec![false; seq.len()];
    let mut cur = tails.last().copied();
    while let Some(i) = cur {
        mask[i] = true;
        cur = before[i];
    }
    mask
}
