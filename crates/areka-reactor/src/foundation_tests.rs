use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::api::{
    CopyButton, HiddenWindow, IconId, IconPixels, ItemId, MenuDescription, MenuEntry,
    MenuItemDescription, MenuLabel, Notice, NotifyIconSource, PageRequest, PictureSource,
    PointedRow, PopupBounds, RuntimeCheck, ScreenRect, SettingsNotice, SettingsPageId,
    SettingsWindowDescription, StartFailure, TabBody, TextTab, TextWindowDescription, TextWindowId,
    TrayIcon, TraySource, UnavailableReason,
};
use crate::bridge::{Event, Job, PartEnd};

const WAIT: Duration = Duration::from_secs(5);
const AT: ScreenPoint = ScreenPoint { x: 10, y: 20 };

fn menu(id: u32) -> PartDescription {
    PartDescription::Menu(MenuDescription {
        entries: vec![MenuEntry::Item(MenuItemDescription {
            icon: None,
            id: ItemId(id),
            label: MenuLabel {
                text: format!("item {id}"),
                access_key: None,
            },
            enabled: true,
            checked: false,
        })],
        bounds: PopupBounds::WorkArea,
    })
}

fn first_id(m: &MenuDescription) -> ItemId {
    match &m.entries[0] {
        MenuEntry::Item(item) => item.id,
        other => panic!("expected Item, got {other:?}"),
    }
}

fn ready() -> Event {
    Event::Ready {
        startup: Duration::from_millis(1),
    }
}

fn pump_until(foundation: &mut Foundation, done: impl Fn(&Foundation) -> bool) {
    let give_up = Instant::now() + WAIT;
    while !done(foundation) {
        assert!(
            Instant::now() < give_up,
            "state stayed {:?}",
            foundation.state()
        );
        foundation.pump(Instant::now());
        thread::sleep(Duration::from_millis(1));
    }
}

fn usable(foundation: &mut Foundation) {
    pump_until(foundation, |f| f.state() == FoundationState::Usable);
}

fn with_event<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

fn absent_config() -> FoundationConfig {
    FoundationConfig {
        notify_icon: NotifyIconSource {
            ico_bytes: &[],
            ico_path: PathBuf::from("never-written.ico"),
            tooltip: "areka".to_string(),
        },
        tray: TraySource {
            standard_icon: 2,
            decode: refuse,
        },
        menu_pictures: PictureSource {
            resolve: |dir, file| Ok(dir.join(file)),
            decode: refuse,
        },
        runtime_check: RuntimeCheck::PretendAbsent,
        start_limit: WAIT,
    }
}

fn refuse(_: &std::path::Path) -> Result<IconPixels, String> {
    Err("refused".to_string())
}

fn icon(tip: &str) -> TrayIcon {
    TrayIcon {
        tip: tip.to_string(),
        label: tip.to_string(),
        image: None,
    }
}

fn text_window(title: &str) -> TextWindowDescription {
    TextWindowDescription {
        title: title.to_string(),
        tabs: vec![
            TextTab {
                heading: "one".to_string(),
                body: TabBody::Plain("header".to_string()),
                status: None,
                copy: Some(CopyButton {
                    label: "copy".to_string(),
                    text: "line".to_string(),
                    done: "done".to_string(),
                    failed: "failed".to_string(),
                }),
            },
            TextTab {
                heading: "two".to_string(),
                body: TabBody::Plain("body".to_string()),
                status: None,
                copy: None,
            },
        ],
    }
}

fn settings_window(title: &str) -> SettingsWindowDescription {
    SettingsWindowDescription {
        title: title.to_string(),
        pages: Vec::new(),
        banner: None,
    }
}

fn send_every_unanswered_job(f: &mut Foundation) {
    f.set_icon(IconId(1), icon("a"));
    f.remove_icon(IconId(1));
    f.clear_icons();
    f.release_foreground();
    f.show_text_window(TextWindowId(7), text_window("t"));
    f.show_settings_window(settings_window("s"), PageRequest::Select(SettingsPageId(2)));
    f.refresh_settings_window(settings_window("r"));
}

