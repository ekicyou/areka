//! 2 体の World の終了相: 知らせは送り主の席で捌かれ、どの席の止まりでもアプリを 1 度だけ終える。

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use areka_kanade::{KanadeNotice, KanadeStopCause, KanadeStopped};
use log_capture_kit::capture;

use super::*;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};

struct Pair {
    world: World,
    a: (GhostSeatId, Sender<KanadeNotice>),
    b: (GhostSeatId, Sender<KanadeNotice>),
}

fn pair() -> Pair {
    let mut world = World::new();
    world.insert_non_send(wintf::AppExit::new());
    let mut seat = |name: &str| {
        let (kanade, _kanade_rx) = mpsc::channel();
        let (tx, notices) = mpsc::channel();
        let seat = add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: name.to_owned(),
                ghost_dir: PathBuf::from(format!(r"C:\ghost\{name}")),
                kanade,
                notices,
                scopes: vec![0, 1],
            },
        );
        (seat, tx)
    };
    let a = seat("A");
    let b = seat("B");
    Pair { world, a, b }
}

fn stopped() -> KanadeNotice {
    KanadeNotice::Stopped(KanadeStopped {
        cause: KanadeStopCause::Quit,
        handoff: None,
    })
}

fn exit_requested(world: &World) -> bool {
    world.non_send::<wintf::AppExit>().is_requested()
}

fn quit_seat(world: &World) -> Option<GhostSeatId> {
    world.get_resource::<QuitSeat>().map(|q| q.0)
}

fn quit_lines(events: &[log_capture_kit::CapturedEvent]) -> Vec<Option<String>> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_quit"))
        .map(|e| e.field("seat").map(str::to_owned))
        .collect()
}

#[test]
fn a_stop_and_b_steady_in_one_pass_end_the_app_on_a() {
    let mut p = pair();
    p.a.1.send(stopped()).unwrap();
    p.b.1.send(KanadeNotice::Steady).unwrap();

    let (consumed, events) = capture(|| run_ghost_quit_phase(&mut p.world));

    let left_in_b = p
        .world
        .non_send::<GhostSeats>()
        .get(p.b.0)
        .map(|s| s.notices().try_iter().count());
    assert_eq!(
        (
            consumed,
            exit_requested(&p.world),
            quit_seat(&p.world),
            quit_lines(&events),
            left_in_b,
        ),
        (
            true,
            true,
            Some(p.a.0),
            vec![Some(p.a.0.to_string())],
            Some(0),
        ),
        "消化した・終了の指示・終わりを起こした席・記録の席・B に残った知らせ"
    );
}

#[test]
fn b_stop_during_a_handshake_is_recorded_as_b_not_a() {
    let mut p = pair();
    p.a.1.send(KanadeNotice::Steady).unwrap();
    p.b.1.send(stopped()).unwrap();

    let (_, events) = capture(|| run_ghost_quit_phase(&mut p.world));

    assert_eq!(
        (quit_seat(&p.world), quit_lines(&events)),
        (Some(p.b.0), vec![Some(p.b.0.to_string())])
    );
}

#[test]
fn steady_notices_from_both_seats_do_not_end_the_app() {
    let mut p = pair();
    p.a.1.send(KanadeNotice::Steady).unwrap();
    p.b.1.send(KanadeNotice::Steady).unwrap();

    let consumed = run_ghost_quit_phase(&mut p.world);

    assert_eq!(
        (consumed, exit_requested(&p.world), quit_seat(&p.world)),
        (false, false, None)
    );
}

#[test]
fn stops_from_both_seats_end_the_app_once_on_the_first_seat() {
    let mut p = pair();
    p.b.1.send(stopped()).unwrap();
    p.a.1.send(stopped()).unwrap();

    let (_, events) = capture(|| run_ghost_quit_phase(&mut p.world));

    let extra = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_quit_extra"))
        .count();
    assert_eq!(
        (quit_seat(&p.world), quit_lines(&events).len(), extra),
        (Some(p.a.0), 1, 1),
        "席は起きた順に捌くので、送った順に関わらず先に起きた A が終わりを起こす"
    );
}
