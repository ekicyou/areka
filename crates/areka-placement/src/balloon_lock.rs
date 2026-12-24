//! スコープごとの「バルーンの動かせない指定」の帳簿と、バルーンの窓の
//! `DragConfig.move_window` の書き手。
//!
//! 帳簿は descript の段（ゴースト・シェルの `balloon.dontmove`）と台本の lock
//! （`\![lock,balloonmove]`）を分けて持つ。unlock は台本の分だけを解くので、descript の段が
//! 禁止している間は unlock で動かせるようにならない。
//!
//! 窓を作った後にバルーンの窓の `move_window` を書くのは [`sync_balloon_drag_writer`] だけ。
//! `enabled` と閾値は触らない（クリック・選択肢・リンク・スクロールは今どおり）。

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::WindowHandle;
use wintf::ecs::drag::{DragConfig, WindowDragContextResource, WindowDragging};

use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{put_seat_state, seat_state, seat_state_or_default};
use super::spawn::{BalloonWindowMarker, GhostWindowMarker};

// 外へはテストのビルド（`test-support`）でだけ開く。crate の中は記録に使う（道と名前は同じ）。
// 本番は型の名前を書かない（`hold_reason` の戻りで読むだけ）ので、型は crate のテストにだけ開く。
#[cfg(all(test, not(feature = "test-support")))]
pub(crate) use test_open::HoldReason;
#[cfg(not(feature = "test-support"))]
pub(crate) use test_open::hold_reason;
#[cfg(feature = "test-support")]
pub use test_open::{HoldReason, hold_reason};

mod test_open {
    use super::BalloonLockLedger;

    /// 止めた理由（記録に出す）。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct HoldReason {
        pub descript: bool,
        pub script: bool,
    }

    /// 動かせないなら理由、動かせるなら `None`。
    pub fn hold_reason(ledger: &BalloonLockLedger, scope: u32) -> Option<HoldReason> {
        let reason = HoldReason {
            descript: ledger.descript.contains(&scope),
            script: ledger.script.contains(&scope),
        };
        (reason.descript || reason.script).then_some(reason)
    }
}

/// スコープごとの動かせない指定の帳簿。
#[derive(Component, Debug, Default)]
pub struct BalloonLockLedger {
    descript: BTreeSet<u32>,
    script: BTreeSet<u32>,
}

impl BalloonLockLedger {
    pub(crate) fn lock_descript(&mut self, scope: u32) {
        self.descript.insert(scope);
    }

    /// 片付けたスコープを descript の段と台本の段の両方から外す。
    pub(crate) fn forget_scope(&mut self, scope: u32) {
        self.descript.remove(&scope);
        self.script.remove(&scope);
    }
}

/// 起動（窓を作る閉包・`seed_sticky_descript` の直後）: 席の帳簿を新しく据え、書き手を呼ぶ。
/// 窓に受け手は付けない（バルーンの窓の受け手は今の `OnDrag`・`OnDragEnd` のまま）。
pub fn seed_balloon_lock(world: &mut World, seat: GhostSeatId, descript: &BTreeSet<u32>) {
    put_seat_state(
        world,
        seat,
        BalloonLockLedger {
            descript: descript.clone(),
            script: BTreeSet::new(),
        },
    );
    sync_balloon_drag_writer(world);
}

/// 席の帳簿。無ければ記録して空の帳簿を据える（席の entity が無ければ `None`）。
fn ledger_or_seed<'w>(
    world: &'w mut World,
    seat: GhostSeatId,
    scope: Option<u32>,
    directive: &'static str,
) -> Option<Mut<'w, BalloonLockLedger>> {
    if seat_state::<BalloonLockLedger>(world, seat).is_none() {
        warn!(
            event = "balloon_lock_ledger_missing",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            directive
        );
    }
    seat_state_or_default::<BalloonLockLedger>(world, seat)
}

/// シェルの切り替えの後始末: 席の descript の段だけを取り替え、台本の lock は保ち、書き手を呼ぶ。
pub fn replace_balloon_lock_descript(
    world: &mut World,
    seat: GhostSeatId,
    descript: &BTreeSet<u32>,
) {
    if let Some(mut ledger) = ledger_or_seed(world, seat, None, "descript_replace") {
        ledger.descript = descript.clone();
    }
    sync_balloon_drag_writer(world);
}

