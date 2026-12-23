//! バルーン位置初期化（`\![execute,resetballoonpos]`・メニュー・近道の 3 つの入口が呼ぶ 1 つの関数）。
//!
//! 標準の位置は、シェルの切り替えが部品を入れ直すのと同じ [`resolve_scopes`] で解き
//! （記憶は重ねず、左右が自動のバルーンの側は決め直す）、同じ [`reinstall_balloon`] で据え直す。材料（[`DefaultPlacementBasis`]）は起動とシェルの切り替えが同じ形で置き、
//! バルーンの面が変わるとその面の `windowposition` へ入れ替わる（`face_windowposition`）。窓の今の DPI で
//! 解くので、同じシェル・同じ面・同じ拡大率なら同じ位置になる。
//! 記憶のずらしの鍵は戻せた全スコープの分を集めて 1 回で消す（次の起動はキーワードから標準を
//! 導き直す）。
//! キャラクターの窓・`Anchored`・`AnchorSource`・窓の組の帳簿には触らない。

use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::world::World;
use tracing::{info, warn};
use wintf::ecs::WindowPos;

use super::persist::forget_entries;
use super::reseed::{
    Layer, SideRule, SizeSource, StandardScope, reinstall_balloon, resolve_scopes,
};
use super::reset_pos::DefaultPlacementBasis;
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_windows};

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

    let resolved = resolve_scopes(
        world,
        &windows,
        &basis.source,
        &basis.balloon,
        Layer::Script,
        SizeSource::Window,
        SideRule::Decide,
    );
    for scope in windows.scopes() {
        if !resolved.iter().any(|s| s.running.input.scope == scope) {
            warn!(
                event = "balloon_pos_reset_skipped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                reason = "not_resolved",
                trigger = trigger.as_str(),
                "標準の位置を解けないスコープのバルーンは戻さない"
            );
        }
    }

    let mut forget = Vec::new();
    for StandardScope {
        running,
        placement,
        settled,
    } in resolved
    {
        let scope = running.input.scope;
        let base = placement.balloon_offset_base;
        reinstall_balloon(world, &running, &placement, settled);
        let scope_u32 = scope as u32;
        forget.extend([Axis::X, Axis::Y].map(|axis| PersistKey::BalloonOffset {
            scope: scope_u32,
            axis,
        }));
        forget.push(PersistKey::BalloonOffsetZoom { scope: scope_u32 });
        let to = world
            .get::<WindowPos>(running.balloon_window)
            .and_then(|wp| wp.position);
        info!(
            event = "balloon_pos_reset",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            to_x = to.map(|p| p.x),
            to_y = to.map(|p| p.y),
            offset_x = base.offset.x,
            offset_y = base.offset.y,
            trigger = trigger.as_str(),
            "バルーンを標準の位置へ戻した"
        );
    }
    let reset = !forget.is_empty();
    if reset {
        // 記憶のずらしの鍵を 1 回で消す（次の起動もキーワードから標準の位置に出る）。
        forget_entries(world, seat, forget);
    }
    reset
}
