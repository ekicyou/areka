//! reactor のスレッドの本体。

mod app;
mod host;
mod menu;
mod menu_picture;
mod menu_row;
mod metrics;
mod notify_icon;
mod pointed;
mod receiver;
mod routed_handler;
mod tooltip;
mod tooltip_place;
mod tray;
mod tray_picture;
mod window;

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use tracing::{error, info, warn};

use crate::api::{
    FoundationConfig, HiddenWindow, MenuDescription, Notice, NotifyIconSource, PartDescription,
    PictureSource, PointedRow, REQUIRED_RUNTIME, RuntimeCheck, ScreenPoint, StartFailure,
    TooltipDescription, TraySource, UnavailableReason,
};
use crate::bindings::HWND;
use crate::bridge::{EndCause, Event, Job, PartEnd, Ticket};
use crate::runtime_check::{self, RuntimeReport};
use host::XamlHost;
use menu::MenuPart;
use menu_picture::MenuPictures;
use tooltip::TooltipPart;
pub use tooltip::tooltip_window;
use tray::{OsShell, TrayIcons, TrayInput};
pub use tray_picture::probe_icon;

/// 主スレッドから reactor のスレッドを起こす口（どのスレッドから呼んでもよい）。
pub(crate) type Waker = Box<dyn Fn() + Send + Sync>;

/// スレッドの本体が受け取る線の端。
pub(crate) struct BodyLink {
    pub(crate) jobs: Receiver<Job>,
    pub(crate) events: EventSender,
    pub(crate) stop: Arc<AtomicBool>,
    /// 本体が起こしの口を置く控え。`Ended` は本体ではなく包む守りが送る。
    pub(crate) waker: Arc<OnceLock<Waker>>,
}

/// 知らせの線の送り手。送るたびに配送の知らせを呼ぶ。
#[derive(Clone)]
pub(crate) struct EventSender(pub(crate) Sender<Event>);

impl EventSender {
    pub(crate) fn send(&self, event: Event) {
        // A closed line means the main thread dropped the Foundation; nobody is left to tell.
        let _ = self.try_send(event);
    }

    fn try_send(&self, event: Event) -> bool {
        let sent = self.0.send(event).is_ok();
        areka_actor::delivered();
        sent
    }
}

/// 見えない窓に届いた閉鎖要求を、主スレッドへの知らせにして送る（土台の窓も受ける窓も使う）。
pub(crate) fn send_close_requested(events: Option<&EventSender>, window: HiddenWindow) {
    let reason = match events {
        None => "reactor_thread_gone",
        Some(events) if events.try_send(Event::Notice(Notice::CloseRequested { window })) => {
            return;
        }
        Some(_) => "receiver_closed",
    };
    warn!(
        event = "reactor_close_not_delivered",
        window = match window {
            HiddenWindow::Host => "host",
            HiddenWindow::IconReceiver => "icon_receiver",
        },
        reason,
        "[reactor_thread::send_close_requested] the close request reached no one"
    );
}

fn notify_close_requested(window: HiddenWindow) {
    let events = with_body(|body| body.events.clone());
    send_close_requested(events.as_ref(), window);
}

/// 起動に掛かった時間の内訳。
#[derive(Debug, Clone, Copy)]
struct Startup {
    began: Instant,
    check: Duration,
    prepare: Duration,
    entered: Instant,
}

/// 上流の入口の戻り。
#[derive(Debug, Clone)]
struct Entered {
    result: Result<(), String>,
    /// 戻る前に `Ready` を送っていたか。
    ready: bool,
}

/// 本体の並びが呼ぶ口（本番は OS と上流の入口）。
trait Ports {
    fn check_runtime(&mut self) -> RuntimeReport;
    fn prepare(&mut self, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure>;
    fn enter(&mut self, startup: Startup) -> Entered;
    /// 持ち物を落とす。どの出口（巻き戻りを含む）でも 1 回呼ばれる。
    fn teardown(&mut self);
}

struct Teardown<'a, P: Ports + ?Sized>(&'a mut P);

impl<P: Ports + ?Sized> Drop for Teardown<'_, P> {
    fn drop(&mut self) {
        self.0.teardown();
    }
}