/// 台本の lock（`locked: true`）・unlock（`false`）を席の `scope` にだけ当て、記録し、書き手を呼ぶ。
/// 帳簿が無ければ空の帳簿を据えてから当てる。
pub fn apply_script_balloon_lock(world: &mut World, seat: GhostSeatId, scope: u32, locked: bool) {
    let ghost = seat_ghost_name(world, seat).to_owned();
    let Some(mut ledger) = ledger_or_seed(world, seat, Some(scope), "script") else {
        return;
    };
    if locked {
        ledger.script.insert(scope);
        info!(event = "balloon_move_locked", seat = %seat, ghost, scope);
    } else {
        let was_locked = ledger.script.remove(&scope);
        info!(event = "balloon_move_unlocked", seat = %seat, ghost, scope, was_locked);
        if ledger.descript.contains(&scope) {
            info!(event = "balloon_move_unlock_held", seat = %seat, ghost, scope);
        }
    }
    sync_balloon_drag_writer(world);
}

/// すべてのバルーンの窓の `DragConfig.move_window` を窓の席の帳簿から付け直す（書き手は 1 か所）。
/// 帳簿が無ければ全部動かせる。
pub(crate) fn sync_balloon_drag_writer(world: &mut World) {
    let mut query = world.query::<(Entity, Option<&GhostWindowMarker>, &BalloonWindowMarker)>();
    let writes: Vec<(Entity, bool)> = query
        .iter(world)
        .map(|(window, seat, marker)| {
            let locked = seat
                .and_then(|m| seat_state::<BalloonLockLedger>(world, m.seat))
                .zip(u32::try_from(marker.scope).ok())
                .is_some_and(|(l, s)| hold_reason(l, s).is_some());
            (window, !locked)
        })
        .collect();
    for (window, moves) in writes {
        if let Some(mut drag) = world.get_mut::<DragConfig>(window) {
            drag.move_window = moves;
        }
    }
}

/// `on_balloon_drag` の入口の見張り: このドラッグを止めているか。
/// wintf がドラッグの始まりに控えた `WindowDragContextResource` の `hwnd` がこの窓のものなら
/// 控えの `move_window` で決める。控えが消えた後（`hwnd: None`・`move_window: false`）や
/// 別の窓のものなら、控えを読まずにこの窓の今の `DragConfig.move_window` で決める
/// （先例 `sticky_follow::drag_wintf_moves` と同じ縮退）。
pub(crate) fn balloon_drag_held(world: &World, entity: Entity) -> bool {
    let start = world
        .get_resource::<WindowDragContextResource>()
        .and_then(|r| r.get());
    let hwnd = world.get::<WindowHandle>(entity).map(|h| h.as_raw());
    match start {
        Some(ctx) if ctx.hwnd.is_some() && ctx.hwnd.map(|h| h.as_raw()) == hwnd => !ctx.move_window,
        _ => world
            .get::<DragConfig>(entity)
            .is_some_and(|d| !d.move_window),
    }
}

/// 利用者がバルーンの窓を動かしている最中か（動かせない指定で効かないドラッグは含めない）。
pub(crate) fn balloon_dragged(world: &World, entity: Entity) -> bool {
    world.get::<WindowDragging>(entity).is_some() && !balloon_drag_held(world, entity)
}

/// `on_balloon_drag_end` の入口の見張り: [`balloon_drag_held`] と同じ見方で止めたドラッグなら、
/// 終わりのときの帳簿の理由（記録のためだけ）で記録を 1 件残して `true`。
pub(crate) fn end_balloon_drag(world: &World, entity: Entity) -> bool {
    if !balloon_drag_held(world, entity) {
        return false;
    }
    let scope = world.get::<BalloonWindowMarker>(entity).map(|m| m.scope);
    let seat = world.get::<GhostWindowMarker>(entity).map(|m| m.seat);
    let reason = scope
        .and_then(|s| u32::try_from(s).ok())
        .and_then(|s| hold_reason(seat_state::<BalloonLockLedger>(world, seat?)?, s));
    info!(
        event = "balloon_drag_held",
        seat = seat.map(GhostSeatId::get),
        ghost = seat.map_or("", |seat| seat_ghost_name(world, seat)),
        scope = scope.map(|s| s as u64),
        descript = reason.is_some_and(|r| r.descript),
        script = reason.is_some_and(|r| r.script),
    );
    true
}

#[cfg(test)]
#[path = "balloon_lock_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "balloon_lock_drag_tests.rs"]
mod drag_tests;
