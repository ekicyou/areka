use super::GhostHostSink;
use crate::test_log_capture::{capture_events, label_of};
use areka_kanade::KanadeMsg;
use areka_kanade::host_post::HostPost;
use areka_shiori_client::HostRequestSink;
use areka_sylphya::store::MemBackend;
use areka_sylphya::{AskerId, ScopeRoots, SylphyaInit, SylphyaParts, spawn_sylphya};
use log_capture_kit::CapturedEvent;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use tracing::Level;

const TARGET: &str = "shiori4-host";
const SECRET: &str = "secret-script-9c1e";

fn fixture() -> (GhostHostSink, SylphyaParts, Receiver<KanadeMsg>) {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let (tx, rx) = mpsc::channel();
    let sink = GhostHostSink::new(parts.reader.clone(), AskerId::new("ghost/port"), tx);
    (sink, parts, rx)
}

fn send(script: &str) -> String {
    format!("Command: SEND\r\nScript: {script}\r\n")
}

fn received_posts(rx: &Receiver<KanadeMsg>) -> Vec<HostPost> {
    rx.try_iter()
        .map(|m| match m {
            KanadeMsg::HostPost(p) => p,
            _ => panic!("unexpected message on the line"),
        })
        .collect()
}

fn ours<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == TARGET && label_of(e, "event").as_deref() == Some(event))
        .collect()
}

fn assert_one(events: &[CapturedEvent], event: &str, level: Level) -> CapturedEvent {
    let found = ours(events, event);
    assert_eq!(found.len(), 1, "{event}: {events:?}");
    assert_eq!(found[0].level, level, "{event}");
    found[0].clone()
}

fn assert_no_secret(events: &[CapturedEvent]) {
    for e in events
        .iter()
        .filter(|e| e.target == TARGET && e.level <= Level::INFO)
    {
        for (name, value) in &e.fields {
            assert!(!value.debug.contains(SECRET), "{name} in {e:?}");
        }
    }
}

#[test]
fn request_through_the_port_answers_the_same_as_the_inherent_answer() {
    let (sink, _parts, rx) = fixture();
    for request in [
        "ID: setproperty\r\nReference0: my.flag\r\nReference1: v\r\n",
        "ID: getproperty\r\nReference0: my.flag\r\n",
        "ID: getproperty\r\nReference0: my.absent\r\n",
        "ID: OnBoot\r\n",
    ] {
        let through_port = HostRequestSink::request(&sink, request);
        let inherent = sink.answer(request);
        assert_eq!(through_port.status, inherent.status, "{request}");
        assert_eq!(through_port.body, inherent.body, "{request}");
    }
    assert_eq!(rx.try_recv().err(), Some(TryRecvError::Empty));
}

