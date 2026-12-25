//! 文字の区画の描画面の持ち主の取っ手の檻（付けた木の形・位置だけの変化・読み戻しの包み）。

use bevy_ecs::component::ComponentId;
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
    attach_area_with_one_line(world, &TextArea::flat(SIZE, (2.0, 1.0)))
}

fn attach_area_with_one_line(world: &mut World, area: &TextArea) -> (Entity, TextSurface) {
    let (window, slot) = spawn_slot(world);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);
    let mut surface = TextSurface::attach(world, &binding, area).expect("付ける");
    assert_eq!(
        sync_one_line(world, &mut surface, 0),
        1,
        "新しい行を記録する"
    );
    set_frame_time(world, at_ms(50));
    render_frame(world);
    (slot, surface)
}

/// 縦の送りの位置 `scroll` で 1 行を同期し、記録した行の数を返す。
fn sync_one_line(world: &mut World, surface: &mut TextSurface, scroll: i32) -> usize {
    let list = filled(world.resource::<GraphicsCore>(), FILL);
    let line = LineSpec {
        index: 0,
        key: line_key(),
        range: FILL,
    };
    surface
        .lines_mut()
        .sync(world, (0, scroll), &[line], &mut |_| {
            Ok(RecordedLine {
                list: list.clone(),
                content: FILL,
                range_independent: true,
                holds: Vec::new(),
            })
        })
        .expect("行の節の同期")
        .recorded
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

    surface.set_area(world, &TextArea::flat(SIZE, (40.0, 30.0)));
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
    let mut surface = TextSurface::attach(&mut world, &binding, &TextArea::flat(SIZE, (2.0, 1.0)))
        .expect("付ける");

    surface.set_area(&mut world, &TextArea::flat((50, 40), (2.0, 1.0)));
    let arrangement = world.get::<Arrangement>(slot).expect("配置");
    assert_eq!(
        (arrangement.size.width, arrangement.size.height),
        (50.0, 40.0)
    );
    assert_eq!((arrangement.offset.x, arrangement.offset.y), (2.0, 1.0));
    assert_eq!(surface.size(), (50, 40));
}

const MARGIN: Margin = Margin {
    left: 7,
    top: 5,
    right: 3,
    bottom: 4,
};

/// 端数の位置に在る、余白つきの文字の領域。
fn margined() -> TextArea {
    TextArea {
        margin: MARGIN,
        ..TextArea::flat(SIZE, (9.5, 8.25))
    }
}

fn size_and_offset(world: &World, entity: Entity) -> ((f32, f32), (f32, f32)) {
    let a = world.get::<Arrangement>(entity).expect("配置");
    assert_eq!(a.scale, LayoutScale::default(), "拡大 1");
    ((a.size.width, a.size.height), (a.offset.x, a.offset.y))
}

/// `entity` が持つ部品の集まり。
fn components(world: &World, entity: Entity) -> Vec<ComponentId> {
    let mut ids: Vec<_> = world
        .inspect_entity(entity)
        .expect("居る")
        .map(|(id, _)| id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn a_margin_puts_the_surface_on_an_untouchable_child_and_leaves_the_slot_at_the_region() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, surface) = attach_area_with_one_line(world, &margined());

    assert_eq!(size_and_offset(world, slot), ((32.0, 24.0), (9.5, 8.25)));
    assert_eq!(world.get::<HitTest>(slot), Some(&HitTest::bounds()));
    assert!(world.get::<OwnSurface>(slot).is_none());
    assert!(world.get::<ComposeMode>(slot).is_none());

    let owner = surface.owner();
    assert_ne!(owner, slot);
    assert_eq!(children(world, slot), vec![owner], "差し込み口の子は面だけ");
    assert_eq!(size_and_offset(world, owner), ((42.0, 33.0), (-7.0, -5.0)));
    assert_eq!(world.get::<HitTest>(owner), Some(&HitTest::none()));
    assert!(world.get::<OwnSurface>(owner).is_some());
    assert_eq!(world.get::<ComposeMode>(owner), Some(&surface.compose()));
    let scroll = surface.scroll_node();
    assert_eq!(children(world, owner), vec![scroll], "面の子は送りの節だけ");
    assert_eq!(
        size_and_offset(world, scroll).1,
        (7.0, 5.0),
        "送りの量 0＋余白"
    );

    assert_eq!(surface.slot_owner(), Some(slot));
    assert_eq!(surface.window_child(), None);
    assert_eq!(surface.size(), (42, 33));
    assert_eq!(surface.region_size(), SIZE);
    assert_eq!(surface.margin(), MARGIN);

    let px = surface.read_back(world).expect("読み戻し");
    assert_eq!(px.len(), 42 * 33 * 4, "読み戻しは面の本当の寸");
    let first = px.as_chunks::<4>().0.iter().position(|p| p[3] != 0);
    assert_eq!(
        first,
        Some((5 + FILL.top as usize) * 42 + 7 + FILL.left as usize),
        "行の墨は余白の分だけ右下から始まる"
    );
}

/// 余白が在っても、ポインタを受ける点と受ける実体が余白なしと同じ。
#[test]
fn a_margin_never_takes_the_pointer_outside_the_region() {
    let hits = |area: &TextArea| {
        let mut ecs = ecs_world();
        let world = ecs.world_mut();
        let (slot, _surface) = attach_area_with_one_line(world, area);
        let window = world.get::<ChildOf>(slot).expect("窓の子").parent();
        let mut hits = Vec::new();
        for y in 0..45 {
            for x in 0..55 {
                let point = PointF::new(x as f32 + 0.5, y as f32 + 0.5);
                if let Some(hit) = hit_test(world, window, point) {
                    assert_eq!(hit, slot, "受けるのは差し込み口だけ: ({x}, {y})");
                    hits.push((x, y));
                }
            }
        }
        hits
    };
    let flat = hits(&TextArea::flat(SIZE, margined().offset));
    assert!(!flat.is_empty() && flat.len() < 45 * 55, "{}", flat.len());
    assert_eq!(hits(&margined()), flat);
}

