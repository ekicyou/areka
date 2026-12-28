//! 計画を描画の木の節へ写す部品と、計画の重ね方から節の混ぜ方への写し。

use std::mem::Discriminant;

use areka_emo_compose::{
    Affine, BlendKind, BlendMode, CompositeRule, Crop, DrawPlan, Fit, IRect, Mix, PlanItem,
    Transform,
};
use bevy_ecs::component::{Component, Mutable};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use windows_numerics::Matrix3x2;
use wintf::com::shared::D2D1Device;
use wintf::ecs::{
    Arrangement, ClipShape, HitTest, LayoutScale, MixMode, Offset, Size, Visual, VisualDrawContent,
    VisualGroup, VisualTransform,
};
use wintf::numerics::{Aabb, Transform2D};

use crate::bindings::*;
use crate::command::PresentError;
use crate::gpu_atlas::{GpuAtlas, LeafDraw, LeafTones, hollow_groups};

/// 計画の重ね方 → 節の混ぜ方（写しはこの 1 か所）。
pub(crate) fn mix_mode_of(mix: Mix) -> MixMode {
    match mix {
        Mix::Composite(c) => MixMode::Composite(composite_mode(c)),
        Mix::Blend(BlendMode {
            kind,
            source_atop: false,
        }) => MixMode::Blend(blend_mode(kind)),
        Mix::Blend(BlendMode {
            kind,
            source_atop: true,
        }) => MixMode::BlendAtop(blend_mode(kind)),
    }
}

fn composite_mode(c: CompositeRule) -> D2D1_COMPOSITE_MODE {
    match c {
        CompositeRule::SourceOver => D2D1_COMPOSITE_MODE_SOURCE_OVER,
        CompositeRule::DestinationOver => D2D1_COMPOSITE_MODE_DESTINATION_OVER,
        CompositeRule::SourceIn => D2D1_COMPOSITE_MODE_SOURCE_IN,
        CompositeRule::DestinationIn => D2D1_COMPOSITE_MODE_DESTINATION_IN,
        CompositeRule::SourceOut => D2D1_COMPOSITE_MODE_SOURCE_OUT,
        CompositeRule::DestinationOut => D2D1_COMPOSITE_MODE_DESTINATION_OUT,
        CompositeRule::SourceAtop => D2D1_COMPOSITE_MODE_SOURCE_ATOP,
        CompositeRule::DestinationAtop => D2D1_COMPOSITE_MODE_DESTINATION_ATOP,
        CompositeRule::Xor => D2D1_COMPOSITE_MODE_XOR,
        CompositeRule::Plus => D2D1_COMPOSITE_MODE_PLUS,
        CompositeRule::SourceCopy => D2D1_COMPOSITE_MODE_SOURCE_COPY,
        CompositeRule::BoundedSourceCopy => D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY,
        CompositeRule::MaskInvert => D2D1_COMPOSITE_MODE_MASK_INVERT,
    }
}

