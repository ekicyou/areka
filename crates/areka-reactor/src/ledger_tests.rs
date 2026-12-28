use std::time::{Duration, Instant};

use super::*;
use crate::api::{HiddenWindow, IconId, ItemId, Notice, StartFailure};
use crate::bridge::{EndCause, PartEnd};

const LIMIT: Duration = Duration::from_secs(5);

fn starting() -> (Ledger, Instant) {
    let t0 = Instant::now();
    (Ledger::new(t0 + LIMIT), t0)
}

fn usable() -> Ledger {
    let (mut ledger, _) = starting();
    assert!(ledger.on_event(ready()).is_empty());
    ledger
}

fn ready() -> Event {
    Event::Ready {
        startup: Duration::from_millis(10),
    }
}

fn send(admission: Admission) -> Ticket {
    match admission {
        Admission::Send(ticket) => ticket,
        other => panic!("expected Send, got {other:?}"),
    }
}

fn open_three(ledger: &mut Ledger) -> Vec<Ticket> {
    (0..3).map(|_| send(ledger.open())).collect()
}

fn all_with(tickets: &[Ticket], outcome: Outcome) -> Vec<Resolved> {
    tickets
        .iter()
        .map(|&ticket| Resolved {
            ticket,
            outcome: outcome.clone(),
        })
        .collect()
}

fn unavailable_state(reason: UnavailableReason) -> Ledger {
    let (mut ledger, _) = starting();
    ledger.on_event(Event::Ended(EndCause::Prep(reason)));
    ledger
}

#[test]
fn new_ledger_is_starting() {
    let (ledger, _) = starting();
    assert_eq!(ledger.state(), FoundationState::Starting);
}

#[test]
fn open_while_starting_or_usable_sends_distinct_tickets() {
    let (mut ledger, _) = starting();
    let a = send(ledger.open());
    ledger.on_event(ready());
    let b = send(ledger.open());
    assert_ne!(a, b);
}

#[test]
fn open_while_unavailable_answers_with_the_reason() {
    let mut ledger = unavailable_state(UnavailableReason::RuntimeMissing);
    match ledger.open() {
        Admission::Answered(_, outcome) => assert_eq!(
            outcome,
            Outcome::Unavailable(UnavailableReason::RuntimeMissing)
        ),
        other => panic!("expected Answered, got {other:?}"),
    }
}

#[test]
fn open_while_stopped_answers_stopped() {
    let mut ledger = usable();
    ledger.request_stop();
    match ledger.open() {
        Admission::Answered(_, outcome) => assert_eq!(outcome, Outcome::Stopped),
        other => panic!("expected Answered, got {other:?}"),
    }
}

#[test]
fn ready_while_starting_keeps_held_tickets_and_becomes_usable() {
    let (mut ledger, _) = starting();
    let held = open_three(&mut ledger);
    assert!(ledger.on_event(ready()).is_empty());
    assert_eq!(ledger.state(), FoundationState::Usable);
    let resolved = ledger.on_event(Event::PartOutcome {
        ticket: held[1],
        end: PartEnd::Dismissed,
    });
    assert_eq!(resolved, all_with(&held[1..2], Outcome::Dismissed));
}

#[test]
fn ready_outside_starting_is_dropped() {
    let mut stopped = usable();
    stopped.request_stop();
    assert!(stopped.on_event(ready()).is_empty());
    assert_eq!(stopped.state(), FoundationState::Stopped);

    let mut unavailable = unavailable_state(UnavailableReason::RuntimeMissing);
    assert!(unavailable.on_event(ready()).is_empty());
    assert_eq!(
        unavailable.state(),
        FoundationState::Unavailable(UnavailableReason::RuntimeMissing)
    );
}

#[test]
fn part_outcome_for_known_ticket_resolves_once() {
    let mut ledger = usable();
    let ticket = send(ledger.open());
    let event = Event::PartOutcome {
        ticket,
        end: PartEnd::Selected(ItemId(7)),
    };
    assert_eq!(
        ledger.on_event(event.clone()),
        all_with(&[ticket], Outcome::Selected(ItemId(7)))
    );
    assert!(ledger.on_event(event).is_empty());
}

#[test]
fn part_failure_resolves_failed_and_keeps_usable() {
    let mut ledger = usable();
    let ticket = send(ledger.open());
    let resolved = ledger.on_event(Event::PartOutcome {
        ticket,
        end: PartEnd::Failed {
            detail: "boom".into(),
        },
    });
    assert_eq!(
        resolved,
        all_with(
            &[ticket],
            Outcome::Failed {
                detail: "boom".into()
            }
        )
    );
    assert_eq!(ledger.state(), FoundationState::Usable);
}

#[test]
fn part_outcome_for_unknown_ticket_is_dropped() {
    let mut ledger = usable();
    let ticket = send(ledger.open());
    let resolved = ledger.on_event(Event::PartOutcome {
        ticket: ticket + 100,
        end: PartEnd::Dismissed,
    });
    assert!(resolved.is_empty());
}

#[test]
fn prep_failure_while_starting_gives_every_held_ticket_the_same_reason() {
    let (mut ledger, _) = starting();
    let held = open_three(&mut ledger);
    let reason = UnavailableReason::RuntimeTooOld {
        found: crate::api::RuntimeVersion([2, 5, 0, 0]),
    };
    let resolved = ledger.on_event(Event::Ended(EndCause::Prep(reason.clone())));
    assert_eq!(
        resolved,
        all_with(&held, Outcome::Unavailable(reason.clone()))
    );
    assert_eq!(ledger.state(), FoundationState::Unavailable(reason));
}