/// 同じ面のまま、領域か余白の幅が変わった回だけ全部の行を記録し直し、位置だけの回は差し込み口だけを動かす。
#[test]
fn a_margined_surface_follows_its_region_and_margin() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (slot, mut surface) = attach_area_with_one_line(world, &margined());
    let (owner, scroll) = (surface.owner(), surface.scroll_node());

    let moved = TextArea {
        offset: (20.5, 10.25),
        ..margined()
    };
    surface.set_area(world, &moved);
    assert_eq!(size_and_offset(world, slot), ((32.0, 24.0), (20.5, 10.25)));
    assert_eq!(size_and_offset(world, owner), ((42.0, 33.0), (-7.0, -5.0)));
    assert_eq!(sync_one_line(world, &mut surface, 0), 0, "位置だけの変化");

    let wider = TextArea {
        region_size: (40, 30),
        margin: Margin { left: 9, ..MARGIN },
        ..moved
    };
    surface.set_area(world, &wider);
    assert_eq!(size_and_offset(world, slot), ((40.0, 30.0), (20.5, 10.25)));
    assert_eq!(size_and_offset(world, owner), ((52.0, 39.0), (-9.0, -5.0)));
    assert_eq!(sync_one_line(world, &mut surface, 0), 1, "寸と余白の変化");
    assert_eq!(size_and_offset(world, scroll).1, (9.0, 5.0));
    assert_eq!(sync_one_line(world, &mut surface, -6), 0, "送りだけの変化");
    assert_eq!(size_and_offset(world, scroll).1, (9.0, -1.0), "送り＋余白");
    assert_eq!(
        (surface.size(), surface.region_size()),
        ((52, 39), (40, 30))
    );

    let gone = TextArea::flat((40, 30), (20.5, 10.25));
    surface.set_area(world, &gone);
    assert_eq!(surface.owner(), owner, "幅が 0 になっても持ち主は変えない");
    assert_eq!(size_and_offset(world, owner), ((40.0, 30.0), (0.0, 0.0)));
    assert_eq!(sync_one_line(world, &mut surface, 0), 1, "余白だけの変化");
    assert_eq!(size_and_offset(world, scroll).1, (0.0, 0.0));
}

#[test]
fn a_surface_made_without_a_margin_refuses_one_and_stays_at_the_region() {
    let mut world = World::new();
    let (window, slot) = spawn_slot(&mut world);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);
    let flat = TextArea::flat(SIZE, margined().offset);
    let mut surface = TextSurface::attach(&mut world, &binding, &flat).expect("付ける");

    let ((), events) = log_capture_kit::capture(|| surface.set_area(&mut world, &margined()));
    let errors = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .count();
    assert_eq!(errors, 1, "{events:?}");
    assert_eq!(surface.owner(), slot);
    assert_eq!(surface.margin(), Margin::default());
    assert_eq!(size_and_offset(&world, slot), ((32.0, 24.0), (9.5, 8.25)));
}

/// 片付けの後の差し込み口は、余白の有無によらず同じ部品・同じ配置で子を持たず、余白なしで付け直せる。
#[test]
fn releasing_a_margined_surface_leaves_the_slot_as_a_flat_one_does() {
    let mut ecs = ecs_world();
    let world = ecs.world_mut();
    let (flat_slot, flat) = attach_area_with_one_line(world, &TextArea::flat(SIZE, (2.0, 1.0)));
    flat.release(world);
    let (slot, surface) = attach_area_with_one_line(world, &margined());
    let (owner, scroll) = (surface.owner(), surface.scroll_node());
    let line = children(world, scroll)[0];
    surface.release(world);

    assert!(children(world, slot).is_empty());
    for part in [owner, scroll, line] {
        assert!(world.get_entity(part).is_err(), "面の部分木が残っている");
    }
    assert_eq!(
        world.get::<Arrangement>(slot),
        Some(&Arrangement::default())
    );
    assert_eq!(world.get::<HitTest>(slot), Some(&HitTest::bounds()));
    render_frame(world);
    assert_eq!(components(world, slot), components(world, flat_slot));

    let window = world.get::<ChildOf>(slot).expect("窓の子").parent();
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);
    let again =
        TextSurface::attach(world, &binding, &TextArea::flat(SIZE, (2.0, 1.0))).expect("付け直し");
    assert_eq!(again.owner(), slot);
    assert_eq!(children(world, slot), vec![again.scroll_node()]);
}

#[test]
fn attach_fails_without_panic_when_slot_entity_missing() {
    let mut world = World::new();
    let (window, slot) = spawn_slot(&mut world);
    world.despawn(slot);
    let binding = TextSlotBinding::new(slot, window, 1.0, SIZE, SIZE);

    let err = TextSurface::attach(&mut world, &binding, &TextArea::flat(SIZE, (0.0, 0.0)))
        .err()
        .expect("slot 不在で attach は Err を返す（panic しない）");
    assert!(matches!(err, TextLayerError::Device { .. }), "{err:?}");
}

#[test]
fn fixed_overlay_seam_is_type_only() {
    assert_eq!(std::mem::size_of::<FixedOverlaySeam>(), 0);
    assert_eq!(FixedOverlaySeam::default(), FixedOverlaySeam::default());
}