/// スレッドの本体。
pub(crate) fn run(config: FoundationConfig, link: BodyLink) -> EndCause {
    let deadline = Instant::now() + config.start_limit;
    let stop = Arc::clone(&link.stop);
    let mode = config.runtime_check;
    BODY.set(Some(Body {
        jobs: link.jobs,
        events: link.events,
        stop: link.stop,
        waker: Arc::clone(&link.waker),
        icon: config.notify_icon.clone(),
        tray: config.tray.clone(),
        menu_pictures: config.menu_pictures,
        startup: None,
        ready: false,
        exiting: false,
        failure: None,
    }));
    let mut ports = OsPorts {
        config,
        waker: link.waker,
    };
    drive(&mut ports, mode, &stop, deadline)
}

fn drive(
    ports: &mut (impl Ports + ?Sized),
    mode: RuntimeCheck,
    stop: &AtomicBool,
    deadline: Instant,
) -> EndCause {
    let began = Instant::now();
    let ports = Teardown(ports);
    let stopping = || stop.load(Ordering::SeqCst);
    if stopping() {
        return EndCause::Returned;
    }
    let report = ports.0.check_runtime();
    record_check(&report, mode == RuntimeCheck::PretendAbsent);
    let unusable = match report {
        RuntimeReport::Present { .. } | RuntimeReport::Skipped => None,
        RuntimeReport::Missing => Some(UnavailableReason::RuntimeMissing),
        RuntimeReport::TooOld { found } => Some(UnavailableReason::RuntimeTooOld { found }),
        RuntimeReport::CheckFailed { .. } => Some(UnavailableReason::StartFailed(
            StartFailure::RuntimeCheckFailed,
        )),
    };
    if let Some(reason) = unusable {
        return EndCause::Prep(reason);
    }
    let check = began.elapsed();
    if stopping() {
        return EndCause::Returned;
    }
    if let Err(failure) = ports
        .0
        .prepare(&|| stopping() || Instant::now() >= deadline)
    {
        return EndCause::Prep(UnavailableReason::StartFailed(failure));
    }
    let prepare = began.elapsed() - check;
    if stopping() {
        return EndCause::Returned;
    }
    let Entered { result, ready } = ports.0.enter(Startup {
        began,
        check,
        prepare,
        entered: Instant::now(),
    });
    let cause = match result {
        Ok(()) => EndCause::Returned,
        Err(_) => EndCause::EntryFailed,
    };
    if result.is_ok() && stopping() {
        return cause;
    }
    let detail = result.err().unwrap_or_else(|| "returned".to_string());
    if ready {
        error!(
            event = "reactor_ended_unexpectedly",
            cause = ?cause,
            error = %detail,
            "[reactor_thread::drive] the entry ended without being asked to stop"
        );
    } else {
        error!(
            event = "reactor_start_failed",
            reason = ?StartFailure::EntryFailed,
            error = %detail,
            "[reactor_thread::drive] the entry ended before the thread became ready"
        );
    }
    cause
}

fn record_check(report: &RuntimeReport, pretended: bool) {
    const MSG: &str = "[reactor_thread::record_check] Windows App Runtime";
    let required = REQUIRED_RUNTIME;
    match report {
        RuntimeReport::Present { found } => info!(
            event = "reactor_runtime_check",
            outcome = "present",
            found = %found,
            required = %required,
            pretended,
            "{MSG} found"
        ),
        RuntimeReport::Missing => warn!(
            event = "reactor_runtime_check",
            outcome = "missing",
            required = %required,
            pretended,
            "{MSG} not installed"
        ),
        RuntimeReport::TooOld { found } => warn!(
            event = "reactor_runtime_check",
            outcome = "too_old",
            found = %found,
            required = %required,
            pretended,
            "{MSG} too old"
        ),
        RuntimeReport::CheckFailed { detail } => warn!(
            event = "reactor_runtime_check",
            outcome = "check_failed",
            required = %required,
            error = %detail,
            pretended,
            "{MSG} could not be checked"
        ),
        RuntimeReport::Skipped => info!(
            event = "reactor_runtime_check",
            outcome = "skipped",
            required = %required,
            "{MSG} check skipped"
        ),
    }
}

