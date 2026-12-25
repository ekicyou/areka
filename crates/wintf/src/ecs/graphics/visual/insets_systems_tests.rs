//! 描画面の余白の変化と、描画面を作る係・木を組む係・描く係・ずらしを書く係の配線。
//! 窓は出さず、`PreRenderSurface` から `Composition` までのうち要る段だけを回す。配置の伝播は回さないので `GlobalArrangement` は手で置く。

use super::draw::emit_test_support::{BLUE, RED, solid_on};
use super::promotion::Phase;
use super::systems_gate_tests::command_shape;
use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, D2D_RECT_F};
use crate::ecs::graphics::damage::DAMAGE_TARGET;
use crate::ecs::graphics::wuc_resource::WucGraphicsResource;
use crate::ecs::graphics::{FrameTime, GraphicsCommandList, GraphicsCore, SurfaceCreationStats};
use crate::ecs::layout::{Arrangement, GlobalArrangement, LayoutScale};
use crate::ecs::test_support::capture_under_filter;
use crate::ecs::types::InsetsPx;
use crate::ecs::window::WindowInsets;
use crate::ecs::world::{Composition, EcsWorld, PreRenderSurface, RenderSurface};
use crate::ecs::{Offset, Size, Window};
use crate::numerics::Aabb;
use log_capture_kit::{LineFormat, capture_lines};

fn insets(left: i32, top: i32, right: i32, bottom: i32) -> SurfaceInsets {
    SurfaceInsets(InsetsPx {
        left,
        top,
        right,
        bottom,
    })
}

/// 装置と WUC の資源を入れた世界。フレームの時刻は外す（上げ下げの判断をしない）。
fn device_world() -> EcsWorld {
    // SAFETY: Windows API 境界。このスレッドを MTA に入れるだけ。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let core = GraphicsCore::new().expect("GraphicsCore");
    let wuc = WucGraphicsResource::new(core.d2d_device().expect("d2d_device").get()).expect("WUC");
    world.insert_resource(core);
    world.insert_resource(wuc);
    world.remove_resource::<FrameTime>();
    ecs
}

fn arranged(x: f32, y: f32, w: f32, h: f32, scale: f32) -> (Arrangement, GlobalArrangement) {
    let arrangement = Arrangement {
        offset: Offset { x, y },
        scale: LayoutScale { x: scale, y: scale },
        size: Size {
            width: w,
            height: h,
        },
    };
    (arrangement, GlobalArrangement::default() * arrangement)
}

/// 倍率 1・大きさ 40×20 の持ち主。
fn owner(world: &mut World) -> Entity {
    let window = world.spawn(Window::default()).id();
    let place = arranged(0.0, 0.0, 40.0, 20.0, 1.0);
    world
        .spawn((Visual::default(), place, ChildOf(window)))
        .id()
}

/// `parent` の下の `(x, y)` に、4×4 の色 `bgra` の節を置く。
fn node(world: &mut World, parent: Entity, x: f32, y: f32, bgra: [u8; 4]) -> Entity {
    let square = D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: 4.0,
        bottom: 4.0,
    };
    let core = world.resource::<GraphicsCore>();
    let content = solid_on(core.device_context().unwrap().get(), square, bgra);
    let place = arranged(x, y, 4.0, 4.0, 1.0);
    world
        .spawn((Visual::default(), content, place, ChildOf(parent)))
        .id()
}

/// 1 フレームぶん回し、描画面を描いた理由を返す（描かない回は空）。
fn frame(world: &mut World) -> Vec<String> {
    let log = capture_under_filter(&format!("{DAMAGE_TARGET}=debug"), || {
        world.run_schedule(PreRenderSurface);
        world.run_schedule(RenderSurface);
    });
    log.lines()
        .filter(|l| l.contains("[render_surface] damage"))
        .map(|l| {
            let reason = l.split("reason=\"").nth(1).unwrap_or_default();
            reason.split('"').next().unwrap_or_default().to_owned()
        })
        .collect()
}

fn pixel(world: &World, owner: Entity, x: u32, y: u32) -> [u8; 4] {
    let surface = world.get::<SurfaceGraphics>(owner).unwrap();
    surface.composite().unwrap().read_pixel(x, y).unwrap()
}

