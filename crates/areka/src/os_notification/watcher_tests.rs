use std::cell::{Cell, RefCell};
use std::rc::Rc;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;

const FAILED: i32 = 0x8000_4005_u32 as i32;

struct FakePort {
    access: Result<Access, i32>,
    access_calls: Cell<u32>,
    list_calls: Cell<u32>,
    read_calls: Cell<u32>,
}

impl Port for FakePort {
    type Item = ();

    fn access(&self) -> Result<Access, i32> {
        self.access_calls.set(self.access_calls.get() + 1);
        self.access
    }

    fn list(&self) -> Result<Vec<(u32, ())>, i32> {
        self.list_calls.set(self.list_calls.get() + 1);
        Ok(Vec::new())
    }

    fn created(&self, _item: &()) -> i64 {
        0
    }

    fn read(&self, _item: &()) -> Result<Content, i32> {
        self.read_calls.set(self.read_calls.get() + 1);
        Err(FAILED)
    }

    fn subscribe(&mut self) -> Result<(), i32> {
        Ok(())
    }

    fn unsubscribe(&mut self) {}
}

struct Bench {
    watcher: Watcher<FakePort>,
    out: Rc<RefCell<Vec<&'static str>>>,
}

impl Bench {
    fn zip(choice: bool, access: Result<Access, i32>) -> Self {
        Self::new(choice, access, None)
    }

    fn msix(choice: bool, access: Result<Access, i32>) -> Self {
        Self::new(choice, access, Some("areka_test".to_owned()))
    }

    fn new(choice: bool, access: Result<Access, i32>, own_family: Option<String>) -> Self {
        let port = FakePort {
            access,
            access_calls: Cell::new(0),
            list_calls: Cell::new(0),
            read_calls: Cell::new(0),
        };
        let out = Rc::new(RefCell::new(Vec::new()));
        let sink = out.clone();
        let deliver = Box::new(move |delivery| {
            sink.borrow_mut().push(match delivery {
                Delivery::Notice(_) => "notice",
                Delivery::AskConsent => "ask",
                Delivery::OpenSettings => "settings",
            })
        });
        Self {
            watcher: Watcher::new(port, choice, own_family, deliver),
            out,
        }
    }

    fn choose(&mut self, on: bool) {
        self.watcher.handle(Command::Choose(on));
    }

    fn consent(&mut self, answer: Result<Access, i32>) {
        self.watcher.handle(Command::Consent(answer));
    }

    /// Windows の側の許可を変えてから、待ちの時間が過ぎたことにする。
    fn tick_with(&mut self, access: Result<Access, i32>) {
        self.watcher.port.access = access;
        self.watcher.tick();
    }

    fn picking(&self) -> bool {
        self.watcher.method.is_some()
    }

    fn wait_secs(&self) -> Option<u64> {
        self.watcher.wait().map(|d| d.as_secs())
    }

    fn delivered(&self) -> Vec<&'static str> {
        self.out.take()
    }
}

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

#[test]
fn boot_checks_access_once_and_never_asks() {
    for access in [
        Ok(Access::Unspecified),
        Ok(Access::Allowed),
        Ok(Access::Denied),
        Err(FAILED),
    ] {
        for choice in [false, true] {
            let (bench, events) = capture(|| Bench::zip(choice, access));
            assert_eq!(bench.watcher.port.access_calls.get(), 1);
            assert_eq!(named(&events, "os_notification_access").len(), 1);
            assert_eq!(bench.delivered(), [""; 0], "{access:?} {choice}");
            assert_eq!(bench.picking(), choice && access == Ok(Access::Allowed));
        }
    }
}

#[test]
fn a_remembered_choice_never_asks_on_later_checks_either() {
    let mut bench = Bench::zip(true, Ok(Access::Unspecified));
    bench.watcher.tick();
    bench.tick_with(Ok(Access::Denied));
    bench.tick_with(Err(FAILED));
    assert_eq!(bench.delivered(), [""; 0]);
}

#[test]
fn choosing_acts_on_each_access_state() {
    for (access, delivered, picking) in [
        (Ok(Access::Allowed), vec![], true),
        (Ok(Access::Unspecified), vec!["ask"], false),
        (Ok(Access::Denied), vec!["settings"], false),
        (Err(FAILED), vec![], false),
    ] {
        let mut bench = Bench::zip(false, access);
        bench.choose(true);
        assert_eq!(bench.delivered(), delivered, "{access:?}");
        assert_eq!(bench.picking(), picking, "{access:?}");
    }
}

#[test]
fn choosing_uses_the_access_of_that_moment() {
    let mut bench = Bench::zip(false, Ok(Access::Denied));
    bench.watcher.port.access = Ok(Access::Allowed);
    bench.choose(true);
    assert_eq!(bench.delivered(), [""; 0]);
    assert!(bench.picking());
}

#[test]
fn consent_answers() {
    for (answer, delivered, picking) in [
        (Ok(Access::Allowed), vec![], true),
        (Ok(Access::Denied), vec![], false),
        (Ok(Access::Unspecified), vec![], false),
        (Err(FAILED), vec!["settings"], false),
    ] {
        let mut bench = Bench::zip(false, Ok(Access::Unspecified));
        bench.choose(true);
        assert_eq!(bench.delivered(), ["ask"]);

        let ((), events) = capture(|| bench.consent(answer));
        assert_eq!(bench.delivered(), delivered, "{answer:?}");
        assert_eq!(bench.picking(), picking, "{answer:?}");
        let answered = named(&events, "os_notification_consent");
        let failed = named(&events, "os_notification_consent_failed");
        if answer.is_ok() {
            assert_eq!((answered.len(), failed.len()), (1, 0));
        } else {
            assert_eq!((answered.len(), failed.len()), (0, 1));
            assert_eq!(failed[0].level, Level::WARN);
            assert_eq!(failed[0].field("code"), Some("0x80004005"));
        }
    }
}

