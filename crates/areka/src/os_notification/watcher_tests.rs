use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;

const FAILED: i32 = 0x8000_4005_u32 as i32;

#[derive(Clone)]
struct Item {
    created: i64,
    family: Option<String>,
    app: String,
    title: String,
    body: String,
    error: Option<i32>,
}

struct FakePort {
    access: Cell<Result<Access, i32>>,
    /// 一覧を読んでいる間に変わる許可。
    access_during_list: Cell<Option<Access>>,
    items: Vec<(u32, Item)>,
    list_error: Option<i32>,
    subscribe_error: Option<i32>,
    calls: RefCell<Vec<&'static str>>,
}

impl FakePort {
    fn new(access: Result<Access, i32>) -> Self {
        Self {
            access: Cell::new(access),
            access_during_list: Cell::new(None),
            items: Vec::new(),
            list_error: None,
            subscribe_error: None,
            calls: RefCell::new(Vec::new()),
        }
    }

    fn allowed() -> Self {
        Self::new(Ok(Access::Allowed))
    }

    /// 通知センターに 1 件足す。題は `t` と番号。
    fn arrive(&mut self, id: u32, created: i64) -> &mut Item {
        self.items.push((
            id,
            Item {
                created,
                family: None,
                app: "app".to_owned(),
                title: format!("t{id}"),
                body: "body".to_owned(),
                error: None,
            },
        ));
        &mut self.items.last_mut().unwrap().1
    }

    fn count(&self, name: &str) -> usize {
        self.calls.borrow().iter().filter(|c| **c == name).count()
    }
}

impl Port for FakePort {
    type Item = Item;

    fn access(&self) -> Result<Access, i32> {
        self.calls.borrow_mut().push("access");
        self.access.get()
    }

    fn list(&self) -> Result<Vec<(u32, Item)>, i32> {
        self.calls.borrow_mut().push("list");
        if let Some(access) = self.access_during_list.take() {
            self.access.set(Ok(access));
        }
        match self.list_error {
            Some(code) => Err(code),
            // Windows は、許していないときにエラーでなく空の一覧を返す。
            None if self.access.get() != Ok(Access::Allowed) => Ok(Vec::new()),
            None => Ok(self.items.clone()),
        }
    }

    fn created(&self, item: &Item) -> i64 {
        item.created
    }

    fn read(&self, item: &Item) -> Result<Content, i32> {
        self.calls.borrow_mut().push("read");
        match item.error {
            Some(code) => Err(code),
            None => Ok(Content {
                family: item.family.clone(),
                app: Some(item.app.clone()),
                texts: vec![item.title.clone(), item.body.clone()],
            }),
        }
    }

    fn subscribe(&mut self) -> Result<(), i32> {
        self.calls.borrow_mut().push("subscribe");
        self.subscribe_error.map_or(Ok(()), Err)
    }

    fn unsubscribe(&mut self) {
        self.calls.borrow_mut().push("unsubscribe");
    }
}

const OWN: &str = "areka_test";

struct Bench {
    watcher: Watcher<FakePort>,
    out: Rc<RefCell<Vec<&'static str>>>,
    notices: Rc<RefCell<Vec<Vec<String>>>>,
}

impl Bench {
    fn zip(choice: bool, access: Result<Access, i32>) -> Self {
        Self::new(FakePort::new(access), choice, None)
    }

    fn msix(choice: bool, access: Result<Access, i32>) -> Self {
        Self::new(FakePort::new(access), choice, Some(OWN))
    }

    fn new(port: FakePort, choice: bool, own_family: Option<&str>) -> Self {
        let out = Rc::new(RefCell::new(Vec::new()));
        let notices = Rc::new(RefCell::new(Vec::new()));
        let (sink, notice_sink) = (out.clone(), notices.clone());
        let deliver = Box::new(move |delivery| match delivery {
            Delivery::Notice(references) => notice_sink.borrow_mut().push(references),
            Delivery::AskConsent => sink.borrow_mut().push("ask"),
            Delivery::OpenSettings => sink.borrow_mut().push("settings"),
        });
        Self {
            watcher: Watcher::new(port, choice, own_family.map(str::to_owned), deliver),
            out,
            notices,
        }
    }

    fn port(&mut self) -> &mut FakePort {
        &mut self.watcher.port
    }

    fn choose(&mut self, on: bool) {
        self.watcher.handle(Command::Choose(on));
    }

