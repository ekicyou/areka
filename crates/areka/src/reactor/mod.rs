//! WinUI3 の部品の土台（`areka-reactor`）を本体につなぐ窓口。

mod desk;
mod env;
pub(crate) mod icon_actions;
mod icon_image;
mod icon_override;
mod seat_icons;
mod tooltip;
pub(crate) mod tray_icon_sink;
pub(crate) mod tray_script;
mod trial;

use bevy_ecs::world::World;

pub(crate) use desk::{ReactorDesk, ReactorPumped, STOP_LIMIT, stop};

/// 汲む系と、席の変化の observer と、差し替えのタグの受け口と、届いた合図を当てる系を足す。
pub(crate) fn register(world: &mut World) {
    desk::register(world);
    seat_icons::register(world);
    icon_override::register(world);
    tray_icon_sink::register(world);
    tray_script::register(world);
}

/// 環境変数を 1 回読み、土台を起こし、確かめの走りが在れば最小の消費者も足す。
pub(crate) fn install(world: &mut World) {
    let env = env::read();
    desk::install(world, env.runtime_check);
    attach(world, env.trial);
}

/// 起こした土台を使うものを足す。
fn attach(world: &mut World, trial: Option<env::TrialSpec>) {
    seat_icons::sync_all(world);
    tooltip::install(world);
    trial::install(world, trial);
}

#[cfg(test)]
mod probe_timing_tests;
