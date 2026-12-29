use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::tray::{self, TrayInput};
use super::*;
use crate::api::{REQUIRED_RUNTIME, RuntimeVersion, ScreenRect};
use crate::bridge::Ticket;

const FOUND: RuntimeVersion = RuntimeVersion([2, 7, 2, 0]);
const OLD: RuntimeVersion = RuntimeVersion([2, 5, 0, 0]);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Point {
    Check,
    Prepare,
}

struct FakePorts {
    calls: Vec<&'static str>,
    report: RuntimeReport,
    prepared: Result<(), StartFailure>,
    entered: Entered,
    stop: Arc<AtomicBool>,
    raise_stop_in: Option<Point>,
    panic_in_enter: bool,
    gave_up: Option<bool>,
}

impl FakePorts {
    fn new(stop: &Arc<AtomicBool>) -> Self {
        FakePorts {
            calls: Vec::new(),
            report: RuntimeReport::Present { found: FOUND },
            prepared: Ok(()),
            entered: Entered {
                result: Ok(()),
                ready: true,
            },
            stop: Arc::clone(stop),
            raise_stop_in: None,
            panic_in_enter: false,
            gave_up: None,
        }
    }

    fn raise_stop_at(&self, point: Point) {
        if self.raise_stop_in == Some(point) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }
}

impl Ports for FakePorts {
    fn check_runtime(&mut self) -> RuntimeReport {
        self.calls.push("check");
        self.raise_stop_at(Point::Check);
        self.report.clone()
    }

    fn prepare(&mut self, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure> {
        self.calls.push("prepare");
        self.gave_up = Some(give_up());
        self.raise_stop_at(Point::Prepare);
        self.prepared
    }

    fn enter(&mut self, _startup: Startup) -> Entered {
        self.calls.push("enter");
        assert!(!self.panic_in_enter, "entry panicked");
        self.entered.clone()
    }

    fn teardown(&mut self) {
        self.calls.push("teardown");
    }
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

fn run_fake(ports: &mut FakePorts, stop: &AtomicBool) -> (EndCause, Vec<CapturedEvent>) {
    capture(|| drive(ports, RuntimeCheck::Os, stop, later()))
}

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

fn errors(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events.iter().filter(|e| e.level == Level::ERROR).collect()
}

#[test]
fn a_present_runtime_runs_prepare_then_the_entry_then_teardown() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    let (cause, events) = capture(|| {
        drive(
            &mut StopOnEnter(&mut ports),
            RuntimeCheck::Os,
            &stop,
            later(),
        )
    });
    assert_eq!(cause, EndCause::Returned);
    assert_eq!(ports.calls, ["check", "prepare", "enter", "teardown"]);
    let check = named(&events, "reactor_runtime_check");
    assert_eq!(check.len(), 1, "{events:?}");
    assert_eq!(check[0].level, Level::INFO);
    assert_eq!(check[0].field("found"), Some("2.7.2.0"));
    assert_eq!(check[0].field("pretended"), Some("false"));
    assert!(errors(&events).is_empty(), "{events:?}");
}

/// The stop flag is raised while the entry runs, which is how the entry is asked to return.
struct StopOnEnter<'a>(&'a mut FakePorts);

impl Ports for StopOnEnter<'_> {
    fn check_runtime(&mut self) -> RuntimeReport {
        self.0.check_runtime()
    }
    fn prepare(&mut self, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure> {
        self.0.prepare(give_up)
    }
    fn enter(&mut self, startup: Startup) -> Entered {
        let entered = self.0.enter(startup);
        self.0.stop.store(true, Ordering::SeqCst);
        entered
    }
    fn teardown(&mut self) {
        self.0.teardown()
    }
}

#[test]
fn an_unusable_runtime_ends_before_prepare_with_one_warning() {
    let cases = [
        (
            RuntimeReport::Missing,
            EndCause::Prep(UnavailableReason::RuntimeMissing),
        ),
        (
            RuntimeReport::TooOld { found: OLD },
            EndCause::Prep(UnavailableReason::RuntimeTooOld { found: OLD }),
        ),
        (
            RuntimeReport::CheckFailed {
                detail: "boom".to_string(),
            },
            EndCause::Prep(UnavailableReason::StartFailed(
                StartFailure::RuntimeCheckFailed,
            )),
        ),
    ];
    for (report, expected) in cases {
        let stop = Arc::new(AtomicBool::new(false));
        let mut ports = FakePorts::new(&stop);
        ports.report = report.clone();
        let (cause, events) = run_fake(&mut ports, &stop);
        assert_eq!(cause, expected);
        assert_eq!(ports.calls, ["check", "teardown"], "{report:?}");
        let check = named(&events, "reactor_runtime_check");
        assert_eq!(check.len(), 1, "{events:?}");
        assert_eq!(check[0].level, Level::WARN);
        assert_eq!(
            check[0].field("required"),
            Some(REQUIRED_RUNTIME.to_string().as_str())
        );
        assert!(errors(&events).is_empty(), "{events:?}");
    }
}