fn blend_mode(kind: BlendKind) -> D2D1_BLEND_MODE {
    match kind {
        BlendKind::Multiply => D2D1_BLEND_MODE_MULTIPLY,
        BlendKind::Screen => D2D1_BLEND_MODE_SCREEN,
        BlendKind::Darken => D2D1_BLEND_MODE_DARKEN,
        BlendKind::Lighten => D2D1_BLEND_MODE_LIGHTEN,
        BlendKind::Dissolve => D2D1_BLEND_MODE_DISSOLVE,
        BlendKind::ColorBurn => D2D1_BLEND_MODE_COLOR_BURN,
        BlendKind::LinearBurn => D2D1_BLEND_MODE_LINEAR_BURN,
        BlendKind::DarkerColor => D2D1_BLEND_MODE_DARKER_COLOR,
        BlendKind::LighterColor => D2D1_BLEND_MODE_LIGHTER_COLOR,
        BlendKind::ColorDodge => D2D1_BLEND_MODE_COLOR_DODGE,
        BlendKind::LinearDodge => D2D1_BLEND_MODE_LINEAR_DODGE,
        BlendKind::Overlay => D2D1_BLEND_MODE_OVERLAY,
        BlendKind::SoftLight => D2D1_BLEND_MODE_SOFT_LIGHT,
        BlendKind::HardLight => D2D1_BLEND_MODE_HARD_LIGHT,
        BlendKind::VividLight => D2D1_BLEND_MODE_VIVID_LIGHT,
        BlendKind::LinearLight => D2D1_BLEND_MODE_LINEAR_LIGHT,
        BlendKind::PinLight => D2D1_BLEND_MODE_PIN_LIGHT,
        BlendKind::HardMix => D2D1_BLEND_MODE_HARD_MIX,
        BlendKind::Difference => D2D1_BLEND_MODE_DIFFERENCE,
        BlendKind::Exclusion => D2D1_BLEND_MODE_EXCLUSION,
        BlendKind::Hue => D2D1_BLEND_MODE_HUE,
        BlendKind::Saturation => D2D1_BLEND_MODE_SATURATION,
        BlendKind::Color => D2D1_BLEND_MODE_COLOR,
        BlendKind::Luminosity => D2D1_BLEND_MODE_LUMINOSITY,
        BlendKind::Subtract => D2D1_BLEND_MODE_SUBTRACT,
        BlendKind::Division => D2D1_BLEND_MODE_DIVISION,
    }
}

/// 計画を根の下の節へ写す。画面と画面の外が同じ写しを使う。
pub(crate) struct DrawNodes {
    root: Entity,
    /// `slots[..live]` が見えている節、`slots[live..]` は計画が短くなって隠してある節（伸びたら戻して使う）。
    slots: Vec<Slot>,
    live: usize,
    /// 開いているまとめの、項の親の節と、まとめの座標でのその左上。
    parents: Vec<(Entity, (f32, f32))>,
    /// 写している計画の、項ごとの [`Around::hollow`]。
    hollow: Vec<Option<(u32, u32)>>,
    /// 節の葉を記録した装置（替われば残す節の葉も差し替える）。
    device: Option<D2D1Device>,
    /// 節の葉の直し方（替われば残す節の葉も差し替える）。
    tones: LeafTones,
}

/// 計画の 1 項と、それを写した節。外から `clip`（範囲の切り抜き）→ `node` → `cut`（まとめの中の切り抜き）。
struct Slot {
    item: PlanItem,
    around: Around,
    clip: Option<Entity>,
    node: Option<Entity>,
    cut: Option<Entity>,
}

/// 項の節の値を決める、項の外の事。
#[derive(Clone, Copy, PartialEq)]
struct Around {
    /// 項の座標での、親の節の左上。
    corner: (f32, f32),
    /// 何も描かない中身を持つまとめ（[`hollow_groups`]）なら、面の外形の大きさ。
    hollow: Option<(u32, u32)>,
}

impl DrawNodes {
    pub(crate) fn new(root: Entity) -> Self {
        Self {
            root,
            slots: Vec::new(),
            live: 0,
            parents: Vec::new(),
            hollow: Vec::new(),
            device: None,
            tones: LeafTones::default(),
        }
    }