#[test]
fn posts_arrive_on_the_line_in_send_order_without_waiting_for_a_reader() {
    let (sink, _parts, rx) = fixture();
    let mut events = Vec::new();
    for script in ["\\0one\\e", "\\0two\\e", "\\0three\\e"] {
        events.extend(capture_events(|| sink.post(send(script))));
    }
    let scripts: Vec<_> = received_posts(&rx)
        .into_iter()
        .map(|p| match p {
            HostPost::Send { script, .. } => script,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(scripts, ["\\0one\\e", "\\0two\\e", "\\0three\\e"]);
    assert_eq!(ours(&events, "host_post_received").len(), 3);
    assert!(
        ours(&events, "host_post_received")
            .iter()
            .all(|e| e.level == Level::DEBUG)
    );
}

#[test]
fn the_receipt_record_names_the_command_and_whether_it_is_tagged() {
    let (sink, _parts, _rx) = fixture();
    let events = capture_events(|| {
        sink.post(format!(
            "Command: NOTIFY\r\nEvent: OnX\r\nTag: {SECRET}\r\n"
        ))
    });
    let rec = assert_one(&events, "host_post_received", Level::DEBUG);
    assert_eq!(label_of(&rec, "command").as_deref(), Some("NOTIFY"));
    assert_eq!(label_of(&rec, "tagged").as_deref(), Some("true"));
    for (name, value) in &rec.fields {
        assert!(!value.debug.contains(SECRET), "{name} in {rec:?}");
    }
}

#[test]
fn an_invalid_post_with_a_tag_leaves_one_invalid_warn_and_is_delivered_for_its_400() {
    let (sink, _parts, rx) = fixture();
    let events =
        capture_events(|| sink.post(format!("Command: SEND\r\nScript: \r\nTag: {SECRET}\r\n")));
    let rec = assert_one(&events, "host_post_invalid", Level::WARN);
    assert_eq!(label_of(&rec, "reason").as_deref(), Some("empty_script"));
    assert_eq!(label_of(&rec, "command").as_deref(), Some("SEND"));
    assert_eq!(label_of(&rec, "tagged").as_deref(), Some("true"));
    assert_no_secret(&events);
    assert!(ours(&events, "host_post_undeliverable").is_empty());
    assert_eq!(
        received_posts(&rx),
        [HostPost::Invalid {
            command: "SEND".to_owned(),
            tag: SECRET.to_owned(),
        }]
    );
}

#[test]
fn an_unreportable_post_leaves_one_invalid_warn_and_is_not_delivered() {
    let (sink, _parts, rx) = fixture();
    for (message, command, reason) in [
        ("Command: BOGUS\r\n", "BOGUS", "unknown_command"),
        ("Command: SEND\r\nScript: \r\n", "SEND", "empty_script"),
        ("Command: NOTIFY\r\n", "NOTIFY", "missing_event"),
        ("Script: x\r\n", "", "unknown_command"),
    ] {
        let events = capture_events(|| sink.post(message.to_owned()));
        let rec = assert_one(&events, "host_post_invalid", Level::WARN);
        assert_eq!(
            label_of(&rec, "reason").as_deref(),
            Some(reason),
            "{message}"
        );
        assert_eq!(
            label_of(&rec, "command").as_deref(),
            Some(command),
            "{message}"
        );
        assert_eq!(
            label_of(&rec, "tagged").as_deref(),
            Some("false"),
            "{message}"
        );
        assert!(ours(&events, "host_post_undeliverable").is_empty());
    }
    assert_eq!(rx.try_recv().err(), Some(TryRecvError::Empty));
}

#[test]
fn posts_after_close_leave_an_undeliverable_warn_and_are_dropped() {
    let (sink, _parts, rx) = fixture();
    sink.post(send("\\0before\\e"));
    sink.close();
    sink.close();
    let events = capture_events(|| sink.post(send(SECRET)));
    let rec = assert_one(&events, "host_post_undeliverable", Level::WARN);
    assert_eq!(label_of(&rec, "command").as_deref(), Some("SEND"));
    assert_eq!(label_of(&rec, "tagged").as_deref(), Some("false"));
    assert_no_secret(&events);
    assert_eq!(received_posts(&rx).len(), 1);
    assert_eq!(rx.try_recv().err(), Some(TryRecvError::Disconnected));
}

#[test]
fn posts_after_the_line_closed_leave_an_undeliverable_warn() {
    let (sink, _parts, rx) = fixture();
    drop(rx);
    let events = capture_events(|| sink.post(send(SECRET)));
    assert_one(&events, "host_post_undeliverable", Level::WARN);
    assert_no_secret(&events);
}

#[test]
fn log_maps_the_shiori_level_to_the_record_level() {
    let (sink, _parts, _rx) = fixture();
    for (level, expected) in [
        (1, Level::ERROR),
        (2, Level::WARN),
        (3, Level::INFO),
        (4, Level::DEBUG),
        (0, Level::INFO),
        (5, Level::INFO),
    ] {
        let events = capture_events(|| sink.log(level, "hello from shiori"));
        let recs: Vec<_> = events.iter().filter(|e| e.target == TARGET).collect();
        assert_eq!(recs.len(), 1, "level {level}: {events:?}");
        assert_eq!(recs[0].level, expected, "level {level}");
    }
}