#[test]
fn the_old_version_is_in_the_warning() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    ports.report = RuntimeReport::TooOld { found: OLD };
    let (_, events) = run_fake(&mut ports, &stop);
    assert_eq!(
        named(&events, "reactor_runtime_check")[0].field("found"),
        Some("2.5.0.0")
    );
}

#[test]
fn a_pretended_absence_is_marked_in_the_record() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    ports.report = RuntimeReport::Missing;
    let (_, events) = capture(|| drive(&mut ports, RuntimeCheck::PretendAbsent, &stop, later()));
    assert_eq!(
        named(&events, "reactor_runtime_check")[0].field("pretended"),
        Some("true")
    );
}

#[test]
fn a_failed_prepare_never_calls_the_entry_and_is_not_logged_again() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    ports.prepared = Err(StartFailure::NotifyIconUnavailable);
    let (cause, events) = run_fake(&mut ports, &stop);
    assert_eq!(
        cause,
        EndCause::Prep(UnavailableReason::StartFailed(
            StartFailure::NotifyIconUnavailable
        ))
    );
    assert_eq!(ports.calls, ["check", "prepare", "teardown"]);
    assert!(errors(&events).is_empty(), "{events:?}");
}

#[test]
fn the_stop_flag_is_seen_before_and_after_the_check_and_after_prepare() {
    let before = Arc::new(AtomicBool::new(true));
    let mut ports = FakePorts::new(&before);
    let (cause, _) = run_fake(&mut ports, &before);
    assert_eq!(cause, EndCause::Returned);
    assert_eq!(ports.calls, ["teardown"]);

    for (point, calls) in [
        (Point::Check, &["check", "teardown"][..]),
        (Point::Prepare, &["check", "prepare", "teardown"][..]),
    ] {
        let stop = Arc::new(AtomicBool::new(false));
        let mut ports = FakePorts::new(&stop);
        ports.raise_stop_in = Some(point);
        let (cause, events) = run_fake(&mut ports, &stop);
        assert_eq!(cause, EndCause::Returned, "{point:?}");
        assert_eq!(ports.calls, calls, "{point:?}");
        assert!(errors(&events).is_empty(), "{events:?}");
    }
}

#[test]
fn prepare_gives_up_at_the_start_limit_or_on_the_stop_flag() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    let _ = capture(|| drive(&mut ports, RuntimeCheck::Os, &stop, later()));
    assert_eq!(ports.gave_up, Some(false));

    let mut ports = FakePorts::new(&stop);
    let _ = capture(|| drive(&mut ports, RuntimeCheck::Os, &stop, Instant::now()));
    assert_eq!(ports.gave_up, Some(true));
}

#[test]
fn an_entry_that_fails_before_ready_is_one_start_failure() {
    for result in [Err("RoInitialize: 0x80004005".to_string()), Ok(())] {
        let stop = Arc::new(AtomicBool::new(false));
        let mut ports = FakePorts::new(&stop);
        ports.entered = Entered {
            result: result.clone(),
            ready: false,
        };
        let (cause, events) = run_fake(&mut ports, &stop);
        let expected = if result.is_ok() {
            EndCause::Returned
        } else {
            EndCause::EntryFailed
        };
        assert_eq!(cause, expected);
        assert_eq!(ports.calls, ["check", "prepare", "enter", "teardown"]);
        let errs = errors(&events);
        assert_eq!(errs.len(), 1, "{events:?}");
        assert_eq!(errs[0].field_str("event"), Some("reactor_start_failed"));
        if let Err(detail) = result {
            assert_eq!(errs[0].field("error"), Some(detail.as_str()));
        }
    }
}

#[test]
fn an_entry_that_ends_after_ready_without_a_stop_is_one_unexpected_end() {
    for result in [Err("lost".to_string()), Ok(())] {
        let stop = Arc::new(AtomicBool::new(false));
        let mut ports = FakePorts::new(&stop);
        ports.entered = Entered {
            result,
            ready: true,
        };
        let (_, events) = run_fake(&mut ports, &stop);
        let errs = errors(&events);
        assert_eq!(errs.len(), 1, "{events:?}");
        assert_eq!(
            errs[0].field_str("event"),
            Some("reactor_ended_unexpectedly")
        );
    }
}