fn announce_ready(events: &EventSender, startup: Startup) {
    let now = Instant::now();
    let total = now - startup.began;
    info!(
        event = "reactor_ready",
        startup_ms = total.as_millis() as u64,
        check_ms = startup.check.as_millis() as u64,
        prepare_ms = startup.prepare.as_millis() as u64,
        entry_ms = (now - startup.entered).as_millis() as u64,
        "[reactor_thread::announce_ready] the reactor thread accepts jobs"
    );
    events.send(Event::Ready { startup: total });
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Run(Job),
    Wait,
    Stop,
}

/// 次に何をするか。止める旗は線の残りより先に見る。
fn next_step(stop: bool, ready: bool, next: impl FnOnce() -> Option<Job>) -> Step {
    if stop {
        return Step::Stop;
    }
    if !ready {
        return Step::Wait;
    }
    match next() {
        Some(Job::Stop) => Step::Stop,
        Some(job) => Step::Run(job),
        None => Step::Wait,
    }
}

struct Body {
    jobs: Receiver<Job>,
    events: EventSender,
    stop: Arc<AtomicBool>,
    waker: Arc<OnceLock<Waker>>,
    icon: NotifyIconSource,
    tray: TraySource,
    menu_pictures: PictureSource,
    startup: Option<Startup>,
    ready: bool,
    exiting: bool,
    /// 入口の中で起きた、入口を戻す失敗。
    failure: Option<String>,
}

/// 土台の窓と部品。部品が窓より先に落ち、一覧の絵の読み手もそこで終わる。
struct Stage {
    menu: MenuPart,
    tooltip: TooltipPart,
    host: XamlHost,
}

thread_local! {
    static BODY: RefCell<Option<Body>> = const { RefCell::new(None) };
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
}

fn with_body<R>(f: impl FnOnce(&mut Body) -> R) -> Option<R> {
    BODY.with_borrow_mut(|body| body.as_mut().map(f))
}

struct OsPorts {
    config: FoundationConfig,
    waker: Arc<OnceLock<Waker>>,
}

impl Ports for OsPorts {
    fn check_runtime(&mut self) -> RuntimeReport {
        runtime_check::check(self.config.runtime_check)
    }

    fn prepare(&mut self, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure> {
        notify_icon::prepare(&self.config.notify_icon, give_up)
    }

    fn enter(&mut self, startup: Startup) -> Entered {
        with_body(|body| body.startup = Some(startup));
        let result = app::run(app::Entry {
            icon_path: self.config.notify_icon.ico_path.clone(),
            tooltip: self.config.notify_icon.tooltip.clone(),
            waker: Arc::clone(&self.waker),
            build_host,
            on_wake: drain,
        });
        let (ready, failure) =
            with_body(|body| (body.ready, body.failure.take())).unwrap_or_default();
        Entered {
            result: result
                .map_err(|e| e.to_string())
                .and(failure.map_or(Ok(()), Err)),
            ready,
        }
    }

    fn teardown(&mut self) {
        drop(STAGE.take());
        tray::uninstall();
        drop(BODY.take());
        notify_icon::discard(&self.config.notify_icon);
    }
}

fn stopping() -> bool {
    with_body(|body| body.stop.load(Ordering::SeqCst)).unwrap_or(true)
}

fn build_host() {
    if stopping() {
        shut_down();
        return;
    }
    if let Err(e) = build_stage(&mut OsStage) {
        with_body(|body| body.failure = Some(e));
        shut_down();
    }
}

/// 土台を起こす・畳むときに順に呼ぶ口（本番は受ける窓・アイコンの表・土台の窓と部品・上流の入口）。
trait StageSteps {
    /// 上流の受ける窓の処理を差し替える。無ければ `None`。
    fn adopt_receiver(&mut self) -> Option<HWND>;
    /// アイコンの表を据え、上流のアイコンを隠す。
    fn install_tray(&mut self, receiver: HWND);
    fn create_host(&mut self) -> Result<(), String>;
    /// 畳みに入る印を立てる。前から立っていたら true。
    fn begin_exit(&mut self) -> bool;
    /// 全部のアイコンを消し、試し直しの時計を止める。
    fn clear_icons(&mut self);
    fn drop_stage(&mut self);
    fn request_exit(&mut self);
}

/// 起こす順。受ける窓が無くても土台の窓は作る（メニューは働く）。
fn build_stage(steps: &mut impl StageSteps) -> Result<(), String> {
    if let Some(receiver) = steps.adopt_receiver() {
        steps.install_tray(receiver);
    }
    steps.create_host()
}

/// 畳む順（2 回目からは何もしない）。
fn close_stage(steps: &mut impl StageSteps) {
    if steps.begin_exit() {
        return;
    }
    steps.clear_icons();
    steps.drop_stage();
    steps.request_exit();
}

struct OsStage;

impl StageSteps for OsStage {
    fn adopt_receiver(&mut self) -> Option<HWND> {
        receiver::adopt().ok()
    }

