//! 席の通知領域アイコンの元の値と台本の差し替えの値を持ち、重ねる。

use std::path::PathBuf;

use areka_reactor::TrayIcon;
use bevy_ecs::prelude::*;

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
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn is_empty(&self) -> bool {
        self.picture.is_none() && self.text.is_none()
    }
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
