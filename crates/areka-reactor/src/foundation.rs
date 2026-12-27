//! 主スレッドの側の土台の取っ手。

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use areka_actor::{ActorHandle, spawn_actor};
use tracing::{debug, error, info};

use crate::api::{
    FoundationConfig, FoundationState, IconId, Notice, Outcome, PageRequest, PartDescription,
    PointedRow, ScreenPoint, SettingsWindowDescription, StartFailure, TextWindowDescription,
    TextWindowId, TrayIcon, UnavailableReason,
};
use crate::bridge::{EndCause, Event, Job, Ticket};
use crate::ledger::{Admission, Ledger, Resolved};
use crate::reactor_thread::{self, BodyLink, EventSender, Waker};

static STARTED: AtomicBool = AtomicBool::new(false);

/// 受け口の中身。
#[derive(Default)]
struct Received {
    opened: bool,
    pointed: Option<PointedRow>,
    outcome: Option<Outcome>,
}

type Slot = Mutex<Received>;

/// 主スレッドの側の土台の取っ手（主スレッドだけが持つ）。
pub struct Foundation {
    ledger: Ledger,
    jobs: Sender<Job>,
    events: Receiver<Event>,
    thread: Option<ActorHandle>,
    ended: bool,
    stop_flag: Arc<AtomicBool>,
    waker: Arc<OnceLock<Waker>>,
    slots: HashMap<Ticket, Weak<Slot>>,
    notices: Vec<Notice>,
    _main_thread_only: PhantomData<*const ()>,
}

/// 結果の受け口。落とすと「受け取りをやめた」になる。
pub struct PendingOutcome {
    ticket: Ticket,
    slot: Arc<Slot>,
}

/// 止めた答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReport {
    /// スレッドは既に終わっている。
    NothingToStop,
    Stopped {
        waited: Duration,
    },
    /// 上限までに終わらなかった（`limit` が 0 なら待つ予算が残っていなかった）。
    TimedOut {
        waited: Duration,
        limit: Duration,
    },
}

/// どの出口（巻き戻りを含む）でも `Ended` をちょうど 1 回送る。
struct EndGuard {
    events: EventSender,
    cause: Option<EndCause>,
}

impl Drop for EndGuard {
    fn drop(&mut self) {
        let cause = self.cause.take().unwrap_or_else(|| {
            error!(
                event = "reactor_ended_unexpectedly",
                cause = ?EndCause::Unwound,
                "[EndGuard] reactor thread unwound"
            );
            EndCause::Unwound
        });
        self.events.send(Event::Ended(cause));
    }
}

impl Foundation {
    /// reactor のスレッドを起こす。戻りを待たない。
    pub fn start(config: FoundationConfig) -> Foundation {
        if STARTED.swap(true, Ordering::SeqCst) {
            let reason = StartFailure::AlreadyStarted;
            error!(
                event = "reactor_start_failed",
                reason = ?reason,
                "[Foundation::start] the reactor thread is started only once per process"
            );
            return Foundation::refused(UnavailableReason::StartFailed(reason));
        }
        let start_limit = config.start_limit;
        Foundation::start_with(start_limit, move |link| reactor_thread::run(config, link))
    }

    pub(crate) fn start_with(
        start_limit: Duration,
        body: impl FnOnce(BodyLink) -> EndCause + Send + 'static,
    ) -> Foundation {
        let (event_tx, events) = mpsc::channel();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let waker = Arc::new(OnceLock::new());
        let link_stop = Arc::clone(&stop_flag);
        let link_waker = Arc::clone(&waker);
        let (jobs, thread) = spawn_actor("reactor", move |jobs| {
            let events = EventSender(event_tx);
            let mut guard = EndGuard {
                events: events.clone(),
                cause: None,
            };
            guard.cause = Some(body(BodyLink {
                jobs,
                events,
                stop: link_stop,
                waker: link_waker,
            }));
        });
        Foundation {
            ledger: Ledger::new(Instant::now() + start_limit),
            jobs,
            events,
            thread: Some(thread),
            ended: false,
            stop_flag,
            waker,
            slots: HashMap::new(),
            notices: Vec::new(),
            _main_thread_only: PhantomData,
        }
    }