    fn install_tray(&mut self, receiver: HWND) {
        let Some(source) = with_body(|body| body.tray.clone()) else {
            return;
        };
        let mut icons = TrayIcons::new(OsShell::new(receiver, source));
        tray::install(move |input| {
            if let Some(notice) = icons.handle(input) {
                send_notice(notice);
            }
        });
        tray::push(TrayInput::HideUpstream);
        tray::drain();
    }

    fn create_host(&mut self) -> Result<(), String> {
        let pictures =
            with_body(|body| MenuPictures::new(body.menu_pictures, Arc::clone(&body.waker)))
                .ok_or("the thread body is gone")?;
        let host = XamlHost::create(on_ready).map_err(|e| format!("XamlHost::create: {e}"))?;
        STAGE.set(Some(Stage {
            menu: MenuPart::new(report_part, pictures),
            tooltip: TooltipPart::new(report_part),
            host,
        }));
        Ok(())
    }

    fn begin_exit(&mut self) -> bool {
        with_body(|body| std::mem::replace(&mut body.exiting, true)).unwrap_or(true)
    }

    fn clear_icons(&mut self) {
        tray::push(TrayInput::Clear);
        tray::drain();
    }

    fn drop_stage(&mut self) {
        drop(STAGE.take());
    }

    fn request_exit(&mut self) {
        app::request_exit();
    }
}

fn on_ready() {
    let Some((events, startup, icon, waker)) = with_body(|body| {
        body.ready = true;
        (
            body.events.clone(),
            body.startup,
            body.icon.clone(),
            Arc::clone(&body.waker),
        )
    }) else {
        return;
    };
    if let Some(startup) = startup {
        announce_ready(&events, startup);
    }
    // Upstream reads the icon file once, when the declaration is applied.
    notify_icon::discard(&icon);
    // Jobs are drained from the dispatcher, not from inside this Loaded handler, because a
    // stop drops the host whose handler is running.
    if let Some(wake) = waker.get() {
        wake();
    }
}

fn drain() {
    if DRAINING.replace(true) {
        return;
    }
    loop {
        let step = BODY.with_borrow(|body| match body {
            Some(body) => next_step(body.stop.load(Ordering::SeqCst), body.ready, || {
                body.jobs.try_recv().ok()
            }),
            None => Step::Wait,
        });
        match step {
            Step::Run(job) => run_job(job),
            Step::Wait => {
                STAGE.with_borrow(|stage| {
                    if let Some(stage) = stage {
                        stage.menu.deliver_pictures();
                    }
                });
                break;
            }
            Step::Stop => {
                shut_down();
                break;
            }
        }
    }
    DRAINING.set(false);
}

fn run_job(job: Job) {
    let input = match job {
        Job::SetIcon { id, icon } => TrayInput::Set { id, icon },
        Job::RemoveIcon { id } => TrayInput::Remove { id },
        Job::ClearIcons => TrayInput::Clear,
        Job::ReleaseForeground => {
            menu::release_foreground();
            return;
        }
        Job::ShowTextWindow(id, window) => {
            // Before the release that follows a menu action: the activation needs this thread in front.
            // A refused description shows nothing, so the held foreground stays for that release.
            if window::showable(&window) {
                menu::yield_foreground_to_window();
            }
            app::show_text_window(id, window);
            return;
        }
        Job::ShowSettingsWindow(window, page) => {
            if window::has_pages(&window) {
                menu::yield_foreground_to_window();
            }
            app::show_settings_window(window, page);
            return;
        }
        Job::RefreshSettingsWindow(window) => {
            app::refresh_settings_window(window);
            return;
        }
        Job::Open { .. } | Job::Close { .. } | Job::Stop => {
            STAGE.with_borrow(|stage| run_part_job(job, stage.as_ref()));
            return;
        }
    };
    tray::push(input);
    tray::drain();
}

/// 部品の仕事が呼ぶ口（本番は `Stage`）。
trait PartSteps {
    fn menu_is_open(&self) -> bool;
    fn open_menu(&self, ticket: Ticket, at: ScreenPoint, menu: &MenuDescription);
    fn close_menu(&self, ticket: Ticket);
    fn open_tooltip(&self, ticket: Ticket, at: ScreenPoint, tip: &TooltipDescription);
    fn close_tooltip(&self, ticket: Ticket);
    fn retire_tooltip(&self);
}

impl PartSteps for Stage {
    fn menu_is_open(&self) -> bool {
        menu::is_open()
    }

