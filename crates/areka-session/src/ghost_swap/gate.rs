//! ゴーストごとの門（再生の開始と終わりを順番の状態機械へ伝える）と、門の鍵の発行・席への結び。

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use areka_ghost::{Admission, TalkGate};
use areka_interface::swap_board::board::{Admitted, Board, GateKey, Lane, Removed, SwitchCause};
use areka_interface::swap_board::{SwapBoard, lock};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_runtime::talk_clock::TalkClock;
use areka_talk::{StartTalk, TalkId};
use bevy_ecs::world::World;
use dola::TimePoint;

use super::GhostSwap;

/// 実行系 1 つぶんの門（dispatcher のスレッドが持ち、落ちる時に鍵を退かせる）。
struct SeatGate {
    board: Arc<Mutex<Board>>,
    key: GateKey,
    clock: TalkClock,
    /// 最後の開始のゴースト（鍵を退かせる時の記録が使う）。
    ghost: RefCell<String>,
}

impl SeatGate {
    /// 1 つの錠の中で状態を変え、番が変わったか `wakes` が真なら、錠を放してから進行役を 1 回起こす。
    fn change<R>(
        &self,
        f: impl FnOnce(&mut Board, TimePoint) -> R,
        wakes: impl FnOnce(&R) -> bool,
    ) -> (R, Option<GhostSeatId>) {
        let (answer, seat, turned) = {
            let mut board = lock(&self.board);
            let now = self.clock.now();
            let before = board.turn_due(now);
            let answer = f(&mut board, now);
            let turned = board.turn_due(now) != before;
            (answer, board.seat_of(self.key), turned)
        };
        if turned || wakes(&answer) {
            areka_actor::delivered();
        }
        (answer, seat)
    }
}

impl TalkGate for SeatGate {
    fn admit(&self, start: &StartTalk) -> Admission {
        let ghost = &start.meta.runner.name;
        self.ghost.borrow_mut().clone_from(ghost);
        // 番が変わらなくても、持ち主の操作と待ち合う開始は進行役が捨てるので、持ったら必ず起こす。
        let (admitted, seat) = self.change(
            |board, now| board.admit(self.key, start, now),
            |admitted| matches!(admitted, Admitted::Hold { .. }),
        );
        let (answer, position, superseded) = match admitted {
            Admitted::Pass { superseded } => (Admission::Pass, None, superseded),
            Admitted::Hold {
                position,
                superseded,
            } => (Admission::Hold, Some(position), superseded),
        };
        if let Some(position) = position
            && Lane::of(start) == Lane::Answer
        {
            tracing::info!(
                event = "ghost_swap_answer_queued",
                seat = seat.map(GhostSeatId::get),
                ghost = %ghost,
                talk_id = start.talk_id.0,
                position,
                dropped = superseded.map(|old| old.0),
                "[ghost_swap] 別のゴーストへの返事を返事の列へ入れた"
            );
        } else if let Some(old) = superseded {
            tracing::info!(
                event = "ghost_swap_superseded",
                seat = seat.map(GhostSeatId::get),
                ghost = %ghost,
                talk_id = old.0,
                new_talk_id = start.talk_id.0,
                position,
                reason = "new_start",
                "[ghost_swap] 待っていた台本を同じゴーストの新しい台本が置き換えた"
            );
        } else if let Some(position) = position {
            tracing::info!(
                event = "ghost_swap_queued",
                seat = seat.map(GhostSeatId::get),
                ghost = %ghost,
                talk_id = start.talk_id.0,
                position,
                "[ghost_swap] 台本を待ち行列へ入れた"
            );
        }
        answer
    }

    fn ended(&self, talk_id: TalkId) {
        self.change(|board, now| board.ended(self.key, talk_id, now), |_| false);
    }
}

impl Drop for SeatGate {
    fn drop(&mut self) {
        let (removed, seat) = {
            let mut board = lock(&self.board);
            let seat = board.seat_of(self.key);
            (board.retire(self.key), seat)
        };
        record_removed(&removed, seat, &self.ghost.borrow());
        areka_actor::delivered();
    }
}

/// 実行系を起こす前に鍵を発行して門を作る（置き場が無ければ `None`＝門なしで起きる）。
///
/// 鍵は [`bind_pending`] が席へ結ぶまで置き場が預かる。
pub(crate) fn enroll(world: &mut World) -> Option<Box<dyn TalkGate>> {
    let board = Arc::clone(&world.get_resource::<SwapBoard>()?.0);
    let mut swap = world.get_resource_mut::<GhostSwap>()?;
    let key = lock(&board).enroll();
    swap.pending = Some(key);
    Some(Box::new(SeatGate {
        board,
        key,
        clock: swap.clock.clone(),
        ghost: RefCell::default(),
    }))
}

/// 起動に失敗した実行系の預かった鍵を捨てる（鍵を退かせるのは落ちた門）。
pub(crate) fn discard_pending(world: &mut World) {
    if let Some(mut swap) = world.get_resource_mut::<GhostSwap>() {
        swap.pending = None;
    }
}

/// 預かった鍵を席へ結び、席の窓とマウスの知らせを今の状態に合わせ、進行役を起こす
/// （席を据える所が呼ぶ）。
pub(crate) fn bind_pending(world: &mut World, seat: GhostSeatId) {
    let pending = world
        .get_resource_mut::<GhostSwap>()
        .and_then(|mut swap| swap.pending.take());
    let (Some(key), Some(board)) = (pending, world.get_resource::<SwapBoard>()) else {
        return;
    };
    let removed = lock(&board.0).bind(key, seat);
    record_removed(&removed, Some(seat), seat_ghost_name(world, seat));
    super::windows::sync_seat(world, seat);
    areka_actor::delivered();
}

/// 実行系が止まったゴーストの、待ち行列と予約から外れた物を記録する。
pub(super) fn record_removed(removed: &Removed, seat: Option<GhostSeatId>, ghost: &str) {
    for held in &removed.held {
        tracing::info!(
            event = "ghost_swap_dropped",
            seat = seat.map(GhostSeatId::get),
            ghost,
            talk_id = held.talk_id.0,
            reason = "owner_stopped",
            "[ghost_swap] 持ち主が止まったので、待っていた台本を再生せずに外した"
        );
    }
    if let Some((_, cause)) = removed.handover {
        record_handover_removed(cause, seat, ghost, "target_stopped");
    }
}

/// 外れた表示の切り替えの予約を記録する（`seat`・`ghost` は予約の相手）。
pub(super) fn record_handover_removed(
    cause: SwitchCause,
    seat: Option<GhostSeatId>,
    ghost: &str,
    reason: &'static str,
) {
    tracing::info!(
        event = "ghost_swap_switch_refused",
        seat = seat.map(GhostSeatId::get),
        ghost,
        cause = ?cause,
        reason,
        "[ghost_swap] 表示の切り替えの予約を外した"
    );
}

#[cfg(test)]
#[path = "gate_tests.rs"]
pub(super) mod tests;
