use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::{ChangeOrigin, KanadeMsg, KanadeNotice, ShioriMethod};
use areka_placement::seat::{put_in_seat_map, take_from_seat_map};
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_swap::{enter_for_test, hold_for_test, install};
use crate::seat_arrival::ArrivalPending;
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;
use areka_interface::switch_in_flight::{PrevGhost, SwitchInFlight, SwitchStage, SwitchTarget};

fn face(sakura: &str, name: &str, shell: &str) -> GhostFace {
    GhostFace {
        sakura_name: sakura.into(),
        name: name.into(),
        shell_folder: shell.into(),
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn calling_refs_put_the_callee_in_ref0_to_3() {
    let dir = std::path::absolute("ghost/B").unwrap();
    let target = CallTarget {
        dir: dir.clone(),
        folder: "B".into(),
        name: "Bee".into(),
        sakura_name: Some("Bさくら".into()),
    };
    assert_eq!(
        calling_refs(&target, ChangeOrigin::Manual),
        vec![
            "Bさくら".to_owned(),
            "manual".into(),
            "Bee".into(),
            dir.display().to_string()
        ]
    );
    let nameless = CallTarget {
        sakura_name: None,
        ..target
    };
    assert_eq!(
        calling_refs(&nameless, ChangeOrigin::Automatic)[..2],
        s(&["", "automatic"])
    );
}

#[test]
fn arrived_refs_keep_the_gaps_and_put_the_shell_in_ref7() {
    let b = face("Bさくら", "Bee", "master");
    assert_eq!(
        arrived_refs(&b, Some(r"\0hi\e")),
        s(&["Bさくら", r"\0hi\e", "Bee", "", "", "", "", "master"])
    );
    assert_eq!(
        arrived_refs(&b, None),
        s(&["Bさくら", "", "Bee", "", "", "", "", "master"])
    );
}

#[test]
fn changed_refs_put_the_shells_in_ref14_and_ref15() {
    let prev = face("Aさくら", "Ay", "shellA");
    let now = face("Bさくら", "Bee", "shellB");
    let refs = changed_refs(&prev, Some("bye"), &now, Some("hello"));
    assert_eq!(
        refs,
        s(&[
            "Aさくら",
            "Bさくら",
            "bye",
            "hello",
            "Ay",
            "Bee",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "shellA",
            "shellB"
        ])
    );
    let back = changed_refs(&prev, None, &now, None);
    assert_eq!(back.len(), 16);
    assert_eq!((back[2].as_str(), back[3].as_str()), ("", ""));
}

struct Seat {
    id: GhostSeatId,
    kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.into(),
            sakura_name: name.into(),
            ghost_dir: PathBuf::from(format!("other_ghost_notice_tests/{name}")),
            kanade: kanade_tx,
            notices,
            scopes: vec![],
        },
    );
    Seat {
        id,
        kanade,
        _notices: notice_tx,
    }
}

fn world_with(names: &[&str]) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    let seats = names.iter().map(|n| seat(&mut world, n)).collect();
    (world, seats)
}

fn ids(seats: &[Seat]) -> Vec<GhostSeatId> {
    seats.iter().map(|s| s.id).collect()
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

fn switching(seat: GhostSeatId) -> (GhostSeatId, SwitchInFlight) {
    let ghost = |n: &str| PathBuf::from(format!("other_ghost_notice_tests/{n}"));
    (
        seat,
        SwitchInFlight {
            target: SwitchTarget {
                dir: ghost("X"),
                folder: "X".into(),
                name: "X".into(),
                sakura_name: None,
            },
            prev: PrevGhost {
                dir: ghost("B"),
                name: None,
                sakura_name: None,
                shell_folder: String::new(),
            },
            stage: SwitchStage::SendOff,
            boot_event: None,
            copy: areka_interface::switch_in_flight::SwitchCopy::None,
        },
    )
}

#[test]
fn recipients_are_open_seats_in_boot_order() {
    let (world, seats) = world_with(&["A", "B", "C"]);
    assert_eq!(recipients(&world, &[]), ids(&seats));
    assert_eq!(
        recipients(&world, &[seats[1].id]),
        vec![seats[0].id, seats[2].id]
    );
}

#[test]
fn recipients_leave_out_closing_switching_and_call_booting_seats() {
    let (mut world, seats) = world_with(&["A", "B", "C", "D", "E"]);
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut world,
        seats[1].id,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut world, seats[1].id, 0);
    let (seat, inflight) = switching(seats[2].id);
    put_in_seat_map(&mut world, seat, inflight);
    put_in_seat_map(
        &mut world,
        seats[3].id,
        ArrivalPending::Called {
            caller: seats[0].id,
            caller_folder: "A".into(),
        },
    );
    put_in_seat_map(
        &mut world,
        seats[4].id,
        ArrivalPending::Changed {
            prev: face("", "", ""),
            script: None,
        },
    );

    assert_eq!(recipients(&world, &[]), vec![seats[0].id, seats[4].id]);
}

