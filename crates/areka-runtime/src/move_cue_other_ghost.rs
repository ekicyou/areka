//! `\![move]` の基準の他のゴースト（本体側名・ID）を、走っている席の窓へ解く。

use bevy_ecs::prelude::World;
use tracing::warn;

use super::MoveBase;
use super::args::MoveNote;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};

/// 基準の本体側名を解いた先。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherGhostBase {
    /// 当たった席と、その席のスコープ。
    Seat { seat: GhostSeatId, scope: u32 },
    /// 当たる席が走っていない。
    NotRunning,
}

/// 起きた順に席の本体側名と比べ、最初に当たった席を返す。
pub fn resolve_other_ghost_base(world: &World, sakura_name: &str, scope: u32) -> OtherGhostBase {
    let Some(index) = world.get_resource::<GhostSeatIndex>() else {
        return OtherGhostBase::NotRunning;
    };
    index
        .in_boot_order()
        .find(|&seat| {
            index
                .entity(seat)
                .and_then(|e| world.get::<GhostSeatNames>(e))
                .is_some_and(|n| !n.sakura_name.is_empty() && n.sakura_name == sakura_name)
        })
        .map_or(OtherGhostBase::NotRunning, |seat| OtherGhostBase::Seat {
            seat,
            scope,
        })
}

/// 基準を（基準の窓の席・その席での基準）へ解く。他のゴーストの基準は当たった席のスコープへ、
/// 当たらなければ指令の席のスコープ 0 へ置き換えて `move_arg_substituted` を残す。
pub(super) fn base_seat(
    world: &World,
    mover: GhostSeatId,
    mover_scope: u32,
    base: &MoveBase,
) -> (GhostSeatId, MoveBase) {
    let MoveBase::OtherGhost { sakura_name, scope } = base else {
        return (mover, base.clone());
    };
    match resolve_other_ghost_base(world, sakura_name, *scope) {
        OtherGhostBase::Seat { seat, scope } => (seat, MoveBase::Scope(scope)),
        OtherGhostBase::NotRunning => {
            warn!(
                event = "move_arg_substituted",
                scope = mover_scope,
                note = ?MoveNote::OtherGhostBase {
                    name: sakura_name.clone(),
                },
                "\\![move] の基準の本体側名のゴーストが走っていないので、自分のスコープ 0 を基準にする"
            );
            (mover, MoveBase::Scope(0))
        }
    }
}

#[cfg(test)]
#[path = "move_cue_other_ghost_tests.rs"]
mod tests;
