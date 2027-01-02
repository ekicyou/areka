//! 席の通知領域アイコンの元の値と台本の差し替えの値を持ち、重ねる。

use std::path::{Path, PathBuf};

use areka_ghost::same_folder_name;
use areka_interface::exit::FirstExit;
use areka_interface::seat_current::GhostSeatCurrent;
use areka_placement::seat::GhostSeat;
use areka_reactor::TrayIcon;
use bevy_ecs::prelude::*;
use tracing::info;

/// 差し替えの下に敷く絵と文言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnIcon {
    pub(crate) label: String,
    /// 元の値を組んだときのゴーストのフォルダ。
    pub(crate) dir: PathBuf,
    pub(crate) tip: String,
    pub(crate) image: Option<PathBuf>,
}

/// 台本の差し替え（絵と文言は別々）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ScriptIcon {
    picture: Option<PathBuf>,
    text: Option<String>,
}

/// 席のアイコンの値（席の entity の部品）。
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeatIcon {
    pub(crate) own: OwnIcon,
    pub(crate) script: ScriptIcon,
}

/// 解いて確かめた後の変更。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) enum IconChange {
    Set {
        picture: PictureChange,
        text: Option<String>,
    },
    Reset,
}

/// 絵の側の変更。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) enum PictureChange {
    Restore,
    Replace(PathBuf),
}

/// 変更を当てた欄がどうなったか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    Kept,
    Replaced,
    Restored,
}

/// 絵と文言それぞれの結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Applied {
    pub(crate) picture: Effect,
    pub(crate) text: Effect,
}

impl Applied {
    /// どちらかが `Kept` でない。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn changed(&self) -> bool {
        self.picture != Effect::Kept || self.text != Effect::Kept
    }
}

impl ScriptIcon {
    /// 変更を当てる。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn apply(&mut self, change: IconChange) -> Applied {
        match change {
            IconChange::Set { picture, text } => Applied {
                picture: match picture {
                    PictureChange::Restore => restore(&mut self.picture),
                    PictureChange::Replace(path) => replace(&mut self.picture, path),
                },
                text: text.map_or(Effect::Kept, |text| replace(&mut self.text, text)),
            },
            IconChange::Reset => Applied {
                picture: restore(&mut self.picture),
                text: restore(&mut self.text),
            },
        }
    }

    /// 絵も文言も差し替えていない。
    pub(crate) fn is_empty(&self) -> bool {
        self.picture.is_none() && self.text.is_none()
    }
}

/// ゴーストの据え直しと席の降ろしで差し替えを捨てる observer を登録する。
pub(crate) fn register(world: &mut World) {
    // 積まずにその場で捨てる。積まれた `sync_seat` が前のゴーストの差し替えを送らないようにするため。
    world.add_observer(
        |on: On<Insert<GhostSeatCurrent>>,
         mut seats: Query<(&GhostSeat, &GhostSeatCurrent, &mut SeatIcon)>| {
            let Ok((seat, current, mut icon)) = seats.get_mut(on.entity) else {
                return;
            };
            if icon.script.is_empty() {
                return;
            }
            let reason = if same_folder(&icon.own.dir, &current.0.ghost.dir) {
                "ghost_reloaded"
            } else {
                "ghost_replaced"
            };
            record_discarded(seat, &icon, reason);
            icon.script = ScriptIcon::default();
        },
    );
    world.add_observer(
        |on: On<Remove<GhostSeat>>,
         seats: Query<(&GhostSeat, &SeatIcon)>,
         exit: Option<Res<FirstExit>>| {
            if exit.is_some() {
                return;
            }
            if let Ok((seat, icon)) = seats.get(on.entity)
                && !icon.script.is_empty()
            {
                record_discarded(seat, icon, "seat_closed");
            }
        },
    );
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a.file_name()
        .zip(b.file_name())
        .is_some_and(|(a, b)| same_folder_name(&a.to_string_lossy(), &b.to_string_lossy()))
}

fn record_discarded(seat: &GhostSeat, icon: &SeatIcon, reason: &str) {
    info!(
        event = "tray_icon_script_discarded",
        seat = seat.id.get(),
        ghost = icon.own.label.as_str(),
        reason,
        picture = icon.script.picture.is_some(),
        text = icon.script.text.is_some(),
        "[reactor::icon_override] the script's icon override is discarded"
    );
}

/// 差し替えが在ればそれを、無ければ `own` の値を、絵と文言で別々に選ぶ。
pub(crate) fn compose(own: &OwnIcon, script: &ScriptIcon) -> TrayIcon {
    TrayIcon {
        label: own.label.clone(),
        tip: script.text.as_ref().unwrap_or(&own.tip).clone(),
        image: script.picture.as_ref().or(own.image.as_ref()).cloned(),
    }
}

fn replace<T>(slot: &mut Option<T>, value: T) -> Effect {
    *slot = Some(value);
    Effect::Replaced
}

fn restore<T>(slot: &mut Option<T>) -> Effect {
    match slot.take() {
        Some(_) => Effect::Restored,
        None => Effect::Kept,
    }
}

#[cfg(test)]
#[path = "icon_override_tests.rs"]
mod tests;
