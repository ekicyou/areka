use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::{KanadeMsg, KanadeNotice, ShioriMethod};
use areka_placement::seat::{GhostSeatForgetters, forget_seat, put_in_seat_map};
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::boot_resolve::boot_resolve_tests::{count_event, events_named};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_switch::on_notice;
use crate::other_ghost_notice::{arrived_refs, changed_refs};
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;

struct Seat {
    id: GhostSeatId,
    kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, folder: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: format!("{folder}name"),
            sakura_name: format!("{folder}sakura"),
            ghost_dir: PathBuf::from(format!("seat_arrival_tests/{folder}")),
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

fn world_with(folders: &[&str]) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    let seats = folders.iter().map(|f| seat(&mut world, f)).collect();
    (world, seats)
}

fn face_of(folder: &str) -> GhostFace {
    GhostFace {
        sakura_name: format!("{folder}sakura"),
        name: format!("{folder}name"),
        shell_folder: String::new(),
    }
}

fn called_by(caller: GhostSeatId, folder: &str) -> ArrivalPending {
    ArrivalPending::Called {
        caller,
        caller_folder: folder.into(),
    }
}

fn boot_talk_ended(
    world: &mut World,
    seat: GhostSeatId,
    script: Option<&str>,
) -> Vec<CapturedEvent> {
    let script = script.map(str::to_owned);
    capture(|| on_notice(world, seat, KanadeNotice::BootTalkEnded { script })).1
}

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
            _ => panic!("GET の RaiseEvent でない"),
        })
        .collect()
}

