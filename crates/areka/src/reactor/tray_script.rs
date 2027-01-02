//! 台本の差し替えの合図を汲み、ファイルを解いて確かめ、席のアイコンに当てる。

use std::path::Path;

use areka_input::input_slot::InputSlot;
use areka_interface::exit::FirstExit;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_reactor::{UnusablePicture, probe_icon};
use areka_runtime::tray_icon_cue::{PictureField, TrayIconCue, TrayIconDirective};
use areka_session::ghost_session::GhostSeats;
use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::Input;

use super::icon_image::{self, IconUnusable};
use super::icon_override::{Effect, IconChange, PictureChange, SeatIcon};
use super::seat_icons::send_current;
use crate::seat_cues::{self, DropReason, record_dropped};

/// 合図を当てる系を `Input` 段へ足す。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(crate::install::desk::drain),
    );
}

/// 届いている合図を全部当てる（合図が無ければ何もしない）。
pub(crate) fn drain(world: &mut World) {
    drain_with(world, |file| probe_icon(file, icon_image::decode));
}

fn drain_with(world: &mut World, mut probe: impl FnMut(&Path) -> Result<(), String>) {
    for (seat, cue) in seat_cues::take::<TrayIconCue>(world) {
        let entity = match target(world, seat) {
            Ok(entity) => entity,
            Err(reason) => {
                record_dropped(seat, &cue, reason);
                continue;
            }
        };
        match resolve(&cue).and_then(|change| check(change, &mut probe)) {
            Ok(change) => apply(world, seat, entity, &cue, change),
            Err(unusable) => record_refused(seat, &cue, unusable),
        }
    }
}

/// 合図を当てる席の entity（ゴーストの居る席だけ）。
fn target(world: &World, seat: GhostSeatId) -> Result<Entity, DropReason> {
    if world.contains_resource::<FirstExit>() {
        return Err(DropReason::Exiting);
    }
    world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|_| world.get_resource::<GhostSeatIndex>()?.entity(seat))
        .filter(|&entity| world.get::<SeatIcon>(entity).is_some())
        .ok_or(DropReason::GhostGone)
}

/// 合図のファイル名を、在るファイルに解く。
fn resolve(cue: &TrayIconCue) -> Result<IconChange, IconUnusable> {
    let TrayIconDirective::Set { picture, text } = &cue.directive else {
        return Ok(IconChange::Reset);
    };
    let picture = match picture {
        PictureField::Restore => PictureChange::Restore,
        PictureField::File { written, numbered } => {
            PictureChange::Replace(icon_image::resolve_script(
                cue.runner.place.as_ref(),
                written,
                *numbered,
                Path::exists,
            )?)
        }
    };
    Ok(IconChange::Set {
        picture,
        text: text.clone(),
    })
}

/// 差し替える絵が読めるときだけ、変更をそのまま返す。
fn check(
    change: IconChange,
    probe: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<IconChange, IconUnusable> {
    if let Some(path) = new_picture(&change)
        && let Err(error) = probe(path)
    {
        return Err(IconUnusable::Unreadable {
            path: path.to_path_buf(),
            error,
        });
    }
    Ok(change)
}

fn new_picture(change: &IconChange) -> Option<&Path> {
    match change {
        IconChange::Set {
            picture: PictureChange::Replace(path),
            ..
        } => Some(path),
        _ => None,
    }
}

/// 確かめ終えた変更を席の値に当て、変わったときだけ送る。
fn apply(
    world: &mut World,
    seat: GhostSeatId,
    entity: Entity,
    cue: &TrayIconCue,
    change: IconChange,
) {
    let Some(mut icon) = world.get_mut::<SeatIcon>(entity) else {
        return;
    };
    let file = new_picture(&change).map_or_else(String::new, |path| path.display().to_string());
    let applied = icon.script.apply(change);
    let ghost = cue.runner.name.as_str();
    if !applied.changed() {
        debug!(
            event = "tray_icon_script_unchanged",
            seat = %seat,
            ghost,
            "[tray_icon] 差し替えが無いので、取り消しで変わる物が無い"
        );
        return;
    }
    send_current(world, entity);
    info!(
        event = "tray_icon_script_applied",
        seat = %seat,
        ghost,
        picture = word(applied.picture),
        text = word(applied.text),
        file,
        "[tray_icon] 台本の差し替えか取り消しをアイコンに当てました"
    );
}

fn word(effect: Effect) -> &'static str {
    match effect {
        Effect::Kept => "kept",
        Effect::Replaced => "replaced",
        Effect::Restored => "restored",
    }
}

fn record_refused(seat: GhostSeatId, cue: &TrayIconCue, unusable: IconUnusable) {
    let UnusablePicture { file, reason } = unusable.into();
    warn!(
        event = "tray_icon_script_refused",
        seat = %seat,
        ghost = cue.runner.name.as_str(),
        file = %file.display(),
        reason,
        "[tray_icon] 絵のファイルを使えないので、アイコンを替えない"
    );
}

#[cfg(test)]
#[path = "tray_script_tests.rs"]
mod tests;
