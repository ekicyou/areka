//! 開く前の道と届いた結果の道（純粋な関数）の決定論テスト。

use areka_reactor::{
    FoundationState, ItemId, Outcome, RuntimeVersion, StartFailure, UnavailableReason,
};

use std::cell::Cell;
use std::rc::Rc;

use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use tracing::Level;

use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::plan::{self, MenuPlan, PlanEntry};
use crate::menu::trigger::{InFlightGuard, MenuRequest};
use crate::menu::{Frame, ItemBody, MenuItem, desk, use_spawn_win32_for_test};
use crate::session_tests::events_named;

#[test]
fn route_without_desk_falls_back_to_win32() {
    assert_eq!(route(None), Route::Win32(FallbackReason::NoReactorDesk));
}

#[test]
fn route_starting_goes_winui() {
    assert_eq!(route(Some(&FoundationState::Starting)), Route::WinUi);
}

#[test]
fn route_usable_goes_winui() {
    assert_eq!(route(Some(&FoundationState::Usable)), Route::WinUi);
}

#[test]
fn route_unavailable_carries_each_reason() {
    let reasons = [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 2, 3, 4]),
        },
        UnavailableReason::StartFailed(StartFailure::RuntimeCheckFailed),
        UnavailableReason::EndedWhileRunning,
    ];
    for r in reasons {
        assert_eq!(
            route(Some(&FoundationState::Unavailable(r.clone()))),
            Route::Win32(FallbackReason::Unavailable(r))
        );
    }
}

#[test]
fn route_stopped_drops() {
    assert_eq!(route(Some(&FoundationState::Stopped)), Route::Drop);
}

#[test]
fn outcome_selected_closes_with_id() {
    assert_eq!(
        outcome_step(&Outcome::Selected(ItemId(7))),
        OutcomeStep::Closed(Some(7))
    );
}

#[test]
fn outcome_dismissed_closes_without_id() {
    assert_eq!(outcome_step(&Outcome::Dismissed), OutcomeStep::Closed(None));
}

#[test]
fn outcome_failed_falls_back_as_display_failed() {
    assert_eq!(
        outcome_step(&Outcome::Failed { detail: "x".into() }),
        OutcomeStep::Fallback(FallbackReason::DisplayFailed)
    );
}

#[test]
fn outcome_unavailable_falls_back_with_reason() {
    assert_eq!(
        outcome_step(&Outcome::Unavailable(UnavailableReason::RuntimeMissing)),
        OutcomeStep::Fallback(FallbackReason::Unavailable(
            UnavailableReason::RuntimeMissing
        ))
    );
}

#[test]
fn outcome_stopped_drops() {
    assert_eq!(outcome_step(&Outcome::Stopped), OutcomeStep::Drop);
}

#[test]
fn only_a_usable_foundation_holds_input_on_send() {
    assert!(holds_on_send(&FoundationState::Usable));
    assert!(!holds_on_send(&FoundationState::Starting));
}

pub(super) type Spawned = Vec<ReadyMenu>;

pub(super) fn record_spawn(world: &mut World, ready: ReadyMenu) {
    world.non_send_mut::<Spawned>().push(ready);
}

fn fake_hwnd() -> crate::bindings::HWND {
    crate::handle_from_raw(0x1234 as *mut std::ffi::c_void)
}

pub(super) fn test_world() -> World {
    let mut world = World::new();
    world.insert_non_send::<Spawned>(Vec::new());
    use_spawn_win32_for_test(&mut world, record_spawn);
    world
}

fn item(name: &str, called: &Rc<Cell<bool>>) -> MenuItem {
    let called = Rc::clone(called);
    MenuItem {
        icon: None,
        label: name.to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(move |_, _| called.set(true))),
    }
}

/// 説明書（id 1）と終了（id 2）の計画。動作が呼ばれたら `called` が立つ。
pub(super) fn plan_of(called: &Rc<Cell<bool>>) -> MenuPlan {
    plan::build(
        vec![
            (Frame::Info, item("readme", called)),
            (Frame::Close, item("close", called)),
        ],
        &CaptionMap::default(),
    )
}

pub(super) fn expected_entries() -> Vec<PlanEntry> {
    plan_of(&Rc::new(Cell::new(false))).entries
}

pub(super) fn ready(world: &mut World, called: &Rc<Cell<bool>>) -> ReadyMenu {
    let entity = world.spawn_empty().id();
    let flag = Rc::clone(&desk(world).in_flight);
    ReadyMenu {
        request: MenuRequest {
            scope: 1,
            seat: GhostSeatId::FIRST,
            origin: MenuOrigin::Window {
                entity,
                hwnd: fake_hwnd(),
            },
            screen_pos: (1030, 2040),
        },
        plan: plan_of(called),
        guard: InFlightGuard::engage(&flag),
    }
}

pub(super) fn in_flight(world: &mut World) -> bool {
    desk(world).in_flight.get()
}

