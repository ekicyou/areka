use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use areka_ghost::BasewareRoot;
use areka_kanade::talk::{SecurityLevel, TalkId};
use areka_kanade::{KanadeMsg, KanadeNotice, OtherGhostEvent, OtherGhostOutcome, ShioriMethod};
use areka_placement::seat::GhostSeatId;
use areka_runtime::other_ghost_cue::{OtherGhostCue, OtherGhostSend, OtherGhostVerb};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use wintf::AppExit;
use wintf::ecs::Input;

use crate::body_systems::NO_BODY;
use crate::boot_resolve::boot_resolve_tests::assert_one_event;
use crate::ghost_seats_pair_switch_test_support::{
    FakeSwitchLines, put_fake_switch_lines_for_test,
};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_session::register_systems;
use crate::ghost_switch_test_support::boot_context;
use crate::other_ghost_line::hold;

struct Seat {
    id: GhostSeatId,
    line: mpsc::Sender<OtherGhostCue>,
    kanade: mpsc::Receiver<KanadeMsg>,
    _switch: FakeSwitchLines,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn world_with(names: &[&str]) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, NO_BODY);
    let root = BasewareRoot::new(PathBuf::from("other_ghost_round_trip_tests/root"));
    world.insert_resource(boot_context(&root, names[0]));
    let seats = names.iter().map(|name| seat(&mut world, name)).collect();
    (world, seats)
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: format!("{name}さくら"),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade: kanade_tx,
            notices,
            scopes: vec![0],
        },
    );
    let line = held_line(world);
    let switch = put_fake_switch_lines_for_test(world, id);
    Seat {
        id,
        line,
        kanade,
        _switch: switch,
        _notices: notice_tx,
    }
}

/// 起動と同じ預かりで線の受信端を預け、送り口を返す（席へ据えるのは切り替えの線の据え）。
fn held_line(world: &mut World) -> mpsc::Sender<OtherGhostCue> {
    let (line, rx) = mpsc::channel();
    hold(world, rx);
    line
}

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

fn other_ghost_events(seat: &Seat) -> Vec<OtherGhostEvent> {
    seat.kanade
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::OtherGhostEvent(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn take_one(seat: &Seat) -> OtherGhostEvent {
    let mut got = other_ghost_events(seat);
    assert_eq!(got.len(), 1, "受け手に届いたイベントの数");
    got.remove(0)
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
        seats[0].line = held_line(&mut world);
        seats[0]._switch = put_fake_switch_lines_for_test(&mut world, seats[0].id);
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
