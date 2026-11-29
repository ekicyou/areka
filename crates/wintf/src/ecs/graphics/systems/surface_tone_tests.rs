use super::*;
use crate::com::display_config::MonitorOutput;
use crate::ecs::App;
use crate::ecs::graphics::color::ComposeMode;
use crate::ecs::graphics::{SurfaceGraphics, SurfaceGraphicsDirty};
use crate::ecs::window::WindowHandle;
use bevy_ecs::prelude::*;
use log_capture_kit::count_levels;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::{E_FAIL, HWND};

fn schedule() -> Schedule {
    let mut s = Schedule::default();
    // 記録の捕まえはスレッドごとなので、係を同じスレッドで回す。
    s.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
    s.add_systems(
        (
            update_output_white,
            resolve_surface_tone,
            retry_lost_present,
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
