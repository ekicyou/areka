//! 指している行に合わせて絵の窓を出し入れする系の決定論テスト（土台の代役・窓なしの World）。

use std::cell::RefCell;
use std::rc::Rc;

use areka_placement::seat::GhostSeatId;
use areka_placement::test_support::with_com_initialized;
use areka_reactor::{FoundationState, ItemId, Outcome, PointedRow, ScreenRect, UnavailableReason};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use log_capture_kit::capture;
use wintf::ecs::{AlwaysClickThrough, Input, Point, SizeI, WicCore, WindowHandle, WindowPos};

use crate::menu::captions::CaptionMap;
use crate::menu::reactor_show::{FakeFoundation, begin};
use crate::menu::trigger::{InFlightGuard, MenuOrigin, MenuRequest, ReadyMenu};
use crate::menu::{desk, plan, register_menu_poll, use_spawn_win32_for_test};
use crate::session_tests::events_named;

type Fake = Rc<RefCell<FakeFoundation>>;

fn world_with(state: FoundationState) -> (World, Fake) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    register_menu_poll(&mut world);
    use_spawn_win32_for_test(&mut world, |_, _| {});
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    world.insert_non_send(Rc::clone(&fake));
    (world, fake)
}

fn open_menu(world: &mut World) {
    let raw = 0x1234 as *mut std::ffi::c_void;
    let entity = world.spawn(WindowHandle::from_raw(raw)).id();
    let flag = Rc::clone(&desk(world).in_flight);
    let ready = ReadyMenu {
        request: MenuRequest {
            scope: 0,
            seat: GhostSeatId::FIRST,
            origin: MenuOrigin::Window {
                entity,
                hwnd: crate::handle_from_raw(raw),
            },
            screen_pos: (0, 0),
        },
        plan: plan::build(Vec::new(), &CaptionMap::default()),
        guard: InFlightGuard::engage(&flag),
    };
    begin(world, ready);
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 親の段と、その右に開いた子の段。行は子の段に在る。
fn row(id: u32, top: i32) -> Option<PointedRow> {
    Some(PointedRow {
        id: ItemId(id),
        row: rect(210, top, 390, top + 30),
        stages: vec![rect(0, 0, 200, 500), rect(200, 0, 400, 500)],
    })
}

fn thumbnails(world: &mut World) -> Vec<(Entity, Point, SizeI)> {
    world
        .query_filtered::<(Entity, &WindowPos), With<AlwaysClickThrough>>()
        .iter(world)
        .map(|(entity, pos)| (entity, pos.position.unwrap(), pos.size.unwrap()))
        .collect()
}

fn tick(world: &mut World) -> Vec<(Entity, Point, SizeI)> {
    world.run_schedule(Input);
    thumbnails(world)
}

#[test]
fn one_window_follows_the_pointed_row_and_goes_when_none_is_pointed() {
    with_com_initialized(|| {
        let (mut world, fake) = world_with(FoundationState::Usable);
        world.insert_resource(WicCore::new().unwrap());
        open_menu(&mut world);
        assert_eq!(tick(&mut world), []);

        fake.borrow_mut().pointed = row(1, 50);
        let first = tick(&mut world);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].1, Point { x: 400, y: 50 });
        assert_eq!(tick(&mut world), first);

        fake.borrow_mut().pointed = row(2, 80);
        let second = tick(&mut world);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].1, Point { x: 400, y: 80 });
        assert_ne!(second[0].0, first[0].0);
        assert_ne!(second[0].2, first[0].2);

        fake.borrow_mut().pointed = None;
        assert_eq!(tick(&mut world), []);
    });
}

#[test]
fn a_moved_row_takes_its_window_along() {
    with_com_initialized(|| {
        let (mut world, fake) = world_with(FoundationState::Usable);
        world.insert_resource(WicCore::new().unwrap());
        open_menu(&mut world);
        fake.borrow_mut().pointed = row(1, 50);
        let first = tick(&mut world)[0];

        fake.borrow_mut().pointed = row(1, 60);
        let moved = tick(&mut world);

        assert_eq!(moved, [(first.0, Point { x: 400, y: 60 }, first.2)]);
    });
}

#[test]
fn a_row_outside_every_stage_has_no_window_until_it_comes_back() {
    with_com_initialized(|| {
        let (mut world, fake) = world_with(FoundationState::Usable);
        world.insert_resource(WicCore::new().unwrap());
        open_menu(&mut world);

        fake.borrow_mut().pointed = row(1, 600);
        let (hidden, events) = capture(|| tick(&mut world));
        assert_eq!(hidden, []);
        assert!(!events.iter().any(|e| e.level == tracing::Level::WARN));

        fake.borrow_mut().pointed = row(1, 50);
        let shown = tick(&mut world);
        assert_eq!(shown.len(), 1);

        fake.borrow_mut().pointed = row(1, -100);
        let (hidden, events) = capture(|| tick(&mut world));
        assert_eq!(hidden, []);
        assert!(!events.iter().any(|e| e.level == tracing::Level::WARN));

        fake.borrow_mut().pointed = row(1, 70);
        let back = tick(&mut world);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].1, Point { x: 400, y: 70 });
    });
}

#[test]
fn closing_removes_the_window_and_the_next_menu_makes_its_own() {
    with_com_initialized(|| {
        let (mut world, fake) = world_with(FoundationState::Usable);
        world.insert_resource(WicCore::new().unwrap());
        open_menu(&mut world);
        fake.borrow_mut().pointed = row(1, 50);
        let first = tick(&mut world);
        assert_eq!(first.len(), 1);

        // 閉じた刻みのうちに同じ番号の行を指す次のメニューが開いても、前の窓を残さない。
        desk(&mut world).open = None;
        open_menu(&mut world);
        let second = tick(&mut world);
        assert_eq!(second.len(), 1);
        assert_ne!(second[0].0, first[0].0);

        fake.borrow_mut().outcome = Some(Outcome::Dismissed);
        assert_eq!(tick(&mut world), []);
    });
}

#[test]
fn the_win32_menu_shows_no_thumbnail() {
    with_com_initialized(|| {
        let reason = UnavailableReason::RuntimeMissing;
        let (mut world, fake) = world_with(FoundationState::Unavailable(reason));
        world.insert_resource(WicCore::new().unwrap());
        fake.borrow_mut().pointed = row(1, 50);
        open_menu(&mut world);
        assert_eq!(tick(&mut world), []);
    });
}

#[test]
fn without_wic_the_row_is_warned_and_nothing_is_shown() {
    let (mut world, fake) = world_with(FoundationState::Usable);
    open_menu(&mut world);
    fake.borrow_mut().pointed = row(1, 50);

    let (shown, events) = capture(|| tick(&mut world));

    assert_eq!(shown, []);
    let warned = events_named(&events, "menu_thumbnail_unavailable");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
}