#[test]
fn recipients_leave_out_a_seat_without_a_session() {
    let (mut world, seats) = world_with(&["A", "B"]);
    take_seat_session_for_test(&mut world, seats[0].id);
    assert_eq!(recipients(&world, &[]), vec![seats[1].id]);
}

#[test]
fn a_lone_seat_has_no_recipients_and_nothing_is_sent() {
    let (world, seats) = world_with(&["A"]);
    assert!(recipients(&world, &[seats[0].id]).is_empty());

    let (sent, events) =
        capture(|| send_to_recipients(&world, &[seats[0].id], "OnOtherGhostBooted", s(&["x"])));
    assert_eq!(sent, 0);
    assert_eq!(count_event(&events, "other_ghost_notice_none"), 1);
    assert!(seats[0].kanade.try_recv().is_err());
}

#[test]
fn notices_go_to_each_recipient_as_get_in_boot_order() {
    let (world, seats) = world_with(&["A", "B", "C"]);
    let (sent, events) = capture(|| {
        send_to_recipients(
            &world,
            &[seats[1].id],
            "OnOtherGhostClosed",
            s(&["b", "", "B"]),
        )
    });
    assert_eq!(sent, 2);
    assert_eq!(count_event(&events, "other_ghost_notice_sent"), 2);
    for (i, seat) in seats.iter().enumerate() {
        let got: Vec<_> = seat.kanade.try_iter().collect();
        if i == 1 {
            assert!(got.is_empty());
            continue;
        }
        assert!(
            matches!(
                got.as_slice(),
                [KanadeMsg::RaiseEvent { id, references, method: ShioriMethod::Get, reply: None }]
                    if id == "OnOtherGhostClosed" && *references == s(&["b", "", "B"])
            ),
            "{} 件",
            got.len()
        );
    }
}

#[test]
fn a_dead_kanade_is_logged_and_the_next_recipient_still_gets_it() {
    let (world, mut seats) = world_with(&["A", "B"]);
    let dead = seats.remove(0);
    drop(dead.kanade);
    let (sent, events) =
        capture(|| send_to_recipients(&world, &[], "OnOtherGhostBooted", s(&["b"])));
    assert_eq!(sent, 1);
    assert_eq!(count_event(&events, "other_ghost_notice_send_failed"), 1);
    assert_eq!(seats[0].kanade.try_iter().count(), 1);
}

/// 届いた GET のイベントの名前と Reference。
fn got(seat: &Seat) -> Vec<(String, Vec<String>)> {
    seat.kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::RaiseEvent {
                id,
                references,
                method: ShioriMethod::Get,
                reply: None,
            } => (id, references),
            _ => panic!("GET の送りではない"),
        })
        .collect()
}

#[test]
fn send_to_all_reaches_each_awake_ghost_once() {
    let (world, seats) = world_with(&["A", "B"]);
    send_get_to_all(&world, "OnX", &s(&["r0", "r1"]));
    for seat in &seats {
        assert_eq!(got(seat), vec![("OnX".to_owned(), s(&["r0", "r1"]))]);
    }
}

#[test]
fn send_to_all_skips_busy_seats_for_good_and_logs_no_reference() {
    let (mut world, seats) = world_with(&["A", "B", "C", "D", "E"]);
    install(&mut world);
    enter_for_test(&mut world, seats[0].id);
    hold_for_test(&mut world, seats[4].id);
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut world,
        seats[1].id,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut world, seats[1].id, 0);
    let (seat, inflight) = switching(seats[2].id);
    put_in_seat_map(&mut world, seat, inflight);
    put_in_seat_map(
        &mut world,
        seats[3].id,
        ArrivalPending::Called {
            caller: seats[0].id,
            caller_folder: "A".into(),
        },
    );
    // 終了の頼みで届いた分は、この試験の対象ではない。
    let _ = seats[1].kanade.try_iter().count();

    let ((), events) = capture(|| send_get_to_all(&world, "OnX", &s(&["secret-marker"])));

    assert_eq!(got(&seats[0]).len(), 1);
    for seat in &seats[1..] {
        assert!(got(seat).is_empty());
    }
    let skipped: Vec<_> = events
        .iter()
        .filter(|e| format!("{e:?}").contains("event_skipped_seat"))
        .collect();
    assert_eq!(skipped.len(), 3, "{events:?}");
    for (event, seat) in skipped.iter().zip(&seats[1..4]) {
        assert_eq!(event.level, tracing::Level::INFO);
        let text = format!("{event:?}");
        assert!(text.contains(&seat.id.to_string()), "{text}");
        assert!(text.contains("OnX"), "{text}");
    }
    assert_one_event(&events, "ghost_swap_event_withheld", tracing::Level::INFO);
    assert!(!format!("{events:?}").contains("secret-marker"));

    // 途中が明けても、とばした分は後から届かない。
    take_from_seat_map::<SwitchInFlight>(&mut world, seats[2].id);
    take_from_seat_map::<ArrivalPending>(&mut world, seats[3].id);
    send_get_to_all(&world, "OnY", &[]);
    for seat in &seats[2..4] {
        assert_eq!(got(seat), vec![("OnY".to_owned(), vec![])]);
    }
}
