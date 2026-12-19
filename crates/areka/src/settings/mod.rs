//! 設定の窓の窓口。

#[cfg_attr(not(test), allow(dead_code))]
mod limits_memory;
#[cfg_attr(not(test), allow(dead_code))]
mod model;

pub(crate) use limits_memory::load_at_boot;

use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, SettingId, SettingValue};
use areka_sylphya::WriteOutcome;
use wintf::ecs::world::WakingSender;

/// 書きの仕事が窓口へ返す「書けた」の知らせ（MCP の書きは番号を持たない）。
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SettingsWritten {
    pub seat: GhostSeatId,
    pub item: SettingId,
    pub serial: Option<EditSerial>,
    pub value: SettingValue,
    pub outcome: WriteOutcome,
}

/// 「書けた」の知らせの送り口（送ると主スレッドを起こす）。
pub(crate) type SettingsChangeSender = WakingSender<SettingsWritten>;