/// 届いた仕事を全部写し、線が切れるまで終わらない本体。
fn recording_body() -> (
    impl FnOnce(BodyLink) -> EndCause + Send + 'static,
    mpsc::Receiver<Job>,
) {
    let (seen_tx, seen_rx) = mpsc::channel::<Job>();
    let body = move |link: BodyLink| {
        link.events.send(ready());
        for job in link.jobs.iter() {
            let _ = seen_tx.send(job);
        }
        EndCause::Returned
    };
    (body, seen_rx)
}

fn all_seen(f: Foundation, seen: mpsc::Receiver<Job>) -> Vec<Job> {
    drop(f);
    let mut jobs = Vec::new();
    while let Ok(job) = seen.recv_timeout(WAIT) {
        jobs.push(job);
    }
    jobs
}

#[test]
fn jobs_reach_the_body_in_the_order_sent_and_each_outcome_arrives_once() {
    let (seen_tx, seen_rx) = mpsc::channel::<Job>();
    let wakes = Arc::new(AtomicUsize::new(0));
    let wake_count = Arc::clone(&wakes);
    let mut f = Foundation::start_with(WAIT, move |link| {
        let _ = link.waker.set(Box::new(move || {
            wake_count.fetch_add(1, Ordering::SeqCst);
        }));
        link.events.send(ready());
        for job in link.jobs.iter() {
            let _ = seen_tx.send(job.clone());
            match job {
                Job::Open {
                    ticket,
                    part: PartDescription::Menu(m),
                    ..
                } => link.events.send(Event::PartOutcome {
                    ticket,
                    end: PartEnd::Selected(first_id(&m)),
                }),
                Job::Stop => break,
                _ => {}
            }
        }
        EndCause::Returned
    });

    let mut pending: Vec<PendingOutcome> = (0..3).map(|i| f.open(AT, menu(i))).collect();
    assert_eq!(wakes.load(Ordering::SeqCst), 0, "no wake while starting");
    usable(&mut f);
    assert_eq!(
        wakes.load(Ordering::SeqCst),
        1,
        "becoming usable wakes the thread for the jobs sent while starting"
    );
    pending.extend((3..5).map(|i| f.open(AT, menu(i))));
    assert_eq!(
        wakes.load(Ordering::SeqCst),
        3,
        "one wake per job once usable"
    );

    let ids: Vec<u32> = (0..5)
        .map(|_| match seen_rx.recv_timeout(WAIT).unwrap() {
            Job::Open {
                part: PartDescription::Menu(m),
                ..
            } => first_id(&m).0,
            other => panic!("expected Open, got {other:?}"),
        })
        .collect();
    assert_eq!(ids, [0, 1, 2, 3, 4]);

    let mut outcomes: Vec<Option<Outcome>> = vec![None; 5];
    let give_up = Instant::now() + WAIT;
    while outcomes.iter().any(Option::is_none) {
        assert!(Instant::now() < give_up, "outcomes: {outcomes:?}");
        f.pump(Instant::now());
        for (slot, p) in outcomes.iter_mut().zip(&mut pending) {
            if slot.is_none() {
                *slot = p.take();
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
    let expected: Vec<Option<Outcome>> =
        (0..5).map(|i| Some(Outcome::Selected(ItemId(i)))).collect();
    assert_eq!(outcomes, expected);
    assert!(pending.iter_mut().all(|p| p.take().is_none()));

    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
    assert_eq!(f.state(), FoundationState::Stopped);
    let again = Instant::now();
    assert_eq!(f.stop(WAIT), StopReport::NothingToStop);
    assert!(again.elapsed() < WAIT, "上限まで待たない");
}

#[test]
fn close_is_sent_only_while_the_outcome_is_pending() {
    let (seen_tx, seen_rx) = mpsc::channel::<Job>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        link.events.send(ready());
        for job in link.jobs.iter() {
            let _ = seen_tx.send(job.clone());
            match job {
                Job::Close { ticket } => link.events.send(Event::PartOutcome {
                    ticket,
                    end: PartEnd::Dismissed,
                }),
                Job::Stop => break,
                _ => {}
            }
        }
        EndCause::Returned
    });
    usable(&mut f);
    let mut p = f.open(AT, menu(1));
    f.close(&p);
    let give_up = Instant::now() + WAIT;
    let outcome = loop {
        assert!(Instant::now() < give_up);
        f.pump(Instant::now());
        if let Some(outcome) = p.take() {
            break outcome;
        }
        thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(outcome, Outcome::Dismissed);
    f.close(&p);
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));

    let seen: Vec<Job> = seen_rx.try_iter().collect();
    assert!(
        matches!(seen[..], [Job::Open { .. }, Job::Close { .. }, Job::Stop]),
        "{seen:?}"
    );
}

