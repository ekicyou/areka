//! 他のゴーストへのイベントの送りと、1 つのタグの結果をまとめた失敗のイベント。

use std::sync::Arc;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_kanade::{KanadeMsg, OtherGhostEvent, OtherGhostOutcome, ShioriMethod};
use areka_placement::seat::{GhostSeatId, in_seat_map_mut, seat_ghost_name, seats_in_map};
use areka_runtime::other_ghost_cue::{OtherGhostSend, OtherGhostVerb};
use bevy_ecs::world::World;

use crate::ghost_session::GhostSeats;
use crate::other_ghost_failure::{Failure, FailureReason, failure_references, reason_of};
use crate::other_ghost_line::OtherGhostLink;
use crate::other_ghost_notice::recipients;
use crate::other_ghost_target::{Target, resolve};
use crate::seat_arrival::seat_face;

/// 1 つのタグの控え（送り手の席の中でタグを汲んだ順に並ぶ）。
pub(crate) struct PendingTag {
    verb: OtherGhostVerb,
    event: String,
    references: Arc<[Arc<str>]>,
    /// 書いた順（全員のときは起きた順）の宛先。
    slots: Vec<Slot>,
}

impl PendingTag {
    /// 宛先の数（捨てるときの記録に使う）。
    pub(crate) fn recipient_count(&self) -> usize {
        self.slots.len()
    }

    fn settled(&self) -> bool {
        !self
            .slots
            .iter()
            .any(|slot| matches!(slot, Slot::Waiting { .. }))
    }
}

enum Slot {
    Done,
    Failed(Failure),
    Waiting {
        written: String,
        receiver: GhostSeatId,
        receiver_sakura: String,
        reply: ReplyReceiver<OtherGhostOutcome>,
    },
}

/// 宛先へイベントを送り、控えを送り手の席に置く（返事は待たない）。
pub(crate) fn on_send(world: &mut World, sender: GhostSeatId, send: OtherGhostSend) {
    let targets = resolve(world, sender, &send.targets, &send.event);
    if targets.is_empty() {
        tracing::debug!(
            event = "other_ghost_no_recipient",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            other_event = %send.event,
            "[other_ghost_raise] 受け手が居ないので送らず、失敗も送らない"
        );
        return;
    }
    let from: Arc<str> = seat_face(world, sender).sakura_name.into();
    let slots = targets
        .into_iter()
        .map(|target| match target {
            Target::Seat(seat) => send_to(world, sender, seat, &send, &from),
            Target::Missing { written } | Target::Unacceptable { written, .. } => {
                Slot::Failed(Failure {
                    reason: FailureReason::NotFound,
                    name: written,
                })
            }
        })
        .collect();
    let tag = PendingTag {
        verb: send.verb,
        event: send.event,
        references: send.references,
        slots,
    };
    match in_seat_map_mut::<OtherGhostLink>(world, sender) {
        Some(link) => link.pending.push(tag),
        None => tracing::info!(
            event = "other_ghost_pending_dropped",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            recipients = tag.recipient_count(),
            "[other_ghost_raise] 送り手の席の項目が無いので控えを捨てた"
        ),
    }
}

fn send_to(
    world: &World,
    sender: GhostSeatId,
    seat: GhostSeatId,
    send: &OtherGhostSend,
    from: &Arc<str>,
) -> Slot {
    let written = seat_ghost_name(world, seat).to_owned();
    let method = match send.verb {
        OtherGhostVerb::Raise => ShioriMethod::Get,
        OtherGhostVerb::Notify => ShioriMethod::Notify,
    };
    let (reply_tx, reply) = reply_channel();
    let msg = KanadeMsg::OtherGhostEvent(OtherGhostEvent {
        id: send.event.clone(),
        references: Arc::clone(&send.references),
        method,
        from: Some(Arc::clone(from)),
        level: send.level,
        reply: Some(reply_tx),
    });
    if !send_kanade(world, seat, msg) {
        tracing::warn!(
            event = "other_ghost_event_send_failed",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            receiver = %seat,
            receiver_ghost = %written,
            other_event = %send.event,
            "[other_ghost_raise] 受け手の kanade へ送れなかった——notfound にする"
        );
        return Slot::Failed(Failure {
            reason: FailureReason::NotFound,
            name: written,
        });
    }
    tracing::debug!(
        event = "other_ghost_event_sent",
        seat = %sender,
        ghost = %seat_ghost_name(world, sender),
        receiver = %seat,
        receiver_ghost = %written,
        other_event = %send.event,
        method = ?method,
        "[other_ghost_raise] 受け手へイベントを送った"
    );
    Slot::Waiting {
        written,
        receiver: seat,
        receiver_sakura: seat_face(world, seat).sakura_name,
        reply,
    }
}

