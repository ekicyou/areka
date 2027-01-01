//! 2 つ目の areka からの頼みを扱う、World の側の部品。

use std::sync::Arc;

use areka_placement::seat::GhostSeatIndex;
use bevy_ecs::prelude::*;

use crate::boot_guard::inbox::Inbox;
use crate::seat_closing::whole_app_ending;

/// World に置く、届いた頼みの箱（見張りを持つ areka だけ）。
#[derive(Resource, Clone)]
pub struct BootDoor(pub Arc<Inbox>);

/// アプリ全体の終わりが始まっているかを箱へ写す（箱が無ければ何もしない）。
pub fn sync_door(world: &World) {
    let Some(BootDoor(inbox)) = world.get_resource::<BootDoor>() else {
        return;
    };
    let ending = whole_app_ending(world);
    let seated = world
        .get_resource::<GhostSeatIndex>()
        .is_some_and(|index| index.in_boot_order().next().is_some());
    // 最後の席を外してから終了を指示するまでの間に、閉じた箱を開かない。
    if !ending && !seated {
        return;
    }
    for ask in inbox.set_closing(ending) {
        tracing::warn!(
            event = "boot_request_dropped",
            reason = "closing",
            ask = ?ask,
            progress = "not_taken",
            "[boot_handoff] areka が終わるので、受け取っていない頼みを捨てます"
        );
    }
}

#[cfg(test)]
#[path = "boot_handoff_tests.rs"]
mod tests;