    fn refused(reason: UnavailableReason) -> Foundation {
        let (jobs, _) = mpsc::channel();
        let (_, events) = mpsc::channel();
        let mut ledger = Ledger::new(Instant::now());
        ledger.on_event(Event::Ended(EndCause::Prep(reason)));
        Foundation {
            ledger,
            jobs,
            events,
            thread: None,
            ended: true,
            stop_flag: Arc::new(AtomicBool::new(true)),
            waker: Arc::new(OnceLock::new()),
            slots: HashMap::new(),
            notices: Vec::new(),
            _main_thread_only: PhantomData,
        }
    }

    /// 土台の状態。
    pub fn state(&self) -> FoundationState {
        self.ledger.state()
    }

    /// 部品を開く仕事を送り、結果の受け口を返す。
    pub fn open(&mut self, at: ScreenPoint, part: PartDescription) -> PendingOutcome {
        match self.ledger.open() {
            Admission::Send(ticket) => {
                let slot = Arc::new(Slot::default());
                self.slots.insert(ticket, Arc::downgrade(&slot));
                self.send(Job::Open { ticket, at, part });
                PendingOutcome { ticket, slot }
            }
            Admission::Answered(ticket, outcome) => PendingOutcome {
                ticket,
                slot: Arc::new(Mutex::new(Received {
                    outcome: Some(outcome),
                    ..Received::default()
                })),
            },
        }
    }

    /// 開いている部品を閉じる仕事を送る（済んだ受け口には何もしない）。
    pub fn close(&mut self, part: &PendingOutcome) {
        if self.slots.contains_key(&part.ticket) {
            self.send(Job::Close {
                ticket: part.ticket,
            });
        }
    }

    /// 在れば中身を替え、無ければ足す。
    pub fn set_icon(&mut self, id: IconId, icon: TrayIcon) {
        self.send_if_open(Job::SetIcon { id, icon });
    }

    /// アイコンを 1 つ消す。
    pub fn remove_icon(&mut self, id: IconId) {
        self.send_if_open(Job::RemoveIcon { id });
    }

    /// 全部を消す。
    pub fn clear_icons(&mut self) {
        self.send_if_open(Job::ClearIcons);
    }

    /// アイコンの右クリックで取った前面を、メニューを開かずに戻す。メニューで選んだ項目の動作の後にも呼ぶ。
    /// 動作が先に `show_text_window` を送っていれば、前面は文章の窓に渡り、何も戻さない。
    pub fn release_foreground(&mut self) {
        self.send_if_open(Job::ReleaseForeground);
    }

    /// 鍵の文章の窓を開く。開いていれば中身を記述に合わせ、最小化から戻して前へ出す。
    /// 結果は返さない。起動中は溜め、使えない・止まったときは送らない。
    pub fn show_text_window(&mut self, id: TextWindowId, window: TextWindowDescription) {
        self.send_if_open(Job::ShowTextWindow(id, Box::new(window)));
    }

    /// 設定の窓を開くか、開いていれば中身を記述に合わせて最小化から戻し前へ出す。
    /// 起動中は溜め、使えない・止まったときは送らない。結果は返さない。
    pub fn show_settings_window(&mut self, window: SettingsWindowDescription, page: PageRequest) {
        self.send_if_open(Job::ShowSettingsWindow(Box::new(window), page));
    }

    /// 窓を前へ出さずに中身だけを記述に合わせる。閉じているときは次に開く宣言だけが替わる。
    pub fn refresh_settings_window(&mut self, window: SettingsWindowDescription) {
        self.send_if_open(Job::RefreshSettingsWindow(Box::new(window)));
    }

    /// `pump` が受け取った知らせを、届いた順に取り出す。
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// 届いた知らせを帳簿に通し、結果を受け口へ置く。起動の上限も `now` で見る。
    pub fn pump(&mut self, now: Instant) {
        let was_usable = self.ledger.state() == FoundationState::Usable;
        while let Ok(event) = self.events.try_recv() {
            if let Event::Notice(notice) = event {
                self.notices.push(notice);
                continue;
            }
            if let Event::PartOpened { ticket } = event {
                if let Some(slot) = self.slots.get(&ticket).and_then(Weak::upgrade) {
                    lock(&slot).opened = true;
                }
                continue;
            }
            if let Event::PartPointed { ticket, pointed } = event {
                if let Some(slot) = self.slots.get(&ticket).and_then(Weak::upgrade) {
                    lock(&slot).pointed = pointed;
                }
                continue;
            }
            self.ended |= matches!(event, Event::Ended(_));
            let resolved = self.ledger.on_event(event);
            self.place(resolved);
        }
        if !was_usable && self.ledger.state() == FoundationState::Usable {
            // Jobs sent while starting were not woken for; the thread may have drained before them.
            self.wake();
        }
        let before = self.ledger.state();
        let resolved = self.ledger.on_time(now);
        self.place(resolved);
        if self.ledger.state() != before {
            error!(
                event = "reactor_start_failed",
                reason = ?StartFailure::TimedOut,
                "[Foundation::pump] the reactor thread did not become ready within the start limit"
            );
            self.ask_to_stop();
        }
    }