    /// 計画を根の下の節へ写し、作り直した項の数を返す。同じ位置の項が等しければ節を変えない（版を上げない）。
    ///
    /// 計画が短くなって余った後ろの節は消さずに隠し、次に伸びたら見えるように戻して使う（戻した項も
    /// 作り直した数に入れる）。形の違う所から後ろは、隠してある節も含めて消す。
    ///
    /// `gpu` の装置か `tones` が前の写しと違えば、残す節の葉も差し替える。絵の節には `tones` で直した葉を載せる。
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        gpu: &mut GpuAtlas,
        plan: &DrawPlan,
        tones: &LeafTones,
    ) -> Result<usize, PresentError> {
        let extent = (plan.extent.w, plan.extent.h);
        self.hollow.clear();
        self.hollow.resize(plan.items.len(), None);
        for i in hollow_groups(plan) {
            self.hollow[i] = Some(extent);
        }
        let keep = self
            .slots
            .iter()
            .zip(plan.items.iter().zip(&self.hollow))
            .take_while(|(slot, (item, hollow))| {
                shape(&slot.item, slot.around.hollow) == shape(item, **hollow)
            })
            .count();
        if keep < plan.items.len() {
            self.drop_from(world, keep);
        }
        let shown = self.live.min(keep);
        let relink = self.device.as_ref() != Some(gpu.device()) || self.tones != *tones;
        let parents = &mut self.parents;
        parents.clear();
        parents.push((self.root, (0.0, 0.0)));
        for (i, item) in plan.items.iter().enumerate() {
            let &(parent, corner) = parents.last().expect("根は消えない");
            let around = Around {
                corner,
                hollow: self.hollow[i],
            };
            if i < keep {
                let back = i >= shown;
                if back {
                    // 隠している間の装置・直し方の替わりを取りこぼさないよう、葉は必ず差し替える。
                    update(world, gpu, &mut self.slots[i], item, around, tones)?;
                    show(world, &self.slots[i], true);
                } else if relink || self.slots[i].item != *item || self.slots[i].around != around {
                    update(world, gpu, &mut self.slots[i], item, around, tones)?;
                }
            } else {
                self.slots
                    .push(spawn(world, gpu, parent, item, around, tones)?);
            }
            self.live = self.live.max(i + 1);
            match item {
                PlanItem::GroupBegin {
                    crop,
                    fit: _,
                    transform: _,
                    opacity: _,
                    mix: _,
                    range: _,
                } => {
                    let slot = &self.slots[i];
                    let corner = crop
                        .filter(|_| slot.cut.is_some())
                        .map_or((0.0, 0.0), |crop| (crop.left, crop.top));
                    let inside = slot.cut.or(slot.node).expect("まとめは節を持つ");
                    parents.push((inside, corner));
                }
                PlanItem::GroupEnd if parents.len() > 1 => {
                    parents.pop();
                }
                _ => {}
            }
        }
        for slot in self.slots.iter().take(self.live).skip(plan.items.len()) {
            show(world, slot, false);
        }
        self.live = plan.items.len();
        self.device = Some(gpu.device().clone());
        self.tones = tones.clone();
        Ok(plan.items.len() - shown)
    }

    /// 写してある計画の項（テストの観測口）。
    #[cfg(test)]
    pub(crate) fn items(&self) -> Vec<PlanItem> {
        self.slots[..self.live]
            .iter()
            .map(|s| s.item.clone())
            .collect()
    }

    /// 写した節の実体（切り抜きの節を含む・テストの観測口）。
    #[cfg(test)]
    pub(crate) fn entities(&self) -> Vec<Entity> {
        self.slots[..self.live]
            .iter()
            .flat_map(|s| [s.clip, s.node, s.cut])
            .flatten()
            .collect()
    }

    fn drop_from(&mut self, world: &mut World, keep: usize) {
        self.live = self.live.min(keep);
        // 後ろから消すので、まとめの子は親より先に消える。
        for slot in self.slots.drain(keep..).rev() {
            for e in [slot.cut, slot.node, slot.clip].into_iter().flatten() {
                let _ = world.try_despawn(e);
            }
        }
    }
}

/// 項の外側の実体（切り抜きの節が在ればそれ）の可視を合わせる（同じなら書かない）。
fn show(world: &mut World, slot: &Slot, visible: bool) {
    if let Some(mut visual) = slot
        .clip
        .or(slot.node)
        .and_then(|e| world.get_mut::<Visual>(e))
        && visual.is_visible != visible
    {
        visual.is_visible = visible;
    }
}

