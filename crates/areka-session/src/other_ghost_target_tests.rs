use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::put_in_seat_map;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_swap::{enter_for_test, install};
use crate::seat_arrival::ArrivalPending;

struct Seats {
    ids: Vec<GhostSeatId>,
    _kanade: Vec<mpsc::Receiver<KanadeMsg>>,
    _notices: Vec<mpsc::Sender<KanadeNotice>>,
}

fn world_with(names: &[&str]) -> (World, Seats) {
    let mut world = World::new();
    install(&mut world);
    let mut seats = Seats {
        ids: Vec::new(),
        _kanade: Vec::new(),
        _notices: Vec::new(),
    };
    for (i, name) in names.iter().enumerate() {
        let (kanade_tx, kanade) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        seats.ids.push(add_seat_for_test(
            &mut world,
            SeatFixture {
                name: (*name).into(),
                sakura_name: format!("{name}さくら"),
                ghost_dir: PathBuf::from(format!("other_ghost_target_tests/folder{i}")),
                kanade: kanade_tx,
                notices,
                scopes: vec![],
            },
        ));
        seats._kanade.push(kanade);
        seats._notices.push(notice_tx);
    }
    (world, seats)
}

fn call_booting(world: &mut World, seat: GhostSeatId, caller: GhostSeatId) {
    put_in_seat_map(
        world,
        seat,
        ArrivalPending::Called {
            caller,
            caller_folder: "folder0".into(),
        },
    );
}

#[test]
fn one_name_resolves_to_its_seat() {
    let (world, s) = world_with(&["A", "B", "C"]);
    assert_eq!(
        resolve(&world, s.ids[0], "C", "OnX"),
        vec![Target::Seat(s.ids[2])]
    );
}

#[test]
fn names_split_by_byte_1_resolve_in_written_order() {
    let (world, s) = world_with(&["A", "B", "C"]);
    assert_eq!(
        resolve(&world, s.ids[0], "C\u{1}B", "OnX"),
        vec![Target::Seat(s.ids[2]), Target::Seat(s.ids[1])]
    );
}

#[test]
fn all_ghosts_are_the_others_in_boot_order_without_unacceptable_seats() {
    let (mut world, s) = world_with(&["A", "B", "C", "D"]);
    call_booting(&mut world, s.ids[2], s.ids[0]);
    assert_eq!(
        resolve(&world, s.ids[1], "__SYSTEM_ALL_GHOST__", "OnX"),
        vec![Target::Seat(s.ids[0]), Target::Seat(s.ids[3])]
    );
}

#[test]
fn all_ghosts_with_nobody_else_is_empty() {
    let (world, s) = world_with(&["A"]);
    assert!(resolve(&world, s.ids[0], "__SYSTEM_ALL_GHOST__", "OnX").is_empty());
}

#[test]
fn own_name_is_skipped_with_a_debug_record() {
    let (world, s) = world_with(&["A", "B"]);
    let (got, events) = capture(|| resolve(&world, s.ids[0], "A\u{1}B", "OnX"));
    assert_eq!(got, vec![Target::Seat(s.ids[1])]);
    assert_one_event(&events, "other_ghost_self_skipped", tracing::Level::DEBUG);
}

#[test]
fn same_name_prefers_the_first_in_boot_order() {
    let (world, s) = world_with(&["A", "B", "B"]);
    assert_eq!(
        resolve(&world, s.ids[0], "B", "OnX"),
        vec![Target::Seat(s.ids[1])]
    );
}

#[test]
fn same_name_prefers_the_displayed_seat_in_swap_mode() {
    let (mut world, s) = world_with(&["A", "B", "B"]);
    enter_for_test(&mut world, s.ids[2]);
    assert_eq!(
        resolve(&world, s.ids[0], "B", "OnX"),
        vec![Target::Seat(s.ids[2])]
    );
}

#[test]
fn unmatched_names_are_missing_with_a_warn_record() {
    let (world, s) = world_with(&["A", "B"]);
    let uuid = "0123abcd-4567-89ef-0123-456789abcdef";
    let field = format!("Zed\u{1}{uuid}\u{1}B\u{1}folder1\u{1}Bさくら");
    let (got, events) = capture(|| resolve(&world, s.ids[0], &field, "OnX"));
    assert_eq!(
        got,
        vec![
            Target::Missing {
                written: "Zed".into()
            },
            Target::Missing {
                written: uuid.into()
            },
            Target::Seat(s.ids[1]),
            Target::Missing {
                written: "folder1".into()
            },
            Target::Missing {
                written: "Bさくら".into()
            },
        ]
    );
    assert_eq!(count_event(&events, "other_ghost_target_missing"), 4);
}

#[test]
fn a_matched_unacceptable_seat_is_unacceptable_with_a_warn_record() {
    let (mut world, s) = world_with(&["A", "B"]);
    call_booting(&mut world, s.ids[1], s.ids[0]);
    let (got, events) = capture(|| resolve(&world, s.ids[0], "B", "OnX"));
    assert_eq!(
        got,
        vec![Target::Unacceptable {
            written: "B".into(),
            seat: s.ids[1]
        }]
    );
    assert_one_event(
        &events,
        "other_ghost_target_unacceptable",
        tracing::Level::WARN,
    );
}