#[test]
fn teardown_runs_even_when_the_entry_unwinds() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    ports.panic_in_enter = true;
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        drive(&mut ports, RuntimeCheck::Os, &stop, later())
    }));
    assert!(unwound.is_err());
    assert_eq!(ports.calls, ["check", "prepare", "enter", "teardown"]);
}

#[test]
fn ready_is_sent_once_with_the_startup_and_recorded_with_its_breakdown() {
    let (tx, rx) = mpsc::channel();
    let began = Instant::now() - Duration::from_millis(10);
    let startup = Startup {
        began,
        check: Duration::from_millis(3),
        prepare: Duration::from_millis(5),
        entered: began + Duration::from_millis(8),
    };
    let ((), events) = capture(|| announce_ready(&EventSender(tx), startup));
    let Ok(Event::Ready { startup: sent }) = rx.try_recv() else {
        panic!("no Ready");
    };
    assert!(rx.try_recv().is_err());
    assert!(sent >= Duration::from_millis(10), "{sent:?}");
    let ready = named(&events, "reactor_ready");
    assert_eq!(ready.len(), 1, "{events:?}");
    assert_eq!(ready[0].level, Level::INFO);
    assert_eq!(ready[0].field("check_ms"), Some("3"));
    assert_eq!(ready[0].field("prepare_ms"), Some("5"));
    assert!(ready[0].field("startup_ms").is_some());
    assert!(ready[0].field("entry_ms").is_some());
}

fn open(ticket: Ticket) -> Job {
    Job::Open {
        ticket,
        at: ScreenPoint { x: 0, y: 0 },
        part: crate::api::PartDescription::Menu(crate::api::MenuDescription {
            entries: vec![],
            bounds: crate::api::PopupBounds::WorkArea,
        }),
    }
}

#[test]
fn jobs_wait_for_the_host_and_then_run_in_order() {
    let (tx, rx) = mpsc::channel();
    tx.send(open(1)).unwrap();
    tx.send(Job::Close { ticket: 1 }).unwrap();

    assert_eq!(next_step(false, false, || rx.try_recv().ok()), Step::Wait);
    assert_eq!(
        next_step(false, true, || rx.try_recv().ok()),
        Step::Run(open(1))
    );
    assert_eq!(
        next_step(false, true, || rx.try_recv().ok()),
        Step::Run(Job::Close { ticket: 1 })
    );
    assert_eq!(next_step(false, true, || rx.try_recv().ok()), Step::Wait);
}

/// このスレッドに本体の控えを置き、知らせの受け手を返す。
pub(super) fn install_body() -> Receiver<Event> {
    let (_jobs_tx, jobs) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    BODY.set(Some(Body {
        jobs,
        events: EventSender(tx),
        stop: Arc::new(AtomicBool::new(false)),
        waker: Arc::new(OnceLock::new()),
        icon: NotifyIconSource {
            ico_bytes: &[],
            ico_path: Default::default(),
            tooltip: String::new(),
        },
        tray: TraySource {
            standard_icon: 0,
            decode: |_| Err(String::new()),
        },
        menu_pictures: PictureSource {
            resolve: |dir, file| Ok(dir.join(file)),
            decode: |_| Err(String::new()),
        },
        startup: None,
        ready: false,
        exiting: false,
        failure: None,
    }));
    rx
}

fn open_tip(ticket: Ticket) -> Job {
    Job::Open {
        ticket,
        at: ScreenPoint { x: 0, y: 0 },
        part: PartDescription::Tooltip(TooltipDescription {
            text: "a".to_string(),
            avoid: ScreenRect {
                left: 0,
                top: 0,
                right: 1,
                bottom: 1,
            },
        }),
    }
}

