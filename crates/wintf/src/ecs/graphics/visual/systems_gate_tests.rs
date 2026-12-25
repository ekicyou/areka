//! 描画の木の係（`update_draw_trees`）の変化の門: 描画の木に関わる変化が無いフレームは巡らず、
//! 巡らなかったフレームの答えは毎フレーム全部巡った答えと同じ。
//! 本物の登録を通すため `EcsWorld` の `PreRenderSurface` だけを回し、フレームの時刻を注入する。

use super::draw_content_test_support::solid_rect_content;
use super::promotion::Phase;
use super::*;
use crate::bindings::D2D_RECT_F;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::ecs::graphics::wuc_resource::WucGraphicsResource;
use crate::ecs::graphics::{FrameTime, GraphicsCore, SurfaceGraphicsDirty, VisualGraphics};
use crate::ecs::layout::{Arrangement, GlobalArrangement};
use crate::ecs::world::{EcsWorld, PreRenderSurface};
use crate::ecs::{Offset, Size, Window};
use bevy_ecs::hierarchy::ChildOf;
use windows_numerics::Matrix3x2;

const DT_MS: i64 = 125;

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn device_world(gate_off: bool) -> EcsWorld {
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let core = GraphicsCore::new().expect("GraphicsCore");
    let wuc = WucGraphicsResource::new(core.d2d_device().expect("d2d_device").get()).expect("WUC");
    world.insert_resource(core);
    world.insert_resource(wuc);
    world.insert_resource(DrawTreeGateProbe {
        gate_off,
        rounds: 0,
    });
    ecs
}

fn placed(x: f32, y: f32, w: f32, h: f32) -> (Arrangement, GlobalArrangement) {
    (
        Arrangement {
            offset: Offset { x, y },
            size: Size {
                width: w,
                height: h,
            },
            ..Default::default()
        },
        GlobalArrangement {
            transform: Matrix3x2::translation(x, y),
            bounds: crate::ecs::types::Rect {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
        },
    )
}

struct Ids {
    window: Entity,
    owner: Entity,
    a: Entity,
    b: Entity,
}

/// 窓 → 持ち主（100×100）→ [節 B (50,50)・節 A (10,10)]。
fn scene(world: &mut World) -> Ids {
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Visual::default(),
            placed(0.0, 0.0, 100.0, 100.0),
            ChildOf(window),
        ))
        .id();
    let b = world
        .spawn((
            Visual::default(),
            solid_rect_content(rect(0.0, 0.0, 4.0, 4.0)),
            placed(50.0, 50.0, 4.0, 4.0),
            ChildOf(owner),
        ))
        .id();
    let a = world
        .spawn((
            Visual::default(),
            solid_rect_content(rect(0.0, 0.0, 4.0, 4.0)),
            placed(10.0, 10.0, 4.0, 4.0),
            ChildOf(owner),
        ))
        .id();
    Ids {
        window,
        owner,
        a,
        b,
    }
}

fn frame(world: &mut World, k: i64) {
    world.insert_resource(FrameTime(dola::time::testing::at_ms(k * DT_MS)));
    world.run_schedule(PreRenderSurface);
}

fn rounds(world: &World) -> u32 {
    world.resource::<DrawTreeGateProbe>().rounds
}

fn phase(world: &World, e: Entity) -> Phase {
    world.get::<AutoPromotion>(e).unwrap().rule.phase()
}

