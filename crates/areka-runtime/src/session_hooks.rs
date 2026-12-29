//! 本体の口の束（`SessionHooks`）。
//!
//! 入力の層（`areka-input`）は本体の状態（置き場のゴースト・切替の予約・席の終わり）を名指さず、
//! 本体が据えた関数のポインタの束を通して同期で読む（前例 `wintf::ecs::cursor::CursorQuery`）。
//! 中身と据え付けは `areka_session::hooks` が持つ。

use areka_placement::seat::GhostSeatId;
use areka_seriko::SerikoSink;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

/// 本体の状態を同期で読む口の束（`areka_session::hooks::install` が据える）。
#[derive(Resource, Clone, Copy)]
pub struct SessionHooks {
    /// 置き場のゴーストの seriko の送り手（`SeatGhost::seriko`）。
    pub seriko_sink: fn(&World, GhostSeatId) -> Option<&SerikoSink>,
    /// 席にゴースト切替の予約（`SwitchInFlight`）が在るか。
    pub ghost_switch_in_flight: fn(&World, GhostSeatId) -> bool,
    /// 席が終わりに入ったか（1 体の終了・全体の終了・アプリの終わり）。
    pub seat_leaving: fn(&World, GhostSeatId) -> bool,
}

/// 本体の状態が無いときの答え: `None`・偽（今の「状態が無い」ときの答えと同じ）。
pub const NO_BODY: SessionHooks = SessionHooks {
    seriko_sink: |_, _| None,
    ghost_switch_in_flight: |_, _| false,
    seat_leaving: |_, _| false,
};
