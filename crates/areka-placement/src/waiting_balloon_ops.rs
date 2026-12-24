//! 拡大率の処理を待つ間に届いた、バルーンを据え直す操作の列（預けて、待ちの終わりに当てる）。
//!
//! 待ちの間は 2 つの窓の大きさと拡大率の時点がそろわないので、その場で据えると、待ちの後に同じ操作を
//! したときと違う位置になる。

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::info;

use super::balloon_settled::BalloonSettled;
use super::face_windowposition::place_face_windowposition;
use super::layout_basis::scope_waits;
use super::reset_balloon_pos::{BalloonResetTrigger, reset_waited_balloon};
use super::script_balloon::{Command, place_script_balloon};
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::seat_windows;
use super::spawn::GhostWindows;

/// 預けた操作の列（キャラクターの窓に付き、届いた順に並ぶ。空の列は付けない）。
#[derive(Component, Debug, Default)]
pub struct WaitingBalloonOps(Vec<WaitingBalloonOp>);

#[derive(Debug)]
pub(crate) enum WaitingBalloonOp {
    Script {
        command: Command,
        landed: bool,
    },
    /// `side_auto` は、決め直す側が自動で決まるか（据えたときの控えは、ドラッグ中の命令で古くなりうる）。
    Reset {
        trigger: BalloonResetTrigger,
        side_auto: bool,
    },
    /// `side_auto` は、この面の値で据えると側が自動で決まるか。
    Face {
        wp: (WindowPosition, WindowPositionRaw),
        side_auto: bool,
    },
}

impl WaitingBalloonOp {
    fn name(&self) -> &'static str {
        match self {
            Self::Script { command, .. } => command.name(),
            Self::Reset { .. } => "balloon_pos_reset",
            Self::Face { .. } => "balloon_face_windowposition",
        }
    }

    /// バルーンの左右を自動で決める操作か。
    fn makes_side_auto(&self) -> bool {
        match self {
            Self::Script { command, .. } => command.makes_side_auto(),
            Self::Reset { side_auto, .. } | Self::Face { side_auto, .. } => *side_auto,
        }
    }
}

/// 預けた操作が残っているか。
pub(crate) fn has_waiting_ops(world: &World, char_window: Entity) -> bool {
    world.get::<WaitingBalloonOps>(char_window).is_some()
}

/// 預けてある操作（届いた順）。
pub(crate) fn waiting_ops(world: &World, char_window: Entity) -> &[WaitingBalloonOp] {
    world
        .get::<WaitingBalloonOps>(char_window)
        .map_or(&[], |ops| &ops.0)
}

/// そのスコープの操作が、拡大率の処理を待つ窓を待つか。`makes_side_auto` は、左右を自動で決める操作か。
///
/// 左右が自動のバルーンの側は、ほかのスコープの幅で替わるので、席の全部の待ちが終わるまで待つ。
pub(crate) fn op_waits(
    world: &World,
    windows: &GhostWindows,
    scope: usize,
    char_window: Entity,
    makes_side_auto: bool,
) -> bool {
    let side_auto = makes_side_auto
        || world
            .get::<BalloonSettled>(char_window)
            .is_some_and(|settled| settled.by_auto);
    scope_waits(world, windows, scope)
        || (side_auto && windows.scopes().any(|s| scope_waits(world, windows, s)))
}

/// 操作を列の終わりに預ける。
pub(crate) fn defer_op(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    op: WaitingBalloonOp,
) {
    info!(
        event = "balloon_op_deferred",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        op = op.name(),
        "拡大率の処理を待つ間に届いたバルーンの操作を預けた"
    );
    world
        .entity_mut(char_window)
        .entry::<WaitingBalloonOps>()
        .or_default()
        .get_mut()
        .0
        .push(op);
}

/// 待ちの終わったスコープの列を、届いた順に当てて空にする。
///
/// 拡大率の相の最後に毎回呼ぶ。関門を通って待ちが終われば同じフレームで、待っていた窓が外されて
/// 終われば次の相で当たる。
pub fn apply_waiting_ops(world: &mut World, seat: GhostSeatId) {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return;
    };
    for scope in windows.scopes() {
        let Some(char_window) = windows.char_window(scope) else {
            continue;
        };
        let ready =
            world
                .get::<WaitingBalloonOps>(char_window)
                .is_some_and(|WaitingBalloonOps(ops)| {
                    let makes_side_auto = ops.iter().any(WaitingBalloonOp::makes_side_auto);
                    !op_waits(world, &windows, scope, char_window, makes_side_auto)
                });
        if !ready {
            continue;
        }
        let Some(WaitingBalloonOps(ops)) = world.entity_mut(char_window).take() else {
            continue;
        };
        for op in ops {
            let name = op.name();
            match op {
                WaitingBalloonOp::Script { command, landed } => {
                    // 標準の位置の材料（`StandardSizes`）は預けたときに書いてある。ここで書くと、
                    // その後にシェルやバルーンの切り替えが採寸の値で書いた分を消す。
                    place_script_balloon(
                        world,
                        seat,
                        &windows,
                        scope,
                        char_window,
                        command,
                        landed,
                    );
                }
                WaitingBalloonOp::Reset { trigger, .. } => {
                    reset_waited_balloon(world, seat, &windows, scope, trigger);
                }
                WaitingBalloonOp::Face { wp, .. } => {
                    place_face_windowposition(world, seat, Some(&windows), scope, wp);
                }
            }
            info!(
                event = "balloon_op_applied",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                op = name,
                "預けたバルーンの操作を当てた"
            );
        }
    }
}

#[cfg(test)]
#[path = "waiting_balloon_ops_tests.rs"]
mod tests;
