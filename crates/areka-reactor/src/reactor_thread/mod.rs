//! reactor のスレッドの本体。

mod app;
mod host;
mod menu;
mod notify_icon;

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};

use crate::api::{FoundationConfig, StartFailure, UnavailableReason};
use crate::bridge::{EndCause, Event, Job};
use crate::runtime_check::{self, RuntimeReport};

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
        let _ = self.0.send(event);
        areka_actor::delivered();
    }
}

/// スレッドの本体。
pub(crate) fn run(config: FoundationConfig, _link: BodyLink) -> EndCause {
    match runtime_check::check(config.runtime_check) {
        RuntimeReport::Missing => EndCause::Prep(UnavailableReason::RuntimeMissing),
        RuntimeReport::TooOld { found } => {
            EndCause::Prep(UnavailableReason::RuntimeTooOld { found })
        }
        RuntimeReport::CheckFailed { .. } => EndCause::Prep(UnavailableReason::StartFailed(
            StartFailure::RuntimeCheckFailed,
        )),
        // shortcut: the windows-reactor entry is not wired here yet, so a present runtime ends
        // as EntryFailed; replace with prep -> entry -> teardown when the real body lands.
        RuntimeReport::Present { .. } => EndCause::EntryFailed,
    }
}