pub(crate) fn send_kanade(world: &World, seat: GhostSeatId, msg: KanadeMsg) -> bool {
    world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|session| session.kanade())
        .is_some_and(|k| k.send(msg).is_ok())
}

/// 各席の控えの待ちを覗き、全部が決まった控えを取り出して、失敗があれば送り手へ失敗のイベントを送る。
pub(crate) fn poll(world: &mut World) {
    for seat in seats_in_map::<OtherGhostLink>(world) {
        let ghost = seat_ghost_name(world, seat).to_owned();
        let Some(link) = in_seat_map_mut::<OtherGhostLink>(world, seat) else {
            continue;
        };
        let mut settled = Vec::new();
        for mut tag in std::mem::take(&mut link.pending) {
            settle(seat, &ghost, &mut tag);
            if tag.settled() {
                settled.push(tag);
            } else {
                link.pending.push(tag);
            }
        }
        for tag in settled {
            finish(world, seat, tag);
        }
    }
}

fn settle(sender: GhostSeatId, ghost: &str, tag: &mut PendingTag) {
    for slot in &mut tag.slots {
        let Slot::Waiting {
            written,
            receiver,
            receiver_sakura,
            reply,
        } = slot
        else {
            continue;
        };
        let outcome = match reply.try_recv() {
            Ok(None) => continue,
            Ok(Some(outcome)) => Ok(outcome),
            Err(e) => Err(e),
        };
        match &outcome {
            Ok(OtherGhostOutcome::Failed) => tracing::warn!(
                event = "other_ghost_receiver_failed",
                seat = %sender,
                ghost = %ghost,
                receiver = %receiver,
                receiver_ghost = %written,
                other_event = %tag.event,
                "[other_ghost_raise] 受け手の SHIORI が失敗した・降ろされていた——notfound にする"
            ),
            Ok(OtherGhostOutcome::NotAccepted) => tracing::warn!(
                event = "other_ghost_receiver_not_accepted",
                seat = %sender,
                ghost = %ghost,
                receiver = %receiver,
                receiver_ghost = %written,
                other_event = %tag.event,
                "[other_ghost_raise] 受け手の kanade が受けられる相でなかった——notfound にする"
            ),
            Err(_) => tracing::warn!(
                event = "other_ghost_receiver_gone",
                seat = %sender,
                ghost = %ghost,
                receiver = %receiver,
                receiver_ghost = %written,
                other_event = %tag.event,
                "[other_ghost_raise] 返事の前に受け手が終わった——notfound にする"
            ),
            Ok(_) => {}
        }
        *slot = match reason_of(outcome) {
            None => Slot::Done,
            Some(reason @ FailureReason::NotFound) => Slot::Failed(Failure {
                reason,
                name: std::mem::take(written),
            }),
            Some(reason @ FailureReason::Status(_)) => Slot::Failed(Failure {
                reason,
                name: std::mem::take(receiver_sakura),
            }),
        };
    }
}

fn finish(world: &World, sender: GhostSeatId, tag: PendingTag) {
    let failures: Vec<Failure> = tag
        .slots
        .into_iter()
        .filter_map(|slot| match slot {
            Slot::Failed(failure) => Some(failure),
            Slot::Done | Slot::Waiting { .. } => None,
        })
        .collect();
    if failures.is_empty() {
        return;
    }
    let id = match tag.verb {
        OtherGhostVerb::Raise => "OnRaiseOtherFailure",
        OtherGhostVerb::Notify => "OnNotifyOtherFailure",
    };
    let references = failure_references(&tag.event, &tag.references, &failures);
    if !recipients(world, &[]).contains(&sender) {
        tracing::info!(
            event = "other_ghost_failure_withheld",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            failure_event = id,
            reasons = %references[0],
            names = %references[1],
            other_event = %tag.event,
            "[other_ghost_raise] 送り手が受け付けられない席なので失敗のイベントを送らない"
        );
        return;
    }
    tracing::info!(
        event = "other_ghost_failure_sent",
        seat = %sender,
        ghost = %seat_ghost_name(world, sender),
        failure_event = id,
        reasons = %references[0],
        names = %references[1],
        other_event = %tag.event,
        "[other_ghost_raise] 送り手へ失敗のイベントを送る"
    );
    let msg = KanadeMsg::RaiseEvent {
        id: id.to_owned(),
        references,
        method: ShioriMethod::Get,
        reply: None,
    };
    if !send_kanade(world, sender, msg) {
        tracing::warn!(
            event = "other_ghost_event_send_failed",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            failure_event = id,
            "[other_ghost_raise] 送り手の kanade へ失敗のイベントを送れなかった"
        );
    }
}

#[cfg(test)]
#[path = "other_ghost_raise_tests.rs"]
mod tests;