/// 節の形（種類と、付く節と部品）。違えばそこから後ろを作り直す。
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    kind: Discriminant<PlanItem>,
    /// 範囲の切り抜きの節。行列を持つ項では、行列もこの節に付く。
    clip: bool,
    /// 項の節に付く行列。
    turned: bool,
    /// 絵の節に付くまとめ（不透明度が 1 未満の絵）。
    sheet: bool,
    /// まとめの中の切り抜きの節。
    cut: bool,
    /// 描く項の無いまとめの節に付く、何も描かない中身。
    hollow: bool,
}

fn shape(item: &PlanItem, hollow: Option<(u32, u32)>) -> Shape {
    let (clip, moved, sheet, cropped) = match *item {
        PlanItem::Image {
            element: _,
            fit,
            transform,
            opacity,
            mix: _,
            range,
        } => {
            let moved = matrix(fit, transform).is_some();
            (range.is_some(), moved, opacity < 1.0, false)
        }
        PlanItem::GroupBegin {
            fit,
            transform,
            opacity: _,
            mix: _,
            range,
            crop,
        } => {
            let moved = matrix(fit, transform).is_some();
            (range.is_some(), moved, false, crop.is_some())
        }
        PlanItem::Fill { rect: _ } | PlanItem::GroupEnd => (false, false, false, false),
    };
    Shape {
        kind: std::mem::discriminant(item),
        clip,
        turned: moved && !clip,
        sheet,
        cut: cropped && !clip,
        hollow: hollow.is_some(),
    }
}

/// 項から決まる節の値。
#[derive(Default)]
struct Parts {
    /// 範囲の切り抜きの節の行列と置き場所。
    clip: Option<(VisualTransform, Arrangement)>,
    place: Arrangement,
    turn: Option<VisualTransform>,
    content: Option<VisualDrawContent>,
    group: Option<VisualGroup>,
    /// まとめの中の切り抜きの節の置き場所。
    cut: Option<Arrangement>,
}

impl Parts {
    /// `size` の大きさの項を置く。範囲が在れば、行列は範囲の切り抜きの節に付ける。
    ///
    /// 範囲の節の左上は範囲の左上なので、項の左上との差を行列の手前に入れる。
    fn at(
        transform: Transform,
        matrix: Option<Matrix3x2>,
        range: Option<Aabb>,
        (w, h): (f32, f32),
        corner: (f32, f32),
    ) -> Self {
        let (x, y) = transform.offset();
        let (x, y) = (x as f32 - corner.0, y as f32 - corner.1);
        let Some(range) = range else {
            return Self {
                place: place_at(x, y, w, h),
                turn: matrix.map(visual_transform),
                ..Self::default()
            };
        };
        let (left, top) = (range.left(), range.top());
        let shift = Matrix3x2::translation(left, top);
        let turn = visual_transform(matrix.map_or(shift, |m| shift * m));
        Self {
            clip: Some((turn, place_at(x, y, range.width(), range.height()))),
            place: place_at(0.0 - left, 0.0 - top, w, h),
            ..Self::default()
        }
    }
}

