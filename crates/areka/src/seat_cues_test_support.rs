//! 2 体の World の席ごとに、台本のインストール・更新の要求の偽の受け端を据えるテストの支え。

use wintf::ecs::world::WakingSender;

use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use bevy_ecs::world::World;

use super::SeatCueInbox;
use crate::install::RawInstallRequest;
use crate::update::RawUpdateRequest;

/// 席に受け端を据え、その席の台本の受け口と同じ送り口（インストール・更新）を返す。
pub(crate) fn put_fake_cues_for_test(
    world: &mut World,
    seat: GhostSeatId,
) -> (
    WakingSender<RawInstallRequest>,
    WakingSender<RawUpdateRequest>,
) {
    let (install_tx, install_rx) = wintf::ecs::world::waking_channel();
    let (update_tx, update_rx) = wintf::ecs::world::waking_channel();
    put_in_seat_map(
        world,
        seat,
        SeatCueInbox {
            install_tx: install_tx.clone(),
            install_rx,
            update_rx,
        },
    );
    (install_tx, update_tx)
}
