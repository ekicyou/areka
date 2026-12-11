use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::KanadeMsg;
use areka_placement::seat::{GhostSeatNames, forget_seat, put_in_seat_map};
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_switch::SwitchStage;
use crate::session_end::test_support::reservation;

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
