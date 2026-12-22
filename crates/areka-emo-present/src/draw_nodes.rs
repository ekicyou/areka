//! 計画を描画の木の節へ写す部品と、計画の重ね方から節の混ぜ方への写し。

use areka_emo_atlas::ElementId;
use areka_emo_compose::{
    BlendKind, BlendMode, CompositeRule, DrawPlan, IRect, Mix, PlanItem, Transform,
};
use bevy_ecs::component::{Component, Mutable};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use wintf::com::shared::D2D1Device;
use wintf::ecs::{
    Arrangement, ClipShape, HitTest, LayoutScale, MixMode, Offset, Size, Visual, VisualDrawContent,
    VisualGroup, VisualTransform,
};
use wintf::numerics::Aabb;

use crate::bindings::*;
use crate::command::PresentError;
use crate::gpu_atlas::{GpuAtlas, LeafDraw, LeafTone};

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
    parents: Vec<Entity>,
    /// 節の葉を記録した装置（替われば残す節の葉も差し替える）。
    device: Option<D2D1Device>,
    /// 節の葉の直し方（替われば残す節の葉も差し替える）。
    tone: LeafTone,
}

/// 計画の 1 項と、それを写した節（`clip` は範囲の切り抜きの節・`node` はその中の節）。
struct Slot {
    item: PlanItem,
    clip: Option<Entity>,
    node: Option<Entity>,
}

impl DrawNodes {
    pub(crate) fn new(root: Entity) -> Self {
        Self {
            root,
            slots: Vec::new(),
            live: 0,
            parents: Vec::new(),
            device: None,
            tone: LeafTone::AsIs,
        }
    }

