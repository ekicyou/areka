//! 移動の終わりの種から知らせを作り、kanade へ渡す。

use areka_interface::seat_ghost::seat_kanade;
use areka_interface::swap_board::withholds_events;
use areka_kanade::{KanadeMsg, MoveCompleteNotice, MoveFinished, MoveResult};
use areka_placement::resolver::PointPx;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_talk::FlowId;
use bevy_ecs::world::World;
use dola::TimePoint;
use tracing::{info, warn};

use super::timed_move::{MoveEndKind, MoveEnded};
use crate::move_cue::{MoveMode, ReleaseToken};

/// 種の知らせの中身。ID の無い移動は `None`。
fn notice_of(ended: &MoveEnded) -> Option<MoveCompleteNotice> {
    let (MoveMode::Sync { event } | MoveMode::Async { event }) = &ended.mode;
    let pair = |p: PointPx| (p.x, p.y);
    Some(MoveCompleteNotice {
        id: event.clone()?,
        scope: ended.scope,
        result: match ended.kind {
            MoveEndKind::Arrived => MoveResult::Complete,
            _ => MoveResult::Canceled,
        },
        position: ended.position.map(pair),
        remaining: ended.remaining.map(pair),
        elapsed_ms: u64::try_from(ended.elapsed.to_std().as_millis()).unwrap_or(u64::MAX),
    })
}

/// ID つきの移動の終わりを席の kanade へ送る。同期の移動は区切りを解く取っ手を添える。ID の無い移動は
/// 送らず、札があれば終わり方を理由に解く。席へのイベントを止めている間と、送れなかったときは、`now` に区切りを解く。
pub(super) fn send_move_finished(
    world: &World,
    seat: GhostSeatId,
    ended: MoveEnded,
    now: TimePoint,
) {
    let Some(notice) = notice_of(&ended) else {
        if let Some(token) = ended.release {
            token.discard(ended.kind.reason());
        }
        return;
    };
    if withholds_events(world, seat) {
        let released = ended
            .release
            .map(|token| token.hand_over().release(now).is_ok());
        info!(
            event = "ghost_swap_event_withheld",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            name = notice.event_name(),
            ?released,
            "[ghost_swap] 席へのイベントを止めているので移動の終わりの知らせを送らない——区切りがあれば解く"
        );
        if released == Some(false) {
            warn!(
                event = "move_release_send_failed",
                seat = %seat,
                "[ghost_swap] 区切りを解く指示を配り手へ送れなかった"
            );
        }
        return;
    }
    let finished = MoveFinished {
        flow: ended.stamp.flow,
        notice,
        release: ended.release.map(ReleaseToken::hand_over),
    };
    let message = KanadeMsg::MoveFinished(finished);
    let unsent = match seat_kanade(world, seat) {
        Some(kanade) => kanade.send(message).err().map(|e| e.0),
        None => Some(message),
    };
    let Some(KanadeMsg::MoveFinished(finished)) = unsent else {
        return;
    };
    let released = finished.release.map(|handle| handle.release(now).is_ok());
    warn!(
        event = "move_complete_send_failed",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope = ended.scope,
        talk = ?ended.stamp.flow.and_then(FlowId::main_talk),
        ?released,
        at = ?now,
        flow = ended.stamp.flow.and_then(FlowId::parallel).map(tracing::field::debug),
        "移動の終わりの知らせを kanade へ送れなかった——区切りがあれば解く"
    );
}

#[cfg(test)]
#[path = "move_complete_tests.rs"]
mod tests;
