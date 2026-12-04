//! アプリの終わりに全部の席を降ろす繰り返しの決定論テスト（偽の SHIORI・実際の窓は作らない）。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_runtime::spine::{Progress, RecordedCall, ScriptedShioriBackend, run_bounded_watching};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

fn closed(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "OnClose"))
    })
}

/// A を起動の席、B（SHIORI は `b`）を検査用の入口の席として起こした足場。
fn rig_with(b: FakeShiori) -> (SwitchRig, GhostSeatId, GhostSeatId) {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        ),
        ("B", b),
    ]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    (rig, a, b)
}

fn rig_with_a_and_b() -> (SwitchRig, GhostSeatId, GhostSeatId) {
    rig_with(FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))))
}

/// 降ろしの記録 1 行の要約（席・ゴースト・道）。
type DownLine = (String, String, String);

/// 取り出した席を別のスレッドで有界に降ろし、結果と `seat_shut_down` の行を返す。
fn shut_down_all(
    rig: &SwitchRig,
    seats: Vec<SeatToDown>,
    budget: Option<WaitBudget>,
) -> (bool, Vec<DownLine>) {
    let (ok, lines) = shut_down_all_lines(rig, seats, budget);
    let lines = lines
        .into_iter()
        .filter(|(event, ..)| event == "seat_shut_down")
        .map(|(_, seat, ghost, path)| (seat, ghost, path))
        .collect();
    (ok, lines)
}

/// 取り出した席を別のスレッドで有界に降ろし、結果と降ろしの記録の行（event・席・ゴースト・道）を返す。
fn shut_down_all_lines(
    rig: &SwitchRig,
    seats: Vec<SeatToDown>,
    budget: Option<WaitBudget>,
) -> (bool, Vec<(String, String, String, String)>) {
    let mut wirings = Vec::new();
    let sendable: Vec<_> = seats
        .into_iter()
        .map(|s| {
            let (session, wiring) = s.session.into_sendable_for_test();
            wirings.push(wiring);
            (s.seat, session, s.quit)
        })
        .collect();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    run_bounded_watching(
        "全部の席を降ろす",
        Progress::Count(&probe),
        move || {
            let seats = sendable
                .into_iter()
                .map(|(seat, session, quit)| SeatToDown {
                    seat,
                    session: session.into_inner(),
                    quit,
                })
                .collect();
            let (down, events) =
                capture(|| shutdown_all_seats(seats, CloseReason::User { scope: 0 }, budget));
            let lines = events
                .iter()
                .filter(|e| {
                    matches!(
                        e.field_str("event"),
                        Some("seat_shut_down" | "seat_shut_down_failed")
                    )
                })
                .map(|e| {
                    (
                        e.field_str("event").unwrap_or_default().to_owned(),
                        e.field("seat").unwrap_or_default().to_owned(),
                        e.field_str("ghost").unwrap_or_default().to_owned(),
                        e.field_str("path").unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            let _ = tx.send((down.result.is_ok(), lines));
        },
    );
    drop(wirings);
    rx.recv().expect("降ろしの結果")
}

fn order(seats: &[SeatToDown]) -> Vec<(GhostSeatId, bool)> {
    seats.iter().map(|s| (s.seat, s.quit)).collect()
}

fn seat_count(rig: &SwitchRig) -> usize {
    rig.world
        .resource::<GhostSeatIndex>()
        .in_boot_order()
        .count()
}

#[test]
fn without_a_quit_seat_all_seats_go_down_in_boot_order_as_force_quit() {
    let (mut rig, a, b) = rig_with_a_and_b();

    let startup = startup_seat(&rig.world);
    let seats = take_seats_for_exit(&mut rig.world);
    let taken = (order(&seats), seat_count(&rig));
    let (ok, lines) = shut_down_all(&rig, seats, None);

    assert_eq!(startup, Some(a));
    assert_eq!(
        taken,
        (vec![(a, false), (b, false)], 2),
        "降ろす順・席は残る"
    );
    assert_eq!(
        (ok, closed(&rig, "A"), closed(&rig, "B")),
        (true, true, true),
        "全部降りた・両方に OnClose が届いた"
    );
    assert_eq!(
        lines,
        vec![
            (a.to_string(), "A".to_owned(), "force_quit".to_owned()),
            (b.to_string(), "B".to_owned(), "force_quit".to_owned()),
        ]
    );
}

#[test]
fn the_quit_seat_goes_down_first_and_the_startup_seat_stays_the_name_source() {
    let (mut rig, a, b) = rig_with_a_and_b();
    rig.world.insert_resource(QuitSeat(b));

    let startup = startup_seat(&rig.world);
    let seats = take_seats_for_exit(&mut rig.world);
    let taken = order(&seats);
    let (ok, lines) = shut_down_all(&rig, seats, None);

    assert_eq!(startup, Some(a));
    assert_eq!(taken, vec![(b, true), (a, false)]);
    assert!(ok);
    assert_eq!(
        lines,
        vec![
            (b.to_string(), "B".to_owned(), "handshake".to_owned()),
            (a.to_string(), "A".to_owned(), "force_quit".to_owned()),
        ]
    );
}

#[test]
fn a_shared_budget_brings_every_seat_down() {
    let (mut rig, _a, _b) = rig_with_a_and_b();

    let seats = take_seats_for_exit(&mut rig.world);
    let budget = WaitBudget {
        started: Instant::now(),
        limit: Duration::from_secs(60),
    };
    let (ok, lines) = shut_down_all(&rig, seats, Some(budget));

    assert_eq!(
        (ok, lines.len(), closed(&rig, "A"), closed(&rig, "B")),
        (true, 2, true, true)
    );
}

/// 先に降ろす B が降ろせなくても A は続けて降り、結果は失敗で、B は `seat_shut_down_failed`・A は `seat_shut_down` の行になる。
#[test]
fn a_seat_that_fails_to_go_down_does_not_keep_the_other_seat_up() {
    let (mut rig, a, b) = rig_with(FakeShiori::Scripted(Box::new(|| {
        ScriptedShioriBackend::builder()
            .notify("OnInitialize", Ok(()))
            .get("OnFirstBoot", Ok(None))
            .get("OnBoot", Ok(Some(r"\0B\e".to_owned())))
            .notify("basewareversion", Ok(()))
            .notify("OnClose", Ok(()))
    })));

    let mut seats = take_seats_for_exit(&mut rig.world);
    seats.reverse();
    let taken = order(&seats);
    let (ok, lines) = shut_down_all_lines(&rig, seats, None);

    assert_eq!(taken, vec![(b, false), (a, false)]);
    assert_eq!(
        (ok, closed(&rig, "A")),
        (false, true),
        "全部は降りていない・A には OnClose が届いた"
    );
    let line = |event: &str, seat: GhostSeatId, ghost: &str| {
        (
            event.to_owned(),
            seat.to_string(),
            ghost.to_owned(),
            "force_quit".to_owned(),
        )
    };
    assert_eq!(
        lines,
        vec![
            line("seat_shut_down_failed", b, "B"),
            line("seat_shut_down", a, "A"),
        ]
    );
}

#[test]
fn no_seats_means_nothing_to_take() {
    let mut world = World::new();
    assert!(take_seats_for_exit(&mut world).is_empty());
    assert_eq!(startup_seat(&world), None);
}
