use std::path::PathBuf;
use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::KanadeNotice;
use areka_placement::seat::{forget_seat, put_in_seat_map};
use areka_runtime::hit_region::HitRegion;
use areka_runtime::other_ghost_cue::OtherGhostCue;
use areka_talk::{SecurityLevel, TalkId};
use bevy_ecs::schedule::Schedules;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_swap::{enter_for_test, hold_for_test, install, withhold_event};
use crate::other_ghost_line::{bind, drain_other_ghost_lines, hold, register};
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;

struct Seat {
    id: GhostSeatId,
    kanade: mpsc::Receiver<KanadeMsg>,
    line: mpsc::Sender<OtherGhostCue>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn world_with(names: &[&str]) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    install(&mut world);
    let seats = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let (kanade_tx, kanade) = mpsc::channel();
            let (notice_tx, notices) = mpsc::channel();
            let id = add_seat_for_test(
                &mut world,
                SeatFixture {
                    name: (*name).into(),
                    sakura_name: format!("{name}さくら"),
                    ghost_dir: PathBuf::from(format!("other_ghost_raise_tests/folder{i}")),
                    kanade: kanade_tx,
                    notices,
                    scopes: vec![],
                },
            );
            let (line, rx) = mpsc::channel();
            hold(&mut world, rx);
            bind(&mut world, id);
            Seat {
                id,
                kanade,
                line,
                _notices: notice_tx,
            }
        })
        .collect();
    (world, seats)
}

fn refs(v: &[&str]) -> Arc<[Arc<str>]> {
    v.iter().map(|r| Arc::from(*r)).collect()
}

fn send(seat: &Seat, verb: OtherGhostVerb, targets: &str, references: &Arc<[Arc<str>]>) {
    seat.line
        .send(OtherGhostCue::Send(OtherGhostSend {
            verb,
            targets: targets.into(),
            event: "OnX".into(),
            references: Arc::clone(references),
            level: SecurityLevel::Local,
            talk_id: TalkId(7),
        }))
        .unwrap();
}

fn take_event(seat: &Seat) -> OtherGhostEvent {
    let got: Vec<KanadeMsg> = seat.kanade.try_iter().collect();
    match <[KanadeMsg; 1]>::try_from(got) {
        Ok([KanadeMsg::OtherGhostEvent(event)]) => event,
        Ok(_) => panic!("OtherGhostEvent でない"),
        Err(got) => panic!("{} 件", got.len()),
    }
}

fn reply(event: OtherGhostEvent, outcome: OtherGhostOutcome) {
    event.reply.expect("返信端").send(outcome).unwrap();
}

fn failure_events(seat: &Seat) -> Vec<(String, Vec<String>)> {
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

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn raise_reaches_the_receiver_as_get_with_references_and_the_sender_name() {
    let (mut world, seats) = world_with(&["A", "B"]);
    let r = refs(&["r0", "r1"]);
    send(&seats[0], OtherGhostVerb::Raise, "B", &r);

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    let event = take_event(&seats[1]);
    assert_eq!(event.id, "OnX");
    assert!(matches!(event.method, ShioriMethod::Get));
    assert!(Arc::ptr_eq(&event.references, &r));
    assert_eq!(event.from.as_deref(), Some("Aさくら"));
    assert_eq!(event.level, SecurityLevel::Local);
    assert!(event.reply.is_some());
    assert_one_event(&events, "other_ghost_event_sent", tracing::Level::DEBUG);
    assert!(seats[0].kanade.try_recv().is_err());
}

#[test]
fn notify_reaches_the_receiver_as_notify() {
    let (mut world, seats) = world_with(&["A", "B"]);
    send(&seats[0], OtherGhostVerb::Notify, "B", &refs(&["r0"]));
    drain_other_ghost_lines(&mut world);

    let event = take_event(&seats[1]);
    assert!(matches!(event.method, ShioriMethod::Notify));
    assert_eq!(event.from.as_deref(), Some("Aさくら"));
}

#[test]
fn missing_204_and_delivered_make_one_failure_event_in_written_order() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    send(
        &seats[0],
        OtherGhostVerb::Raise,
        "Zed\u{1}B\u{1}C",
        &refs(&["r0"]),
    );
    drain_other_ghost_lines(&mut world);
    let to_b = take_event(&seats[1]);
    let to_c = take_event(&seats[2]);
    assert!(failure_events(&seats[0]).is_empty(), "返事の前には送らない");

    reply(to_c, OtherGhostOutcome::Delivered);
    drain_other_ghost_lines(&mut world);
    assert!(failure_events(&seats[0]).is_empty(), "B の返事がまだ");

    reply(to_b, OtherGhostOutcome::Declined { status: 204 });
    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));
    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound\u{1}204", "Zed\u{1}Bさくら", "OnX", "r0"])
        )]
    );
    assert_one_event(&events, "other_ghost_failure_sent", tracing::Level::INFO);

    drain_other_ghost_lines(&mut world);
    assert!(failure_events(&seats[0]).is_empty(), "1 回だけ");
}

#[test]
fn nothing_but_delivered_sends_no_failure_event() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    send(
        &seats[0],
        OtherGhostVerb::Notify,
        "__SYSTEM_ALL_GHOST__",
        &refs(&[]),
    );
    drain_other_ghost_lines(&mut world);
    reply(take_event(&seats[1]), OtherGhostOutcome::Delivered);
    reply(take_event(&seats[2]), OtherGhostOutcome::Delivered);
    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert!(failure_events(&seats[0]).is_empty());
    assert_eq!(count_event(&events, "other_ghost_failure_sent"), 0);
    assert!(
        in_seat_map_mut::<OtherGhostLink>(&mut world, seats[0].id)
            .unwrap()
            .pending
            .is_empty()
    );
}

