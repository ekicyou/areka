use crate::bindings::{LRESULT, WM_DWMSENDICONICTHUMBNAIL};
use crate::ecs::window::OnIconicThumbnail;
use crate::ecs::world::EcsWorld;
use crate::ecs::{WindowMessage, dispatch_window_message};
use bevy_ecs::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Resource, Default)]
struct ThumbnailCalls(Vec<(Entity, u32, u32)>);

fn record_thumbnail(world: &mut World, entity: Entity, max_width: u32, max_height: u32) {
    world
        .resource_mut::<ThumbnailCalls>()
        .0
        .push((entity, max_width, max_height));
}

fn send(world: &Rc<RefCell<EcsWorld>>, entity: Entity, lparam: isize) -> Option<LRESULT> {
    dispatch_window_message(
        world,
        entity,
        &WindowMessage {
            hwnd: std::ptr::null_mut(),
            msg: WM_DWMSENDICONICTHUMBNAIL as u32,
            wparam: 0,
            lparam,
        },
    )
}

#[test]
fn limit_reads_width_from_high_word_and_height_from_low_word() {
    let lparam = (320isize << 16) | 180;
    assert_eq!(super::iconic_thumbnail_limit(lparam), (320, 180));
    assert_eq!(super::iconic_thumbnail_limit(0), (0, 0));
    assert_eq!(
        super::iconic_thumbnail_limit(0xFFFF_FFFFu32 as isize),
        (0xFFFF, 0xFFFF)
    );
}

#[test]
fn hooked_window_calls_function_once_with_limit() {
    let world = Rc::new(RefCell::new(EcsWorld::new()));
    let hooked = {
        let mut w = world.borrow_mut();
        let w = w.world_mut();
        w.init_resource::<ThumbnailCalls>();
        w.spawn(OnIconicThumbnail(record_thumbnail)).id()
    };

    let ret = send(&world, hooked, (320 << 16) | 180);

    assert_eq!(ret, Some(0));
    assert_eq!(
        world.borrow().world().resource::<ThumbnailCalls>().0,
        vec![(hooked, 320, 180)]
    );
}

#[test]
fn plain_or_missing_window_is_left_to_default_procedure() {
    let world = Rc::new(RefCell::new(EcsWorld::new()));
    let (plain, gone) = {
        let mut w = world.borrow_mut();
        let w = w.world_mut();
        w.init_resource::<ThumbnailCalls>();
        let plain = w.spawn_empty().id();
        let gone = w.spawn(OnIconicThumbnail(record_thumbnail)).id();
        w.despawn(gone);
        (plain, gone)
    };

    assert_eq!(send(&world, plain, 1), None);
    assert_eq!(send(&world, gone, 1), None);
    assert!(
        world
            .borrow()
            .world()
            .resource::<ThumbnailCalls>()
            .0
            .is_empty()
    );
}

#[test]
fn world_busy_warns_and_leaves_to_default_procedure() {
    let world = Rc::new(RefCell::new(EcsWorld::new()));
    let hooked = {
        let mut w = world.borrow_mut();
        let w = w.world_mut();
        w.init_resource::<ThumbnailCalls>();
        w.spawn(OnIconicThumbnail(record_thumbnail)).id()
    };

    let held = world.borrow_mut();
    let (ret, events) = log_capture_kit::capture(|| send(&world, hooked, 1));
    drop(held);

    assert_eq!(ret, None);
    let warns = events
        .iter()
        .filter(|e| {
            e.field_str("event") == Some("iconic_thumbnail_world_busy")
                && e.level == tracing::Level::WARN
        })
        .count();
    assert_eq!(warns, 1);
}