    /// 計画を根の下の節へ写し、作り直した項の数を返す。同じ位置の項が等しければ節を変えない（版を上げない）。
    ///
    /// 計画が短くなって余った後ろの節は消さずに隠し、次に伸びたら見えるように戻して使う（戻した項も
    /// 作り直した数に入れる）。形の違う所から後ろは、隠してある節も含めて消す。
    ///
    /// `gpu` の装置か `tone` が前の写しと違えば、残す節の葉も差し替える。絵の節には `tone` で直した葉を載せる。
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        gpu: &mut GpuAtlas,
        plan: &DrawPlan,
        tone: LeafTone,
    ) -> Result<usize, PresentError> {
        let keep = self
            .slots
            .iter()
            .zip(&plan.items)
            .take_while(|(slot, item)| shape(&slot.item) == shape(item))
            .count();
        if keep < plan.items.len() {
            self.drop_from(world, keep);
        }
        let shown = self.live.min(keep);
        let relink = self.device.as_ref() != Some(gpu.device()) || self.tone != tone;
        let parents = &mut self.parents;
        parents.clear();
        parents.push(self.root);
        for (i, item) in plan.items.iter().enumerate() {
            if i < keep {
                let back = i >= shown;
                if back {
                    // 隠している間の装置・直し方の替わりを取りこぼさないよう、葉は必ず差し替える。
                    update(world, gpu, &mut self.slots[i], item, true, tone)?;
                    show(world, &self.slots[i], true);
                } else if relink || self.slots[i].item != *item {
                    update(world, gpu, &mut self.slots[i], item, relink, tone)?;
                }
            } else {
                let parent = *parents.last().expect("根は消えない");
                self.slots.push(spawn(world, gpu, parent, item, tone)?);
            }
            self.live = self.live.max(i + 1);
            match item {
                PlanItem::GroupBegin { .. } => {
                    parents.push(self.slots[i].node.expect("まとめは節を持つ"));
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
        self.tone = tone;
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
            .flat_map(|s| [s.clip, s.node])
            .flatten()
            .collect()
    }

    fn drop_from(&mut self, world: &mut World, keep: usize) {
        self.live = self.live.min(keep);
        // 後ろから消すので、まとめの子は親より先に消える。
        for slot in self.slots.drain(keep..).rev() {
            for e in [slot.node, slot.clip].into_iter().flatten() {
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

/// 節の形（種類と切り抜きの節の有無）。違えばそこから後ろを作り直す。
fn shape(item: &PlanItem) -> (u8, bool) {
    match item {
        PlanItem::Image { range, .. } => (0, range.is_some()),
        PlanItem::Fill { .. } => (1, false),
        PlanItem::GroupBegin { range, .. } => (2, range.is_some()),
        PlanItem::GroupEnd => (3, false),
    }
}

fn spawn(
    world: &mut World,
    gpu: &mut GpuAtlas,
    parent: Entity,
    item: &PlanItem,
    tone: LeafTone,
) -> Result<Slot, PresentError> {
    let (clip, node) = match *item {
        PlanItem::Image {
            element,
            fit,
            transform,
            opacity,
            mix,
            range,
        } => {
            let draw = LeafDraw::of(fit, transform, opacity);
            let (content, place) = image_parts(gpu, element, draw, transform, mix, range, tone)?;
            let clip = range.map(|r| spawn_clip(world, parent, r));
            let node = world
                .spawn((
                    Visual::default(),
                    content,
                    place,
                    HitTest::none(),
                    ChildOf(clip.unwrap_or(parent)),
                ))
                .id();
            (clip, Some(node))
        }
        PlanItem::Fill { rect } => {
            let content = fill_content(gpu, rect)?;
            let node = world
                .spawn((
                    Visual::default(),
                    content,
                    rect_place(rect),
                    HitTest::none(),
                    ChildOf(parent),
                ))
                .id();
            (None, Some(node))
        }
        PlanItem::GroupBegin {
            transform,
            mix,
            range,
            ..
        } => {
            let clip = range.map(|r| spawn_clip(world, parent, r));
            let node = world
                .spawn((
                    Visual::default(),
                    group_of(mix),
                    group_place(transform, range),
                    HitTest::none(),
                    ChildOf(clip.unwrap_or(parent)),
                ))
                .id();
            (clip, Some(node))
        }
        PlanItem::GroupEnd => (None, None),
    };
    Ok(Slot {
        item: item.clone(),
        clip,
        node,
    })
}

/// 形の同じ項の中身だけを差し替える（等しい部品は書かないので版は上がらない）。`relink` は装置が替わった回。
fn update(
    world: &mut World,
    gpu: &mut GpuAtlas,
    slot: &mut Slot,
    item: &PlanItem,
    relink: bool,
    tone: LeafTone,
) -> Result<(), PresentError> {
    let node = slot.node;
    match *item {
        PlanItem::Image {
            element,
            fit,
            transform,
            opacity,
            mix,
            range,
        } => {
            let draw = LeafDraw::of(fit, transform, opacity);
            let (content, place) = image_parts(gpu, element, draw, transform, mix, range, tone)?;
            set(world, node, content);
            set(world, node, place);
        }
        PlanItem::Fill { rect } => {
            let same_size = matches!(slot.item, PlanItem::Fill { rect: old } if (old.w, old.h) == (rect.w, rect.h));
            if relink || !same_size {
                let content = fill_content(gpu, rect)?;
                set(world, node, content);
            }
            set(world, node, rect_place(rect));
        }
        PlanItem::GroupBegin {
            transform,
            mix,
            range,
            ..
        } => {
            set(world, node, group_of(mix));
            set(world, node, group_place(transform, range));
        }
        PlanItem::GroupEnd => {}
    }
    let range = match *item {
        PlanItem::Image { range, .. } | PlanItem::GroupBegin { range, .. } => range,
        _ => None,
    };
    if let Some(r) = range {
        set(world, slot.clip, rect_place(r));
    }
    slot.item = item.clone();
    Ok(())
}

fn set<T: Component<Mutability = Mutable> + PartialEq>(
    world: &mut World,
    e: Option<Entity>,
    value: T,
) {
    if let Some(mut c) = e.and_then(|e| world.get_mut::<T>(e)) {
        c.set_if_neq(value);
    }
}

fn spawn_clip(world: &mut World, parent: Entity, range: IRect) -> Entity {
    world
        .spawn((
            Visual {
                clip: Some(ClipShape::Rectangle),
                ..Visual::default()
            },
            // 中身を持たない切り抜きを描画面の持ち主でなく節にするため。
            VisualTransform::default(),
            rect_place(range),
            HitTest::none(),
            ChildOf(parent),
        ))
        .id()
}

/// 絵の葉と置き場所。範囲が在れば位置は切り抜きの節の左上からの値。
fn image_parts(
    gpu: &mut GpuAtlas,
    element: ElementId,
    draw: LeafDraw,
    transform: Transform,
    mix: Mix,
    range: Option<IRect>,
    tone: LeafTone,
) -> Result<(VisualDrawContent, Arrangement), PresentError> {
    let leaf = gpu.toned_leaf(element, draw, tone)?.clone();
    let size = gpu.original(element);
    let (x, y) = local(transform, range);
    let content = VisualDrawContent {
        local_aabb: Aabb::new(0.0, 0.0, size.w as f32, size.h as f32),
        command_list: leaf,
        interpolation_mode: D2D1_INTERPOLATION_MODE_LINEAR,
        mix_mode: mix_mode_of(mix),
    };
    Ok((content, place(x, y, size.w, size.h)))
}

fn fill_content(gpu: &mut GpuAtlas, rect: IRect) -> Result<VisualDrawContent, PresentError> {
    let list = gpu.fill((rect.w, rect.h))?.clone();
    Ok(VisualDrawContent::new_ex(
        Aabb::new(0.0, 0.0, rect.w as f32, rect.h as f32),
        list,
        D2D1_INTERPOLATION_MODE_LINEAR,
        D2D1_COMPOSITE_MODE_SOURCE_OVER,
    ))
}

fn group_of(mix: Mix) -> VisualGroup {
    VisualGroup::new(mix_mode_of(mix))
}

fn group_place(transform: Transform, range: Option<IRect>) -> Arrangement {
    let (x, y) = local(transform, range);
    let (w, h) = range.map_or((0, 0), |r| (r.w, r.h));
    place(x, y, w, h)
}

fn local(transform: Transform, range: Option<IRect>) -> (i64, i64) {
    let (x, y) = transform.offset();
    let (ox, oy) = range.map_or((0, 0), |r| (r.x, r.y));
    (x - ox, y - oy)
}

fn rect_place(r: IRect) -> Arrangement {
    place(r.x, r.y, r.w, r.h)
}

pub(crate) fn place(x: i64, y: i64, w: u32, h: u32) -> Arrangement {
    Arrangement {
        offset: Offset {
            x: x as f32,
            y: y as f32,
        },
        scale: LayoutScale::default(),
        size: Size {
            width: w as f32,
            height: h as f32,
        },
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
