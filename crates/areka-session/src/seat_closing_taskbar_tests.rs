use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_interface::exit::FirstExit;
use areka_kanade::KanadeMsg;
use areka_placement::seat::{GhostSeatNames, forget_seat, put_in_seat_map};
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::session_end::test_support::reservation;
use areka_interface::switch_in_flight::SwitchStage;

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

fn seat(world: &mut World, name: &str) -> (GhostSeatId, mpsc::Receiver<KanadeMsg>) {
    world.init_resource::<SeatClosing>();
    let seat = GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.into(),
            sakura_name: name.into(),
        },
    )
    .0;
    let (tx, rx) = mpsc::channel();
    put_in_seat_map(
        world,
        seat,
        MouseWiring::new(tx, RegionSource::Mock(no_hit)),
    );
    (seat, rx)
}

fn close_count(rx: &mpsc::Receiver<KanadeMsg>) -> usize {
    rx.try_iter()
        .filter(|m| matches!(m, KanadeMsg::CloseRequest { .. }))
        .count()
}

#[test]
fn close_all_with_every_seat_already_closing_is_recorded_as_no_open_seat() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    request_close(&mut world, a, 0);
    assert_eq!(close_count(&a_rx), 1);

    let ((), events) = capture(|| {
        request_close_all(&mut world, a, 0);
        request_close_all(&mut world, a, 0);
    });

    let whys: Vec<_> = events_named(&events, "close_all_duplicate")
        .iter()
        .map(|e| e.field_str("why").map(str::to_owned))
        .collect();
    assert_eq!(
        (whys, close_count(&a_rx)),
        (
            vec![
                Some("no_open_seat".to_owned()),
                Some("close_all".to_owned())
            ],
            0
        )
    );
}

#[test]
fn close_all_on_the_only_seat_between_ghosts_quits_without_sending() {
    let mut world = World::new();
    world.insert_non_send(crate::ghost_session::GhostSeats::default());
    let (a, a_rx) = seat(&mut world, "a");
    put_in_seat_map(&mut world, a, reservation(SwitchStage::SendOff));

    request_close_all(&mut world, a, 0);

    assert_eq!(
        (
            close_count(&a_rx),
            world
                .get_resource::<FirstExit>()
                .map(|f| matches!(f.0, ExitOrigin::OsClose)),
        ),
        (0, Some(true))
    );
}

#[test]
fn a_seat_with_a_reservation_but_no_seat_table_still_gets_the_close() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    put_in_seat_map(&mut world, a, reservation(SwitchStage::SendOff));

    request_close_all(&mut world, a, 0);

    assert_eq!(close_count(&a_rx), 1);
}

#[test]
fn taskbar_close_sends_one_close_all_for_the_lead_seat() {
    let mut world = World::new();
    let (_a, a_rx) = seat(&mut world, "a");
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    let kinds: Vec<_> = events_named(&events, "os_close_request")
        .iter()
        .map(|e| e.field_str("kind").map(str::to_owned))
        .collect();
    let scopes: Vec<_> = a_rx
        .try_iter()
        .filter_map(|m| match m {
            KanadeMsg::CloseRequest {
                reason: areka_kanade::CloseReason::UserAll { scope },
            } => Some(scope),
            _ => None,
        })
        .collect();
    assert_eq!(
        (kinds, scopes, world.get_resource::<FirstExit>().is_some()),
        (vec![Some("taskbar".to_owned())], vec![0], false)
    );
}

#[test]
fn taskbar_close_without_a_seat_table_quits_immediately() {
    let mut world = World::new();
    let window = world.spawn_empty().id();

    crate::app_exit::on_taskbar_close(&mut world, window);

    assert!(matches!(
        world.get_resource::<FirstExit>().map(|f| &f.0),
        Some(ExitOrigin::OsClose)
    ));
}

#[test]
fn boot_is_withheld_only_after_the_seat_is_gone_or_the_app_ends() {
    let mut bare = World::new();
    let bare_seat = GhostSeatId::FIRST;
    assert!(!boot_withheld_for_close(&bare, bare_seat), "席の表が無い");

    let mut world = World::new();
    let (a, _a_rx) = seat(&mut world, "a");
    let (b, _b_rx) = seat(&mut world, "b");
    assert!(!boot_withheld_for_close(&world, a), "生きた席");
    forget_seat(&mut world, a);
    assert!(boot_withheld_for_close(&world, a), "降ろした席");
    assert!(!boot_withheld_for_close(&world, b), "残る席");
    begin_app_ending(&mut world);
    assert!(boot_withheld_for_close(&world, b), "アプリの終わりの最中");

    quit_app(&mut bare, ExitOrigin::OsClose);
    assert!(boot_withheld_for_close(&bare, bare_seat), "FirstExit の後");
}

