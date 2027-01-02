//! 席の変化を拾い、席 1 つ分の通知領域のアイコンを組んで土台へ送る。
//! descript の `icon` をファイルに解き、PNG などの絵を読む。

use areka_ghost::catalog::tray_icon_keys;
use areka_interface::exit::FirstExit;
use areka_interface::seat_current::GhostSeatCurrent;
use areka_placement::seat::{GhostSeat, GhostSeatIndex, GhostSeatNames};
use areka_reactor::{IconId, TrayIcon, UnusablePicture};
use bevy_ecs::prelude::*;
use tracing::{info, warn};

use super::desk::ReactorDesk;
use super::icon_image;
use super::icon_override::{OwnIcon, ScriptIcon, SeatIcon, compose};

/// 席の変化と終了の決まりの observer を登録する（observer は仕事を積むだけ）。
pub(crate) fn register(world: &mut World) {
    world.add_observer(
        |on: On<Insert<(GhostSeatNames, GhostSeatCurrent)>>, mut commands: Commands| {
            let seat = on.entity;
            commands.queue(move |world: &mut World| sync_seat(world, seat));
        },
    );
    world.add_observer(
        |on: On<Remove<GhostSeat>>, seats: Query<&GhostSeat>, mut commands: Commands| {
            let Ok(seat) = seats.get(on.entity) else {
                return;
            };
            let id = IconId(seat.id.get());
            commands.queue(move |world: &mut World| {
                if !world.contains_resource::<FirstExit>() {
                    send(world, TrayCall::Remove(id));
                }
            });
        },
    );
    world.add_observer(|_: On<Insert<FirstExit>>, mut commands: Commands| {
        commands.queue(|world: &mut World| send(world, TrayCall::Clear));
    });
}

/// 在る席を起きた順に全部写す（土台を起こした直後に 1 度だけ呼ぶ）。
pub(crate) fn sync_all(world: &mut World) {
    let seats: Vec<Entity> = world
        .get_resource::<GhostSeatIndex>()
        .map(|index| {
            index
                .in_boot_order()
                .filter_map(|seat| index.entity(seat))
                .collect()
        })
        .unwrap_or_default();
    for seat in seats {
        sync_seat(world, seat);
    }
}

/// 席 1 つ分の元の値を組んで席に書き、差し替えを重ねて土台へ送る（部品が欠けた席・終了の後は何もしない）。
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
                let UnusablePicture { file, reason } = unusable.into();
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
    let own = OwnIcon {
        tip: format!("areka/{name}"),
        label: name,
        dir,
        image,
    };
    if let Some(mut icon) = world.get_mut::<SeatIcon>(seat) {
        icon.own = own;
    } else {
        world.entity_mut(seat).insert(SeatIcon {
            own,
            script: ScriptIcon::default(),
        });
    }
    send_current(world, seat);
}

/// 席の今の値を重ねて土台へ送る（`SeatIcon` の無い席・終了の後は何もしない）。
pub(crate) fn send_current(world: &mut World, seat: Entity) {
    if world.contains_resource::<FirstExit>() {
        return;
    }
    let Ok(entity) = world.get_entity(seat) else {
        return;
    };
    let (Some(id), Some(icon)) = (entity.get::<GhostSeat>(), entity.get::<SeatIcon>()) else {
        return;
    };
    let call = TrayCall::Set(IconId(id.id.get()), compose(&icon.own, &icon.script));
    send(world, call);
}

fn send(world: &mut World, call: TrayCall) {
    #[cfg(test)]
    if let Some(mut fake) = world.get_resource_mut::<FakeTray>() {
        fake.0.push(call);
        return;
    }
    if let Some(mut reactor) = world.get_non_send_mut::<ReactorDesk>() {
        let foundation = reactor.foundation();
        match call {
            TrayCall::Set(id, icon) => foundation.set_icon(id, icon),
            TrayCall::Remove(id) => foundation.remove_icon(id),
            TrayCall::Clear => foundation.clear_icons(),
        }
    }
}

/// 試験用の土台の代役（World に在れば本物の土台の代わりに仕事を記録する）。
#[cfg(test)]
#[derive(Resource, Default)]
pub(crate) struct FakeTray(pub Vec<TrayCall>);

/// 土台へ送る仕事。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayCall {
    Set(IconId, TrayIcon),
    Remove(IconId),
    Clear,
}

#[cfg(test)]
#[path = "seat_icons_tests.rs"]
mod tests;
