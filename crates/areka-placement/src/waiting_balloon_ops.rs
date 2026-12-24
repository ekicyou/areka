//! 拡大率の処理を待つ間に届いた、バルーンを据え直す操作の列（預けて、待ちの終わりに当てる）。
//!
//! 待ちの間は 2 つの窓の大きさと拡大率の時点がそろわないので、その場で据えると、待ちの後に同じ操作を
//! したときと違う位置になる。

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::info;

use super::balloon_settled::BalloonSettled;
use super::face_windowposition::place_face_windowposition;
use super::layout_basis::scope_waits;
use super::reseed::place_waited_shell_balloon;
use super::reset_balloon_pos::{BalloonResetTrigger, reset_waited_balloon};
use super::reset_pos::DefaultPlacementBasis;
use super::script_balloon::{Command, place_script_balloon};
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_state_mut, seat_windows};
use super::spawn::GhostWindows;

/// 預けた操作の列（キャラクターの窓に付き、届いた順に並ぶ。空の列は付けない）。
#[derive(Component, Debug, Default)]
pub struct WaitingBalloonOps(Vec<WaitingBalloonOp>);

/// 待ちの間に席の材料が入れ替わる前の写し（待つスコープのキャラクターの窓に付く）。
///
/// 位置はまだ入れ替える前の材料で据えたままなので、利用者のずらしは写しの標準から測る。
#[derive(Component, Debug, Clone)]
pub(crate) struct BasisBeforeSwap(pub(crate) DefaultPlacementBasis);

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
    /// `restored` は、そのスコープの記憶のずらしの鍵と値だけを持つ。`side_auto` は、新しいシェルで側が
    /// 自動で決まるか。
    Shell {
        restored: Vec<(PersistKey, String)>,
        side_auto: bool,
    },
}

impl WaitingBalloonOp {
    fn name(&self) -> &'static str {
        match self {
            Self::Script { command, .. } => command.name(),
            Self::Reset { .. } => "balloon_pos_reset",
            Self::Face { .. } => "balloon_face_windowposition",
            Self::Shell { .. } => "shell_switch",
        }
    }

    /// バルーンの左右を自動で決める操作か。
    fn makes_side_auto(&self) -> bool {
        match self {
            Self::Script { command, .. } => command.makes_side_auto(),
            Self::Reset { side_auto, .. }
            | Self::Face { side_auto, .. }
            | Self::Shell { side_auto, .. } => *side_auto,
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

/// バルーンを今の位置に据えた材料。待ちの間に席の材料が入れ替わったスコープは、入れ替わる前の写し。
pub(crate) fn placed_basis(
    world: &World,
    seat: GhostSeatId,
    char_window: Entity,
) -> Option<&DefaultPlacementBasis> {
    match world.get::<BasisBeforeSwap>(char_window) {
        Some(BasisBeforeSwap(before)) => Some(before),
        None => seat_state(world, seat),
    }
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
///
/// 初期化とシェルの切り替えが両方あれば、届いた順によらず、切り替えに記憶のずらしを重ねない。
/// 資産づくりが初期化の前に読んだ記憶だと、消したずらしが戻る。
pub(crate) fn defer_op(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    mut op: WaitingBalloonOp,
) {
    info!(
        event = "balloon_op_deferred",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        op = op.name(),
        "拡大率の処理を待つ間に届いたバルーンの操作を預けた"
    );
    let mut entity = world.entity_mut(char_window);
    let mut queue = entity.entry::<WaitingBalloonOps>().or_default();
    let ops = &mut queue.get_mut().0;
    match &mut op {
        WaitingBalloonOp::Reset { .. } => {
            for queued in ops.iter_mut() {
                if let WaitingBalloonOp::Shell { restored, .. } = queued {
                    restored.clear();
                }
            }
        }
        WaitingBalloonOp::Shell { restored, .. } => {
            if ops
                .iter()
                .any(|op| matches!(op, WaitingBalloonOp::Reset { .. }))
            {
                restored.clear();
            }
        }
        WaitingBalloonOp::Script { .. } | WaitingBalloonOp::Face { .. } => {}
    }
    ops.push(op);
}

/// 席の材料の作者の DPI を `author_dpi` へ入れ替え、面の `windowposition` を空ける。入れ替えたら前の値を返す。
///
/// 席に待つ窓があれば、先に材料の写しを控える（既に在る写しは残す）。新しい面で左右が自動になる
/// スコープも席の全部を待つので、どのスコープにも控え、待たずに据えるときと待ちの終わりに外す。
pub fn swap_balloon_author_dpi(
    world: &mut World,
    seat: GhostSeatId,
    author_dpi: u16,
) -> Option<u16> {
    let basis = seat_state::<DefaultPlacementBasis>(world, seat)?;
    if basis.balloon.author_dpi == author_dpi {
        return None;
    }
    let before = BasisBeforeSwap(basis.clone());
    if let Some(windows) = seat_windows(world, seat).cloned() {
        let seat_waits = windows.scopes().any(|s| scope_waits(world, &windows, s));
        for char_window in windows.scopes().filter_map(|s| windows.char_window(s)) {
            if seat_waits || has_waiting_ops(world, char_window) {
                world.entity_mut(char_window).insert_if_new(before.clone());
            }
        }
    }
    let mut basis = seat_state_mut::<DefaultPlacementBasis>(world, seat)?;
    basis.balloon.windowpositions.clear();
    Some(std::mem::replace(&mut basis.balloon.author_dpi, author_dpi))
}

/// 席の材料が入れ替わる前に、今の材料の写しを控える（既に在る写しは残す）。
pub(crate) fn keep_basis_before_swap(world: &mut World, seat: GhostSeatId, char_window: Entity) {
    if let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat).cloned() {
        world
            .entity_mut(char_window)
            .insert_if_new(BasisBeforeSwap(basis));
    }
}

/// 位置を席の今の材料で据え直すので、入れ替える前の写しを外す。
pub(crate) fn forget_basis_before_swap(world: &mut World, char_window: Entity) {
    world.entity_mut(char_window).remove::<BasisBeforeSwap>();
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
        let ops = waiting_ops(world, char_window);
        if ops.is_empty() && world.get::<BasisBeforeSwap>(char_window).is_none() {
            continue;
        }
        let makes_side_auto = ops.iter().any(WaitingBalloonOp::makes_side_auto);
        if op_waits(world, &windows, scope, char_window, makes_side_auto) {
            continue;
        }
        forget_basis_before_swap(world, char_window);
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
                WaitingBalloonOp::Shell { restored, .. } => {
                    place_waited_shell_balloon(world, seat, &windows, scope, &restored);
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
