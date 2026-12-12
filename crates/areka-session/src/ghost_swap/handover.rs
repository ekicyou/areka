//! 交代モードの間に席が居なくなった時の始末（次の 1 体を出すのは進行役）。

use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;
use wintf::ecs::world::TickWaker;

use super::{GhostSwap, gate, lock};
use crate::ghost_session::ghost_seats::unseating_ghost_name;

/// 降りた席の鍵を退かせ、待っていた台本と予約を外して記録する（席の消し方として登録する）。
///
/// 実行系の後始末は背景で後から終わるので、門が落ちるのを待つと、降りた席を次の 1 体に選びうる。
pub(crate) fn forget_seat(world: &mut World, seat: GhostSeatId) {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return;
    };
    let removed = lock(&swap.board).vacate(seat);
    gate::record_removed(&removed, Some(seat), unseating_ghost_name(world));
    TickWaker::new().wake();
}