fn sent_order(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "other_ghost_notice_sent")
        .iter()
        .map(|e| {
            (
                e.field_str("notice").unwrap_or_default().to_owned(),
                e.field("seat").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_called_seat_tells_the_caller_first_then_the_others_in_boot_order() {
    let (mut world, seats) = world_with(&["A", "B", "C", "D"]);
    put_in_seat_map(&mut world, seats[2].id, called_by(seats[0].id, "A"));

    let events = boot_talk_ended(&mut world, seats[2].id, Some(r"\0hi\e"));

    let refs = arrived_refs(&face_of("C"), Some(r"\0hi\e"));
    assert_eq!(
        got(&seats[0]),
        vec![("OnGhostCallComplete".into(), refs.clone())]
    );
    assert_eq!(
        got(&seats[1]),
        vec![("OnOtherGhostBooted".into(), refs.clone())]
    );
    assert!(got(&seats[2]).is_empty());
    assert_eq!(got(&seats[3]), vec![("OnOtherGhostBooted".into(), refs)]);
    assert_eq!(
        sent_order(&events),
        vec![
            ("OnGhostCallComplete".into(), seats[0].id.to_string()),
            ("OnOtherGhostBooted".into(), seats[1].id.to_string()),
            ("OnOtherGhostBooted".into(), seats[3].id.to_string()),
        ]
    );
    assert!(!is_call_booting(&world, seats[2].id));
}

fn assert_skipped(caller_state: impl FnOnce(&mut World, &[Seat]), reason: &str) {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    put_in_seat_map(&mut world, seats[2].id, called_by(seats[0].id, "A"));
    caller_state(&mut world, &seats);

    let events = boot_talk_ended(&mut world, seats[2].id, None);

    assert!(
        got(&seats[0]).is_empty(),
        "{reason}: 呼んだ席へは何も送らない"
    );
    assert_eq!(
        got(&seats[1]),
        vec![(
            "OnOtherGhostBooted".into(),
            arrived_refs(&face_of("C"), None)
        )],
        "{reason}"
    );
    let skipped = events_named(&events, "ghost_call_complete_skipped");
    assert_eq!(skipped.len(), 1, "{reason}: {events:?}");
    assert_eq!(skipped[0].level, tracing::Level::INFO);
    assert_eq!(skipped[0].field_str("reason"), Some(reason));
}

#[test]
fn a_caller_that_stopped_is_not_told_but_the_others_are() {
    assert_skipped(
        |world, seats| {
            take_seat_session_for_test(world, seats[0].id);
        },
        "caller_gone",
    );
}

#[test]
fn a_caller_that_changed_ghost_is_not_told_but_the_others_are() {
    assert_skipped(
        |world, seats| {
            put_in_seat_map(world, seats[2].id, called_by(seats[0].id, "Z"));
        },
        "caller_changed",
    );
}

#[test]
fn a_closing_caller_is_not_told_but_the_others_are() {
    assert_skipped(
        |world, seats| {
            let (close_tx, _close_rx) = mpsc::channel();
            put_in_seat_map(
                world,
                seats[0].id,
                MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
            );
            request_close(world, seats[0].id, 0);
        },
        "caller_closing",
    );
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

#[test]
fn a_seat_booted_for_a_swap_tells_everyone_else_that_it_booted() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    put_in_seat_map(&mut world, seats[2].id, ArrivalPending::Booted);
    assert!(!is_call_booting(&world, seats[2].id));

    boot_talk_ended(&mut world, seats[2].id, Some("hello"));

    let refs = arrived_refs(&face_of("C"), Some("hello"));
    let told = vec![("OnOtherGhostBooted".into(), refs)];
    assert_eq!(got(&seats[0]), told);
    assert_eq!(got(&seats[1]), told);
    assert!(got(&seats[2]).is_empty());
}

#[test]
fn a_seat_booted_for_a_swap_drops_its_record_when_it_is_rebooted_or_forgotten() {
    let (mut world, seats) = world_with(&["A", "B"]);
    put_in_seat_map(&mut world, seats[1].id, ArrivalPending::Booted);
    let (_, events) = capture(|| on_seat_booted(&mut world, seats[1].id, None));
    assert_eq!(count_event(&events, "arrival_dropped"), 1);
    boot_talk_ended(&mut world, seats[1].id, None);
    assert!(got(&seats[0]).is_empty());

    let (_, _, events) = forget_with_arrival(ArrivalPending::Booted);
    assert_eq!(count_event(&events, "arrival_dropped"), 1);
    assert_eq!(count_event(&events, "ghost_call_failed"), 0);
}

#[test]
fn a_changed_seat_tells_the_others_with_both_faces() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    let prev = face_of("P");
    put_in_seat_map(
        &mut world,
        seats[1].id,
        ArrivalPending::Changed {
            prev: prev.clone(),
            script: Some("bye".into()),
        },
    );

    let events = boot_talk_ended(&mut world, seats[1].id, Some("hello"));

    let refs = changed_refs(&prev, Some("bye"), &face_of("B"), Some("hello"));
    assert_eq!(
        got(&seats[0]),
        vec![("OnOtherGhostChanged".into(), refs.clone())]
    );
    assert!(got(&seats[1]).is_empty());
    assert_eq!(got(&seats[2]), vec![("OnOtherGhostChanged".into(), refs)]);
    assert_eq!(count_event(&events, "other_ghost_notice_sent"), 2);
}

#[test]
fn a_boot_that_was_not_a_call_or_a_change_sends_nothing() {
    let (mut world, seats) = world_with(&["A", "B"]);
    let events = boot_talk_ended(&mut world, seats[1].id, Some("hello"));
    assert!(seats.iter().all(|s| got(s).is_empty()));
    assert_eq!(count_event(&events, "other_ghost_notice_none"), 0);
    assert_eq!(count_event(&events, "other_ghost_notice_sent"), 0);
}

#[test]
fn the_arrival_record_is_spent_after_the_boot_talk_ends() {
    let (mut world, seats) = world_with(&["A", "B"]);
    put_in_seat_map(&mut world, seats[1].id, called_by(seats[0].id, "A"));
    boot_talk_ended(&mut world, seats[1].id, None);
    let _ = got(&seats[0]);

    boot_talk_ended(&mut world, seats[1].id, None);
    assert!(got(&seats[0]).is_empty());
}

fn forget_with_arrival(pending: ArrivalPending) -> (World, Vec<Seat>, Vec<CapturedEvent>) {
    let (mut world, seats) = world_with(&["A", "B"]);
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget_arrival);
    put_in_seat_map(&mut world, seats[1].id, pending);
    let (_, events) = capture(|| forget_seat(&mut world, seats[1].id));
    (world, seats, events)
}

#[test]
fn a_called_seat_forgotten_before_its_boot_talk_ends_is_a_failed_call() {
    let (world, seats, events) = forget_with_arrival(called_by(GhostSeatId::FIRST, "A"));
    let failed = events_named(&events, "ghost_call_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, tracing::Level::WARN);
    assert_eq!(
        failed[0].field_str("reason"),
        Some("stopped_before_boot_talk_end")
    );
    assert!(!is_call_booting(&world, seats[1].id));
    assert!(got(&seats[0]).is_empty());
}

#[test]
fn a_changed_seat_forgotten_before_its_boot_talk_ends_is_dropped_quietly() {
    let (world, seats, events) = forget_with_arrival(ArrivalPending::Changed {
        prev: face_of("P"),
        script: None,
    });
    assert_eq!(count_event(&events, "ghost_call_failed"), 0);
    assert!(areka_placement::seat::in_seat_map::<ArrivalPending>(&world, seats[1].id).is_none());
}

#[test]
fn a_switch_on_a_called_seat_before_its_boot_talk_ends_is_refused_and_keeps_the_record() {
    use crate::ghost_switch::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch};
    use areka_kanade::ChangeOrigin;

    for (origin, ghost) in [
        (ChangeOrigin::Automatic, GhostSpec::Name("X".into())),
        (ChangeOrigin::Manual, GhostSpec::Folder("X".into())),
    ] {
        let (mut world, seats) = world_with(&["A", "B"]);
        put_in_seat_map(&mut world, seats[1].id, called_by(seats[0].id, "A"));

        let (verdict, events) = capture(|| {
            request_ghost_switch(
                &mut world,
                seats[1].id,
                SwitchRequest {
                    ghost,
                    raise_event: true,
                    origin,
                    boot_event: None,
                },
            )
        });

        let refused = events_named(&events, "ghost_switch_refused");
        assert_eq!(verdict, SwitchVerdict::CallBooting, "{origin:?}");
        assert_eq!(refused.len(), 1, "{origin:?}: {events:?}");
        assert_eq!(refused[0].level, tracing::Level::WARN);
        assert_eq!(refused[0].field_str("reason"), Some("call_booting"));
        assert!(
            is_call_booting(&world, seats[1].id),
            "{origin:?}: 控えが残る"
        );
        assert!(seats.iter().all(|s| got(s).is_empty()), "{origin:?}");
    }
}

#[test]
fn a_reboot_drops_a_stale_changed_record_and_places_the_next_one() {
    let (mut world, seats) = world_with(&["A", "B"]);
    let stale = ArrivalPending::Changed {
        prev: face_of("P"),
        script: Some("old".into()),
    };
    put_in_seat_map(&mut world, seats[1].id, stale.clone());

    on_seat_booted(&mut world, seats[1].id, None);
    boot_talk_ended(&mut world, seats[1].id, None);
    assert!(got(&seats[0]).is_empty(), "古い控えで知らせない");

    put_in_seat_map(&mut world, seats[1].id, stale);
    let next = ArrivalPending::Changed {
        prev: face_of("Q"),
        script: None,
    };
    on_seat_booted(&mut world, seats[1].id, Some(next.clone()));
    assert_eq!(
        areka_placement::seat::in_seat_map::<ArrivalPending>(&world, seats[1].id),
        Some(&next)
    );
}

#[test]
fn a_reboot_keeps_a_called_record() {
    let (mut world, seats) = world_with(&["A", "B"]);
    put_in_seat_map(&mut world, seats[1].id, called_by(seats[0].id, "A"));
    on_seat_booted(&mut world, seats[1].id, None);
    assert!(is_call_booting(&world, seats[1].id));
}
