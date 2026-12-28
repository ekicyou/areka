use super::{GhostHostSink, write_answer};
use crate::test_log_capture::{assert_logged_event, capture, capture_events};
use areka_kanade::KanadeMsg;
use areka_shiori_client::HostAnswer;
use areka_shiori_client::host_protocol::{Headers, REASON_FORBIDDEN};
use areka_sylphya::store::MemBackend;
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, PersistScope, ScopeRoots, SylphyaInit, SylphyaParts,
    WriteFailed, WriteOutcome, spawn_sylphya,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use tracing::Level;

const TARGET: &str = "shiori4-host";
const SECRET: &str = "secret-value-7f3a";

struct Fixture {
    sink: GhostHostSink,
    parts: SylphyaParts,
    asker: AskerId,
    kanade_rx: Receiver<KanadeMsg>,
}

fn fixture() -> Fixture {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let asker = AskerId::new("ghost/host-sink");
    let (tx, kanade_rx) = mpsc::channel();
    let sink = GhostHostSink::new(parts.reader.clone(), asker.clone(), tx);
    Fixture {
        sink,
        parts,
        asker,
        kanade_rx,
    }
}

fn get(name: &str) -> String {
    format!("ID: getproperty\r\nReference0: {name}\r\n")
}

fn set(name: &str, value: &str) -> String {
    format!("ID: setproperty\r\nReference0: {name}\r\nReference1: {value}\r\n")
}

fn header<'a>(answer: &'a HostAnswer, name: &str) -> Option<&'a str> {
    Headers::parse(&answer.body).get(name)
}

fn assert_bad_request_without_reason(answer: &HostAnswer) {
    assert_eq!(answer.status, 400, "{answer:?}");
    assert_eq!(header(answer, "Reason"), None, "{answer:?}");
}

fn assert_forbidden(answer: &HostAnswer) {
    assert_eq!(answer.status, 400, "{answer:?}");
    assert_eq!(
        header(answer, "Reason"),
        Some(REASON_FORBIDDEN),
        "{answer:?}"
    );
}

impl Fixture {
    fn ask(&self, request: &str) -> HostAnswer {
        self.sink.answer(request)
    }

    fn read_back(&self, name: &str) -> DottedResolution {
        self.parts.reader.resolve_dotted_str(
            &AskerContext {
                asker: self.asker.clone(),
            },
            name,
        )
    }

    fn assert_kanade_untouched(&self) {
        assert_eq!(self.kanade_rx.try_recv().err(), Some(TryRecvError::Empty));
    }
}

#[test]
fn getproperty_of_a_present_name_answers_200_with_the_value_without_cr_lf() {
    let f = fixture();
    assert_eq!(f.ask(&set("my.flag", "a")).status, 204);
    f.parts
        .reader
        .kvs(f.asker.clone())
        .set(PersistScope::Ghost, "my.text", "line1\r\nline2\nend");

    let answer = f.ask(&get("my.flag"));
    assert_eq!(answer.status, 200, "{answer:?}");
    assert_eq!(header(&answer, "Value"), Some("a"));

    let answer = f.ask(&get("my.text"));
    assert_eq!(answer.status, 200, "{answer:?}");
    assert_eq!(header(&answer, "Value"), Some("line1line2end"));
    f.assert_kanade_untouched();
}

#[test]
fn getproperty_reads_the_name_without_regard_to_ascii_case() {
    let f = fixture();
    assert_eq!(f.ask(&set("my.flag", "on")).status, 204);
    let answer = f.ask(&get("MY.Flag"));
    assert_eq!(answer.status, 200, "{answer:?}");
    assert_eq!(header(&answer, "Value"), Some("on"));
}

#[test]
fn getproperty_of_an_absent_name_answers_204() {
    let f = fixture();
    let answer = f.ask(&get("my.nothing"));
    assert_eq!(answer.status, 204, "{answer:?}");
    assert_eq!(answer.body, "");
    f.assert_kanade_untouched();
}

#[test]
fn getproperty_of_an_unparseable_name_answers_204_and_the_reader_warns() {
    let f = fixture();
    let events = capture(|| {
        let answer = f.ask(&get("bad..name"));
        assert_eq!(answer.status, 204, "{answer:?}");
    });
    assert!(
        events
            .iter()
            .any(|e| e.level == Level::WARN && e.target == "areka_sylphya::reader"),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| e.target == TARGET),
        "受け側は重ねて記録しない: {events:?}"
    );
}

#[test]
fn getproperty_without_reference0_answers_400_without_reason() {
    let f = fixture();
    let events = capture(|| {
        assert_bad_request_without_reason(&f.ask("ID: getproperty\r\n"));
    });
    assert_logged_event(&events, Level::WARN, TARGET, "host_request_invalid");
    f.assert_kanade_untouched();
}

#[test]
fn setproperty_that_is_written_answers_204_and_reads_back_from_the_reader() {
    let f = fixture();
    let answer = f.ask(&set("my.flag", "v1"));
    assert_eq!(answer.status, 204, "{answer:?}");
    assert_eq!(answer.body, "");
    assert_eq!(f.read_back("my.flag"), DottedResolution::Value("v1".into()));
    assert_eq!(
        f.parts
            .reader
            .kvs(f.asker.clone())
            .get_in(PersistScope::Ghost, "my.flag")
            .as_deref(),
        Some("v1"),
        "ゴーストの層へ書く"
    );
    f.assert_kanade_untouched();
}