    fn open_menu(&self, ticket: Ticket, at: ScreenPoint, menu: &MenuDescription) {
        self.menu.open(&self.host, ticket, at, menu);
    }

    fn close_menu(&self, ticket: Ticket) {
        self.menu.close(ticket);
    }

    fn open_tooltip(&self, ticket: Ticket, at: ScreenPoint, tip: &TooltipDescription) {
        self.tooltip.open(&self.host, ticket, at, tip);
    }

    fn close_tooltip(&self, ticket: Ticket) {
        self.tooltip.close(ticket);
    }

    fn retire_tooltip(&self) {
        self.tooltip.retire();
    }
}

fn run_part_job(job: Job, stage: Option<&impl PartSteps>) {
    match (job, stage) {
        (Job::Open { ticket, at, part }, stage) => match (part, stage) {
            (PartDescription::Menu(menu), Some(stage)) => {
                stage.retire_tooltip();
                stage.open_menu(ticket, at, &menu);
            }
            // The tooltip would move the host window, which the open menu is placed against.
            (PartDescription::Tooltip(_), Some(stage)) if stage.menu_is_open() => {
                fail_open(ticket, "a menu is open")
            }
            (PartDescription::Tooltip(tip), Some(stage)) => stage.open_tooltip(ticket, at, &tip),
            (_, None) => fail_open(ticket, "the host window is gone"),
        },
        (Job::Close { ticket }, Some(stage)) => {
            stage.close_menu(ticket);
            stage.close_tooltip(ticket);
        }
        _ => {}
    }
}

fn fail_open(ticket: Ticket, detail: &str) {
    error!(
        event = "reactor_job_failed",
        ticket,
        job = "open",
        detail = %detail,
        "[reactor_thread::run_job] part job failed"
    );
    let detail = detail.to_string();
    report_part(ticket, PartEnd::Failed { detail });
}

/// 右クリックの知らせは、前面を取る権利の在るうちに前面を控えて取ってから送る。
fn send_notice(notice: Notice) {
    if let Notice::IconMenu { .. } = notice
        && let Some(host) = STAGE.with_borrow(|stage| stage.as_ref().map(|s| s.host.hwnd()))
    {
        menu::hold_foreground(host);
    }
    with_body(|body| body.events.send(Event::Notice(notice)));
}

fn report_opened(ticket: Ticket) {
    with_body(|body| body.events.send(Event::PartOpened { ticket }));
}

fn report_pointed(ticket: Ticket, pointed: Option<PointedRow>) {
    with_body(|body| body.events.send(Event::PartPointed { ticket, pointed }));
}

fn report_part(ticket: Ticket, end: PartEnd) {
    BODY.with_borrow(|body| {
        if let Some(body) = body {
            body.events.send(Event::PartOutcome { ticket, end });
        }
    });
}

/// アイコン・部品・土台の窓を畳み、上流の入口に戻るよう頼む（2 回目からは何もしない）。
fn shut_down() {
    close_stage(&mut OsStage);
}

#[cfg(test)]
#[path = "reactor_thread_tests.rs"]
mod tests;