#[derive(Default)]
struct FakeParts {
    calls: RefCell<Vec<(&'static str, Ticket)>>,
    menu_open: Cell<bool>,
}

impl FakeParts {
    fn call(&self, name: &'static str, ticket: Ticket) {
        self.calls.borrow_mut().push((name, ticket));
    }
}

impl PartSteps for FakeParts {
    fn menu_is_open(&self) -> bool {
        self.menu_open.get()
    }
    fn open_menu(&self, ticket: Ticket, _: ScreenPoint, _: &MenuDescription) {
        self.call("open_menu", ticket);
        self.menu_open.set(true);
    }
    fn close_menu(&self, ticket: Ticket) {
        self.call("close_menu", ticket);
    }
    fn open_tooltip(&self, ticket: Ticket, _: ScreenPoint, _: &TooltipDescription) {
        self.call("open_tooltip", ticket);
    }
    fn close_tooltip(&self, ticket: Ticket) {
        self.call("close_tooltip", ticket);
    }
    fn retire_tooltip(&self) {
        self.call("retire_tooltip", 0);
    }
}

#[test]
fn a_menu_after_a_tooltip_clears_the_tooltip_before_it_opens() {
    let parts = FakeParts::default();
    run_part_job(open_tip(1), Some(&parts));
    run_part_job(open(2), Some(&parts));
    assert_eq!(
        parts.calls.take(),
        [("open_tooltip", 1), ("retire_tooltip", 0), ("open_menu", 2)]
    );
}

#[test]
fn a_tooltip_is_refused_while_a_menu_is_open_and_shown_after_it_closed() {
    let rx = install_body();
    let parts = FakeParts::default();
    run_part_job(open(1), Some(&parts));
    parts.calls.take();
    let ((), events) = capture(|| run_part_job(open_tip(2), Some(&parts)));
    assert_eq!(parts.calls.take(), []);
    let Ok(Event::PartOutcome {
        ticket: 2,
        end: PartEnd::Failed { detail },
    }) = rx.try_recv()
    else {
        panic!("no failure for the tooltip job");
    };
    assert!(detail.contains("menu"), "{detail}");
    assert_eq!(named(&events, "reactor_job_failed").len(), 1, "{events:?}");

    parts.menu_open.set(false);
    run_part_job(open_tip(3), Some(&parts));
    BODY.set(None);
    assert_eq!(parts.calls.take(), [("open_tooltip", 3)]);
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_close_job_reaches_both_parts() {
    let parts = FakeParts::default();
    run_part_job(Job::Close { ticket: 6 }, Some(&parts));
    assert_eq!(
        parts.calls.take(),
        [("close_menu", 6), ("close_tooltip", 6)]
    );
}

#[test]
fn a_tooltip_job_without_the_host_window_is_answered_with_one_failure_and_a_record() {
    let rx = install_body();
    let ((), events) = capture(|| {
        run_job(open_tip(7));
    });
    BODY.set(None);
    let Ok(Event::PartOutcome {
        ticket: 7,
        end: PartEnd::Failed { detail },
    }) = rx.try_recv()
    else {
        panic!("no failure for the tooltip job");
    };
    assert!(detail.contains("host window"), "{detail}");
    assert!(rx.try_recv().is_err());
    let failed = named(&events, "reactor_job_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
}

#[test]
fn the_stop_flag_skips_the_remaining_jobs() {
    let (tx, rx) = mpsc::channel();
    tx.send(open(1)).unwrap();
    for ready in [false, true] {
        assert_eq!(next_step(true, ready, || rx.try_recv().ok()), Step::Stop);
    }
    assert_eq!(rx.try_recv().ok(), Some(open(1)), "the job was not taken");

    tx.send(Job::Stop).unwrap();
    assert_eq!(next_step(false, true, || rx.try_recv().ok()), Step::Stop);
}

fn icon(tip: &str) -> crate::api::TrayIcon {
    crate::api::TrayIcon {
        tip: tip.to_string(),
        label: tip.to_string(),
        image: None,
    }
}

#[test]
fn icon_jobs_reach_the_table_in_the_order_sent() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    tray::install(move |input| sink.borrow_mut().push(input));
    let id = crate::api::IconId(1);
    let ((), events) = capture(|| {
        for job in [
            Job::SetIcon {
                id,
                icon: icon("a"),
            },
            Job::ReleaseForeground,
            Job::SetIcon {
                id,
                icon: icon("b"),
            },
            Job::RemoveIcon { id },
            Job::ClearIcons,
        ] {
            run_job(job);
        }
    });
    tray::uninstall();
    assert_eq!(
        *seen.borrow(),
        [
            TrayInput::Set {
                id,
                icon: icon("a")
            },
            TrayInput::Set {
                id,
                icon: icon("b")
            },
            TrayInput::Remove { id },
            TrayInput::Clear,
        ]
    );
    assert!(events.is_empty(), "{events:?}");
}

#[derive(Default)]
struct FakeStage {
    calls: Vec<&'static str>,
    receiver: bool,
    exiting: bool,
}

impl StageSteps for FakeStage {
    fn adopt_receiver(&mut self) -> Option<HWND> {
        self.calls.push("adopt_receiver");
        self.receiver.then(std::ptr::null_mut)
    }
    fn install_tray(&mut self, _receiver: HWND) {
        self.calls.push("install_tray");
    }
    fn create_host(&mut self) -> Result<(), String> {
        self.calls.push("create_host");
        Ok(())
    }
    fn begin_exit(&mut self) -> bool {
        std::mem::replace(&mut self.exiting, true)
    }
    fn clear_icons(&mut self) {
        self.calls.push("clear_icons");
    }
    fn drop_stage(&mut self) {
        self.calls.push("drop_stage");
    }
    fn request_exit(&mut self) {
        self.calls.push("request_exit");
    }
}

#[test]
fn the_receiver_and_the_table_come_right_before_the_host_window() {
    let mut stage = FakeStage {
        receiver: true,
        ..FakeStage::default()
    };
    assert_eq!(build_stage(&mut stage), Ok(()));
    assert_eq!(
        stage.calls,
        ["adopt_receiver", "install_tray", "create_host"]
    );
}

#[test]
fn stopping_clears_the_icons_once_before_the_parts_and_windows() {
    let mut stage = FakeStage::default();
    close_stage(&mut stage);
    close_stage(&mut stage);
    assert_eq!(stage.calls, ["clear_icons", "drop_stage", "request_exit"]);
}

#[test]
fn without_a_receiver_the_host_is_built_and_menu_jobs_still_run() {
    let mut stage = FakeStage::default();
    assert_eq!(build_stage(&mut stage), Ok(()));
    assert_eq!(stage.calls, ["adopt_receiver", "create_host"]);

    let (tx, rx) = mpsc::channel();
    tx.send(Job::SetIcon {
        id: crate::api::IconId(1),
        icon: icon("a"),
    })
    .unwrap();
    tx.send(open(1)).unwrap();
    let ((), events) = capture(|| {
        let Step::Run(job) = next_step(false, true, || rx.try_recv().ok()) else {
            panic!("the icon job was not taken");
        };
        run_job(job);
    });
    let dropped = named(&events, "tray_input_dropped");
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert!(errors(&events).is_empty(), "{events:?}");
    assert_eq!(
        next_step(false, true, || rx.try_recv().ok()),
        Step::Run(open(1))
    );
}

fn not_delivered(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    named(events, "reactor_close_not_delivered")
}

#[test]
fn a_close_request_goes_out_once_as_a_notice() {
    let (tx, rx) = mpsc::channel();
    let ((), events) =
        capture(|| send_close_requested(Some(&EventSender(tx)), HiddenWindow::IconReceiver));
    assert_eq!(
        rx.try_recv().ok(),
        Some(Event::Notice(Notice::CloseRequested {
            window: HiddenWindow::IconReceiver
        }))
    );
    assert!(rx.try_recv().is_err());
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn a_close_request_to_a_closed_receiver_is_recorded_with_window_and_reason() {
    let (tx, rx) = mpsc::channel();
    drop(rx);
    let ((), events) =
        capture(|| send_close_requested(Some(&EventSender(tx)), HiddenWindow::IconReceiver));
    let hit = not_delivered(&events);
    assert_eq!(hit.len(), 1, "{events:?}");
    assert_eq!(hit[0].level, Level::WARN);
    assert_eq!(hit[0].field_str("window"), Some("icon_receiver"));
    assert_eq!(hit[0].field_str("reason"), Some("receiver_closed"));
}

#[test]
fn a_skipped_check_goes_on_with_one_record_and_an_entry_failure_stays_a_start_failure() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut ports = FakePorts::new(&stop);
    ports.report = crate::runtime_check::check(RuntimeCheck::SkipPackaged);
    ports.entered = Entered {
        result: Err("boom".to_string()),
        ready: false,
    };
    let (cause, events) = capture(|| drive(&mut ports, RuntimeCheck::SkipPackaged, &stop, later()));
    assert_eq!(cause, EndCause::EntryFailed);
    assert_eq!(ports.calls, ["check", "prepare", "enter", "teardown"]);
    let check = named(&events, "reactor_runtime_check");
    assert_eq!(check.len(), 1, "{events:?}");
    assert_eq!(check[0].level, Level::INFO);
    assert_eq!(check[0].field_str("outcome"), Some("skipped"));
    assert_eq!(
        check[0].field("required"),
        Some(REQUIRED_RUNTIME.to_string().as_str())
    );
    assert_eq!(
        named(&events, "reactor_start_failed").len(),
        1,
        "{events:?}"
    );
}