    fn consent(&mut self, answer: Result<Access, i32>) {
        self.watcher.handle(Command::Consent(answer));
    }

    /// Windows の側の許可を変えてから、待ちの時間が過ぎたことにする。
    fn tick_with(&mut self, access: Result<Access, i32>) {
        self.watcher.port.access.set(access);
        self.watcher.tick();
    }

    /// 命令を全部積み、送り手が居なくなったところから繰り返しを回す。
    fn run(&mut self, commands: impl IntoIterator<Item = Command>) {
        self.watcher.run(&queued(commands));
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

    /// 前に見た後に届いた通知の題。
    fn titles(&self) -> Vec<String> {
        self.notices
            .take()
            .into_iter()
            .map(|references| references[1].clone())
            .collect()
    }
}

fn queued(commands: impl IntoIterator<Item = Command>) -> mpsc::Receiver<Command> {
    let (tx, rx) = mpsc::channel();
    for command in commands {
        tx.send(command).unwrap();
    }
    rx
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
            // 拾い始めると、一覧の後でもう一度確かめる。
            let checks = if bench.picking() { 2 } else { 1 };
            assert_eq!(bench.watcher.port.count("access"), checks);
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
    bench.port().access.set(Ok(Access::Allowed));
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

        if answer.is_ok() {
            bench.port().access.set(answer);
        }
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

    bench.port().arrive(1, 1);
    bench.port().calls.take();
    bench.watcher.handle(Command::Changed);
    assert_eq!(bench.port().calls.take(), [""; 0]);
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
    bench.port().list_error = Some(FAILED);
    bench.watcher.tick();
    assert_eq!(bench.wait_secs(), Some(5));
    bench.tick_with(Ok(Access::Denied));
    assert_eq!(bench.wait_secs(), Some(30));
    bench.choose(false);
    assert_eq!(bench.wait_secs(), None);
}

#[test]
fn nothing_is_read_while_not_receiving() {
    for own in [None, Some(OWN)] {
        let mut port = FakePort::allowed();
        port.arrive(1, 1);
        let mut bench = Bench::new(port, false, own);
        bench.watcher.handle(Command::Changed);
        assert_eq!(bench.port().calls.take(), ["access"]);
        assert_eq!(bench.titles(), [""; 0]);
    }
}

#[test]
fn starting_subscribes_before_the_first_list() {
    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    assert_eq!(
        bench.port().calls.take(),
        ["access", "subscribe", "list", "access"]
    );
    bench.watcher.tick();
    assert_eq!(bench.port().calls.take(), ["access", "list", "access"]);

    let mut bench = Bench::zip(true, Ok(Access::Allowed));
    assert_eq!(bench.port().calls.take(), ["access", "list", "access"]);
}

#[test]
fn a_new_notice_arrives_once_by_the_periodic_check_alone() {
    for own in [None, Some(OWN)] {
        let mut port = FakePort::allowed();
        port.arrive(1, 1);
        let mut bench = Bench::new(port, true, own);
        bench.port().arrive(2, 2);
        bench.watcher.tick();
        assert_eq!(bench.notices.take(), [["app", "t2", "body"]]);
        bench.watcher.tick();
        bench.watcher.handle(Command::Changed);
        assert_eq!(bench.titles(), [""; 0]);
        assert_eq!(bench.port().count("read"), 1);
    }
}

#[test]
fn a_signal_picks_the_new_notice_once() {
    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    bench.port().arrive(1, 1);
    bench.watcher.handle(Command::Changed);
    assert_eq!(bench.titles(), ["t1"]);
    bench.watcher.handle(Command::Changed);
    bench.watcher.tick();
    assert_eq!(bench.titles(), [""; 0]);
}

#[test]
fn new_notices_go_in_the_order_of_arrival() {
    let mut bench = Bench::zip(true, Ok(Access::Allowed));
    for (id, created) in [(9, 30), (4, 20), (7, 10), (3, 20)] {
        bench.port().arrive(id, created);
    }
    bench.watcher.tick();
    assert_eq!(bench.titles(), ["t7", "t3", "t4", "t9"]);
}

#[test]
fn a_removed_notice_sends_nothing() {
    let mut port = FakePort::allowed();
    port.arrive(1, 1);
    port.arrive(2, 2);
    let mut bench = Bench::new(port, true, None);
    bench.port().items.remove(0);
    bench.watcher.tick();
    assert_eq!(bench.titles(), [""; 0]);
    assert_eq!(bench.watcher.seen.as_ref().unwrap().len(), 1);
}

#[test]
fn notices_that_came_while_not_picking_are_not_new() {
    for own in [None, Some(OWN)] {
        let mut bench = Bench::new(FakePort::allowed(), true, own);
        bench.choose(false);
        bench.port().arrive(1, 1);
        bench.choose(true);
        bench.watcher.tick();
        assert_eq!(bench.titles(), [""; 0]);

        bench.tick_with(Ok(Access::Denied));
        bench.port().arrive(2, 2);
        bench.tick_with(Ok(Access::Allowed));
        bench.watcher.tick();
        assert_eq!(bench.titles(), [""; 0]);

        bench.port().arrive(3, 3);
        bench.watcher.tick();
        assert_eq!(bench.titles(), ["t3"]);
        let subscribed = if own.is_some() { 3 } else { 0 };
        assert_eq!(bench.port().count("subscribe"), subscribed);
        assert_eq!(
            bench.port().count("unsubscribe"),
            subscribed.saturating_sub(1)
        );
    }
}

#[test]
fn an_empty_list_by_revocation_does_not_make_old_notices_new() {
    let mut port = FakePort::allowed();
    port.arrive(1, 1);
    let mut bench = Bench::new(port, true, None);
    bench.port().access_during_list.set(Some(Access::Denied));
    let ((), events) = capture(|| bench.watcher.tick());
    assert!(!bench.picking());
    assert_eq!(named(&events, "os_notification_stopped").len(), 1);

    bench.tick_with(Ok(Access::Allowed));
    bench.watcher.tick();
    assert!(bench.picking());
    assert_eq!(bench.titles(), [""; 0]);
}

#[test]
fn a_failed_subscription_falls_back_to_polling_for_good() {
    let mut port = FakePort::allowed();
    port.subscribe_error = Some(FAILED);
    port.arrive(1, 1);
    let (mut bench, events) = capture(|| Bench::new(port, true, Some(OWN)));
    let failed = named(&events, "os_notification_subscribe_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].level, Level::WARN);
    assert_eq!(failed[0].field("code"), Some("0x80004005"));
    assert_eq!(methods(&events), ["Poll"]);
    assert_eq!(bench.wait_secs(), Some(5));

    bench.port().arrive(2, 2);
    bench.watcher.tick();
    bench.watcher.tick();
    assert_eq!(bench.titles(), ["t2"]);

    bench.port().subscribe_error = None;
    bench.choose(false);
    let ((), events) = capture(|| bench.choose(true));
    assert_eq!(methods(&events), ["Poll"]);
    assert_eq!(bench.port().count("subscribe"), 1);
}

#[test]
fn the_method_is_recorded_when_picking_starts() {
    for (own, method) in [(None, "Poll"), (Some(OWN), "Subscribe")] {
        let (mut bench, events) = capture(|| Bench::new(FakePort::allowed(), true, own));
        assert_eq!(methods(&events), [method]);
        let ((), events) = capture(|| bench.watcher.tick());
        assert_eq!(methods(&events), [""; 0]);
    }
}

fn methods(events: &[CapturedEvent]) -> Vec<&str> {
    named(events, "os_notification_started")
        .iter()
        .filter_map(|e| e.field("method"))
        .collect()
}

#[test]
fn a_late_consent_keeps_the_subscription_and_the_seen_numbers() {
    let mut port = FakePort::new(Ok(Access::Unspecified));
    port.arrive(1, 1);
    let mut bench = Bench::new(port, false, Some(OWN));
    bench.choose(true);
    bench.tick_with(Ok(Access::Allowed));
    bench.port().arrive(2, 2);
    bench.consent(Ok(Access::Allowed));
    bench.watcher.tick();
    assert_eq!(bench.titles(), ["t2"]);
    assert_eq!(bench.port().count("subscribe"), 1);
}

#[test]
fn a_list_failure_is_recorded_once_and_so_is_the_recovery() {
    const OTHER: i32 = 0x8007_0005_u32 as i32;
    let mut port = FakePort::allowed();
    port.arrive(1, 1);
    let mut bench = Bench::new(port, true, Some(OWN));
    let ((), events) = capture(|| {
        for error in [
            Some(FAILED),
            Some(FAILED),
            Some(OTHER),
            None,
            None,
            Some(OTHER),
        ] {
            bench.port().list_error = error;
            bench.watcher.tick();
        }
    });
    let records: Vec<_> = events
        .iter()
        .map(|e| (e.level, e.field_str("event").unwrap(), e.field("code")))
        .collect();
    let (failed, recovered) = (
        "os_notification_list_failed",
        "os_notification_list_recovered",
    );
    assert_eq!(
        records,
        [
            (Level::WARN, failed, Some("0x80004005")),
            (Level::WARN, failed, Some("0x80070005")),
            (Level::INFO, recovered, None),
            (Level::WARN, failed, Some("0x80070005")),
        ]
    );

    bench.port().list_error = None;
    bench.port().arrive(2, 2);
    bench.watcher.tick();
    assert_eq!(bench.titles(), ["t2"]);
}

#[test]
fn a_list_failure_is_recorded_again_after_a_restart() {
    let mut bench = Bench::zip(true, Ok(Access::Allowed));
    bench.port().list_error = Some(FAILED);
    let ((), events) = capture(|| {
        bench.watcher.tick();
        bench.choose(false);
        bench.choose(true);
    });
    assert_eq!(named(&events, "os_notification_list_failed").len(), 2);
}

#[test]
fn an_unreadable_notice_is_skipped_for_good() {
    let mut bench = Bench::zip(true, Ok(Access::Allowed));
    bench.port().arrive(1, 1);
    bench.port().arrive(2, 2).error = Some(FAILED);
    bench.port().arrive(3, 3);
    let ((), events) = capture(|| bench.watcher.tick());
    assert_eq!(bench.titles(), ["t1", "t3"]);
    let failed = named(&events, "os_notification_read_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].level, Level::WARN);
    assert_eq!(failed[0].field("id"), Some("2"));
    assert_eq!(failed[0].field("code"), Some("0x80004005"));

    bench.watcher.tick();
    assert_eq!(bench.titles(), [""; 0]);
    assert_eq!(bench.port().count("read"), 3);
}

#[test]
fn own_notices_are_dropped_only_when_the_own_family_is_known() {
    for (own, titles) in [
        (Some(OWN), vec!["t2", "t3"]),
        (None, vec!["t1", "t2", "t3"]),
    ] {
        let mut bench = Bench::new(FakePort::allowed(), true, own);
        bench.port().arrive(1, 1).family = Some(OWN.to_owned());
        bench.port().arrive(2, 2).family = Some("other_test".to_owned());
        bench.port().arrive(3, 3);
        let ((), events) = capture(|| bench.watcher.tick());
        assert_eq!(bench.titles(), titles);
        let skipped: Vec<_> = named(&events, "os_notification_own_skipped")
            .iter()
            .map(|e| e.field("id"))
            .collect();
        assert_eq!(skipped, vec![Some("1"); 3 - titles.len()]);
    }
}

#[test]
fn no_record_carries_the_content() {
    const MARK: &str = "目印の文";
    let marked = |bench: &mut Bench, id: u32| {
        let item = bench.port().arrive(id, id.into());
        item.family = Some(MARK.to_owned());
        item.app = MARK.to_owned();
        item.title = MARK.to_owned();
        item.body = MARK.to_owned();
    };
    let (sent, events) = capture(|| {
        let mut port = FakePort::new(Err(FAILED));
        port.subscribe_error = Some(FAILED);
        let mut bench = Bench::new(port, true, Some(MARK));
        marked(&mut bench, 1);
        bench.tick_with(Ok(Access::Unspecified));
        bench.choose(true);
        bench.consent(Err(FAILED));
        bench.tick_with(Ok(Access::Allowed));

        marked(&mut bench, 2);
        marked(&mut bench, 3);
        bench.port().items[2].1.error = Some(FAILED);
        marked(&mut bench, 4);
        bench.port().items[3].1.family = None;
        bench.port().list_error = Some(FAILED);
        bench.watcher.tick();
        bench.port().list_error = None;
        bench.watcher.tick();

        bench.port().access_during_list.set(Some(Access::Denied));
        bench.watcher.tick();
        bench.notices.take()
    });
    assert_eq!(sent, [[MARK, MARK, MARK]]);
    for name in [
        "os_notification_access",
        "os_notification_consent_failed",
        "os_notification_subscribe_failed",
        "os_notification_started",
        "os_notification_list_failed",
        "os_notification_list_recovered",
        "os_notification_own_skipped",
        "os_notification_read_failed",
        "os_notification_stopped",
    ] {
        assert!(!named(&events, name).is_empty(), "{name}");
    }
    assert!(!format!("{events:?}").contains(MARK));
}

#[test]
fn queued_signals_and_a_choice_read_the_list_once() {
    use Command::{Changed, Choose};
    for (choice, titles) in [(false, vec![]), (true, vec!["t1"])] {
        let mut bench = Bench::msix(choice, Ok(Access::Allowed));
        bench.port().arrive(1, 1);
        bench.port().calls.take();
        bench.run([Changed, Choose(true), Changed, Changed]);
        assert_eq!(bench.port().count("list"), 1, "{choice}");
        assert_eq!(bench.titles(), titles, "{choice}");
    }

    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    bench.port().arrive(1, 1);
    bench.port().calls.take();
    bench.run([Changed, Changed, Changed]);
    assert_eq!(bench.port().count("list"), 1);
    assert_eq!(bench.titles(), ["t1"]);
}

#[test]
fn signals_queued_before_turning_off_read_nothing() {
    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    bench.port().arrive(1, 1);
    bench.port().calls.take();
    bench.run([Command::Changed, Command::Choose(false)]);
    assert_eq!(bench.port().calls.take(), ["unsubscribe"]);
    assert_eq!(bench.titles(), [""; 0]);
}

#[test]
fn other_commands_run_in_the_order_they_came() {
    use Command::{Choose, Consent};
    let mut bench = Bench::zip(false, Ok(Access::Unspecified));
    bench.run([Choose(true), Consent(Err(FAILED)), Choose(false)]);
    assert_eq!(bench.delivered(), ["ask", "settings"]);
    assert!(!bench.watcher.choice);
}

#[test]
fn quit_drops_everything_queued_with_it() {
    use Command::{Changed, Choose, Quit};
    let mut bench = Bench::msix(true, Ok(Access::Allowed));
    bench.port().arrive(1, 1);
    bench.port().calls.take();
    // 知らせの受け取りの処理が送り口を持ち続けるので、送り手が残っていても戻ること。
    let (tx, rx) = mpsc::channel();
    for command in [Changed, Choose(true), Quit, Choose(true), Changed] {
        tx.send(command).unwrap();
    }
    bench.watcher.run(&rx);
    assert_eq!(bench.port().calls.take(), ["unsubscribe"]);
    assert_eq!(bench.titles(), [""; 0]);
    assert!(!bench.picking());

    let mut bench = Bench::zip(false, Ok(Access::Unspecified));
    let ((), events) = capture(|| bench.run([Choose(true), Quit, Choose(true)]));
    assert_eq!(bench.delivered(), [""; 0]);
    assert_eq!(named(&events, "os_notification_stopped").len(), 0);
}

#[test]
fn a_batch_is_empty_on_timeout_and_none_at_the_end() {
    let (tx, rx) = mpsc::channel();
    let batch = || next_batch(&rx, Some(Duration::ZERO)).map(|batch| batch.len());
    assert_eq!(batch(), Some(0));
    tx.send(Command::Changed).unwrap();
    tx.send(Command::Choose(true)).unwrap();
    assert_eq!(batch(), Some(2));
    tx.send(Command::Changed).unwrap();
    drop(tx);
    assert_eq!(batch(), Some(1));
    assert_eq!(batch(), None);
    assert!(next_batch(&rx, None).is_none());
}

#[test]
fn the_periodic_check_runs_when_due_whatever_is_queued() {
    // 拾っていない間の知らせは何もしないので、確かめた数に入れない。
    let mut bench = Bench::msix(true, Ok(Access::Denied));
    bench.port().calls.take();
    let early = CHECK_INTERVAL - Duration::from_millis(1);
    assert!(!bench.watcher.turn(vec![Command::Changed], early));
    assert_eq!(bench.port().calls.take(), [""; 0]);
    for batch in [vec![], vec![Command::Changed]] {
        assert!(bench.watcher.turn(batch, CHECK_INTERVAL));
        assert_eq!(bench.port().calls.take(), ["access"]);
    }

    // 命令で確かめたばかりなら重ねず、選択をやめたなら確かめない。
    assert!(
        bench
            .watcher
            .turn(vec![Command::Choose(true)], CHECK_INTERVAL)
    );
    assert_eq!(bench.port().calls.take(), ["access"]);
    assert!(
        !bench
            .watcher
            .turn(vec![Command::Choose(false)], CHECK_INTERVAL)
    );
    assert_eq!(bench.port().calls.take(), [""; 0]);
}