#[test]
fn an_outcome_for_a_dropped_receiver_is_discarded_with_one_info() {
    let (sent_tx, sent_rx) = mpsc::channel::<()>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        link.events.send(ready());
        for job in link.jobs.iter() {
            match job {
                Job::Open { ticket, .. } => {
                    link.events.send(Event::PartOutcome {
                        ticket,
                        end: PartEnd::Dismissed,
                    });
                    let _ = sent_tx.send(());
                }
                Job::Stop => break,
                _ => {}
            }
        }
        EndCause::Returned
    });
    usable(&mut f);
    drop(f.open(AT, menu(7)));
    sent_rx.recv_timeout(WAIT).unwrap();

    let ((), events) = capture(|| f.pump(Instant::now()));
    let discarded = with_event(&events, "reactor_outcome_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert_eq!(discarded[0].level, Level::INFO);
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}

#[test]
fn a_body_that_unwinds_without_ending_still_ends_once() {
    let ((state, outcome, mut f), events) = capture(|| {
        let mut f = Foundation::start_with(WAIT, |link| {
            link.events.send(ready());
            let _ = link.jobs.recv();
            panic!("fake body unwinds");
        });
        usable(&mut f);
        let mut p = f.open(AT, menu(1));
        pump_until(&mut f, |f| f.state() != FoundationState::Usable);
        (f.state(), p.take(), f)
    });
    assert_eq!(
        state,
        FoundationState::Unavailable(UnavailableReason::EndedWhileRunning)
    );
    assert!(
        matches!(outcome, Some(Outcome::Failed { .. })),
        "{outcome:?}"
    );
    let ended = with_event(&events, "reactor_ended_unexpectedly");
    assert_eq!(ended.len(), 1, "{events:?}");
    assert_eq!(ended[0].level, Level::ERROR);
    assert_eq!(f.stop(WAIT), StopReport::NothingToStop);
}

#[test]
fn a_body_that_ignores_the_stop_flag_is_given_up_at_the_limit() {
    const LIMIT: Duration = Duration::from_millis(200);
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        link.events.send(ready());
        let _ = release_rx.recv();
        EndCause::Returned
    });
    usable(&mut f);

    let began = Instant::now();
    let report = f.stop(LIMIT);
    let elapsed = began.elapsed();
    match report {
        StopReport::TimedOut { waited, limit } => {
            assert_eq!(limit, LIMIT);
            assert!(waited >= LIMIT, "{waited:?}");
        }
        other => panic!("expected TimedOut, got {other:?}"),
    }
    assert!(elapsed < LIMIT * 2, "{elapsed:?}");
    assert_eq!(f.state(), FoundationState::Stopped);

    let again = Instant::now();
    assert_eq!(f.stop(LIMIT), StopReport::NothingToStop);
    assert!(again.elapsed() < LIMIT, "the second stop does not wait");
    release_tx.send(()).unwrap();
}

