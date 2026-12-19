use std::sync::Arc;

use areka_kanade::talk::{SecurityLevel, TalkId};
use areka_kanade::{KanadeMsg, OtherGhostEvent, OtherGhostOutcome, ShioriMethod};
use areka_runtime::other_ghost_cue::{OtherGhostCue, OtherGhostSend, OtherGhostVerb};
use log_capture_kit::capture;
use wintf::ecs::Input;

use crate::boot_resolve::boot_resolve_tests::assert_one_event;
use crate::other_ghost_line::world_test_support::{Seat, take_one, world_with};

fn send(seat: &Seat, verb: OtherGhostVerb, targets: &str, references: &[&str]) {
    seat.line
        .send(OtherGhostCue::Send(OtherGhostSend {
            verb,
            targets: targets.into(),
            event: "OnX".into(),
            references: references.iter().map(|r| Arc::from(*r)).collect(),
            level: SecurityLevel::Local,
            talk_id: TalkId(1),
        }))
        .expect("席の線が生きている");
}

fn reply(event: OtherGhostEvent, outcome: OtherGhostOutcome) {
    event.reply.expect("返信端").send(outcome).expect("返信");
}

fn failure_events(seat: &Seat) -> Vec<(String, Vec<String>)> {
    seat.kanade
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::RaiseEvent { id, references, .. } if id.ends_with("OtherFailure") => {
                Some((id, references))
            }
            _ => None,
        })
        .collect()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn raiseother_round_trip_turns_a_204_into_one_failure_event_for_the_sender() {
    let (mut world, seats) = world_with(&["Alpha", "Beta"]);
    send(&seats[0], OtherGhostVerb::Raise, "Beta", &["r0", "r1"]);
    world.run_schedule(Input);

    let event = take_one(&seats[1]);
    assert_eq!(event.id, "OnX");
    assert!(matches!(event.method, ShioriMethod::Get));
    assert_eq!(&*event.references[0], "r0");
    assert_eq!(&*event.references[1], "r1");
    assert_eq!(event.from.as_deref(), Some("Alphaさくら"));
    assert!(failure_events(&seats[0]).is_empty(), "返事の前には送らない");

    reply(event, OtherGhostOutcome::Declined { status: 204 });
    world.run_schedule(Input);
    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["204", "Betaさくら", "OnX", "r0", "r1"])
        )]
    );

    world.run_schedule(Input);
    assert!(failure_events(&seats[0]).is_empty(), "1 回だけ");
}

#[test]
fn notifyother_fails_only_on_an_error_status() {
    let (mut world, seats) = world_with(&["Alpha", "Beta"]);
    send(&seats[0], OtherGhostVerb::Notify, "Beta", &[]);
    world.run_schedule(Input);
    let event = take_one(&seats[1]);
    assert!(matches!(event.method, ShioriMethod::Notify));
    reply(event, OtherGhostOutcome::Delivered);
    world.run_schedule(Input);
    assert!(
        failure_events(&seats[0]).is_empty(),
        "200・204 は失敗でない"
    );

    send(&seats[0], OtherGhostVerb::Notify, "Beta", &[]);
    world.run_schedule(Input);
    reply(
        take_one(&seats[1]),
        OtherGhostOutcome::Declined { status: 500 },
    );
    world.run_schedule(Input);
    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnNotifyOtherFailure".to_owned(),
            s(&["500", "Betaさくら", "OnX"])
        )]
    );
}

#[test]
fn several_recipients_collapse_into_one_failure_event_in_a_three_ghost_world() {
    let (mut world, seats) = world_with(&["Alpha", "Beta", "Gamma"]);
    send(
        &seats[0],
        OtherGhostVerb::Raise,
        "Zed\u{1}Beta\u{1}Gamma",
        &[],
    );
    world.run_schedule(Input);
    reply(
        take_one(&seats[1]),
        OtherGhostOutcome::Declined { status: 204 },
    );
    reply(take_one(&seats[2]), OtherGhostOutcome::Delivered);
    world.run_schedule(Input);
    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["notfound\u{1}204", "Zed\u{1}Betaさくら", "OnX"])
        )]
    );

    send(
        &seats[0],
        OtherGhostVerb::Raise,
        "__SYSTEM_ALL_GHOST__",
        &[],
    );
    world.run_schedule(Input);
    reply(
        take_one(&seats[1]),
        OtherGhostOutcome::Declined { status: 204 },
    );
    world.run_schedule(Input);
    assert!(failure_events(&seats[0]).is_empty(), "Gamma の返事がまだ");
    reply(
        take_one(&seats[2]),
        OtherGhostOutcome::Declined { status: 500 },
    );
    world.run_schedule(Input);
    assert_eq!(
        failure_events(&seats[0]),
        vec![(
            "OnRaiseOtherFailure".to_owned(),
            s(&["204\u{1}500", "Betaさくら\u{1}Gammaさくら", "OnX"])
        )]
    );
}

#[test]
fn a_switch_drops_the_waiting_tags_and_their_replies_send_nothing() {
    let (mut world, mut seats) = world_with(&["Alpha", "Beta"]);
    send(&seats[0], OtherGhostVerb::Raise, "Beta", &[]);
    world.run_schedule(Input);
    let event = take_one(&seats[1]);

    let ((), events) = capture(|| {
        seats[0].rebuild(&mut world);
    });
    assert_one_event(&events, "other_ghost_pending_dropped", tracing::Level::INFO);

    let replied = event
        .reply
        .expect("返信端")
        .send(OtherGhostOutcome::Declined { status: 204 });
    world.run_schedule(Input);
    assert!(replied.is_err(), "控えと一緒に待ちの受け端も捨てた");
    assert!(failure_events(&seats[0]).is_empty());
}