pub(super) fn take_spawned(world: &mut World) -> Spawned {
    std::mem::take(&mut *world.non_send_mut::<Spawned>())
}

pub(super) fn guide_label() -> PlanEntry {
    PlanEntry::Item {
        icon: None,
        id: 3,
        label: "Windows App Runtime のご案内...".to_string(),
        enabled: true,
        checked: false,
    }
}

#[test]
fn without_the_reactor_desk_the_same_plan_and_point_go_to_win32_once() {
    let mut world = test_world();
    let called = Rc::new(Cell::new(false));
    let menu = ready(&mut world, &called);

    begin(&mut world, menu);

    let spawned = take_spawned(&mut world);
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].plan.entries, expected_entries());
    assert_eq!(spawned[0].request.screen_pos, (1030, 2040));
    assert_eq!(spawned[0].request.scope, 1);
    assert!(in_flight(&mut world), "旗は Win32 の道へ移って立ったまま");
    assert!(desk(&mut world).open.is_none());
    assert!(
        !areka_runtime::hold::is_held(),
        "門は Win32 の道が自分で閉じる"
    );
    assert!(!called.get());
    drop(spawned);
    assert!(!in_flight(&mut world));
}

#[test]
fn a_missing_or_too_old_runtime_puts_the_guide_on_top() {
    for reason in [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 2, 3, 4]),
        },
    ] {
        let mut world = test_world();
        let called = Rc::new(Cell::new(false));
        let menu = ready(&mut world, &called);

        take(
            &mut world,
            menu,
            route(Some(&FoundationState::Unavailable(reason.clone()))),
        );

        let spawned = take_spawned(&mut world);
        assert_eq!(spawned.len(), 1, "{reason:?}");
        let mut expected = vec![guide_label(), PlanEntry::Separator];
        expected.extend(expected_entries());
        assert_eq!(spawned[0].plan.entries, expected, "{reason:?}");
        assert_eq!(spawned[0].request.screen_pos, (1030, 2040));
    }
}

#[test]
fn a_link_menu_gets_no_guide_when_the_runtime_is_missing_or_too_old() {
    for reason in [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 2, 3, 4]),
        },
    ] {
        let mut world = test_world();
        let called = Rc::new(Cell::new(false));
        let mut menu = ready(&mut world, &called);
        menu.request.origin = MenuOrigin::Link;

        take(
            &mut world,
            menu,
            route(Some(&FoundationState::Unavailable(reason.clone()))),
        );

        let spawned = take_spawned(&mut world);
        assert_eq!(spawned.len(), 1, "{reason:?}");
        assert_eq!(spawned[0].plan.entries, expected_entries(), "{reason:?}");
        assert_eq!(spawned[0].request.screen_pos, (1030, 2040));
    }
}

#[test]
fn other_fallback_reasons_put_no_guide() {
    let reasons = [
        FallbackReason::Unavailable(UnavailableReason::StartFailed(
            StartFailure::RuntimeCheckFailed,
        )),
        FallbackReason::Unavailable(UnavailableReason::EndedWhileRunning),
        FallbackReason::DisplayFailed,
        FallbackReason::NoReactorDesk,
    ];
    for reason in reasons {
        let mut world = test_world();
        let called = Rc::new(Cell::new(false));
        let menu = ready(&mut world, &called);

        take(&mut world, menu, Route::Win32(reason.clone()));

        let spawned = take_spawned(&mut world);
        assert_eq!(spawned.len(), 1, "{reason:?}");
        assert_eq!(spawned[0].plan.entries, expected_entries(), "{reason:?}");
    }
}

#[test]
fn the_first_fallback_warns_and_later_ones_debug() {
    let mut world = test_world();
    let called = Rc::new(Cell::new(false));

    let ((), events) = capture(|| {
        for _ in 0..2 {
            let menu = ready(&mut world, &called);
            begin(&mut world, menu);
            drop(take_spawned(&mut world));
        }
    });

    let fallbacks = events_named(&events, "menu_fallback");
    assert_eq!(fallbacks.len(), 2, "{events:?}");
    assert_eq!(fallbacks[0].level, Level::WARN);
    assert_eq!(fallbacks[1].level, Level::DEBUG);
    for e in fallbacks {
        assert_eq!(e.field("scope"), Some("1"));
        assert_eq!(e.field("reason"), Some("NoReactorDesk"));
    }
}

#[test]
fn stopped_drops_the_menu_without_action_or_win32() {
    let mut world = test_world();
    let called = Rc::new(Cell::new(false));
    let menu = ready(&mut world, &called);

    let ((), events) = capture(|| {
        take(&mut world, menu, route(Some(&FoundationState::Stopped)));
    });

    assert!(take_spawned(&mut world).is_empty());
    assert!(!in_flight(&mut world), "表示中の印は倒れる");
    assert!(desk(&mut world).open.is_none());
    assert!(!called.get());
    assert!(events_named(&events, "menu_shown").is_empty(), "{events:?}");
}