#[test]
fn stopping_a_thread_that_already_ended_has_nothing_to_stop() {
    let mut f = Foundation::start_with(WAIT, |_| EndCause::Prep(UnavailableReason::RuntimeMissing));
    pump_until(&mut f, |f| f.state() != FoundationState::Starting);
    let missing = UnavailableReason::RuntimeMissing;
    assert_eq!(f.state(), FoundationState::Unavailable(missing.clone()));
    assert_eq!(
        f.open(AT, menu(1)).take(),
        Some(Outcome::Unavailable(missing))
    );
    let began = Instant::now();
    assert_eq!(f.stop(WAIT), StopReport::NothingToStop);
    assert!(began.elapsed() < WAIT, "上限まで待たない");
    assert_eq!(f.state(), FoundationState::Stopped);
}

#[test]
fn the_start_limit_makes_it_unavailable_and_asks_the_thread_to_stop() {
    let (seen_tx, seen_rx) = mpsc::channel::<(Job, bool)>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        for job in link.jobs.iter() {
            let stop = link.stop.load(Ordering::SeqCst);
            let _ = seen_tx.send((job.clone(), stop));
            if job == Job::Stop {
                break;
            }
        }
        EndCause::Returned
    });
    let mut p = f.open(AT, menu(1));
    f.pump(Instant::now());
    assert_eq!(f.state(), FoundationState::Starting);

    let ((), events) = capture(|| f.pump(Instant::now() + WAIT));
    let timed_out = UnavailableReason::StartFailed(StartFailure::TimedOut);
    assert_eq!(f.state(), FoundationState::Unavailable(timed_out.clone()));
    assert_eq!(p.take(), Some(Outcome::Unavailable(timed_out)));
    let failed = with_event(&events, "reactor_start_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, Level::ERROR);

    assert!(matches!(
        seen_rx.recv_timeout(WAIT).unwrap(),
        (Job::Open { .. }, _)
    ));
    assert_eq!(seen_rx.recv_timeout(WAIT).unwrap(), (Job::Stop, true));
    assert!(!matches!(f.stop(WAIT), StopReport::TimedOut { .. }));
}

#[test]
fn the_production_start_runs_once_per_process() {
    let mut first = Foundation::start(absent_config());
    let (mut second, events) = capture(|| Foundation::start(absent_config()));

    let refused = UnavailableReason::StartFailed(StartFailure::AlreadyStarted);
    assert_eq!(
        second.state(),
        FoundationState::Unavailable(refused.clone())
    );
    let failed = with_event(&events, "reactor_start_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(
        second.open(AT, menu(1)).take(),
        Some(Outcome::Unavailable(refused))
    );
    assert_eq!(second.stop(WAIT), StopReport::NothingToStop);

    pump_until(&mut first, |f| f.state() != FoundationState::Starting);
    assert_eq!(
        first.state(),
        FoundationState::Unavailable(UnavailableReason::RuntimeMissing)
    );
    assert_eq!(first.stop(WAIT), StopReport::NothingToStop);
}

#[test]
fn unanswered_jobs_sent_while_starting_arrive_in_the_order_sent_once_usable() {
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (seen_tx, seen_rx) = mpsc::channel::<Job>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        let _ = go_rx.recv();
        link.events.send(ready());
        for job in link.jobs.iter() {
            let _ = seen_tx.send(job.clone());
            if job == Job::Stop {
                break;
            }
        }
        EndCause::Returned
    });
    send_every_unanswered_job(&mut f);
    f.pump(Instant::now());
    assert_eq!(f.state(), FoundationState::Starting);
    go_tx.send(()).unwrap();
    usable(&mut f);
    f.set_icon(IconId(2), icon("b"));
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));

    let seen: Vec<Job> = seen_rx.try_iter().collect();
    assert_eq!(
        seen,
        [
            Job::SetIcon {
                id: IconId(1),
                icon: icon("a")
            },
            Job::RemoveIcon { id: IconId(1) },
            Job::ClearIcons,
            Job::ReleaseForeground,
            Job::ShowTextWindow(TextWindowId(7), Box::new(text_window("t"))),
            Job::ShowSettingsWindow(
                Box::new(settings_window("s")),
                PageRequest::Select(SettingsPageId(2))
            ),
            Job::RefreshSettingsWindow(Box::new(settings_window("r"))),
            Job::SetIcon {
                id: IconId(2),
                icon: icon("b")
            },
            Job::Stop,
        ]
    );
}

