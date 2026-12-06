//! 起き終わりの控え（呼ばれた席・切り替わった席）と、呼び出しの起動の途中かの問い。

use areka_placement::seat::{GhostSeatId, in_seat_map};
use bevy_ecs::world::World;

/// 起き終わりに周りへ知らせる控え（起きた席の表に 1 席 1 つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArrivalPending {
    /// 呼び出しで起きた席。
    Called {
        caller: GhostSeatId,
        caller_folder: String,
    },
    /// 切り替わった席（既定への戻しを含む）。
    Changed {
        prev: GhostFace,
        script: Option<String>,
    },
}

/// ゴーストの顔（周りへの知らせの Reference の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GhostFace {
    pub sakura_name: String,
    pub name: String,
    /// シェルのフォルダ名。
    pub shell_folder: String,
}

/// 席が呼ばれて起動の台詞を終えていないか。
pub(crate) fn is_call_booting(world: &World, seat: GhostSeatId) -> bool {
    matches!(
        in_seat_map::<ArrivalPending>(world, seat),
        Some(ArrivalPending::Called { .. })
    )
}