/// (作った数, 作り直した数, 描く列の変化の時点)。
fn made(world: &World, owner: Entity) -> (u32, u32, u32) {
    let stats = world.resource::<SurfaceCreationStats>();
    let tree = world.entity(owner).get_ref::<DrawTree>().unwrap();
    (
        stats.created_count as u32,
        stats.resize_count as u32,
        tree.last_changed().get(),
    )
}

fn set(world: &mut World, owner: Entity, value: SurfaceInsets) {
    let mut e = world.entity_mut(owner);
    match e.get_mut::<SurfaceInsets>() {
        Some(mut now) => {
            now.set_if_neq(value);
        }
        None => {
            e.insert(value);
        }
    }
}

/// 根の列が描く実体。
fn drawn(world: &World, owner: Entity) -> Vec<Entity> {
    let tree = world.get::<DrawTree>(owner).unwrap();
    let draws = tree.commands.iter().filter_map(|c| match c {
        DrawCommand::Draw(d) => Some(d.entity),
        _ => None,
    });
    draws.collect()
}

#[test]
fn each_change_of_the_insets_redraws_the_surface_once() {
    let mut ecs = device_world();
    let world = ecs.world_mut();
    let owner = owner(world);
    let inside = node(world, owner, 2.0, 2.0, RED);
    let above = node(world, owner, 10.0, -6.0, BLUE);
    assert_eq!(frame(world), ["first"]);
    assert_eq!(drawn(world, owner), [inside]);
    assert_eq!(pixel(world, owner, 3, 3), RED);

    set(world, owner, insets(0, 8, 6, 0));
    let before = made(world, owner);
    assert_eq!(frame(world), ["recreated"], "広がった回");
    let wide = made(world, owner);
    assert_eq!((wide.0, wide.1), (before.0, before.1 + 1));
    assert_ne!(wide.2, before.2);
    assert_eq!(world.get::<SurfaceGraphics>(owner).unwrap().size, (46, 28));
    assert_eq!(drawn(world, owner), [inside, above]);
    assert_eq!(pixel(world, owner, 3, 11), RED);
    assert_eq!(pixel(world, owner, 11, 3), BLUE, "上の余白の中");

    set(world, owner, insets(6, 0, 0, 8));
    assert_eq!(frame(world), ["scale"], "原点だけが動いた回");
    let moved = made(world, owner);
    assert_eq!((moved.0, moved.1), (wide.0, wide.1), "作り直さない");
    assert_ne!(moved.2, wide.2, "列を組み直す");
    assert_eq!(drawn(world, owner), [inside]);
    assert_eq!(pixel(world, owner, 9, 3), RED);

    set(world, owner, insets(6, 0, 0, 8));
    assert!(frame(world).is_empty(), "同じ値");
    assert_eq!(made(world, owner), moved, "同じ値なら何もしない");

    set(world, owner, insets(0, 0, 0, 0));
    assert_eq!(frame(world), ["recreated"], "0 に戻した回");
    assert_eq!(world.get::<SurfaceGraphics>(owner).unwrap().size, (40, 20));
    assert_eq!(pixel(world, owner, 3, 3), RED);
    assert!(frame(world).is_empty(), "落ち着いた後");
}

#[test]
fn an_origin_change_redraws_an_owner_without_a_tree() {
    let mut ecs = device_world();
    let world = ecs.world_mut();
    let owner = owner(world);
    world
        .entity_mut(owner)
        .insert((GraphicsCommandList::empty(), insets(4, 0, 2, 0)));
    assert_eq!(frame(world), ["first"]);
    assert!(frame(world).is_empty());
    set(world, owner, insets(2, 0, 4, 0));
    assert_eq!(frame(world), ["scale"]);
    assert!(frame(world).is_empty());
}

/// 余白は物理の幅なので、倍率だけが変わっても見せる範囲（DIP）は変わる。
#[test]
fn a_scale_change_moves_the_view_only_with_insets() {
    let mut ecs = device_world();
    let world = ecs.world_mut();
    let (wide, plain) = (owner(world), owner(world));
    set(world, wide, insets(10, 0, 0, 0));
    let inside = node(world, wide, 2.0, 2.0, RED);
    let outside = node(world, wide, -12.0, 2.0, BLUE);
    node(world, plain, 2.0, 2.0, RED);
    frame(world);
    assert_eq!(drawn(world, wide), [inside, outside]);
    let before = made(world, plain).2;

    for owner in [wide, plain] {
        let global = arranged(0.0, 0.0, 40.0, 20.0, 2.0).1;
        world.entity_mut(owner).insert(global);
    }
    frame(world);
    assert_eq!(drawn(world, wide), [inside], "-5 より左は見せない");
    assert_eq!(
        made(world, plain).2,
        before,
        "余白の無い持ち主は組み直さない"
    );
    let rebuilt = made(world, wide).2;
    // 位置だけの変化では、余白の在る持ち主も組み直さない。
    let global = arranged(9.0, 5.0, 40.0, 20.0, 2.0).1;
    world.entity_mut(wide).insert(global);
    assert!(frame(world).is_empty());
    assert_eq!(made(world, wide).2, rebuilt);
}

