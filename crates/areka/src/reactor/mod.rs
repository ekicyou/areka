//! WinUI3 の部品の土台（`areka-reactor`）を本体につなぐ窓口。

mod desk;
mod env;
pub(crate) mod icon_actions;
mod icon_image;
mod seat_icons;
mod trial;
mod trial_tray;

use bevy_ecs::world::World;

pub(crate) use desk::{ReactorDesk, ReactorPumped, STOP_LIMIT, stop};

/// 汲む系と、席の変化の observer を足す。
pub(crate) fn register(world: &mut World) {
    desk::register(world);
    seat_icons::register(world);
}

/// 環境変数を 1 回読み、土台を起こし、確かめの走りが在れば最小の消費者を足す。
pub(crate) fn install(world: &mut World) {
    let env = env::read();
    desk::install(world, env.runtime_check);
    seat_icons::sync_all(world);
    trial::install(world, env.trial);
    trial_tray::install(world, env.tray);
}