#[test]
fn unanswered_jobs_to_an_unavailable_foundation_do_nothing() {
    let (body, seen) = recording_body();
    let mut f = Foundation::start_with(WAIT, |link| {
        let _ = link.jobs.recv();
        body(link)
    });
    capture(|| f.pump(Instant::now() + WAIT));
    assert!(matches!(f.state(), FoundationState::Unavailable(_)));
    send_every_unanswered_job(&mut f);
    assert!(f.take_notices().is_empty());
    assert_eq!(all_seen(f, seen), []);
}

#[test]
fn unanswered_jobs_to_a_stopped_foundation_do_nothing() {
    let (body, seen) = recording_body();
    let mut f = Foundation::start_with(WAIT, body);
    usable(&mut f);
    assert!(matches!(
        f.stop(Duration::from_millis(50)),
        StopReport::TimedOut { .. }
    ));
    assert_eq!(f.state(), FoundationState::Stopped);
    send_every_unanswered_job(&mut f);
    assert!(f.take_notices().is_empty());
    assert_eq!(all_seen(f, seen), [Job::Stop]);
}

#[test]
fn notices_are_taken_once_in_arrival_order_after_a_pump_and_resolve_no_part() {
    let notices = [
        Notice::IconActivated { id: IconId(3) },
        Notice::IconMenu {
            id: IconId(4),
            at: AT,
        },
        Notice::CloseRequested {
            window: HiddenWindow::Host,
        },
        Notice::Settings(SettingsNotice::Opened),
        Notice::Settings(SettingsNotice::PageSelected(SettingsPageId(2))),
        Notice::Settings(SettingsNotice::Closed),
    ];
    let sent = notices.clone();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let mut f = Foundation::start_with(WAIT, move |link| {
        link.events.send(ready());
        let _ = go_rx.recv();
        for notice in sent {
            link.events.send(Event::Notice(notice));
        }
        let _ = done_tx.send(());
        for job in link.jobs.iter() {
            if job == Job::Stop {
                break;
            }
        }
        EndCause::Returned
    });
    usable(&mut f);
    let mut pending = f.open(AT, menu(1));
    go_tx.send(()).unwrap();
    done_rx.recv_timeout(WAIT).unwrap();

    assert!(f.take_notices().is_empty(), "notices gather only in pump");
    f.pump(Instant::now());
    assert_eq!(f.take_notices(), notices);
    assert!(f.take_notices().is_empty());
    assert_eq!(pending.take(), None);
    assert_eq!(f.state(), FoundationState::Usable);
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}

