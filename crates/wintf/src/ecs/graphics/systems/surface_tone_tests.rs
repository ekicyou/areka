use super::*;
use crate::com::display_config::MonitorOutput;
use crate::ecs::App;
use crate::ecs::graphics::color::ComposeMode;
use crate::ecs::graphics::composite::SurfaceComposite;
use crate::ecs::graphics::visual::emit_test_support::{solid, warp_dc};
use crate::ecs::graphics::{SurfaceGraphics, SurfaceGraphicsDirty};
use crate::ecs::window::WindowHandle;
use bevy_ecs::prelude::*;
use log_capture_kit::{ExpectField, capture, count_levels, expect_one};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows_numerics::Matrix3x2;

#[derive(Resource, Default)]
struct Redraws(Vec<Entity>);

fn collect_redraws(
    changed: Query<Entity, Changed<SurfaceGraphicsDirty>>,
    out: Option<ResMut<Redraws>>,
) {
    if let Some(mut out) = out {
        out.0 = changed.iter().collect();
    }
}

fn schedule() -> Schedule {
    let mut s = Schedule::default();
    // 記録の捕まえはスレッドごとなので、係を同じスレッドで回す。
    s.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
    s.add_systems(
        (
            update_output_white,
            resolve_surface_tone,
            retry_lost_present,
            collect_redraws,
        )
            .chain(),
    );
    s
}

fn surface() -> (SurfaceGraphics, SurfaceGraphicsDirty) {
    (SurfaceGraphics::default(), SurfaceGraphicsDirty::default())
}

fn tone(world: &World, e: Entity) -> crate::ecs::graphics::color::SurfaceTone {
    world.get::<SurfaceGraphics>(e).unwrap().tone()
}

#[test]
fn root_compose_mode_reaches_descendants_and_untagged_tree_stays_u8() {
    let mut world = World::new();
    let root = world.spawn((ComposeMode::F16, surface())).id();
    let child = world.spawn((surface(), ChildOf(root))).id();
    let grandchild = world.spawn((surface(), ChildOf(child))).id();
    let other = world.spawn(surface()).id();
    let other_child = world.spawn((surface(), ChildOf(other))).id();

    let ((), counts) = count_levels(|| schedule().run(&mut world));

    for e in [root, child, grandchild] {
        assert_eq!(tone(&world, e).mode, ComposeMode::F16);
    }
    for e in [other, other_child] {
        assert_eq!(tone(&world, e).mode, ComposeMode::U8);
    }
    assert_eq!(counts.debug, 1, "F16 の根を見つけた debug は 1 行");
}

#[test]
fn compose_mode_attached_later_reaches_existing_surfaces() {
    let mut world = World::new();
    let mut s = schedule();
    let root = world.spawn(surface()).id();
    let child = world.spawn((surface(), ChildOf(root))).id();
    s.run(&mut world);
    assert_eq!(tone(&world, child).mode, ComposeMode::U8);

    world.entity_mut(root).insert(ComposeMode::F16);
    s.run(&mut world);
    assert_eq!(tone(&world, child).mode, ComposeMode::F16);
}

fn probe(
    world: &mut World,
    read: fn() -> windows::core::Result<MonitorOutput>,
) -> Arc<AtomicUsize> {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&calls);
    world.insert_resource(OutputProbe(Box::new(move |_| {
        c.fetch_add(1, Ordering::SeqCst);
        (0x10, read())
    })));
    calls
}

#[test]
fn window_white_scale_reaches_surfaces_and_is_read_only_on_creation_and_mark() {
    let mut world = World::new();
    world.insert_resource(App::new());
    let calls = probe(&mut world, || {
        Ok(MonitorOutput {
            hdr: true,
            sdr_white_nits: 240.0,
        })
    });
    let window = world
        .spawn(WindowHandle {
            hwnd: HWND::default(),
        })
        .id();
    let owner = world.spawn((surface(), ChildOf(window))).id();
    let mut s = schedule();

    let ((), counts) = count_levels(|| s.run(&mut world));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(counts.info, 1, "倍率が変わった info は 1 行");
    assert_eq!(tone(&world, owner).white_scale, 3.0);

    s.run(&mut world);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "印が無い回は読まない");

    world.resource::<App>().mark_output_tone_stale();
    s.run(&mut world);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn unreadable_output_warns_and_draws_with_one() {
    let mut world = World::new();
    probe(&mut world, || Err(E_FAIL.into()));
    let window = world
        .spawn(WindowHandle {
            hwnd: HWND::default(),
        })
        .id();
    let owner = world.spawn((surface(), ChildOf(window))).id();

    let ((), counts) = count_levels(|| schedule().run(&mut world));

    assert_eq!(counts.warn, 1);
    assert_eq!(tone(&world, owner).white_scale, 1.0);
    assert_eq!(
        world.get::<OutputMonitor>(window).map(|o| o.white_scale),
        Some(1.0)
    );
}

