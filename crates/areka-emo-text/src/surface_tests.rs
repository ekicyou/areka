//! 文字の区画の描画面の持ち主の取っ手の檻（付けた木の形・位置だけの変化・読み戻しの包み）。

use bevy_ecs::hierarchy::Children;
use dola::time::testing::at_ms;
use wintf::ecs::pointer::{OnPointerPressed, Phase, PointerState, dispatch_pointer_events};
use wintf::ecs::{GlobalArrangement, GraphicsCommandList, GraphicsCore, PointF, Window, hit_test};

use super::*;
use crate::actor::test_support::{
    damage_row, ecs_world, read_container, render_frame, set_frame_time,
};
use crate::canvas::{GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects};
use crate::viewbox::{LineKey, LineSpec, PxRect};
use crate::viewbox_draw::nodes::RecordedLine;
use crate::viewbox_draw::test_support::filled;

const SIZE: (u32, u32) = (32, 24);
const FILL: PxRect = PxRect {
    left: 4,
    top: 6,
    right: 20,
    bottom: 14,
};

/// emo-present の差し込み口の形（名前・`Visual`・当たり）を窓の子に置く。返り値は (窓, 差し込み口)。
fn spawn_slot(world: &mut World) -> (Entity, Entity) {
    let window = world.spawn(Window::default()).id();
    let slot = world
        .spawn((
            Name::new("emo-text-layer-slot"),
            Visual::default(),
            HitTest::bounds(),
            ChildOf(window),
        ))
        .id();
    world.flush();
    (window, slot)
}

fn children(world: &World, entity: Entity) -> Vec<Entity> {
    world
        .get::<Children>(entity)
        .map(|c| c.iter().collect())
        .unwrap_or_default()
}

fn line_key() -> LineKey {
    let resident = Resident {
        transform: RegionTransform::translation(0.0, 0.0),
        content: ResidentContent::GlyphRun(GlyphRunContent {
            glyphs: Vec::new().into(),
            size: (0.0, 0.0),
        }),
        effects: TextEffects::default(),
    };
    LineKey::new(0, &resident, 1.0)
}

/// 差し込み口に付けて 1 行を同期し、最初の合成まで回す。返り値は (差し込み口, 取っ手)。
fn attach_with_one_line(world: &mut World) -> (Entity, TextSurface) {
    let (window, slot) = spawn_slot(world);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);
    let mut surface = TextSurface::attach(world, &binding, SIZE, (2.0, 1.0)).expect("付ける");
    let list = filled(world.resource::<GraphicsCore>(), FILL);
    let Kind::Slot(lines) = &mut surface.kind else {
        panic!("差し込み口の区画");
    };
    let line = LineSpec {
        index: 0,
        key: line_key(),
        range: FILL,
    };
    lines
        .sync(world, (0, 0), &[line], &mut |_| {
            Ok(RecordedLine {
                list: list.clone(),
                content: FILL,
                range_independent: true,
            })
        })
        .expect("行の節の同期");
    set_frame_time(world, at_ms(50));
    render_frame(world);
    (slot, surface)
}

#[test]
fn attached_region_subtree_is_only_the_scroll_node_and_its_line_nodes() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, surface) = attach_with_one_line(world);

    assert!(
        world.get::<OwnSurface>(slot).is_some(),
        "差し込み口が描画面の持ち主"
    );
    let arrangement = world.get::<Arrangement>(slot).expect("配置");
    assert_eq!(
        (arrangement.size.width, arrangement.size.height),
        (SIZE.0 as f32, SIZE.1 as f32)
    );
    assert_eq!((arrangement.offset.x, arrangement.offset.y), (2.0, 1.0));
    assert_eq!(arrangement.scale, LayoutScale::default(), "拡大 1");
    assert!(world.get::<GraphicsCommandList>(slot).is_none());
    assert_eq!(world.get::<HitTest>(slot), Some(&HitTest::bounds()));
    assert_eq!(
        world.get::<Name>(slot).map(Name::as_str),
        Some("emo-text-layer-slot")
    );

    let scroll = surface.scroll_node();
    assert_eq!(
        children(world, slot),
        vec![scroll],
        "持ち主の子は送りの節だけ"
    );
    assert_eq!(world.get::<HitTest>(scroll), Some(&HitTest::none()));
    let lines = children(world, scroll);
    assert_eq!(lines.len(), 1, "送りの節の子は行の節だけ");
    assert!(children(world, lines[0]).is_empty(), "行の節は子を持たない");

    let px = surface.read_back(world).expect("入れ物の読み戻し");
    assert_eq!(px, read_container(world, slot), "読み戻しは入れ物の画素");
    assert!(
        px.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
        "行の墨が読める"
    );
}

