use areka_ghost::sink::{BootCueSink, TalkMeta};
use areka_ghost::{Admission, TalkGate};
use areka_kanade::talk::{HeardEvent, ScriptOrigin, SpokenKinds, StartTalk, TalkId, TalkSender};
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_runtime::other_ghost_cue::OtherGhostCueSink;
use log_capture_kit::capture;
use wintf::ecs::Input;

use super::*;
use crate::boot_resolve::boot_resolve_tests::assert_one_event;
use crate::ghost_swap::enter_for_test;
use crate::ghost_swap::gate::{bind_pending, enroll};
use crate::other_ghost_line::world_test_support::{Seat, other_ghost_events, take_one, world_with};

fn spoken(script: &str, heard: Option<(&str, &str)>) -> Arc<SpokenTalk> {
    Arc::new(SpokenTalk::new(
        Arc::from(script),
        heard.map(|(id, references)| {
            Arc::new(HeardEvent {
                id: Arc::from(id),
                references: Arc::from(references),
            })
        }),
        SpokenKinds::default(),
    ))
}

/// 席の線へ繋いだ受け口で 1 つのトークを始める（落とすと喋り終わりを送る）。
fn begin(seat: &Seat, spoken: &Arc<SpokenTalk>) -> Box<dyn BootCueSink> {
    let mut talk = OtherGhostCueSink::new(seat.line.clone()).clone_box();
    talk.begin_talk(
        TalkId(1),
        ScriptOrigin::GHOST,
        &TalkMeta {
            spoken: Some(Arc::clone(spoken)),
            ..Default::default()
        },
    );
    talk
}

/// 席のトークで `\![set,otherghosttalk,<value>]` を喋る。
fn set_notice(world: &mut World, seat: &Seat, value: &str) {
    let mut talk = begin(seat, &spoken("\\0set\\e", None));
    talk.emit(carrier_cue("set", &["otherghosttalk", value]));
    drop(talk);
    world.run_schedule(Input);
}

fn texts(references: &[Arc<str>]) -> Vec<&str> {
    references.iter().map(|r| &**r).collect()
}

#[test]
fn a_before_listener_hears_a_neighbour_begin_and_an_after_listener_does_not() {
    let (mut world, seats) = world_with(&["Alpha", "Beta"]);
    set_notice(&mut world, &seats[1], "before");

    let talk = spoken("\\0hi\\e", Some(("OnX", "r0\u{1}r1")));
    let alpha = begin(&seats[0], &talk);
    world.run_schedule(Input);
    let event = take_one(&seats[1]);
    assert_eq!(event.id, "OnOtherGhostTalk");
    assert!(matches!(event.method, ShioriMethod::Get));
    assert_eq!(event.from, None);
    assert!(event.reply.is_none());
    assert_eq!(
        texts(&event.references),
        ["Alpha", "Alphaさくら", "", "OnX", "\\0hi\\e", "r0\u{1}r1"]
    );
    drop(alpha);
    world.run_schedule(Input);
    assert!(
        other_ghost_events(&seats[1]).is_empty(),
        "前の席へ終わりは届かない"
    );

    set_notice(&mut world, &seats[1], "after");
    let alpha = begin(&seats[0], &talk);
    world.run_schedule(Input);
    assert!(
        other_ghost_events(&seats[1]).is_empty(),
        "後の席へ始まりは届かない"
    );
    drop(alpha);
}

#[test]
fn a_true_listener_hears_a_broken_end_and_a_rebuild_turns_the_notice_off() {
    let (mut world, mut seats) = world_with(&["Alpha", "Beta"]);
    set_notice(&mut world, &seats[1], "true");

    let talk = spoken("\\0hi\\e", None);
    let alpha = begin(&seats[0], &talk);
    world.run_schedule(Input);
    assert!(other_ghost_events(&seats[1]).is_empty());
    talk.mark_broken();
    drop(alpha);
    world.run_schedule(Input);
    let event = take_one(&seats[1]);
    assert_eq!(event.id, "OnOtherGhostTalk");
    assert!(event.references[2].split(',').any(|kind| kind == "break"));

    seats[1].rebuild(&mut world);
    let talk = spoken("\\0again\\e", None);
    talk.mark_broken();
    drop(begin(&seats[0], &talk));
    world.run_schedule(Input);
    assert!(
        other_ghost_events(&seats[1]).is_empty(),
        "作り直した席の値は切"
    );
}

fn start(talk_id: u64, sender: TalkSender) -> StartTalk {
    let mut start = StartTalk::new(TalkId(talk_id), "\\0x\\e");
    start.meta.runner.name = "Beta".to_owned();
    start.meta.sender = sender;
    start
}

#[test]
fn a_hidden_waiting_ghost_gets_raiseother_but_not_talk_notices_and_its_answer_jumps_the_queue() {
    let (mut world, seats) = world_with(&["Alpha", "Beta"]);
    set_notice(&mut world, &seats[1], "before");
    enter_for_test(&mut world, seats[0].id);
    let beta_gate: Box<dyn TalkGate> = enroll(&mut world).expect("交代モードの置き場");
    bind_pending(&mut world, seats[1].id);
    assert_eq!(
        beta_gate.admit(&start(1, TalkSender::default())),
        Admission::Hold
    );

    let mut alpha = begin(&seats[0], &spoken("\\0hi\\e", None));
    alpha.emit(carrier_cue("raiseother", &["Beta", "OnX", "r0"]));
    let ((), events) = capture(|| world.run_schedule(Input));
    let event = take_one(&seats[1]);
    assert_eq!(event.id, "OnX", "OnOtherGhostTalk は届かない");
    assert_eq!(event.from.as_deref(), Some("Alphaさくら"));
    assert_one_event(&events, "ghost_swap_event_withheld", tracing::Level::INFO);

    let answer = start(
        2,
        TalkSender::Ghost(event.from.as_deref().expect("送り手").to_owned()),
    );
    let (admission, events) = capture(|| beta_gate.admit(&answer));
    assert_eq!(admission, Admission::Hold);
    assert_one_event(&events, "ghost_swap_answer_queued", tracing::Level::INFO);
    let queued = events
        .iter()
        .find(|e| e.field_str("event") == Some("ghost_swap_answer_queued"))
        .expect("記録");
    assert_eq!(queued.field("position"), Some("1"));
    assert_eq!(queued.field("dropped"), Some("1"));
    drop(alpha);
}