/// COM の番地を除いた描く命令の写し（2 つの世界で比べられる形）。
pub(super) fn command_shape(c: &DrawCommand) -> String {
    match c {
        DrawCommand::Draw(d) => format!(
            "draw {:?} h={} v={} m={:?} a={:?} i={:?} mix={:?} r={}",
            d.entity,
            d.hash,
            d.version,
            d.world_mat,
            d.world_aabb,
            d.interpolation_mode,
            d.mix_mode,
            d.range_independent
        ),
        DrawCommand::PushClipRect(r) => {
            format!("clip {:?} v={} a={:?}", r.entity, r.version, r.world_aabb)
        }
        DrawCommand::PushClipGeometry(g) => format!(
            "geo {:?} v={} m={:?} a={:?}",
            g.entity, g.version, g.world_mat, g.world_aabb
        ),
        DrawCommand::PushOpacity(o) => format!(
            "opacity {:?} v={} o={} a={:?}",
            o.entity, o.version, o.opacity, o.world_aabb
        ),
        DrawCommand::PushGroup(g) => format!(
            "group {:?} v={} mix={:?} o={} s={:?} m={:?} l={:?} a={:?}",
            g.entity,
            g.version,
            g.mix,
            g.opacity,
            g.sampling,
            g.world_mat,
            g.local_aabb,
            g.world_aabb
        ),
        DrawCommand::PopClipRect => "pop clip".into(),
        DrawCommand::PopClipGeometry => "pop geo".into(),
        DrawCommand::PopOpacity => "pop opacity".into(),
        DrawCommand::PopGroup => "pop group".into(),
    }
}

/// 描画の木の係が書く物と、それを受けて描き直しの印が最後に変わった時点の全部。
fn snapshot(world: &mut World) -> Vec<String> {
    let mut visuals: Vec<Entity> = world
        .query_filtered::<Entity, With<Visual>>()
        .iter(world)
        .collect();
    visuals.sort();
    visuals
        .into_iter()
        .map(|e| {
            let r = world.entity(e);
            let tree = r.get_ref::<DrawTree>().map(|t| {
                (
                    t.commands.iter().map(command_shape).collect::<Vec<_>>(),
                    t.device_px,
                    t.unit_rect.is_some(),
                    t.last_changed().get(),
                )
            });
            let placement = r
                .get_ref::<SurfacePlacement>()
                .map(|p| (format!("{:?}", *p), p.last_changed().get()));
            format!(
                "{e:?} wv={:?} ver={:?} phase={:?} vg={} dirty={:?} placement={placement:?} tree={tree:?}",
                r.get::<WorldVisual>(),
                r.get::<VisualVersion>(),
                r.get::<AutoPromotion>().map(|a| a.rule.phase()),
                r.contains::<VisualGraphics>(),
                r.get_ref::<SurfaceGraphicsDirty>()
                    .map(|d| d.last_changed().get()),
            )
        })
        .collect()
}

/// 変化の無いフレームは巡らない（tick の門の心拍で回るフレームも同じ）。変化のあるフレームは巡る。
#[test]
fn unchanged_frames_skip_the_traversal() {
    let mut ecs = device_world(false);
    let world = ecs.world_mut();
    let ids = scene(world);
    frame(world, 0);
    frame(world, 1);
    let before = rounds(world);
    for k in 2..10 {
        frame(world, k);
    }
    assert_eq!(rounds(world), before, "変化が無ければ巡らない");

    world.get_mut::<Visual>(ids.b).unwrap().opacity = 0.5;
    frame(world, 10);
    assert_eq!(rounds(world), before + 1, "変化のあるフレームは巡る");
    frame(world, 11);
    assert_eq!(
        rounds(world),
        before + 1,
        "変化の次のフレームはまた巡らない"
    );
}

/// 自動の持ち主が居る間は、変化が無くても巡る（落ち着いて戻すのは時刻で進む）。
#[test]
fn frames_with_auto_owners_keep_traversing_until_demoted() {
    let mut ecs = device_world(false);
    let world = ecs.world_mut();
    let ids = scene(world);
    let mut k = 0;
    while phase(world, ids.a) != Phase::Active {
        assert!(k < 24, "上がらない");
        world
            .get_mut::<VisualDrawContent>(ids.a)
            .unwrap()
            .set_changed();
        frame(world, k);
        k += 1;
    }
    let mut quiet = 0;
    while phase(world, ids.a) != Phase::Node {
        assert!(quiet < 80, "落ち着いても戻らない");
        let before = rounds(world);
        frame(world, k);
        assert_eq!(rounds(world), before + 1, "自動の持ち主が居る間は巡る");
        k += 1;
        quiet += 1;
    }
    for _ in 0..3 {
        frame(world, k);
        k += 1;
    }
    let before = rounds(world);
    for _ in 0..5 {
        frame(world, k);
        k += 1;
    }
    assert_eq!(rounds(world), before, "戻して落ち着いた後は巡らない");
}

