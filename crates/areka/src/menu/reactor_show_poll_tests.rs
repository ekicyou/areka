//! WinUI3 の道で開いたメニューの結果を毎刻み読む系の決定論テスト（土台の代役・Win32 の差し替え口）。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use areka_placement::seat::GhostSeatId;
use areka_reactor::{
    FoundationState, ItemId, Outcome, PartDescription, PopupBounds, ScreenPoint, UnavailableReason,
};
use areka_runtime::hold::is_held;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::WindowHandle;
use wintf::ecs::pointer::{ButtonReleased, Phase, PointerState};

use super::reactor_show_tests::{
    Spawned, expected_entries, guide_label, in_flight, ready, take_spawned,
};
use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::plan::{self, PlanEntry};
use crate::menu::trigger::{InFlightGuard, MenuRequest};
use crate::menu::{Frame, ItemBody, MenuItem, use_spawn_win32_for_test};
use crate::session_tests::events_named;

type Fake = Rc<RefCell<FakeFoundation>>;

/// Win32 の道が起こされた時点で門が閉じていたか。
struct GateAtSpawn(Vec<bool>);

fn record_spawn_and_gate(world: &mut World, ready: ReadyMenu) {
    world.non_send_mut::<GateAtSpawn>().0.push(is_held());
    world.non_send_mut::<Spawned>().push(ready);
}

fn fake_world(state: FoundationState) -> (World, Fake) {
    let mut world = World::new();
    world.insert_non_send::<Spawned>(Vec::new());
    world.insert_non_send(GateAtSpawn(Vec::new()));
    use_spawn_win32_for_test(&mut world, record_spawn_and_gate);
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

/// 窓の在る要求で WinUI3 の道に乗せる。
fn begin_open(world: &mut World, called: &Rc<Cell<bool>>) -> bevy_ecs::entity::Entity {
    let menu = ready(world, called);
    let entity = menu.request.window_entity().expect("窓の開き元");
    world
        .entity_mut(entity)
        .insert(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void));
    begin(world, menu);
    entity
}

fn counting_item(name: &str, count: &Rc<Cell<u32>>) -> MenuItem {
    let count = Rc::clone(count);
    MenuItem {
        icon: None,
        label: name.to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(move |_, _| count.set(count.get() + 1))),
    }
}

/// 説明書（id 1）と終了（id 2）の計画で、動作の回数を数える要求を開く。
fn begin_counting(world: &mut World, count: &Rc<Cell<u32>>) {
    let entity = world
        .spawn(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void))
        .id();
    let flag = Rc::clone(&desk(world).in_flight);
    let menu = ReadyMenu {
        request: MenuRequest {
            scope: 1,
            seat: GhostSeatId::FIRST,
            origin: MenuOrigin::Window {
                entity,
                hwnd: crate::handle_from_raw(0x1234 as *mut std::ffi::c_void),
            },
            screen_pos: (1030, 2040),
        },
        plan: plan::build(
            vec![
                (Frame::Info, counting_item("readme", count)),
                (Frame::Close, counting_item("close", count)),
            ],
            &CaptionMap::default(),
        ),
        guard: InFlightGuard::engage(&flag),
    };
    begin(world, menu);
}

fn is_open(world: &mut World) -> bool {
    desk(world).open.is_some()
}

#[test]
fn polling_without_an_open_menu_touches_nothing() {
    let mut world = World::new();
    poll_menu_outcome(&mut world);
    assert!(!world.contains_non_send::<MenuDesk>());
}

#[test]
fn a_usable_foundation_opens_the_description_at_the_point_and_holds_input() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));

    let (_, events) = capture(|| begin_open(&mut world, &called));

    let opened = &fake.borrow().opened;
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].0, ScreenPoint { x: 1030, y: 2040 });
    assert_eq!(
        opened[0].1,
        PartDescription::Menu(describe(&expected_entries(), PopupBounds::WorkArea))
    );
    let shown = events_named(&events, "menu_shown");
    assert_eq!(shown.len(), 1, "{events:?}");
    assert_eq!(shown[0].field_str("via"), Some("winui3"));
    assert_eq!(shown[0].level, Level::INFO);
    assert!(is_held());
    assert!(in_flight(&mut world));
    assert!(is_open(&mut world));
    assert!(take_spawned(&mut world).is_empty());
}

#[test]
fn sent_while_starting_the_gate_stays_open_until_the_tick_that_sees_usable() {
    let (mut world, fake) = fake_world(FoundationState::Starting);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);
    assert!(!is_held(), "起動中に送ったときは門を閉じない");

    poll_menu_outcome(&mut world);
    assert!(!is_held(), "まだ起動中");

    fake.borrow_mut().state = FoundationState::Usable;
    poll_menu_outcome(&mut world);
    assert!(is_held(), "使えるのを見た刻みで閉じる");
    assert!(is_open(&mut world));

    fake.borrow_mut().outcome = Some(Outcome::Dismissed);
    poll_menu_outcome(&mut world);
    assert!(!is_held());
}