    /// 止める。`wait_limit` まで reactor のスレッドの終わりを待つ。何度呼んでもよい。
    pub fn stop(&mut self, wait_limit: Duration) -> StopReport {
        let began = Instant::now();
        let resolved = self.ledger.request_stop();
        self.place(resolved);
        let Some(thread) = self.thread.take() else {
            return StopReport::NothingToStop;
        };
        if self.ended || thread.is_finished() {
            release(thread);
            return StopReport::NothingToStop;
        }
        self.ask_to_stop();
        let timed_out = || StopReport::TimedOut {
            waited: began.elapsed(),
            limit: wait_limit,
        };
        while !self.ended {
            match self
                .events
                .recv_timeout(wait_limit.saturating_sub(began.elapsed()))
            {
                Ok(Event::Notice(notice)) => debug!(
                    event = "reactor_notice_discarded",
                    notice = ?notice,
                    "[Foundation::stop] a notice arrived while stopping"
                ),
                Ok(event) => self.ended = matches!(event, Event::Ended(_)),
                Err(RecvTimeoutError::Disconnected) => self.ended = true,
                Err(RecvTimeoutError::Timeout) => return timed_out(),
            }
        }
        // Ended is sent from the guard just before the thread exits; wait out that last step.
        while !thread.is_finished() {
            if began.elapsed() >= wait_limit {
                return timed_out();
            }
            thread::sleep(Duration::from_millis(1));
        }
        release(thread);
        StopReport::Stopped {
            waited: began.elapsed(),
        }
    }

    fn send(&self, job: Job) {
        // A closed line means the thread already ended; its Ended answers this job on the next pump.
        let _ = self.jobs.send(job);
        if self.ledger.state() == FoundationState::Usable {
            self.wake();
        }
    }

    fn send_if_open(&self, job: Job) {
        if matches!(
            self.ledger.state(),
            FoundationState::Starting | FoundationState::Usable
        ) {
            self.send(job);
        }
    }

    fn ask_to_stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let _ = self.jobs.send(Job::Stop);
        self.wake();
    }

    fn wake(&self) {
        if let Some(wake) = self.waker.get() {
            wake();
        }
    }

    fn place(&mut self, resolved: Vec<Resolved>) {
        for Resolved { ticket, outcome } in resolved {
            match self.slots.remove(&ticket).and_then(|slot| slot.upgrade()) {
                Some(slot) => lock(&slot).outcome = Some(outcome),
                None => info!(
                    event = "reactor_outcome_discarded",
                    ticket,
                    outcome = ?outcome,
                    "[Foundation] the caller stopped waiting for this outcome"
                ),
            }
        }
    }
}

fn release(thread: ActorHandle) {
    if thread.is_finished() {
        // join itself records a panic of the body.
        let _ = thread.join();
    }
}

fn lock(slot: &Slot) -> std::sync::MutexGuard<'_, Received> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PendingOutcome {
    /// 結果が届いていれば 1 回だけ返す。
    pub fn take(&mut self) -> Option<Outcome> {
        lock(&self.slot).outcome.take()
    }

    /// 部品が画面に開いたことが伝わったか（結果を取った後も残る）。
    pub fn opened(&self) -> bool {
        lock(&self.slot).opened
    }

    /// 最後に伝わった、メニューで指している項目（結果が届いた後も残る）。
    pub fn pointed(&self) -> Option<PointedRow> {
        lock(&self.slot).pointed.clone()
    }
}

#[cfg(test)]
#[path = "foundation_tests.rs"]
mod tests;
