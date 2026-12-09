//! インストールの注文の席（イベントと結果の知らせの宛先・素性と記録を読むゴースト）。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_session::ghost_session::ghost_seats::orderless_target_seat;
use bevy_ecs::world::World;

use super::desk::InstallDesk;

/// 背景のスレッドが扱っている注文の席。注文が席を持たない（起動の引数・初めの書庫・URL の取得）か
/// 窓口が無ければ起動の席。
pub(crate) fn order_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_non_send::<InstallDesk>()
        .and_then(|desk| desk.order_seat)
        .or_else(|| orderless_target_seat(world))
}

/// 席が降りているか（席の表に無いか）。
pub(super) fn is_gone(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<GhostSeatIndex>()
        .is_none_or(|index| index.entity(seat).is_none())
}