#[test]
fn other_end_while_starting_is_entry_failed_for_every_held_ticket() {
    for cause in [EndCause::EntryFailed, EndCause::Returned, EndCause::Unwound] {
        let (mut ledger, _) = starting();
        let held = open_three(&mut ledger);
        let reason = UnavailableReason::StartFailed(StartFailure::EntryFailed);
        let resolved = ledger.on_event(Event::Ended(cause));
        assert_eq!(
            resolved,
            all_with(&held, Outcome::Unavailable(reason.clone()))
        );
        assert_eq!(ledger.state(), FoundationState::Unavailable(reason));
    }
}

#[test]
fn end_while_usable_fails_every_open_ticket() {
    for cause in [EndCause::EntryFailed, EndCause::Returned, EndCause::Unwound] {
        let mut ledger = usable();
        let open = open_three(&mut ledger);
        let resolved = ledger.on_event(Event::Ended(cause));
        assert_eq!(resolved.len(), 3);
        for (r, ticket) in resolved.iter().zip(&open) {
            assert_eq!(r.ticket, *ticket);
            assert!(matches!(r.outcome, Outcome::Failed { .. }));
        }
        assert_eq!(
            ledger.state(),
            FoundationState::Unavailable(UnavailableReason::EndedWhileRunning)
        );
    }
}

#[test]
fn end_while_stopped_or_unavailable_does_nothing() {
    let mut stopped = usable();
    stopped.request_stop();
    assert!(
        stopped
            .on_event(Event::Ended(EndCause::Returned))
            .is_empty()
    );
    assert_eq!(stopped.state(), FoundationState::Stopped);

    let mut unavailable = unavailable_state(UnavailableReason::RuntimeMissing);
    assert!(
        unavailable
            .on_event(Event::Ended(EndCause::Returned))
            .is_empty()
    );
    assert_eq!(
        unavailable.state(),
        FoundationState::Unavailable(UnavailableReason::RuntimeMissing)
    );
}

#[test]
fn start_limit_before_deadline_keeps_starting() {
    let (mut ledger, t0) = starting();
    open_three(&mut ledger);
    assert!(
        ledger
            .on_time(t0 + LIMIT - Duration::from_millis(1))
            .is_empty()
    );
    assert_eq!(ledger.state(), FoundationState::Starting);
}

#[test]
fn start_limit_at_deadline_times_out_every_held_ticket() {
    let (mut ledger, t0) = starting();
    let held = open_three(&mut ledger);
    let reason = UnavailableReason::StartFailed(StartFailure::TimedOut);
    let resolved = ledger.on_time(t0 + LIMIT);
    assert_eq!(
        resolved,
        all_with(&held, Outcome::Unavailable(reason.clone()))
    );
    assert_eq!(ledger.state(), FoundationState::Unavailable(reason));
}

#[test]
fn start_limit_after_ready_does_nothing() {
    let (mut ledger, t0) = starting();
    ledger.on_event(ready());
    send(ledger.open());
    assert!(ledger.on_time(t0 + LIMIT * 2).is_empty());
    assert_eq!(ledger.state(), FoundationState::Usable);
}

#[test]
fn request_stop_from_any_state_resolves_everything_stopped() {
    let (mut starting_ledger, _) = starting();
    let held = open_three(&mut starting_ledger);
    assert_eq!(
        starting_ledger.request_stop(),
        all_with(&held, Outcome::Stopped)
    );
    assert_eq!(starting_ledger.state(), FoundationState::Stopped);

    let mut usable_ledger = usable();
    let open = open_three(&mut usable_ledger);
    assert_eq!(
        usable_ledger.request_stop(),
        all_with(&open, Outcome::Stopped)
    );
    assert_eq!(usable_ledger.state(), FoundationState::Stopped);

    let mut unavailable = unavailable_state(UnavailableReason::RuntimeMissing);
    assert!(unavailable.request_stop().is_empty());
    assert_eq!(unavailable.state(), FoundationState::Stopped);
}

#[test]
fn events_after_stop_are_dropped() {
    let mut ledger = usable();
    let ticket = send(ledger.open());
    ledger.request_stop();
    assert!(
        ledger
            .on_event(Event::PartOutcome {
                ticket,
                end: PartEnd::Dismissed,
            })
            .is_empty()
    );
    assert!(ledger.on_event(Event::Ended(EndCause::Returned)).is_empty());
    assert_eq!(ledger.state(), FoundationState::Stopped);
}

#[test]
fn a_notice_resolves_no_ticket_and_leaves_the_state() {
    let mut ledger = usable();
    let tickets = open_three(&mut ledger);
    for notice in [
        Notice::IconActivated { id: IconId(0) },
        Notice::CloseRequested {
            window: HiddenWindow::IconReceiver,
        },
    ] {
        assert!(ledger.on_event(Event::Notice(notice)).is_empty());
    }
    let pointed = Event::PartPointed {
        ticket: tickets[0],
        pointed: None,
    };
    assert!(ledger.on_event(pointed).is_empty());
    assert_eq!(ledger.state(), FoundationState::Usable);
    assert_eq!(
        ledger.request_stop(),
        all_with(&tickets, Outcome::Stopped),
        "the notices answered none of the pending tickets"
    );
}
