//! バルーン位置初期化（`\![execute,resetballoonpos]`・メニュー・近道の 3 つの入口が呼ぶ 1 つの関数）。
//!
//! 標準の位置は、シェルの切り替えが部品を入れ直すのと同じ [`resolve_scopes`] で解き
//! （記憶は重ねず、左右が自動のバルーンの側は決め直す）、同じ [`install_balloon`] で据え直す。材料（[`DefaultPlacementBasis`]）は起動とシェルの切り替えが同じ形で置き、
//! バルーンの面が変わるとその面の `windowposition` へ入れ替わる（`face_windowposition`）。窓の反映ずみの
//! 拡大率で解くので、同じシェル・同じ面・同じ拡大率なら同じ位置になる。
//! 拡大率の処理を待つスコープは据え直しだけを預け、待ちの終わりに当てる（`waiting_balloon_ops`）。
//! 記憶のずらしの鍵は戻せた全スコープの分を集めて 1 回で消す（次の起動はキーワードから標準を
//! 導き直す）。
//! キャラクターの窓・`Anchored`・`AnchorSource`・窓の組の帳簿には触らない。

use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::world::World;
use tracing::{info, warn};
use wintf::ecs::WindowPos;

use super::diag::PlacementRoute;
use super::display_scaling::write_standard_sizes;
use super::persist::forget_entries;
use super::reseed::{Layer, SideRule, SizeSource, StandardScope, install_balloon, resolve_scopes};
use super::reset_pos::DefaultPlacementBasis;
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_windows};
use super::spawn::GhostWindows;
use super::waiting_balloon_ops::{
    WaitingBalloonOp, defer_op, forget_basis_before_swap, has_waiting_ops, op_waits,
};

/// 初期化のきっかけ（ログの `trigger` 欄）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonResetTrigger {
    Script,
    Menu,
    Shortcut,
}

impl BalloonResetTrigger {
    fn as_str(self) -> &'static str {
        match self {
            Self::Script => "script",
            Self::Menu => "menu",
            Self::Shortcut => "shortcut",
        }
    }
}

/// すべてのバルーンを各キャラクターの窓に対する標準の位置へ戻し、記憶の鍵を消す。1 つでも戻せたら真。
///
/// 拡大率の処理を待つスコープは据え直しを預け（戻せたと数える）、記憶の鍵はその場で消す。
///
/// 材料（[`DefaultPlacementBasis`]・席の窓の正本）が無ければ
/// `warn!(event = "balloon_pos_reset_skipped", reason)` を出して何もしない。標準の位置を解けなかった
/// スコープは同じ語の `warn!`（scope・reason）で外し、残りを戻す。
pub fn reset_balloon_positions(
    world: &mut World,
    seat: GhostSeatId,
    trigger: BalloonResetTrigger,
) -> bool {
    let skipped = |reason: &str| {
        warn!(
            event = "balloon_pos_reset_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason,
            trigger = trigger.as_str(),
            "バルーン位置初期化の材料が無いので何もしない"
        );
        false
    };
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat).cloned() else {
        return skipped("no_default_basis");
    };
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return skipped("no_ghost_windows");
    };

    let resolved = resolve_reset(world, &windows, &basis);
    for scope in windows.scopes() {
        if !resolved.iter().any(|s| s.running.input.scope == scope) {
            warn_unresolved(world, seat, scope, trigger, "not_resolved");
        }
    }

    let mut forget = Vec::new();
    for standard in resolved {
        let scope = standard.running.input.scope;
        let char_window = standard.running.char_window;
        let balloon_window = standard.running.balloon_window;
        let side_auto = standard.settled.by_auto;
        if has_waiting_ops(world, char_window)
            || op_waits(world, &windows, scope, char_window, side_auto)
        {
            let op = WaitingBalloonOp::Reset { trigger, side_auto };
            defer_op(world, seat, scope, char_window, op);
        } else {
            place_standard(world, seat, standard, trigger);
            forget_basis_before_swap(world, char_window);
        }
        write_standard_sizes(world, char_window, balloon_window);
        forget.extend(shift_keys(scope));
    }
    let reset = !forget.is_empty();
    if reset {
        // 預けた分もここで消す。当てるときに消すと、待ちの間に離した位置の記憶が失われる。
        forget_entries(world, seat, forget);
    }
    reset
}

/// 利用者のずらしの記憶の鍵。
pub(crate) fn shift_keys(scope: usize) -> [PersistKey; 3] {
    let scope = scope as u32;
    let offset = |axis| PersistKey::BalloonOffset { scope, axis };
    [
        offset(Axis::X),
        offset(Axis::Y),
        PersistKey::BalloonOffsetZoom { scope },
    ]
}

/// 預けた初期化を当てる。今の窓の状態で標準の位置を解き、`scope` のバルーンを据え直す。
///
/// 記憶の鍵と標準の位置の材料（`StandardSizes`）には触らない（預けたときに済んでいる）。
pub(crate) fn reset_waited_balloon(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
    trigger: BalloonResetTrigger,
) {
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat) else {
        return warn_unresolved(world, seat, scope, trigger, "no_default_basis");
    };
    let standard = resolve_reset(world, windows, basis)
        .into_iter()
        .find(|s| s.running.input.scope == scope);
    match standard {
        Some(standard) => place_standard(world, seat, standard, trigger),
        None => warn_unresolved(world, seat, scope, trigger, "not_resolved"),
    }
}

fn resolve_reset(
    world: &World,
    windows: &GhostWindows,
    basis: &DefaultPlacementBasis,
) -> Vec<StandardScope> {
    resolve_scopes(
        world,
        windows,
        &basis.source,
        &basis.balloon,
        Layer::Script,
        SizeSource::Window,
        SideRule::Decide,
    )
}

/// 1 つのスコープのバルーンを標準の位置へ据え直す。
fn place_standard(
    world: &mut World,
    seat: GhostSeatId,
    standard: StandardScope,
    trigger: BalloonResetTrigger,
) {
    let StandardScope {
        running,
        placement,
        settled,
    } = standard;
    install_balloon(
        world,
        &running,
        &placement,
        settled,
        PlacementRoute::Restore,
    );
    let offset = placement.balloon_offset_base.offset;
    let to = world
        .get::<WindowPos>(running.balloon_window)
        .and_then(|wp| wp.position);
    info!(
        event = "balloon_pos_reset",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope = running.input.scope,
        to_x = to.map(|p| p.x),
        to_y = to.map(|p| p.y),
        offset_x = offset.x,
        offset_y = offset.y,
        trigger = trigger.as_str(),
        "バルーンを標準の位置へ戻した"
    );
}

fn warn_unresolved(
    world: &World,
    seat: GhostSeatId,
    scope: usize,
    trigger: BalloonResetTrigger,
    reason: &str,
) {
    warn!(
        event = "balloon_pos_reset_skipped",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        reason,
        trigger = trigger.as_str(),
        "標準の位置を解けないスコープのバルーンは戻さない"
    );
}