fn parts(
    gpu: &mut GpuAtlas,
    item: &PlanItem,
    around: Around,
    tones: &LeafTones,
) -> Result<Option<Parts>, PresentError> {
    Ok(Some(match *item {
        PlanItem::Image {
            element,
            fit,
            transform,
            opacity,
            mix,
            range,
        } => {
            let draw = LeafDraw::of(fit, transform, opacity);
            let size = gpu.original(element);
            let size = (size.w as f32, size.h as f32);
            let range = range.map(|r| range_in_item(r, transform, fit, None));
            let sheet = opacity < 1.0;
            let mix_mode = mix_mode_of(mix);
            Parts {
                content: Some(VisualDrawContent {
                    local_aabb: Aabb::new(0.0, 0.0, size.0, size.1),
                    command_list: gpu.toned_leaf(element, draw, tones)?.clone(),
                    interpolation_mode: draw.interpolation(),
                    // 不透明度を持つ絵は、まとめを閉じるときに重ねる。
                    mix_mode: if sheet { MixMode::default() } else { mix_mode },
                }),
                group: sheet.then(|| VisualGroup {
                    mix: mix_mode,
                    opacity,
                    sampling: LeafDraw::sheet_sampling(fit, transform),
                }),
                ..Parts::at(
                    transform,
                    matrix(fit, transform),
                    range,
                    size,
                    around.corner,
                )
            }
        }
        PlanItem::Fill { rect } => {
            let (w, h) = (rect.w as f32, rect.h as f32);
            let (x, y) = (rect.x as f32, rect.y as f32);
            Parts {
                content: Some(VisualDrawContent::new_ex(
                    Aabb::new(0.0, 0.0, w, h),
                    gpu.fill((rect.w, rect.h))?.clone(),
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                )),
                place: place_at(x - around.corner.0, y - around.corner.1, w, h),
                ..Parts::default()
            }
        }
        PlanItem::GroupBegin {
            fit,
            transform,
            opacity,
            mix,
            range,
            crop,
        } => {
            let range = range.map(|r| range_in_item(r, transform, fit, crop));
            let size = range.map_or((0.0, 0.0), |r| (r.width(), r.height()));
            // 中身の無い節は描かれないので、消す重ね方が効くよう、範囲だけの中身を持たせる。
            let content = match around.hollow {
                Some(extent) => {
                    let (w, h) = fit.map_or(extent, |fit| fit.from);
                    Some(VisualDrawContent::new_ex(
                        range.unwrap_or(Aabb::new(0.0, 0.0, w as f32, h as f32)),
                        gpu.fill((0, 0))?.clone(),
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    ))
                }
                None => None,
            };
            Parts {
                content,
                group: Some(VisualGroup {
                    mix: mix_mode_of(mix),
                    opacity,
                    sampling: LeafDraw::sheet_sampling(fit, transform),
                }),
                cut: crop.filter(|_| range.is_none()).map(|crop| {
                    let r = crop_rect(crop);
                    place_at(r.left(), r.top(), r.width(), r.height())
                }),
                ..Parts::at(
                    transform,
                    matrix(fit, transform),
                    range,
                    size,
                    around.corner,
                )
            }
        }
        PlanItem::GroupEnd => return Ok(None),
    }))
}

fn spawn(
    world: &mut World,
    gpu: &mut GpuAtlas,
    parent: Entity,
    item: &PlanItem,
    around: Around,
    tones: &LeafTones,
) -> Result<Slot, PresentError> {
    let mut slot = Slot {
        item: item.clone(),
        around,
        clip: None,
        node: None,
        cut: None,
    };
    let Some(parts) = parts(gpu, item, around, tones)? else {
        return Ok(slot);
    };
    slot.clip = parts
        .clip
        .map(|(turn, place)| spawn_clip(world, parent, turn, place));
    // `Visual` が付くときに節か描画面の持ち主かが決まるので、節にする部品を先に入れる。
    let mut node = world.spawn((
        parts.place,
        HitTest::none(),
        ChildOf(slot.clip.unwrap_or(parent)),
    ));
    if let Some(turn) = parts.turn {
        node.insert(turn);
    }
    if let Some(content) = parts.content {
        node.insert(content);
    }
    if let Some(group) = parts.group {
        node.insert(group);
    }
    let node = node.insert(Visual::default()).id();
    slot.node = Some(node);
    slot.cut = parts
        .cut
        .map(|place| spawn_clip(world, node, VisualTransform::default(), place));
    Ok(slot)
}

