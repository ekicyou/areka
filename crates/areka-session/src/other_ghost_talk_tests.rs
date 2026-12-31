use std::path::PathBuf;
use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::KanadeNotice;
use areka_placement::seat::put_in_seat_map;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::other_ghost_cue::{OtherGhostCue, OtherGhostSend, OtherGhostVerb};
use areka_talk::{HeardEvent, SpokenKinds, TalkId};
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_swap::{enter_for_test, hold_for_test, install};
use crate::other_ghost_line::{bind, drain_other_ghost_lines, hold};
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;

struct Seat {
    id: GhostSeatId,
    kanade: mpsc::Receiver<KanadeMsg>,
    line: mpsc::Sender<OtherGhostCue>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn world_with(count: usize) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    install(&mut world);
    let seats = (0..count)
        .map(|i| {
            let name = char::from(b'A' + u8::try_from(i).unwrap()).to_string();
            let (kanade_tx, kanade) = mpsc::channel();
            let (notice_tx, notices) = mpsc::channel();
            let id = add_seat_for_test(
                &mut world,
                SeatFixture {
                    sakura_name: format!("{name}さくら"),
                    name,
                    ghost_dir: PathBuf::from(format!("other_ghost_talk_tests/folder{i}")),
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

fn set_notice(world: &mut World, seats: &[(&Seat, TalkNoticeMode)]) {
    for (seat, mode) in seats {
        seat.line.send(OtherGhostCue::SetTalkNotice(*mode)).unwrap();
    }
    drain_other_ghost_lines(world);
}

fn spoken(script: &str, heard: Option<HeardEvent>, kinds: SpokenKinds) -> Arc<SpokenTalk> {
    Arc::new(SpokenTalk::new(
        Arc::from(script),
        heard.map(Arc::new),
        kinds,
    ))
}

fn talk_events(seat: &Seat) -> Vec<OtherGhostEvent> {
    seat.kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::OtherGhostEvent(event) => event,
            _ => panic!("OtherGhostEvent でない"),
        })
        .collect()
}

fn one_event(seat: &Seat) -> OtherGhostEvent {
    let mut got = talk_events(seat);
    assert_eq!(got.len(), 1);
    got.remove(0)
}

fn texts(references: &[Arc<str>]) -> Vec<&str> {
    references.iter().map(|r| &**r).collect()
}

#[test]
fn began_goes_to_before_listeners_and_ended_to_after_listeners() {
    let (mut world, seats) = world_with(4);
    set_notice(
        &mut world,
        &[
            (&seats[1], TalkNoticeMode::Before),
            (&seats[2], TalkNoticeMode::After),
        ],
    );
    let talk = spoken("\\0hi\\e", None, SpokenKinds::default());

    seats[0]
        .line
        .send(OtherGhostCue::Began(Arc::clone(&talk)))
        .unwrap();
    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));
    let event = one_event(&seats[1]);
    assert_eq!(event.id, "OnOtherGhostTalk");
    assert!(matches!(event.method, ShioriMethod::Get));
    assert_eq!(event.from, None);
    assert_eq!(event.level, SecurityLevel::Local);
    assert!(event.reply.is_none());
    assert!(talk_events(&seats[2]).is_empty());
    assert!(talk_events(&seats[3]).is_empty());
    assert_one_event(&events, "other_ghost_talk_sent", tracing::Level::DEBUG);
    let sent = events
        .iter()
        .find(|e| e.field_str("event") == Some("other_ghost_talk_sent"))
        .unwrap();
    assert_eq!(sent.field("ghost"), Some("A"));
    assert_eq!(sent.field("receiver_ghost"), Some("B"));

    seats[0].line.send(OtherGhostCue::Ended(talk)).unwrap();
    drain_other_ghost_lines(&mut world);
    assert!(talk_events(&seats[1]).is_empty());
    assert_eq!(one_event(&seats[2]).id, "OnOtherGhostTalk");
    assert!(talk_events(&seats[3]).is_empty());
}

#[test]
fn the_speaker_is_not_told_about_its_own_talk() {
    let (mut world, seats) = world_with(2);
    set_notice(&mut world, &[(&seats[0], TalkNoticeMode::Before)]);

    seats[0]
        .line
        .send(OtherGhostCue::Began(spoken(
            "x",
            None,
            SpokenKinds::default(),
        )))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    assert!(seats[0].kanade.try_recv().is_err());
    assert!(seats[1].kanade.try_recv().is_err());
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

#[test]
fn closing_and_hidden_waiting_seats_are_left_out() {
    let (mut world, seats) = world_with(4);
    set_notice(
        &mut world,
        &[
            (&seats[1], TalkNoticeMode::After),
            (&seats[2], TalkNoticeMode::After),
            (&seats[3], TalkNoticeMode::After),
        ],
    );
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut world,
        seats[1].id,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut world, seats[1].id, 0);
    enter_for_test(&mut world, seats[0].id);
    hold_for_test(&mut world, seats[2].id);

    seats[0]
        .line
        .send(OtherGhostCue::Ended(spoken(
            "x",
            None,
            SpokenKinds::default(),
        )))
        .unwrap();
    let ((), events) = capture(|| drain_other_ghost_lines(&mut world));

    assert!(talk_events(&seats[1]).is_empty());
    assert!(talk_events(&seats[2]).is_empty());
    assert_eq!(one_event(&seats[3]).id, "OnOtherGhostTalk");
    assert_one_event(&events, "ghost_swap_event_withheld", tracing::Level::INFO);
    assert_eq!(count_event(&events, "other_ghost_talk_sent"), 1);
}

#[test]
fn references_of_an_owned_sstp_script_after_the_talk() {
    let (mut world, seats) = world_with(2);
    set_notice(&mut world, &[(&seats[1], TalkNoticeMode::After)]);
    let kinds = SpokenKinds {
        sstp_send_owned: true,
        notranslate: false,
    };

    seats[0]
        .line
        .send(OtherGhostCue::Ended(spoken("\\0hi\\e", None, kinds)))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    assert_eq!(
        texts(&one_event(&seats[1]).references),
        ["A", "Aさくら", "sstp-send,owned", "", "\\0hi\\e", ""]
    );
}

#[test]
fn break_is_in_the_kinds_only_when_a_broken_talk_ends() {
    let (mut world, seats) = world_with(2);
    set_notice(&mut world, &[(&seats[1], TalkNoticeMode::After)]);
    let heard = HeardEvent {
        id: Arc::from("OnX"),
        references: Arc::from("r0\u{1}r1"),
    };
    let talk = spoken("s", Some(heard), SpokenKinds::default());
    talk.mark_broken();

    seats[0]
        .line
        .send(OtherGhostCue::Ended(Arc::clone(&talk)))
        .unwrap();
    drain_other_ghost_lines(&mut world);
    assert_eq!(
        texts(&one_event(&seats[1]).references),
        ["A", "Aさくら", "break", "OnX", "s", "r0\u{1}r1"]
    );

    set_notice(&mut world, &[(&seats[1], TalkNoticeMode::Before)]);
    seats[0].line.send(OtherGhostCue::Began(talk)).unwrap();
    drain_other_ghost_lines(&mut world);
    assert_eq!(one_event(&seats[1]).references[2].as_ref(), "");
}

#[test]
fn a_1mb_script_to_8_listeners_shares_one_reference_list() {
    let (mut world, seats) = world_with(9);
    let listeners: Vec<(&Seat, TalkNoticeMode)> = seats[1..]
        .iter()
        .map(|seat| (seat, TalkNoticeMode::Before))
        .collect();
    set_notice(&mut world, &listeners);
    let talk = spoken(&"あ".repeat(1 << 20), None, SpokenKinds::default());

    seats[0]
        .line
        .send(OtherGhostCue::Began(Arc::clone(&talk)))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    let got: Vec<OtherGhostEvent> = seats[1..].iter().map(one_event).collect();
    assert_eq!(got.len(), 8);
    for event in &got {
        assert!(Arc::ptr_eq(&event.references, &got[0].references));
    }
    assert!(Arc::ptr_eq(&got[0].references[4], &talk.script));
}

#[test]
fn a_raiseother_with_a_1mb_reference_to_8_ghosts_shares_one_reference_list() {
    let (mut world, seats) = world_with(9);
    let references: Arc<[Arc<str>]> = Arc::new([Arc::from("あ".repeat(1 << 20))]);
    seats[0]
        .line
        .send(OtherGhostCue::Send(OtherGhostSend {
            verb: OtherGhostVerb::Raise,
            targets: "__SYSTEM_ALL_GHOST__".into(),
            event: "OnX".into(),
            references: Arc::clone(&references),
            level: SecurityLevel::Local,
            talk_id: TalkId(1),
        }))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    let got: Vec<OtherGhostEvent> = seats[1..].iter().map(one_event).collect();
    assert_eq!(got.len(), 8);
    for event in &got {
        assert!(Arc::ptr_eq(&event.references, &references));
    }
}
