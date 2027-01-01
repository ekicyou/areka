//! 動いている areka への引き渡し。

pub(crate) mod ask;
pub(crate) mod desk;
pub(crate) mod hold;

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use areka_session::alert::{self, AlertScene, unanswered_reason};
use areka_session::boot_config::default_app_profile_dir;
use areka_session::boot_guard::enter::{GaveUpWhy, Verdict};
use areka_session::boot_guard::inbox::Inbox;
use areka_session::boot_guard::policy::GuardWords;
use areka_session::boot_guard::wire::{BootAsk, RequestId};
use areka_session::boot_guard::{self, BootGuard};
use areka_session::boot_handoff::BootDoor;
use bevy_ecs::world::World;

use self::ask::{build_ask, unused_names};
use self::hold::ProcessHold;
use crate::bindings::E_FAIL;
use crate::cli::StartupOptions;
use crate::install::startup::StartupInstall;

/// 起動の入口の答え。
pub(crate) enum Entered {
    /// 起動を続ける。
    Boot(ProcessHold),
    /// 起動せずに終わる。
    Leave(Leave),
}

/// 2 つ目の areka の終わり方。
pub(crate) enum Leave {
    HandedOver {
        ask: BootAsk,
        /// 引き渡しで使わなかった起動オプションの名前。
        unused: Vec<&'static str>,
        ms: u64,
    },
    GaveUp {
        ask: BootAsk,
        why: GaveUpWhy,
        maybe_accepted: bool,
        profile_dir: PathBuf,
        ms: u64,
    },
}

/// 記憶の置き場の見張りを確かめ、起動するか、動いている areka に頼んで終わるかを決める。
pub(crate) fn enter(opts: &StartupOptions, install: &mut StartupInstall) -> Entered {
    enter_with(opts, install, &default_app_profile_dir(), boot_guard::enter)
}

/// [`enter`] の中身（見張りの確かめを引数で受ける）。
fn enter_with(
    opts: &StartupOptions,
    install: &mut StartupInstall,
    profile_dir: &Path,
    guard_enter: impl FnOnce(bool, GuardWords, &Path, &BootAsk) -> (Verdict, Option<BootGuard>),
) -> Entered {
    let started = Instant::now();
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let id = RequestId::new(std::process::id(), since_epoch);
    let ask = build_ask(opts, install.request(), id);
    let (verdict, guard) = guard_enter(opts.readonly, opts.guard, profile_dir, &ask);
    let ms = started.elapsed().as_millis() as u64;
    match verdict {
        Verdict::Guarded | Verdict::Unguarded(_) => Entered::Boot(ProcessHold::new(guard)),
        Verdict::HandedOver => {
            install.handed_over();
            Entered::Leave(Leave::HandedOver {
                ask,
                unused: unused_names(opts),
                ms,
            })
        }
        Verdict::GaveUp {
            why,
            maybe_accepted,
        } => Entered::Leave(Leave::GaveUp {
            ask,
            why,
            maybe_accepted,
            profile_dir: profile_dir.to_owned(),
            ms,
        }),
    }
}

impl Leave {
    /// 終わり方を記録し、引き渡せなかったときは告知の後に失敗を返す（`main` が終了コード 1 で終わる）。
    pub fn finish(self) -> windows_core::Result<()> {
        self.finish_with(alert::suppressed())
    }

    /// [`Leave::finish`] の中身。抑止でも失敗を返す（画面だけを抑える）。
    fn finish_with(self, suppressed: bool) -> windows_core::Result<()> {
        match self {
            Leave::HandedOver { ask, unused, ms } => {
                tracing::info!(
                    event = "boot_request_handed_over",
                    ghost = ?ask.ghost,
                    archives = ?ask.archives,
                    call_ghost = ask.call_ghost,
                    delete_source = ask.delete_source,
                    ms,
                    "[boot_handoff] 動いている areka に頼みを引き渡したので、起動せずに終わります"
                );
                if !unused.is_empty() {
                    tracing::info!(
                        event = "boot_request_unused_options",
                        names = ?unused,
                        "[boot_handoff] 引き渡しで使わなかった起動オプションがあります"
                    );
                }
                Ok(())
            }
            Leave::GaveUp {
                ask,
                why,
                maybe_accepted,
                profile_dir,
                ms,
            } => {
                tracing::error!(
                    event = "boot_guard_gave_up",
                    reason = format!("{why:?}"),
                    ask = ?ask,
                    ms,
                    maybe_accepted,
                    "[boot_handoff] 動いている areka に頼みを引き渡せないので、起動をやめます"
                );
                let scene = AlertScene::BootUnanswered {
                    profile_dir,
                    reason: unanswered_reason(&why).to_owned(),
                    maybe_accepted,
                };
                alert::raise(&scene, suppressed);
                Err(E_FAIL.into())
            }
        }
    }
}

/// 頼みを扱う系を登録し、届いた頼みの箱（見張りが無ければ `None`）を World へ置く（`register_body` の後に 1 回）。
pub(crate) fn install(world: &mut World, door: Option<BootDoor>) {
    desk::register(world);
    if let Some(door) = door {
        world.insert_resource(door);
    }
}

/// 終わりが始まったので捨てる頼みを記録する（`progress` は、どこまで扱ったか）。
fn log_dropped(ask: &BootAsk, progress: &str) {
    tracing::warn!(
        event = "boot_request_dropped",
        reason = "closing",
        ask = ?ask,
        progress,
        "[boot_handoff] areka が終わるので、扱い終えていない頼みを捨てます"
    );
}

/// 箱を閉じ切り、残っていた頼みを記録する（2 回目からは何もしない）。
fn shut_inbox(inbox: &Inbox) {
    for ask in inbox.shut() {
        log_dropped(&ask, "not_taken");
    }
}

#[cfg(test)]
#[path = "boot_handoff_tests.rs"]
mod tests;