/// 形の同じ項の中身だけを差し替える（等しい部品は書かないので版は上がらない）。
fn update(
    world: &mut World,
    gpu: &mut GpuAtlas,
    slot: &mut Slot,
    item: &PlanItem,
    around: Around,
    tones: &LeafTones,
) -> Result<(), PresentError> {
    if let Some(parts) = parts(gpu, item, around, tones)? {
        let (turn, place) = parts.clip.unzip();
        set(world, slot.clip, turn);
        set(world, slot.clip, place);
        set(world, slot.node, Some(parts.place));
        set(world, slot.node, parts.turn);
        set(world, slot.node, parts.content);
        set(world, slot.node, parts.group);
        set(world, slot.cut, parts.cut);
    }
    slot.item = item.clone();
    slot.around = around;
    Ok(())
}

fn set<T: Component<Mutability = Mutable> + PartialEq>(
    world: &mut World,
    e: Option<Entity>,
    value: Option<T>,
) {
    if let Some(value) = value
        && let Some(mut c) = e.and_then(|e| world.get_mut::<T>(e))
    {
        c.set_if_neq(value);
    }
}

fn spawn_clip(
    world: &mut World,
    parent: Entity,
    turn: VisualTransform,
    place: Arrangement,
) -> Entity {
    world
        .spawn((
            Visual {
                clip: Some(ClipShape::Rectangle),
                ..Visual::default()
            },
            // 行列が恒等でも付ける。中身を持たない切り抜きを描画面の持ち主でなく節にするため。
            turn,
            place,
            HitTest::none(),
            ChildOf(parent),
        ))
        .id()
}

/// 項の座標（`fit` と変形を掛ける前・項の左上から）での、範囲の矩形。
///
/// 切り抜きが在れば計画の範囲は外向きに丸めてあるので、切り抜きそのものを範囲とする。
fn range_in_item(range: IRect, transform: Transform, fit: Option<Fit>, crop: Option<Crop>) -> Aabb {
    if let Some(crop) = crop {
        return crop_rect(crop);
    }
    if let Some(fit) = fit {
        return Aabb::new(0.0, 0.0, fit.from.0 as f32, fit.from.1 as f32);
    }
    let (x, y) = transform.offset();
    let left = range.x.saturating_sub(x) as f32;
    let top = range.y.saturating_sub(y) as f32;
    Aabb::new(left, top, left + range.w as f32, top + range.h as f32)
}

fn crop_rect(crop: Crop) -> Aabb {
    Aabb::new(crop.left, crop.top, crop.right, crop.bottom)
}

/// 項の座標に掛ける行列（大きさと反転の後に変形）。どちらも無ければ `None`。
fn matrix(fit: Option<Fit>, transform: Transform) -> Option<Matrix3x2> {
    let fit = fit.map(|fit| matrix_of(fit.matrix()));
    let turn = transform.turn.map(matrix_of);
    match (fit, turn) {
        (Some(fit), Some(turn)) => Some(fit * turn),
        (fit, turn) => fit.or(turn),
    }
}

fn matrix_of(m: Affine) -> Matrix3x2 {
    Matrix3x2 {
        m11: m.m11,
        m12: m.m12,
        m21: m.m21,
        m22: m.m22,
        m31: m.dx,
        m32: m.dy,
    }
}

fn visual_transform(mat: Matrix3x2) -> VisualTransform {
    VisualTransform::new(Transform2D {
        mat,
        ..Transform2D::identity()
    })
}

pub(crate) fn place(x: i64, y: i64, w: u32, h: u32) -> Arrangement {
    place_at(x as f32, y as f32, w as f32, h as f32)
}

fn place_at(x: f32, y: f32, width: f32, height: f32) -> Arrangement {
    Arrangement {
        offset: Offset { x, y },
        scale: LayoutScale::default(),
        size: Size { width, height },
    }
}

#[cfg(test)]
#[path = "draw_nodes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "draw_nodes_tone_tests.rs"]
mod tone_tests;

#[cfg(test)]
#[path = "draw_methods_composite_warp_tests.rs"]
mod composite_warp_tests;

#[cfg(test)]
#[path = "draw_methods_blend_warp_tests.rs"]
mod blend_warp_tests;

#[cfg(test)]
#[path = "clip_warp_tests.rs"]
mod clip_warp_tests;