#[test]
fn an_owner_without_the_component_keeps_its_size_view_and_commands() {
    let run = |component: Option<SurfaceInsets>| {
        let mut ecs = device_world();
        let world = ecs.world_mut();
        let owner = owner(world);
        if let Some(value) = component {
            world.entity_mut(owner).insert(value);
        }
        let faded = node(world, owner, 38.0, 18.0, RED);
        world.get_mut::<Visual>(faded).unwrap().opacity = 0.5;
        for (x, y) in [(-6.0, 2.0), (2.0, -6.0), (42.0, 2.0), (2.0, 22.0)] {
            node(world, owner, x, y, BLUE);
        }
        frame(world);
        assert_eq!(drawn(world, owner), [faded], "外の節は間引く");
        let tree = world.get::<DrawTree>(owner).unwrap();
        let layer = tree.commands.iter().find_map(|c| match c {
            DrawCommand::PushOpacity(o) => Some(o.world_aabb),
            _ => None,
        });
        let cut = Aabb::new(38.0, 18.0, 40.0, 20.0);
        assert_eq!(layer, Some(cut), "層は持ち主の大きさの矩形で切る");
        let shapes: Vec<_> = tree.commands.iter().map(command_shape).collect();
        (shapes, world.get::<SurfaceGraphics>(owner).unwrap().size)
    };
    let plain = run(None);
    assert_eq!(plain.1, (40, 20));
    assert_eq!(plain, run(Some(SurfaceInsets::default())));
}

/// 上げ下げの判断も広げた描画面で行い、上げた持ち主の置き場は余白を含む描画面の画素で決まる。
#[test]
fn a_busy_node_in_the_insets_is_promoted_at_its_place_on_the_surface() {
    let place = |world: &World, e: Entity| match world.get::<SurfacePlacement>(e)?.0 {
        PlacementKind::Auto { origin_px, .. } => Some(origin_px),
        _ => None,
    };
    let run = |value: SurfaceInsets| {
        let mut ecs = device_world();
        let world = ecs.world_mut();
        let owner = owner(world);
        let busy = node(world, owner, -8.0, 8.0, BLUE);
        set(world, owner, value);
        for i in 0..16 {
            world.insert_resource(FrameTime(dola::time::testing::at_ms(i * 125)));
            let mut content = world.get_mut::<VisualDrawContent>(busy).unwrap();
            content.set_changed();
            frame(world);
        }
        let phase = world.get::<AutoPromotion>(busy).unwrap().rule.phase();
        let first = place(world, busy);
        if first.is_some() {
            set(world, owner, insets(12, 2, 8, 0));
            frame(world);
        }
        (phase, first, place(world, busy))
    };
    let (phase, first, moved) = run(insets(20, 0, 0, 2));
    assert_eq!(phase, Phase::Active);
    let (x, y) = first.expect("置き場");
    // 節の左上は描画面の (12, 8)。置き場はにじみの幅だけ外から始まる。
    assert!((8..=12).contains(&x) && (4..=8).contains(&y), "({x}, {y})");
    assert_eq!(moved, Some((x - 8, y + 2)), "原点の動きに付いて来る");
    assert_eq!(
        run(insets(0, 0, 0, 0)),
        (Phase::Node, None, None),
        "描画面の外"
    );
}