#[test]
fn the_flag_and_the_gate_stand_until_the_outcome_arrives() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);

    for _ in 0..3 {
        poll_menu_outcome(&mut world);
        assert!(in_flight(&mut world));
        assert!(is_held());
        assert!(is_open(&mut world));
    }

    fake.borrow_mut().outcome = Some(Outcome::Dismissed);
    let ((), events) = capture(|| poll_menu_outcome(&mut world));

    assert!(!in_flight(&mut world));
    assert!(!is_held());
    assert!(!is_open(&mut world));
    assert!(!called.get());
    let dismissed = events_named(&events, "menu_dismissed");
    assert_eq!(dismissed.len(), 1, "{events:?}");
    assert_eq!(dismissed[0].level, Level::DEBUG);
    assert!(take_spawned(&mut world).is_empty());
}

#[test]
fn a_selected_item_acts_exactly_once() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let count = Rc::new(Cell::new(0));
    begin_counting(&mut world, &count);

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(2)));
    let ((), events) = capture(|| {
        poll_menu_outcome(&mut world);
        poll_menu_outcome(&mut world);
    });

    assert_eq!(count.get(), 1);
    let selected = events_named(&events, "menu_selected");
    assert_eq!(selected.len(), 1, "{events:?}");
    assert_eq!(selected[0].level, Level::INFO);
    assert_eq!(selected[0].field("id"), Some("2"));
    assert!(!in_flight(&mut world));
    assert!(!is_held());
    assert!(take_spawned(&mut world).is_empty());
}

/// 項目 1 つ（id 1）の計画で WinUI3 の道に乗せる。
fn begin_single(world: &mut World, action: crate::menu::MenuAction) {
    let entity = world
        .spawn(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void))
        .id();
    let flag = Rc::clone(&desk(world).in_flight);
    let item = MenuItem {
        icon: None,
        label: "readme".to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Action(action),
    };
    begin(
        world,
        ReadyMenu {
            request: MenuRequest {
                scope: 1,
                seat: GhostSeatId::FIRST,
                origin: MenuOrigin::Window {
                    entity,
                    hwnd: crate::handle_from_raw(0x1234 as *mut std::ffi::c_void),
                },
                screen_pos: (1030, 2040),
            },
            plan: plan::build(vec![(Frame::Info, item)], &CaptionMap::default()),
            guard: InFlightGuard::engage(&flag),
        },
    );
}

#[test]
fn a_selection_releases_the_foreground_once_after_its_action() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let releases_at_action = Rc::new(Cell::new(None));
    let seen = Rc::clone(&releases_at_action);
    let probe = Rc::clone(&fake);
    begin_single(
        &mut world,
        Rc::new(move |_, _| seen.set(Some(probe.borrow().releases))),
    );

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    poll_menu_outcome(&mut world);

    assert_eq!(releases_at_action.get(), Some(0), "動作の後に戻す");
    assert_eq!(fake.borrow().releases, 1);
}

#[test]
fn a_readme_selection_leaves_the_release_to_the_readme_window() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    begin_single(
        &mut world,
        Rc::new(|world, ctx| {
            let sources = crate::menu::readme_load::ReadmeSources {
                title: "t".to_owned(),
                ghost: "missing-readme.txt".into(),
                ghost_descript: "missing-descript.txt".into(),
                shell_dir: None,
                balloon_dir: None,
            };
            readme_window::request_load(world, ctx.seat, areka_session::readme::MENU_TAG, sources)
                .expect("thread starts");
        }),
    );

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    poll_menu_outcome(&mut world);
    assert_eq!(fake.borrow().releases, 0, "選んだ時点では戻さない");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while fake.borrow().shown.is_empty() && std::time::Instant::now() < deadline {
        readme_window::drain_readme_loads(&mut world);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        fake.borrow().shown,
        vec![(crate::menu::README_WINDOW, 0)],
        "窓を頼んでから戻す"
    );
    assert_eq!(fake.borrow().releases, 1);
}

#[test]
fn a_readme_selection_that_starts_no_load_releases_in_settle() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    begin_single(
        &mut world,
        Rc::new(|world, ctx| {
            readme_window::show_readme(world, ctx.seat, areka_session::readme::MENU_TAG)
        }),
    );

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    poll_menu_outcome(&mut world);

    assert_eq!(fake.borrow().releases, 1);
    assert!(fake.borrow().shown.is_empty());
}

#[test]
fn a_dismissed_menu_sends_no_release() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);

    fake.borrow_mut().outcome = Some(Outcome::Dismissed);
    poll_menu_outcome(&mut world);

    assert_eq!(fake.borrow().releases, 0);
}

#[test]
fn a_failed_display_is_recorded_then_goes_to_win32_with_the_same_plan_and_point() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);

    fake.borrow_mut().outcome = Some(Outcome::Failed {
        detail: "ShowAt failed".into(),
    });
    let ((), events) = capture(|| poll_menu_outcome(&mut world));

    let failed = events_named(&events, "menu_display_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(failed[0].field_str("via"), Some("winui3"));
    assert_eq!(failed[0].field("detail"), Some("ShowAt failed"));
    assert_eq!(failed[0].field("scope"), Some("1"));
    let spawned = take_spawned(&mut world);
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].plan.entries, expected_entries());
    assert_eq!(spawned[0].request.screen_pos, (1030, 2040));
    assert_eq!(
        world.non_send::<GateAtSpawn>().0,
        [false],
        "門を開けてから Win32 の道を起こす"
    );
    assert!(!is_open(&mut world));
    assert!(in_flight(&mut world), "旗は Win32 の道へ移る");
    drop(spawned);
    assert!(!in_flight(&mut world));
    assert!(!called.get());
}