#[test]
fn an_unanswered_question_is_not_repeated() {
    let mut bench = Bench::zip(false, Ok(Access::Unspecified));
    bench.choose(true);
    bench.choose(true);
    bench.watcher.tick();
    assert_eq!(bench.delivered(), ["ask"]);

    bench.consent(Ok(Access::Unspecified));
    bench.watcher.tick();
    assert_eq!(bench.delivered(), [""; 0]);

    bench.choose(false);
    bench.choose(true);
    assert_eq!(bench.delivered(), ["ask"]);
}

#[test]
fn turning_off_clears_the_pending_question() {
    let mut bench = Bench::zip(false, Ok(Access::Unspecified));
    bench.choose(true);
    bench.choose(false);
    bench.choose(true);
    assert_eq!(bench.delivered(), ["ask", "ask"]);
}

#[test]
fn a_late_answer_after_turning_off_does_nothing() {
    for answer in [Ok(Access::Allowed), Err(FAILED)] {
        let mut bench = Bench::zip(false, Ok(Access::Unspecified));
        bench.choose(true);
        bench.choose(false);
        bench.delivered();
        bench.consent(answer);
        assert_eq!(bench.delivered(), [""; 0]);
        assert!(!bench.picking());
        assert_eq!(bench.wait_secs(), None);
    }
}

#[test]
fn a_late_consent_does_not_start_twice_or_stop_picking() {
    for answer in [
        Ok(Access::Allowed),
        Ok(Access::Denied),
        Ok(Access::Unspecified),
    ] {
        let mut bench = Bench::zip(false, Ok(Access::Unspecified));
        bench.choose(true);
        let ((), events) = capture(|| {
            bench.tick_with(Ok(Access::Allowed));
            bench.consent(answer);
        });
        assert!(bench.picking());
        assert_eq!(bench.wait_secs(), Some(5));
        assert_eq!(named(&events, "os_notification_started").len(), 1);
    }
}

#[test]
fn turning_off_stops_at_once_and_reads_nothing_afterwards() {
    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    assert!(bench.picking());
    let ((), events) = capture(|| bench.choose(false));
    assert!(!bench.picking());
    assert_eq!(named(&events, "os_notification_stopped").len(), 1);

    let port = &bench.watcher.port;
    let calls = (
        port.access_calls.get(),
        port.list_calls.get(),
        port.read_calls.get(),
    );
    bench.watcher.handle(Command::Changed);
    let port = &bench.watcher.port;
    assert_eq!(
        calls,
        (
            port.access_calls.get(),
            port.list_calls.get(),
            port.read_calls.get()
        )
    );
}

#[test]
fn access_changes_stop_and_resume_picking() {
    for changed in [Ok(Access::Denied), Ok(Access::Unspecified), Err(FAILED)] {
        let mut bench = Bench::zip(true, Ok(Access::Allowed));
        let ((), events) = capture(|| bench.tick_with(changed));
        assert!(!bench.picking(), "{changed:?}");
        assert_eq!(named(&events, "os_notification_stopped").len(), 1);

        let ((), events) = capture(|| bench.tick_with(Ok(Access::Allowed)));
        assert!(bench.picking(), "{changed:?}");
        assert_eq!(named(&events, "os_notification_started").len(), 1);
        assert_eq!(bench.delivered(), [""; 0]);
    }
}

#[test]
fn access_is_recorded_only_when_it_changes() {
    let (_, events) = capture(|| {
        let mut bench = Bench::zip(true, Ok(Access::Unspecified));
        for access in [
            Ok(Access::Unspecified),
            Ok(Access::Allowed),
            Ok(Access::Allowed),
            Err(FAILED),
            Err(FAILED),
            Ok(Access::Denied),
        ] {
            bench.tick_with(access);
        }
    });
    let records: Vec<_> = named(&events, "os_notification_access")
        .iter()
        .map(|e| (e.level, e.field("access"), e.field("code")))
        .collect();
    assert_eq!(
        records,
        [
            (Level::INFO, Some("Unspecified"), None),
            (Level::INFO, Some("Allowed"), None),
            (Level::WARN, None, Some("0x80004005")),
            (Level::INFO, Some("Denied"), None),
        ]
    );
}

#[test]
fn wait_follows_choice_access_and_method() {
    for access in [
        Ok(Access::Allowed),
        Ok(Access::Unspecified),
        Ok(Access::Denied),
        Err(FAILED),
    ] {
        assert_eq!(Bench::zip(false, access).wait_secs(), None, "{access:?}");
        assert_eq!(Bench::msix(false, access).wait_secs(), None, "{access:?}");
    }
    for access in [Ok(Access::Unspecified), Ok(Access::Denied), Err(FAILED)] {
        assert_eq!(Bench::zip(true, access).wait_secs(), Some(30), "{access:?}");
    }
    assert_eq!(Bench::zip(true, Ok(Access::Allowed)).wait_secs(), Some(5));

    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    assert_eq!(bench.wait_secs(), Some(30));
    bench.watcher.list_error = Some(FAILED);
    assert_eq!(bench.wait_secs(), Some(5));
    bench.tick_with(Ok(Access::Denied));
    assert_eq!(bench.wait_secs(), Some(30));
    bench.choose(false);
    assert_eq!(bench.wait_secs(), None);
}
