//! 「情報」の枠と「バージョン情報」の動作。

use std::rc::Rc;

use areka_reactor::{FoundationState, UnavailableReason};
use areka_session::readme;
use bevy_ecs::world::World;
use tracing::{debug, info, warn};

use super::captions::{self, INFO_CHILD_CAPTIONS};
use super::icons;
use super::{
    Frame, ItemBody, MenuContext, MenuItem, VERSION_INFO_WINDOW, readme_window, runtime_guide,
    version_info,
};
use crate::reactor::ReactorDesk;
use areka_reactor::MenuIcon;

/// 「情報」の供給関数。スコープを見ない。
pub(crate) fn info_item(world: &World, ctx: &MenuContext) -> MenuItem {
    let [(readme_id, readme_label), (version_id, version_label)] = INFO_CHILD_CAPTIONS;
    MenuItem {
        label: captions::default_label(Frame::Info).to_string(),
        caption_resource: captions::resource_for(Frame::Info),
        enabled: true,
        checked: None,
        icon: Some(icons::of_frame(Frame::Info)),
        body: ItemBody::Submenu(vec![
            MenuItem {
                label: readme_label.to_string(),
                caption_resource: Some(readme_id),
                enabled: readme::is_available(world, ctx.seat),
                checked: None,
                icon: Some(MenuIcon::Glyph(icons::README)),
                body: ItemBody::Action(Rc::new(open_readme)),
            },
            MenuItem {
                label: version_label.to_string(),
                caption_resource: Some(version_id),
                enabled: true,
                checked: None,
                icon: Some(MenuIcon::Glyph(icons::VERSION_INFO)),
                body: ItemBody::Action(Rc::new(|world, _| show_version_info(world))),
            },
        ]),
    }
}

/// 「説明書」の動作。台本の `\![open,readme]` と同じ関数で開く。
fn open_readme(world: &mut World, ctx: &MenuContext) {
    readme_window::show_readme(world, ctx.seat, readme::MENU_TAG);
}

/// 土台の窓（バージョン情報・設定）を開くときの道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReactorWindowStep {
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
pub(crate) fn decide(state: Option<&FoundationState>) -> ReactorWindowStep {
    match state {
        None => ReactorWindowStep::Skip(SkipReason::NoReactorDesk),
        Some(FoundationState::Starting | FoundationState::Usable) => ReactorWindowStep::Show,
        Some(FoundationState::Unavailable(
            r @ (UnavailableReason::RuntimeMissing | UnavailableReason::RuntimeTooOld { .. }),
        )) => ReactorWindowStep::Guide(r.clone()),
        Some(FoundationState::Unavailable(
            r @ (UnavailableReason::StartFailed(_) | UnavailableReason::EndedWhileRunning),
        )) => ReactorWindowStep::Skip(SkipReason::Unavailable(r.clone())),
        Some(FoundationState::Stopped) => ReactorWindowStep::Skip(SkipReason::Stopped),
    }
}

/// 「バージョン情報」の動作の本体。
pub(crate) fn show_version_info(world: &mut World) {
    let mut desk = world.get_non_send_mut::<ReactorDesk>();
    let state = desk.as_mut().map(|d| d.foundation().state());
    info!(
        event = "version_info_requested",
        state = ?state,
        "[menu::info_frame] version info chosen"
    );
    match decide(state.as_ref()) {
        ReactorWindowStep::Show => {
            if let Some(mut desk) = desk {
                desk.foundation()
                    .show_text_window(VERSION_INFO_WINDOW, version_info::description());
            }
        }
        ReactorWindowStep::Guide(reason) => runtime_guide::open_guide(reason),
        ReactorWindowStep::Skip(SkipReason::Stopped) => debug!(
            event = "version_info_unavailable",
            reason = ?SkipReason::Stopped,
            "[menu::info_frame] reactor is stopping, version info not shown"
        ),
        ReactorWindowStep::Skip(reason) => warn!(
            event = "version_info_unavailable",
            reason = ?reason,
            "[menu::info_frame] reactor unavailable, version info not shown"
        ),
    }
}

#[cfg(test)]
#[path = "info_frame_tests.rs"]
mod tests;