#[test]
fn unavailable_after_starting_goes_to_win32_with_the_guide() {
    let (mut world, fake) = fake_world(FoundationState::Starting);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);

    fake.borrow_mut().outcome = Some(Outcome::Unavailable(UnavailableReason::RuntimeMissing));
    let ((), events) = capture(|| poll_menu_outcome(&mut world));

    let spawned = take_spawned(&mut world);
    assert_eq!(spawned.len(), 1);
    let mut expected = vec![guide_label(), PlanEntry::Separator];
    expected.extend(expected_entries());
    assert_eq!(spawned[0].plan.entries, expected);
    assert_eq!(spawned[0].request.screen_pos, (1030, 2040));
    let fallback = events_named(&events, "menu_fallback");
    assert_eq!(fallback.len(), 1, "{events:?}");
    assert_eq!(fallback[0].level, Level::WARN);
    assert!(events_named(&events, "menu_display_failed").is_empty());
    assert!(!is_held());
}

#[test]
fn a_link_menu_that_could_not_open_goes_to_win32_without_the_guide() {
    for outcome in [
        Outcome::Unavailable(UnavailableReason::RuntimeMissing),
        Outcome::Failed { detail: "x".into() },
    ] {
        let (mut world, fake) = fake_world(FoundationState::Usable);
        let called = Rc::new(Cell::new(false));
        let mut menu = ready(&mut world, &called);
        menu.request.origin = MenuOrigin::Link;
        begin(&mut world, menu);
        fake.borrow_mut().outcome = Some(outcome.clone());

        poll_menu_outcome(&mut world);

        assert_eq!(fake.borrow().closes, 0, "{outcome:?}");
        let spawned = take_spawned(&mut world);
        assert_eq!(spawned.len(), 1, "{outcome:?}");
        assert_eq!(spawned[0].plan.entries, expected_entries(), "{outcome:?}");
    }
}

#[test]
fn stopped_drops_the_menu_without_action_or_win32() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    begin_open(&mut world, &called);

    fake.borrow_mut().outcome = Some(Outcome::Stopped);
    poll_menu_outcome(&mut world);

    assert!(take_spawned(&mut world).is_empty());
    assert!(!called.get());
    assert!(!in_flight(&mut world));
    assert!(!is_held());
    assert!(!is_open(&mut world));
}

#[test]
fn a_vanished_window_sends_one_close_and_a_later_selection_is_window_gone() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let count = Rc::new(Cell::new(0));
    begin_counting(&mut world, &count);
    let entity = desk(&mut world)
        .open
        .as_ref()
        .expect("開いている")
        .ready
        .request
        .window_entity()
        .expect("窓の開き元");

    world.entity_mut(entity).remove::<WindowHandle>();
    poll_menu_outcome(&mut world);
    poll_menu_outcome(&mut world);
    assert_eq!(fake.borrow().closes, 1, "閉じる仕事は 1 回だけ");

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    let ((), events) = capture(|| poll_menu_outcome(&mut world));

    assert_eq!(count.get(), 0);
    assert_eq!(
        events_named(&events, "menu_window_gone").len(),
        1,
        "{events:?}"
    );
    assert_eq!(fake.borrow().closes, 1);
    assert_eq!(fake.borrow().releases, 1);
    assert!(!in_flight(&mut world));
    assert!(!is_held());
}

#[test]
fn a_window_gone_before_falling_back_ends_without_win32() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    let entity = begin_open(&mut world, &called);

    world.entity_mut(entity).remove::<WindowHandle>();
    fake.borrow_mut().outcome = Some(Outcome::Failed { detail: "x".into() });
    let ((), events) = capture(|| poll_menu_outcome(&mut world));

    assert!(take_spawned(&mut world).is_empty());
    let gone = events_named(&events, "menu_window_gone");
    assert_eq!(gone.len(), 1, "{events:?}");
    assert_eq!(gone[0].level, Level::DEBUG);
    assert!(events_named(&events, "menu_fallback").is_empty());
    assert!(!in_flight(&mut world));
    assert!(!is_held());
}

#[test]
fn a_right_release_while_the_menu_is_open_is_ignored() {
    let (mut world, _fake) = fake_world(FoundationState::Usable);
    let called = Rc::new(Cell::new(false));
    let entity = begin_open(&mut world, &called);

    let state = PointerState {
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let (handled, events) = capture(|| {
        crate::menu::trigger::on_char_pointer_released(
            &mut world,
            entity,
            entity,
            &Phase::Bubble(state),
        )
    });

    assert!(!handled);
    assert_eq!(
        events_named(&events, "menu_release_ignored").len(),
        1,
        "{events:?}"
    );
    assert!(is_open(&mut world));
}