fn container() -> SurfaceComposite {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (4, 4)).expect("入れ物");
    let list = solid(
        D2D_RECT_F {
            left: 1.0,
            top: 1.0,
            right: 3.0,
            bottom: 3.0,
        },
        [0, 255, 0, 255],
    )
    .command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(&list), &[])
        .expect("合成");
    comp.mark_presented();
    comp
}

fn with_container() -> (SurfaceGraphics, SurfaceGraphicsDirty) {
    let mut s = SurfaceGraphics::default();
    *s.composite_slot() = Some(container());
    (s, SurfaceGraphicsDirty::default())
}

fn settled(world: &mut World) -> Schedule {
    world.insert_resource(Redraws::default());
    let mut s = schedule();
    s.run(world);
    s
}

fn redraws(world: &World) -> Vec<Entity> {
    world.resource::<Redraws>().0.clone()
}

fn has_container(world: &World, e: Entity) -> bool {
    world
        .get::<SurfaceGraphics>(e)
        .unwrap()
        .composite()
        .is_some()
}

#[test]
fn compose_mode_change_drops_containers_of_root_and_descendants_and_requests_redraw() {
    let mut world = World::new();
    let root = world.spawn((ComposeMode::U8, with_container())).id();
    let child = world.spawn((with_container(), ChildOf(root))).id();
    let other = world.spawn(with_container()).id();
    let mut s = settled(&mut world);

    world.entity_mut(root).insert(ComposeMode::F16);
    s.run(&mut world);

    for e in [root, child] {
        assert!(!has_container(&world, e));
        assert_eq!(tone(&world, e).mode, ComposeMode::F16);
        assert!(redraws(&world).contains(&e));
    }
    assert!(has_container(&world, other), "付けていない木は触らない");
    assert!(!redraws(&world).contains(&other));
}

#[test]
fn white_scale_change_keeps_container_unpresented_and_requests_redraw() {
    let mut world = World::new();
    let window = world
        .spawn((
            WindowHandle {
                hwnd: HWND::default(),
            },
            OutputMonitor {
                hmonitor: 1,
                white_scale: 1.0,
            },
        ))
        .id();
    let owner = world.spawn((with_container(), ChildOf(window))).id();
    let mut s = settled(&mut world);
    let kept = world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .composite()
        .unwrap();
    assert!(kept.presented());
    let bitmap = kept.bitmap().clone();

    world.get_mut::<OutputMonitor>(window).unwrap().white_scale = 2.0;
    s.run(&mut world);

    let c = world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .composite()
        .unwrap();
    assert!(!c.presented());
    assert_eq!(c.generation(), 1, "合成し直さない");
    assert_eq!(c.bitmap(), &bitmap);
    assert_eq!(c.tone().white_scale, 2.0);
    assert!(redraws(&world).contains(&owner));
}

#[test]
fn lost_present_requests_redraw_on_next_run_only_while_flagged() {
    let mut world = World::new();
    let owner = world.spawn(with_container()).id();
    let mut s = settled(&mut world);
    s.run(&mut world);
    assert!(redraws(&world).is_empty());

    world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .composite()
        .unwrap()
        .lose_present(&windows::core::Error::from(E_FAIL));
    s.run(&mut world);
    assert_eq!(redraws(&world), vec![owner]);
}

static NITS: AtomicU32 = AtomicU32::new(80);

#[test]
fn monitor_move_rereads_white_scale_and_logs_only_when_it_changed() {
    let mut world = World::new();
    world.insert_resource(App::new());
    NITS.store(80, Ordering::SeqCst);
    let calls = probe(&mut world, || {
        Ok(MonitorOutput {
            hdr: true,
            sdr_white_nits: NITS.load(Ordering::SeqCst) as f32,
        })
    });
    let window = world
        .spawn(WindowHandle {
            hwnd: HWND::default(),
        })
        .id();
    let owner = world.spawn((with_container(), ChildOf(window))).id();
    let mut s = settled(&mut world);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    world.resource::<App>().mark_output_tone_stale();
    let ((), events) = capture(|| s.run(&mut world));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(
        events.iter().all(|e| e.level != tracing::Level::INFO),
        "倍率が同じなら info は出ない: {events:?}"
    );
    let reread = expect_one(&events, "output white re-read");
    assert_eq!(reread.level, tracing::Level::DEBUG);
    assert_eq!(reread.expect_field("changed"), "false");
    assert_eq!(reread.expect_field("white_scale"), "1.0");
    assert_eq!(reread.expect_field("hdr"), "true");

    NITS.store(160, Ordering::SeqCst);
    world.resource::<App>().mark_output_tone_stale();
    let ((), events) = capture(|| s.run(&mut world));
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let infos = events.iter().filter(|e| e.level == tracing::Level::INFO);
    assert_eq!(infos.count(), 1, "{events:?}");
    let reread = expect_one(&events, "output white re-read");
    assert_eq!(reread.level, tracing::Level::DEBUG);
    assert_eq!(reread.expect_field("changed"), "true");
    assert_eq!(tone(&world, owner).white_scale, 2.0);
    let c = world
        .get::<SurfaceGraphics>(owner)
        .unwrap()
        .composite()
        .unwrap();
    assert!(!c.presented());
    assert!(redraws(&world).contains(&owner));
}