/// 押下を受けた窓の手の記録（送り手, 受けた entity）。
#[derive(Resource, Default)]
struct Pressed(Vec<(Entity, Entity)>);

fn record_bubble(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    if matches!(ev, Phase::Bubble(_)) {
        world.resource_mut::<Pressed>().0.push((sender, entity));
    }
    false
}

/// 区画の中の点は差し込み口に当たり（送りの節・行の節には当たらない）、押下は差し込み口から
/// 窓の押下の手へ泡立って届く。
#[test]
fn press_inside_the_region_hits_the_slot_and_bubbles_to_the_window() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, surface) = attach_with_one_line(world);
    let window = world.get::<ChildOf>(slot).expect("窓の子").parent();
    let lines = children(world, surface.scroll_node());
    assert_eq!(lines.len(), 1, "行の節が 1 つ在る");

    let bounds = world
        .get::<GlobalArrangement>(slot)
        .expect("全体の配置")
        .bounds;
    let x = bounds.left + FILL.left as f32 + 1.0;
    let y = bounds.top + FILL.top as f32 + 1.0;
    assert_eq!(
        hit_test(world, window, PointF::new(x, y)),
        Some(slot),
        "行の墨の上でも当たるのは差し込み口"
    );

    world.init_resource::<Pressed>();
    world
        .entity_mut(window)
        .insert(OnPointerPressed(record_bubble));
    world.entity_mut(slot).insert(PointerState {
        left_down: true,
        ..Default::default()
    });
    dispatch_pointer_events(world);
    assert_eq!(
        world.resource::<Pressed>().0,
        vec![(slot, window)],
        "押下は差し込み口から窓の手へ泡立つ"
    );
}

#[test]
fn position_only_change_logs_no_region_damage_or_skips() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, mut surface) = attach_with_one_line(world);

    surface.set_offset(world, (40.0, 30.0));
    let arrangement = world.get::<Arrangement>(slot).expect("配置");
    assert_eq!((arrangement.offset.x, arrangement.offset.y), (40.0, 30.0));
    assert_eq!(
        (arrangement.size.width, arrangement.size.height),
        (SIZE.0 as f32, SIZE.1 as f32),
        "寸は変えない"
    );

    set_frame_time(world, at_ms(100));
    let events = render_frame(world);
    if let Some(row) = damage_row(world, &events, slot) {
        assert_eq!(row.field_str("mode"), Some("skip"), "{row:?}");
    }
}

#[test]
fn size_rewrite_keeps_the_position() {
    let mut world = World::new();
    let (window, slot) = spawn_slot(&mut world);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);
    let mut surface = TextSurface::attach(&mut world, &binding, SIZE, (2.0, 1.0)).expect("付ける");

    surface.set_size(&mut world, (50, 40));
    let arrangement = world.get::<Arrangement>(slot).expect("配置");
    assert_eq!(
        (arrangement.size.width, arrangement.size.height),
        (50.0, 40.0)
    );
    assert_eq!((arrangement.offset.x, arrangement.offset.y), (2.0, 1.0));
    assert_eq!(surface.size(), (50, 40));
}

#[test]
fn attach_fails_without_panic_when_slot_entity_missing() {
    let mut world = World::new();
    let (window, slot) = spawn_slot(&mut world);
    world.despawn(slot);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);

    let err = TextSurface::attach(&mut world, &binding, SIZE, (0.0, 0.0))
        .err()
        .expect("slot 不在で attach は Err を返す（panic しない）");
    assert!(matches!(err, TextLayerError::Device { .. }), "{err:?}");
}

#[test]
fn fixed_overlay_seam_is_type_only() {
    assert_eq!(std::mem::size_of::<FixedOverlaySeam>(), 0);
    assert_eq!(FixedOverlaySeam::default(), FixedOverlaySeam::default());
}