#[test]
fn notify_failure_carries_the_status_and_the_receiver_sakura_name() {
    let (mut world, seats) = world_with(&["A", "B"]);
    send(&seats[0], OtherGhostVerb::Notify, "B", &refs(&["r0"]));
    drain_other_ghost_lines(&mut world);
    reply(
        take_event(&seats[1]),
        OtherGhostOutcome::Declined { status: 500 },
    );
    drain_other_ghost_lines(&mut world);

    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnNotifyOtherFailure".to_owned(),
            s(&["500", "Bさくら", "OnX", "r0"])
        )]
    );
}

#[test]
fn a_dropped_reply_is_notfound_under_the_written_name() {
    let (mut world, seats) = world_with(&["A", "B"]);
    send(&seats[0], OtherGhostVerb::Raise, "B", &refs(&[]));
    drain_other_ghost_lines(&mut world);
    drop(take_event(&seats[1]));

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound", "B", "OnX"])
        )]
    );
    assert_one_event(&events, "other_ghost_receiver_gone", tracing::Level::WARN);
    let gone = events
        .iter()
        .find(|e| e.field_str("event") == Some("other_ghost_receiver_gone"))
        .unwrap();
    assert_eq!(gone.field("ghost"), Some("A"));
    assert_eq!(gone.field("receiver_ghost"), Some("B"));
}

#[test]
fn failed_and_not_accepted_receivers_are_notfound_with_their_records() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    send(&seats[0], OtherGhostVerb::Raise, "B\u{1}C", &refs(&[]));
    drain_other_ghost_lines(&mut world);
    reply(take_event(&seats[1]), OtherGhostOutcome::Failed);
    reply(take_event(&seats[2]), OtherGhostOutcome::NotAccepted);

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound\u{1}notfound", "B\u{1}C", "OnX"])
        )]
    );
    assert_one_event(&events, "other_ghost_receiver_failed", tracing::Level::WARN);
    assert_one_event(
        &events,
        "other_ghost_receiver_not_accepted",
        tracing::Level::WARN,
    );
}

#[test]
fn a_dead_receiver_kanade_is_notfound_in_the_same_frame() {
    let (mut world, mut seats) = world_with(&["A", "B"]);
    drop(seats.remove(1).kanade);
    send(&seats[0], OtherGhostVerb::Raise, "B", &refs(&[]));

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound", "B", "OnX"])
        )]
    );
    assert_one_event(
        &events,
        "other_ghost_event_send_failed",
        tracing::Level::WARN,
    );
}

#[test]
fn a_closing_sender_gets_no_failure_event_and_it_is_recorded() {
    let (mut world, seats) = world_with(&["A", "B"]);
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut world,
        seats[0].id,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut world, seats[0].id, 0);
    send(&seats[0], OtherGhostVerb::Raise, "Zed", &refs(&[]));

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert!(failure_events(&seats[0]).is_empty());
    assert_one_event(
        &events,
        "other_ghost_failure_withheld",
        tracing::Level::INFO,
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
fn a_hidden_receiver_waiting_its_turn_still_gets_the_event() {
    let (mut world, seats) = world_with(&["A", "B"]);
    enter_for_test(&mut world, seats[0].id);
    hold_for_test(&mut world, seats[1].id);
    assert!(withhold_event(&world, seats[1].id, "OnX"));

    send(&seats[0], OtherGhostVerb::Raise, "B", &refs(&[]));
    drain_other_ghost_lines(&mut world);

    assert_eq!(take_event(&seats[1]).id, "OnX");
}

#[test]
fn a_hidden_sender_waiting_its_turn_still_gets_its_failure_event() {
    let (mut world, seats) = world_with(&["A", "B"]);
    enter_for_test(&mut world, seats[1].id);
    hold_for_test(&mut world, seats[0].id);
    assert!(withhold_event(&world, seats[0].id, "OnRaiseOtherFailure"));

    send(&seats[0], OtherGhostVerb::Raise, "Zed", &refs(&[]));
    drain_other_ghost_lines(&mut world);

    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound", "Zed", "OnX"])
        )]
    );
}

#[test]
fn all_ghosts_with_nobody_else_sends_nothing() {
    let (mut world, seats) = world_with(&["A"]);
    send(
        &seats[0],
        OtherGhostVerb::Raise,
        "__SYSTEM_ALL_GHOST__",
        &refs(&[]),
    );

    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert!(seats[0].kanade.try_recv().is_err());
    assert_one_event(&events, "other_ghost_no_recipient", tracing::Level::DEBUG);
    assert!(
        in_seat_map_mut::<OtherGhostLink>(&mut world, seats[0].id)
            .unwrap()
            .pending
            .is_empty()
    );
}

#[test]
fn rebinding_or_forgetting_the_sender_drops_the_waiting_tags_with_a_record() {
    let (mut world, seats) = world_with(&["A", "B", "C"]);
    world.init_resource::<Schedules>();
    register(&mut world);
    send(&seats[0], OtherGhostVerb::Raise, "B\u{1}C", &refs(&[]));
    send(&seats[1], OtherGhostVerb::Raise, "C", &refs(&[]));
    drain_other_ghost_lines(&mut world);

    let (_line, rx) = mpsc::channel();
    hold(&mut world, rx);
    let ((), events) = capture(|| bind(&mut world, seats[0].id));
    assert_one_event(&events, "other_ghost_pending_dropped", tracing::Level::INFO);
    assert!(events.iter().any(|e| e.field("recipients") == Some("2")));

    let ((), events) = capture(|| forget_seat(&mut world, seats[1].id));
    assert_one_event(&events, "other_ghost_pending_dropped", tracing::Level::INFO);
}