fn sent(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|m| match m {
            KanadeMsg::CloseRequest { reason } => Some(format!("{reason:?}")),
            _ => None,
        })
        .collect()
}

fn whys(events: &[log_capture_kit::CapturedEvent], name: &str) -> Vec<Option<String>> {
    events_named(events, name)
        .iter()
        .map(|e| e.field_str("why").map(str::to_owned))
        .collect()
}

fn ghost_window(world: &mut World, seat: GhostSeatId) -> Entity {
    world
        .spawn((
            areka_placement::spawn::GhostWindowMarker { seat },
            areka_placement::spawn::CharWindowMarker { scope: 0 },
        ))
        .id()
}

#[test]
fn taskbar_close_sends_user_all_scope_zero_once_and_logs_the_acceptance() {
    let mut world = World::new();
    let (_a, a_rx) = seat(&mut world, "a");
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (
            sent(&a_rx),
            events_named(&events, "os_close_request").len(),
            events_named(&events, "close_request_accepted").len(),
        ),
        (vec!["UserAll { scope: 0 }".to_owned()], 1, 1)
    );
}

#[test]
fn taskbar_close_with_two_seats_sends_one_user_all_to_each() {
    let mut world = World::new();
    let (_a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    let one = vec!["UserAll { scope: 0 }".to_owned()];
    assert_eq!(
        (
            sent(&a_rx),
            sent(&b_rx),
            events_named(&events, "close_request_accepted").len(),
        ),
        (one.clone(), one, 2)
    );
}

#[test]
fn a_second_taskbar_close_is_dropped_as_a_close_all_duplicate() {
    let mut world = World::new();
    let (_a, a_rx) = seat(&mut world, "a");
    let window = world.spawn_empty().id();
    crate::app_exit::on_taskbar_close(&mut world, window);
    assert_eq!(sent(&a_rx).len(), 1);

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (sent(&a_rx), whys(&events, "close_all_duplicate")),
        (Vec::<String>::new(), vec![Some("close_all".to_owned())])
    );
}

#[test]
fn taskbar_close_after_the_menu_quit_of_the_only_seat_has_no_open_seat() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let window = world.spawn_empty().id();
    request_close(&mut world, a, 0);
    assert_eq!(sent(&a_rx).len(), 1);

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (sent(&a_rx), whys(&events, "close_all_duplicate")),
        (Vec::<String>::new(), vec![Some("no_open_seat".to_owned())])
    );
}

#[test]
fn taskbar_close_after_the_menu_close_all_is_dropped_as_close_all() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");
    let window = world.spawn_empty().id();
    request_close_all(&mut world, a, 0);
    assert_eq!((sent(&a_rx).len(), sent(&b_rx).len()), (1, 1));

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (
            sent(&a_rx),
            sent(&b_rx),
            whys(&events, "close_all_duplicate")
        ),
        (
            Vec::<String>::new(),
            Vec::<String>::new(),
            vec![Some("close_all".to_owned())]
        )
    );
}

#[test]
fn taskbar_close_while_one_seat_is_closing_by_menu_reaches_only_the_other_seat() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");
    let window = world.spawn_empty().id();
    request_close(&mut world, a, 0);

    crate::app_exit::on_taskbar_close(&mut world, window);

    assert_eq!(
        (sent(&a_rx), sent(&b_rx)),
        (
            vec!["User { scope: 0 }".to_owned()],
            vec!["UserAll { scope: 0 }".to_owned()]
        )
    );
}

#[test]
fn ghost_window_close_then_taskbar_close_sends_once_per_seat() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");
    let bar = world.spawn_empty().id();
    let ghost = ghost_window(&mut world, a);

    crate::app_exit::on_ghost_os_close(&mut world, ghost);
    crate::app_exit::on_taskbar_close(&mut world, bar);

    assert_eq!((sent(&a_rx).len(), sent(&b_rx).len()), (1, 1));
}

