use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::api::{
    ItemId, MenuDescription, MenuEntry, MenuItemDescription, MenuLabel, NotifyIconSource,
    PopupBounds, RuntimeCheck, StartFailure, UnavailableReason,
};
use crate::bridge::{Event, Job, PartEnd};

const WAIT: Duration = Duration::from_secs(5);
const AT: ScreenPoint = ScreenPoint { x: 10, y: 20 };

fn menu(id: u32) -> PartDescription {
    PartDescription::Menu(MenuDescription {
        entries: vec![MenuEntry::Item(MenuItemDescription {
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
        runtime_check: RuntimeCheck::PretendAbsent,
        start_limit: WAIT,
    }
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
                Job::Close { .. } => {}
                Job::Stop => break,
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
    assert!(again.elapsed() < Duration::from_millis(100));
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
                Job::Open { .. } => {}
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
                Job::Close { .. } => {}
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
    assert!(began.elapsed() < Duration::from_millis(100));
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
