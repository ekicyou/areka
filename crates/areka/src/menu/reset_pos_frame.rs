//! 右クリックメニューの「シェル位置初期化」の葉。
//!
//! 選ぶと `OnResetWindowPos` を答えの受け手つきで kanade へ送り、受け手を [`PendingResetRaise`]
//! （席ごとに高々 1 つ）に置く。毎 tick の [`poll_reset_raise`] が答えを覗き、[`decide_reset`] の分類で
//! 並べ直すかを決める。台本が返ればゴーストに任せて並べ直さず、それ以外の答えでは並べ直す。並べ直しは
//! 直接ではなく [`request_reset`] で SHIORI の既定位置を照会してから行う。待つ時間に上限は設けない
//! （kanade は答えを 1 回必ず返し、会話が終われば受け手が切れる）。

use std::rc::Rc;

use areka_actor::{ReplyError, ReplyReceiver, reply_channel};
use areka_kanade::{KanadeMsg, RaiseOutcome, ShioriMethod};
use bevy_ecs::world::World;
use tracing::{info, warn};

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_runtime::frame::request_reset;
use areka_session::ghost_session::GhostSeats;

/// 「シェル位置初期化」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::ResetPosition, Rc::new(reset_pos_item));
}

/// 「シェル位置初期化」を選べるか。窓の組が在り、その席が答えを待っていないとき
/// （動作は再入を拒まないので、待っている間はここで灰色にする）。
pub(crate) fn reset_position_enabled(world: &World, seat: GhostSeatId) -> bool {
    seat_windows(world, seat).is_some()
        && !world
            .get_non_send::<PendingResetRaise>()
            .is_some_and(|pending| pending.0.iter().any(|(s, _)| *s == seat))
}

/// 「シェル位置初期化」の葉。
fn reset_pos_item(world: &World, menu: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::ResetPosition).to_string(),
        caption_resource: captions::resource_for(Frame::ResetPosition),
        enabled: reset_position_enabled(world, menu.seat),
        checked: None,
        icon: Some(icons::of_frame(Frame::ResetPosition)),
        body: ItemBody::Action(Rc::new(|world: &mut World, menu: &MenuContext| {
            raise_reset_window_pos(world, menu.seat)
        })),
    }
}

/// `OnResetWindowPos` の答えの受け手を送った席と組にした並び（NonSend・席ごとに高々 1 つ）。
/// 在る間はどれかの席が答えを待っている（空になれば外す）。
pub(crate) struct PendingResetRaise(pub(crate) Vec<(GhostSeatId, ReplyReceiver<RaiseOutcome>)>);

/// 答えを覗いた結果の決め。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetDecision {
    /// まだ答えが無い。
    Wait,
    /// 並べ直す。
    Reset,
    /// 並べ直さない。
    Leave,
}

/// 答えの分類（純粋）。まだ → 待つ、台本 → 並べ直さない、受け手が切れた → 並べ直さない、
/// それ以外（返事なし・`NotSteady`・`NotAllowed`・`Failed`）→ 並べ直す。
pub(crate) fn decide_reset(outcome: Result<Option<RaiseOutcome>, ReplyError>) -> ResetDecision {
    match outcome {
        Ok(None) => ResetDecision::Wait,
        Ok(Some(RaiseOutcome::Script)) | Err(_) => ResetDecision::Leave,
        Ok(Some(
            RaiseOutcome::NoReply
            | RaiseOutcome::NotSteady
            | RaiseOutcome::NotAllowed
            | RaiseOutcome::Failed,
        )) => ResetDecision::Reset,
    }
}

/// 項目の動作: `OnResetWindowPos` を GET・答えの受け手つきで送り、受け手を置く。
/// 送り口が無い・送れないときは答えが無いのと同じく `warn!` のうえ並べ直す。
pub(crate) fn raise_reset_window_pos(world: &mut World, seat: GhostSeatId) {
    let (tx, rx) = reply_channel();
    let sent = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|session| session.kanade())
        .is_some_and(|k| {
            k.send(KanadeMsg::RaiseEvent {
                id: "OnResetWindowPos".to_owned(),
                references: vec![],
                method: ShioriMethod::Get,
                reply: Some(tx),
            })
            .is_ok()
        });
    if sent {
        match world.get_non_send_mut::<PendingResetRaise>() {
            Some(mut pending) => pending.0.push((seat, rx)),
            None => world.insert_non_send(PendingResetRaise(vec![(seat, rx)])),
        }
        return;
    }
    warn!(
        event = "reset_pos_menu_outcome",
        outcome = "not_sent",
        seat = %seat,
        "OnResetWindowPos を送れなかった（kanade の送り口が無い）——既定の位置へ並べ直す"
    );
    request_reset(world, seat);
}

/// 毎 tick、席ごとの答えの受け手を覗く（`Input` の段の排他の system）。答えが来た席は受け手を外し、
/// 分類を `reset_pos_menu_outcome` に記録して、決めどおりにその席を並べ直す。
pub(crate) fn poll_reset_raise(world: &mut World) {
    let Some(mut pending) = world.get_non_send_mut::<PendingResetRaise>() else {
        return;
    };
    let mut answered = Vec::new();
    pending.0.retain(|(seat, rx)| match rx.try_recv() {
        Ok(None) => true,
        outcome => {
            answered.push((*seat, outcome));
            false
        }
    });
    if pending.0.is_empty() {
        world.remove_non_send::<PendingResetRaise>();
    }
    for (seat, outcome) in answered {
        log_outcome(seat, &outcome);
        if decide_reset(outcome) == ResetDecision::Reset {
            request_reset(world, seat);
        }
    }
}

fn log_outcome(seat: GhostSeatId, outcome: &Result<Option<RaiseOutcome>, ReplyError>) {
    match outcome {
        Ok(None) => {}
        Ok(Some(RaiseOutcome::Script)) => info!(
            event = "reset_pos_menu_outcome",
            outcome = "script",
            seat = %seat,
            "OnResetWindowPos に台本が返った——並べ直さない（台本は kanade が再生する）"
        ),
        Ok(Some(RaiseOutcome::NoReply)) => info!(
            event = "reset_pos_menu_outcome",
            outcome = "no_reply",
            seat = %seat,
            "OnResetWindowPos に返事が無い——既定の位置へ並べ直す"
        ),
        Ok(Some(other)) => warn!(
            event = "reset_pos_menu_outcome",
            outcome = ?other,
            seat = %seat,
            "OnResetWindowPos が送られなかった・往復が失敗した——既定の位置へ並べ直す"
        ),
        Err(err) => warn!(
            event = "reset_pos_menu_outcome",
            outcome = "dropped",
            seat = %seat,
            %err,
            "OnResetWindowPos の答えの受け手が切れた（会話が終わった）——並べ直さない"
        ),
    }
}

#[cfg(test)]
#[path = "reset_pos_frame_tests.rs"]
mod tests;