#[test]
fn a_notice_arriving_while_stopping_is_discarded_with_a_debug() {
    let mut f = Foundation::start_with(WAIT, |link| {
        link.events.send(ready());
        for job in link.jobs.iter() {
            if job == Job::Stop {
                break;
            }
        }
        link.events
            .send(Event::Notice(Notice::IconActivated { id: IconId(5) }));
        EndCause::Returned
    });
    usable(&mut f);
    let (report, events) = capture(|| f.stop(WAIT));
    assert!(matches!(report, StopReport::Stopped { .. }));
    let discarded = with_event(&events, "reactor_notice_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert_eq!(discarded[0].level, Level::DEBUG);
    f.pump(Instant::now());
    assert!(f.take_notices().is_empty());
}

/// 知らせの送り口をテストへ渡し、止めを頼まれるまで何も答えない本体で起こす。
fn started_with_events() -> (Foundation, EventSender) {
    let (events_tx, events_rx) = mpsc::channel();
    let mut f = Foundation::start_with(WAIT, move |link| {
        link.events.send(ready());
        let _ = events_tx.send(link.events.clone());
        for job in link.jobs.iter() {
            if job == Job::Stop {
                break;
            }
        }
        EndCause::Returned
    });
    usable(&mut f);
    (f, events_rx.recv_timeout(WAIT).unwrap())
}

#[test]
fn an_opening_is_seen_only_by_its_own_receiver() {
    let (mut f, events) = started_with_events();
    let mut first = f.open(AT, menu(1));
    let mut second = f.open(AT, menu(2));
    assert!(!first.opened());

    events.send(Event::PartOpened {
        ticket: first.ticket,
    });
    f.pump(Instant::now());

    assert!(first.opened());
    assert!(!second.opened());
    assert_eq!((first.take(), second.take()), (None, None));
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}

#[test]
fn an_opening_leaves_the_single_outcome_as_it_was() {
    let (mut f, events) = started_with_events();
    let mut opened_first = f.open(AT, menu(1));
    let mut ended_first = f.open(AT, menu(2));
    let opening = |p: &PendingOutcome| Event::PartOpened { ticket: p.ticket };
    let outcome = |p: &PendingOutcome| Event::PartOutcome {
        ticket: p.ticket,
        end: PartEnd::Dismissed,
    };

    events.send(opening(&opened_first));
    events.send(outcome(&opened_first));
    events.send(outcome(&ended_first));
    events.send(opening(&ended_first));
    f.pump(Instant::now());

    for p in [&mut opened_first, &mut ended_first] {
        assert_eq!(p.take(), Some(Outcome::Dismissed));
        assert_eq!(p.take(), None);
    }
    assert!(opened_first.opened(), "stays readable after the take");
    assert!(
        !ended_first.opened(),
        "an opening after the outcome is ignored"
    );
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}

fn pointed_row(id: u32) -> PointedRow {
    let rect = |left| ScreenRect {
        left,
        top: 20,
        right: left + 100,
        bottom: 50,
    };
    PointedRow {
        id: ItemId(id),
        row: rect(-30),
        stages: vec![rect(-40), rect(60)],
    }
}

#[test]
fn only_the_latest_pointed_row_is_kept_for_its_own_receiver() {
    let (mut f, events) = started_with_events();
    let mut first = f.open(AT, menu(1));
    let second = f.open(AT, menu(2));
    let send = |pointed| {
        events.send(Event::PartPointed {
            ticket: first.ticket,
            pointed,
        });
    };
    assert_eq!(first.pointed(), None);

    send(Some(pointed_row(1)));
    send(Some(pointed_row(2)));
    f.pump(Instant::now());
    assert_eq!(first.pointed(), Some(pointed_row(2)));
    assert_eq!(first.pointed(), Some(pointed_row(2)), "reading keeps it");
    assert_eq!(second.pointed(), None);

    send(None);
    f.pump(Instant::now());
    assert_eq!(first.pointed(), None);
    assert_eq!(first.take(), None);
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}

#[test]
fn a_pointed_row_after_the_menu_closed_is_dropped() {
    let (mut f, events) = started_with_events();
    let mut pending = f.open(AT, menu(1));
    let pointing = |id| Event::PartPointed {
        ticket: pending.ticket,
        pointed: Some(pointed_row(id)),
    };

    events.send(pointing(1));
    events.send(Event::PartOutcome {
        ticket: pending.ticket,
        end: PartEnd::Dismissed,
    });
    events.send(pointing(2));
    f.pump(Instant::now());

    assert_eq!(pending.pointed(), Some(pointed_row(1)));
    assert_eq!(pending.take(), Some(Outcome::Dismissed));
    assert!(matches!(f.stop(WAIT), StopReport::Stopped { .. }));
}