/// 上げた子は余白つきの描画面の左上から数えて置くので、余白が変わっても画面の上の絵は動かない。
#[test]
fn a_promoted_child_stays_on_screen_while_the_insets_change() {
    let mut ecs = device_world();
    let world = ecs.world_mut();
    let owner = owner(world);
    let window = world.get::<ChildOf>(owner).unwrap().parent();
    world
        .entity_mut(window)
        .insert((Visual::default(), VisualGraphics::default()));
    let busy = node(world, owner, 8.0, 6.0, BLUE);
    let step = |world: &mut World| {
        frame(world);
        world.run_schedule(Composition);
    };
    for i in 0..16 {
        world.insert_resource(FrameTime(dola::time::testing::at_ms(i * 125)));
        let mut content = world.get_mut::<VisualDrawContent>(busy).unwrap();
        content.set_changed();
        step(world);
    }
    let phase = world.get::<AutoPromotion>(busy).unwrap().rule.phase();
    assert_eq!(phase, Phase::Active);

    // 立つ矩形の左上から数えた、上げた子の絵の左上。窓は余白の分だけ左上へ広がる。
    let seen = |world: &World, (left, top): (i32, i32)| {
        let (w, h) = world.get::<SurfaceGraphics>(busy).unwrap().size;
        let inked = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .find(|&(x, y)| pixel(world, busy, x, y) == BLUE);
        let (x, y) = inked.expect("上げた子の絵");
        let mut at = (x as f32 - left as f32, y as f32 - top as f32);
        for e in [window, owner, busy] {
            let visual = world.get::<VisualGraphics>(e).unwrap().visual().unwrap();
            let offset = visual.get().Offset().unwrap();
            at = (at.0 + offset.x, at.1 + offset.y);
        }
        at
    };
    assert_eq!(seen(world, (0, 0)), (8.0, 6.0));
    for (left, top) in [(20, 3), (21, 2), (5, 30), (0, 0), (1, 1)] {
        let value = insets(left, top, 6, 2);
        set(world, owner, value);
        world.entity_mut(window).insert(WindowInsets(value.0));
        step(world);
        let root = world
            .get::<VisualGraphics>(window)
            .unwrap()
            .visual()
            .unwrap();
        let offset = root.get().Offset().unwrap();
        assert_eq!((offset.x, offset.y), (left as f32, top as f32), "同じ回");
        assert_eq!(seen(world, (left, top)), (8.0, 6.0), "({left}, {top})");
    }
}

#[test]
fn an_unsupported_owner_is_reported_once_while_it_lasts() {
    let mut ecs = device_world();
    let world = ecs.world_mut();
    let warned = |world: &mut World| -> Vec<String> {
        let ((), lines) = capture_lines(LineFormat::LevelFields, || {
            world.run_schedule(PreRenderSurface)
        });
        let ours = |l: &String| l.starts_with("level=WARN") && l.contains("余白");
        lines.into_iter().filter(ours).collect()
    };
    let owner = owner(world);
    let child = node(world, owner, 2.0, 2.0, RED);
    set(world, owner, insets(4, 4, 4, 4));
    assert!(warned(world).is_empty(), "制約を守る持ち主");

    let clip = |clip| Visual {
        clip,
        ..Default::default()
    };
    let once = |world: &mut World, shape: &str| {
        let lines = warned(world);
        assert_eq!(lines.len(), 1, "{shape}: {lines:?}");
        assert!(lines[0].contains(shape), "{shape}: {lines:?}");
        // 続く間は、木を組み直す回にも繰り返さない。
        world.get_mut::<Visual>(child).unwrap().set_changed();
        assert!(warned(world).is_empty(), "{shape}: 繰り返す");
    };
    world
        .entity_mut(owner)
        .insert(clip(Some(crate::ecs::graphics::ClipShape::Rectangle)));
    once(world, "clip");
    world
        .entity_mut(owner)
        .insert((clip(None), VisualTransform::default(), OwnSurface));
    once(world, "transform");
    world.entity_mut(owner).remove::<VisualTransform>();
    let below = world.spawn((Visual::default(), ChildOf(child))).id();
    once(world, "owner_below");
    world.entity_mut(below).despawn();
    world
        .entity_mut(owner)
        .insert(SurfacePlacement(PlacementKind::Auto {
            origin_px: (0, 0),
            size_px: (1, 1),
        }));
    once(world, "placement");

    // 節を持たない持ち主の直下の持ち主。
    let bare = self::owner(world);
    world.spawn((Visual::default(), ChildOf(bare)));
    set(world, bare, insets(0, 0, 0, 0));
    assert!(warned(world).is_empty(), "0 の間は何もずれない");
    set(world, bare, insets(1, 0, 0, 0));
    assert_eq!(warned(world).len(), 1);
}
