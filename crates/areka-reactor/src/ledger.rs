//! 橋の帳簿。

use std::collections::BTreeSet;
use std::time::Instant;

use crate::api::{FoundationState, Outcome, StartFailure, UnavailableReason};
use crate::bridge::{EndCause, Event, PartEnd, Ticket};

/// 仕事の求めへの帳簿の答え。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Admission {
    Send(Ticket),
    Answered(Ticket, Outcome),
}

/// 受け口に置く結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub ticket: Ticket,
    pub outcome: Outcome,
}

/// 土台の状態と、まだ結果を返していない受け口の表。
#[derive(Debug)]
pub(crate) struct Ledger {
    state: FoundationState,
    start_deadline: Instant,
    next_ticket: Ticket,
    // BTreeSet: tickets rise monotonically, so iteration order is the order they were opened.
    pending: BTreeSet<Ticket>,
}

impl Ledger {
    pub(crate) fn new(start_deadline: Instant) -> Ledger {
        Ledger {
            state: FoundationState::Starting,
            start_deadline,
            next_ticket: 0,
            pending: BTreeSet::new(),
        }
    }

    pub(crate) fn state(&self) -> FoundationState {
        self.state.clone()
    }

    pub(crate) fn open(&mut self) -> Admission {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        match &self.state {
            FoundationState::Starting | FoundationState::Usable => {
                self.pending.insert(ticket);
                Admission::Send(ticket)
            }
            FoundationState::Unavailable(reason) => {
                Admission::Answered(ticket, Outcome::Unavailable(reason.clone()))
            }
            FoundationState::Stopped => Admission::Answered(ticket, Outcome::Stopped),
        }
    }

    pub(crate) fn on_event(&mut self, event: Event) -> Vec<Resolved> {
        match event {
            Event::Ready { .. } => {
                if self.state == FoundationState::Starting {
                    self.state = FoundationState::Usable;
                }
                Vec::new()
            }
            Event::PartOutcome { ticket, end } => {
                if !self.pending.remove(&ticket) {
                    return Vec::new();
                }
                let outcome = match end {
                    PartEnd::Selected(id) => Outcome::Selected(id),
                    PartEnd::Dismissed => Outcome::Dismissed,
                    PartEnd::Failed { detail } => Outcome::Failed { detail },
                };
                vec![Resolved { ticket, outcome }]
            }
            Event::Ended(cause) => match self.state {
                FoundationState::Starting => {
                    let reason = match cause {
                        EndCause::Prep(reason) => reason,
                        EndCause::EntryFailed | EndCause::Returned | EndCause::Unwound => {
                            UnavailableReason::StartFailed(StartFailure::EntryFailed)
                        }
                    };
                    self.become_unavailable(reason.clone(), Outcome::Unavailable(reason))
                }
                FoundationState::Usable => self.become_unavailable(
                    UnavailableReason::EndedWhileRunning,
                    Outcome::Failed {
                        detail: "reactor のスレッドが終わった".to_owned(),
                    },
                ),
                FoundationState::Unavailable(_) | FoundationState::Stopped => Vec::new(),
            },
            Event::Notice(_) | Event::PartOpened { .. } | Event::PartPointed { .. } => Vec::new(),
        }
    }

    pub(crate) fn on_time(&mut self, now: Instant) -> Vec<Resolved> {
        if self.state != FoundationState::Starting || now < self.start_deadline {
            return Vec::new();
        }
        let reason = UnavailableReason::StartFailed(StartFailure::TimedOut);
        self.become_unavailable(reason.clone(), Outcome::Unavailable(reason))
    }

    pub(crate) fn request_stop(&mut self) -> Vec<Resolved> {
        self.state = FoundationState::Stopped;
        self.resolve_all(Outcome::Stopped)
    }

    fn become_unavailable(&mut self, reason: UnavailableReason, outcome: Outcome) -> Vec<Resolved> {
        self.state = FoundationState::Unavailable(reason);
        self.resolve_all(outcome)
    }

    fn resolve_all(&mut self, outcome: Outcome) -> Vec<Resolved> {
        std::mem::take(&mut self.pending)
            .into_iter()
            .map(|ticket| Resolved {
                ticket,
                outcome: outcome.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
