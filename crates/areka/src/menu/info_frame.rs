//! 「情報」の枠と「バージョン情報」の動作。

use areka_reactor::{FoundationState, UnavailableReason};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};

use super::{runtime_guide, version_info};
use crate::reactor::ReactorDesk;

/// 「バージョン情報」を選んだときの道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VersionInfoStep {
    /// 窓を開く（起動中は準備ができしだい）。
    Show,
    /// ランタイムの案内（RuntimeMissing・RuntimeTooOld）。
    Guide(UnavailableReason),
    /// 記録だけ（StartFailed・EndedWhileRunning・Stopped・土台の机が無い）。
    Skip(SkipReason),
}

/// 記録だけで済ませる理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkipReason {
    Unavailable(UnavailableReason),
    Stopped,
    NoReactorDesk,
}

/// 土台の状態から道を決める（`None` は土台の机が無い）。
pub(crate) fn decide(state: Option<&FoundationState>) -> VersionInfoStep {
    match state {
        None => VersionInfoStep::Skip(SkipReason::NoReactorDesk),
        Some(FoundationState::Starting | FoundationState::Usable) => VersionInfoStep::Show,
        Some(FoundationState::Unavailable(
            r @ (UnavailableReason::RuntimeMissing | UnavailableReason::RuntimeTooOld { .. }),
        )) => VersionInfoStep::Guide(r.clone()),
        Some(FoundationState::Unavailable(
            r @ (UnavailableReason::StartFailed(_) | UnavailableReason::EndedWhileRunning),
        )) => VersionInfoStep::Skip(SkipReason::Unavailable(r.clone())),
        Some(FoundationState::Stopped) => VersionInfoStep::Skip(SkipReason::Stopped),
    }
}

/// 「バージョン情報」の動作の本体。
// shortcut: unused until the menu item and the trial call it, remove then
#[allow(dead_code)]
pub(crate) fn show_version_info(world: &mut World) {
    let mut desk = world.get_non_send_mut::<ReactorDesk>();
    let state = desk.as_mut().map(|d| d.foundation().state());
    info!(
        event = "version_info_requested",
        state = ?state,
        "[menu::info_frame] version info chosen"
    );
    match decide(state.as_ref()) {
        VersionInfoStep::Show => {
            if let Some(mut desk) = desk {
                desk.foundation()
                    .show_text_window(version_info::description());
            }
        }
        VersionInfoStep::Guide(reason) => runtime_guide::open_guide(reason),
        VersionInfoStep::Skip(SkipReason::Stopped) => debug!(
            event = "version_info_unavailable",
            reason = ?SkipReason::Stopped,
            "[menu::info_frame] reactor is stopping, version info not shown"
        ),
        VersionInfoStep::Skip(reason) => warn!(
            event = "version_info_unavailable",
            reason = ?reason,
            "[menu::info_frame] reactor unavailable, version info not shown"
        ),
    }
}

#[cfg(test)]
#[path = "info_frame_tests.rs"]
mod tests;