#[test]
fn taskbar_close_then_ghost_window_close_sends_once_per_seat() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");
    let bar = world.spawn_empty().id();
    let ghost = ghost_window(&mut world, a);

    crate::app_exit::on_taskbar_close(&mut world, bar);
    crate::app_exit::on_ghost_os_close(&mut world, ghost);

    assert_eq!((sent(&a_rx).len(), sent(&b_rx).len()), (1, 1));
}

fn live(world: &mut World, seat: GhostSeatId) {
    crate::ghost_session::ghost_seats::put_session(
        world,
        seat,
        crate::ghost_session::GhostSession::for_test(None, std::path::PathBuf::new()),
    );
}

fn first_exit_is_os_close(world: &World) -> bool {
    matches!(
        world.get_resource::<FirstExit>().map(|f| &f.0),
        Some(ExitOrigin::OsClose)
    )
}

#[test]
fn taskbar_close_on_the_only_seat_between_ghosts_quits_without_sending() {
    let mut world = World::new();
    world.insert_non_send(crate::ghost_session::GhostSeats::default());
    let (a, a_rx) = seat(&mut world, "a");
    put_in_seat_map(&mut world, a, reservation(SwitchStage::SendOff));
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (
            sent(&a_rx),
            first_exit_is_os_close(&world),
            events_named(&events, "close_unwired").len()
        ),
        (Vec::<String>::new(), true, 1)
    );
}

#[test]
fn taskbar_close_with_an_empty_seat_table_quits_immediately() {
    let mut world = World::new();
    world.init_resource::<GhostSeatIndex>();
    let window = world.spawn_empty().id();

    crate::app_exit::on_taskbar_close(&mut world, window);

    assert!(first_exit_is_os_close(&world));
}

#[test]
fn taskbar_close_takes_down_the_between_seat_and_sends_user_all_to_the_live_one() {
    let mut world = World::new();
    world.insert_non_send(crate::ghost_session::GhostSeats::default());
    let (a, a_rx) = seat(&mut world, "a");
    let (b, b_rx) = seat(&mut world, "b");
    put_in_seat_map(&mut world, a, reservation(SwitchStage::SendOff));
    live(&mut world, b);
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (
            sent(&a_rx),
            sent(&b_rx),
            events_named(&events, "close_unwired").len(),
            boot_withheld_for_close(&world, a),
            boot_withheld_for_close(&world, b),
            world.get_resource::<FirstExit>().is_some(),
        ),
        (
            Vec::<String>::new(),
            vec!["UserAll { scope: 0 }".to_owned()],
            1,
            true,
            false,
            false
        )
    );
}

#[test]
fn taskbar_close_in_the_arrival_stage_sends_user_all_to_the_booted_next_ghost() {
    let mut world = World::new();
    world.insert_non_send(crate::ghost_session::GhostSeats::default());
    let (a, a_rx) = seat(&mut world, "a");
    put_in_seat_map(
        &mut world,
        a,
        reservation(SwitchStage::Welcoming {
            attempt: areka_interface::switch_in_flight::WelcomeAttempt::Target,
        }),
    );
    live(&mut world, a);
    let window = world.spawn_empty().id();

    let ((), events) = capture(|| crate::app_exit::on_taskbar_close(&mut world, window));

    assert_eq!(
        (
            sent(&a_rx),
            events_named(&events, "close_unwired").len(),
            world.get_resource::<FirstExit>().is_some()
        ),
        (vec!["UserAll { scope: 0 }".to_owned()], 0, false)
    );
}

#[test]
fn os_session_end_on_the_taskbar_window_and_a_ghost_window_cleans_up_once() {
    let mut world = World::new();
    world.insert_non_send(wintf::AppExit::new());
    let (a, _a_rx) = seat(&mut world, "a");
    let bar = world.spawn_empty().id();
    let ghost = ghost_window(&mut world, a);

    let ((), events) = capture(|| {
        crate::session_end::on_os_session_end(&mut world, bar);
        crate::session_end::on_os_session_end(&mut world, ghost);
    });

    assert_eq!(
        (
            events_named(&events, "os_session_end_begin").len(),
            events_named(&events, "os_session_end_again").len(),
            world.contains_resource::<crate::session_end::SessionEnded>(),
        ),
        (1, 1, true)
    );
}