/// 門の見張り: 門を通す世界と毎フレーム全部巡る世界に同じ変化の列を与え、毎フレームの答えが同じ。
#[test]
fn gated_frames_match_full_traversal_every_frame() {
    let mut gated = device_world(false);
    let mut full = device_world(true);
    let g = scene(gated.world_mut());
    let f = scene(full.world_mut());
    assert_eq!(
        (g.window, g.owner, g.a, g.b),
        (f.window, f.owner, f.a, f.b),
        "2 つの世界で同じ実体"
    );
    let ids = g;
    let mut k = 0i64;
    let mut run = |change: &dyn Fn(&mut World), frames: usize| {
        step(&mut gated, &mut full, &mut k, change, frames)
    };
    let (owner, a, b, window) = (ids.owner, ids.a, ids.b, ids.window);
    run(&|_| {}, 4);
    for _ in 0..12 {
        run(
            &|w| {
                w.get_mut::<VisualDrawContent>(a).unwrap().set_changed();
            },
            1,
        );
    }
    run(
        &|w| {
            let mut ga = w.get_mut::<GlobalArrangement>(owner).unwrap();
            ga.transform = Matrix3x2 {
                m11: 1.5,
                m22: 1.5,
                ..Matrix3x2::identity()
            };
            ga.bounds = crate::ecs::types::Rect {
                left: 0.0,
                top: 0.0,
                right: 150.0,
                bottom: 150.0,
            };
        },
        3,
    );
    run(&|_| {}, 70);
    run(&|w| w.get_mut::<Visual>(b).unwrap().opacity = 0.5, 3);
    run(
        &|w| {
            w.entity_mut(b).insert(VisualTransform::default());
        },
        2,
    );
    run(
        &|w| w.get_mut::<VisualTransform>(b).unwrap().0.rotation = 0.25,
        3,
    );
    run(
        &|w| w.get_mut::<Arrangement>(b).unwrap().offset = Offset { x: 30.0, y: 20.0 },
        3,
    );
    run(
        &|w| {
            w.spawn((
                Name::new("c"),
                Visual::default(),
                solid_rect_content(rect(0.0, 0.0, 8.0, 8.0)),
                placed(60.0, 10.0, 8.0, 8.0),
                ChildOf(owner),
            ));
        },
        3,
    );
    run(
        &|w| {
            let c = named(w, "c");
            w.spawn((
                Visual::default(),
                OwnSurface,
                placed(2.0, 2.0, 4.0, 4.0),
                ChildOf(c),
            ));
        },
        3,
    );
    run(
        &|w| {
            let c = named(w, "c");
            w.get_mut::<Visual>(c).unwrap().is_visible = false;
        },
        3,
    );
    run(
        &|w| {
            let c = named(w, "c");
            w.get_mut::<Visual>(c).unwrap().is_visible = true;
        },
        3,
    );
    run(
        &|w| {
            let c = named(w, "c");
            w.entity_mut(c).remove::<VisualDrawContent>();
        },
        3,
    );
    run(
        &|w| {
            w.entity_mut(b).despawn();
        },
        3,
    );
    run(
        &|w| {
            w.entity_mut(a).insert(ChildOf(window));
        },
        3,
    );
    run(
        &|w| {
            let c = named(w, "c");
            w.entity_mut(c).despawn();
        },
        4,
    );
}

fn named(world: &mut World, name: &str) -> Entity {
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap()
}

fn step(
    gated: &mut EcsWorld,
    full: &mut EcsWorld,
    k: &mut i64,
    change: &dyn Fn(&mut World),
    frames: usize,
) {
    for i in 0..frames {
        for ecs in [&mut *gated, &mut *full] {
            let world = ecs.world_mut();
            if i == 0 {
                change(world);
            }
            frame(world, *k);
        }
        assert_eq!(
            snapshot(gated.world_mut()),
            snapshot(full.world_mut()),
            "k={k}"
        );
        *k += 1;
    }
}