#[test]
fn setproperty_with_an_empty_value_writes_the_empty_value() {
    let f = fixture();
    assert_eq!(f.ask(&set("my.flag", "v1")).status, 204);
    assert_eq!(
        f.ask("ID: setproperty\r\nReference0: my.flag\r\nReference1:\r\n")
            .status,
        204
    );
    assert_eq!(
        f.parts
            .reader
            .kvs(f.asker.clone())
            .get_in(PersistScope::Ghost, "my.flag")
            .as_deref(),
        Some("")
    );
}

#[test]
fn setproperty_of_a_name_the_key_table_refuses_answers_400_forbidden() {
    let f = fixture();
    let events = capture(|| assert_forbidden(&f.ask(&set("areka.boot.count", SECRET))));
    assert_logged_event(&events, Level::INFO, TARGET, "host_request_refused");
    f.assert_kanade_untouched();
}

#[test]
fn an_unparseable_name_is_refused_by_the_writer_and_answers_400_forbidden() {
    let f = fixture();
    assert_eq!(
        f.parts
            .reader
            .kvs(f.asker.clone())
            .set(PersistScope::Ghost, "bad..name", "x"),
        WriteOutcome::Refused
    );
    let events = capture(|| assert_forbidden(&f.ask(&set("bad..name", SECRET))));
    assert_logged_event(&events, Level::INFO, TARGET, "host_request_refused");
}

#[test]
fn each_write_outcome_maps_to_its_answer_and_record() {
    let cases = [
        (WriteOutcome::Written, 204, None, None),
        (
            WriteOutcome::Refused,
            400,
            Some(REASON_FORBIDDEN),
            Some((Level::INFO, "host_request_refused")),
        ),
        (
            WriteOutcome::Rejected("the region name is empty"),
            400,
            Some(REASON_FORBIDDEN),
            Some((Level::INFO, "host_request_refused")),
        ),
        (
            WriteOutcome::Withheld,
            400,
            Some(REASON_FORBIDDEN),
            Some((Level::INFO, "host_request_withheld")),
        ),
        (
            WriteOutcome::Failed(WriteFailed::Stopped),
            500,
            None,
            Some((Level::ERROR, "host_request_failed")),
        ),
    ];
    for (outcome, status, reason, record) in cases {
        let mut answer = None;
        let events = capture(|| answer = Some(write_answer(outcome.clone(), "my.flag")));
        let answer = answer.unwrap();
        assert_eq!(answer.status, status, "{outcome:?}");
        assert_eq!(header(&answer, "Reason"), reason, "{outcome:?}");
        match record {
            Some((level, event)) => assert_logged_event(&events, level, TARGET, event),
            None => assert!(
                !events.iter().any(|e| e.target == TARGET),
                "{outcome:?}: {events:?}"
            ),
        }
    }
}

#[test]
fn setproperty_after_the_guardian_stopped_answers_500() {
    let f = fixture();
    f.parts.publisher.close();
    let events = capture(|| {
        let answer = f.ask(&set("my.flag", SECRET));
        assert_eq!(answer.status, 500, "{answer:?}");
    });
    assert_logged_event(&events, Level::ERROR, TARGET, "host_request_failed");
}

#[test]
fn setproperty_missing_a_reference_answers_400_without_reason() {
    let f = fixture();
    for request in [
        "ID: setproperty\r\nReference1: v\r\n".to_owned(),
        "ID: setproperty\r\nReference0: my.flag\r\n".to_owned(),
        "ID: setproperty\r\n".to_owned(),
    ] {
        let events = capture(|| assert_bad_request_without_reason(&f.ask(&request)));
        assert_logged_event(&events, Level::WARN, TARGET, "host_request_invalid");
    }
    assert_eq!(f.read_back("my.flag"), DottedResolution::NotFound);
    f.assert_kanade_untouched();
}

#[test]
fn other_ids_and_a_missing_id_answer_400_without_reason() {
    let f = fixture();
    for request in [
        "ID: property\r\nReference0: my.flag\r\n",
        "ID: GetProperty\r\nReference0: my.flag\r\n",
        "ID: OnBoot\r\n",
        "Reference0: my.flag\r\n",
        "",
    ] {
        let events = capture(|| assert_bad_request_without_reason(&f.ask(request)));
        assert_logged_event(&events, Level::WARN, TARGET, "host_request_invalid");
    }
    f.assert_kanade_untouched();
}

#[test]
fn refusal_and_failure_records_carry_the_id_and_name_but_never_the_value() {
    let f = fixture();
    let mut events = Vec::new();
    events.extend(capture_events(|| {
        f.ask(&set("areka.boot.count", SECRET));
    }));
    events.extend(capture_events(|| {
        f.ask(&format!("ID: setproperty\r\nReference1: {SECRET}\r\n"));
    }));
    events.extend(capture_events(|| {
        write_answer(WriteOutcome::Withheld, "my.flag");
    }));
    f.parts.publisher.close();
    events.extend(capture_events(|| {
        f.ask(&set("my.flag", SECRET));
    }));

    let ours: Vec<_> = events.iter().filter(|e| e.target == TARGET).collect();
    assert_eq!(ours.len(), 4, "{ours:?}");
    for event in &ours {
        assert_eq!(event.field_str("id"), Some("setproperty"), "{event:?}");
        for (name, value) in &event.fields {
            assert!(
                !value.debug.contains(SECRET),
                "値が記録に載った: {name} in {event:?}"
            );
        }
    }
    assert_eq!(
        ours.iter()
            .filter_map(|e| e.field_str("name"))
            .collect::<Vec<_>>(),
        ["areka.boot.count", "my.flag", "my.flag"],
        "名前が在るときは名前を載せる"
    );
}
