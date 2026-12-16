//! 席の変化を拾い、席 1 つ分の通知領域のアイコンを組んで土台へ送る。
//! descript の `icon` をファイルに解き、PNG などの絵を読む。

use areka_ghost::catalog::tray_icon_keys;
use areka_placement::seat::{GhostSeat, GhostSeatNames};
use areka_reactor::{IconId, TrayIcon};
use areka_session::app_exit::FirstExit;
use areka_session::ghost_session::GhostSeatCurrent;
use bevy_ecs::prelude::*;
use tracing::{info, warn};

use super::desk::ReactorDesk;
use super::icon_image::{self, IconUnusable};

/// 席 1 つ分のアイコンを組んで土台へ送る（部品が欠けた席・終了の後は何もしない）。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn sync_seat(world: &mut World, seat: Entity) {
    if world.contains_resource::<FirstExit>() {
        return;
    }
    let Ok(entity) = world.get_entity(seat) else {
        return;
    };
    let (Some(id), Some(names), Some(current)) = (
        entity.get::<GhostSeat>(),
        entity.get::<GhostSeatNames>(),
        entity.get::<GhostSeatCurrent>(),
    ) else {
        return;
    };
    let id = id.id.get();
    let name = names.name.clone();
    let dir = current.0.ghost.dir.clone();

    let keys = tray_icon_keys(&dir);
    if let Some(value) = &keys.icon_interval {
        info!(
            event = "tray_icon_interval_ignored",
            seat = id,
            ghost = name.as_str(),
            value = value.as_str(),
            "[reactor::seat_icons] icon.interval is not applied"
        );
    }
    let image = keys
        .icon
        .and_then(|written| match icon_image::resolve(&dir, &written) {
            Ok(path) => Some(path),
            Err(unusable) => {
                let (file, reason) = match &unusable {
                    IconUnusable::NotFound { last_tried } => (last_tried, "not_found".to_owned()),
                    IconUnusable::OutsideGhost { path } => (path, "outside_ghost".to_owned()),
                    IconUnusable::Unreadable { path, error } => {
                        (path, format!("unreadable: {error}"))
                    }
                };
                warn!(
                    event = "tray_icon_image_unusable",
                    seat = id,
                    ghost = name.as_str(),
                    file = %file.display(),
                    reason = reason.as_str(),
                    "[reactor::seat_icons] icon file is unusable; the standard icon is used"
                );
                None
            }
        });
    let icon = TrayIcon {
        tip: format!("areka/{name}"),
        label: name,
        image,
    };
    send_set(world, IconId(id), icon);
}

fn send_set(world: &mut World, id: IconId, icon: TrayIcon) {
    #[cfg(test)]
    if let Some(mut fake) = world.get_resource_mut::<FakeTray>() {
        fake.0.push(TrayCall::Set(id, icon));
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        reactor.foundation().set_icon(id, icon);
    }
}

/// 試験用の土台の代役（World に在れば本物の土台の代わりに仕事を記録する）。
#[cfg(test)]
#[derive(Resource, Default)]
pub(crate) struct FakeTray(pub Vec<TrayCall>);

/// 代役に届いた仕事。
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayCall {
    Set(IconId, TrayIcon),
}

#[cfg(test)]
#[path = "seat_icons_tests.rs"]
mod tests;
