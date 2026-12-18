//! 喋りの知らせ: ほかのゴーストが窓で喋り始めた・喋り終えたことを、知らせを頼んだ席へ配る。

use std::sync::Arc;

use areka_kanade::talk::{SecurityLevel, SpokenTalk};
use areka_kanade::{KanadeMsg, OtherGhostEvent, ShioriMethod};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_runtime::other_ghost_cue::TalkNoticeMode;
use bevy_ecs::world::World;

use crate::ghost_swap::withhold_event;
use crate::other_ghost_line::notice_mode;
use crate::other_ghost_notice::recipients;
use crate::other_ghost_raise::send_kanade;
use crate::seat_arrival::seat_face;

// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostTalk:1
const TALK_EVENT: &str = "OnOtherGhostTalk";

/// 喋り始める直前の知らせを、値が前の席へ送る。
pub(crate) fn on_began(world: &World, speaker: GhostSeatId, spoken: &Arc<SpokenTalk>) {
    deliver(world, speaker, spoken, false);
}

/// 喋り終えた後の知らせを、値が後の席へ送る。
pub(crate) fn on_ended(world: &World, speaker: GhostSeatId, spoken: &Arc<SpokenTalk>) {
    deliver(world, speaker, spoken, true);
}

fn deliver(world: &World, speaker: GhostSeatId, spoken: &SpokenTalk, ended: bool) {
    let wanted = if ended {
        TalkNoticeMode::After
    } else {
        TalkNoticeMode::Before
    };
    let to: Vec<GhostSeatId> = recipients(world, &[speaker])
        .into_iter()
        .filter(|&seat| {
            notice_mode(world, seat) == wanted && !withhold_event(world, seat, TALK_EVENT)
        })
        .collect();
    if to.is_empty() {
        return;
    }
    let references = talk_references(world, speaker, spoken, ended);
    let ghost = seat_ghost_name(world, speaker);
    for seat in to {
        let msg = KanadeMsg::OtherGhostEvent(OtherGhostEvent {
            id: TALK_EVENT.to_owned(),
            references: Arc::clone(&references),
            method: ShioriMethod::Get,
            from: None,
            level: SecurityLevel::Local,
            reply: None,
        });
        if send_kanade(world, seat, msg) {
            tracing::debug!(
                event = "other_ghost_talk_sent",
                seat = %speaker,
                ghost = %ghost,
                receiver = %seat,
                receiver_ghost = %seat_ghost_name(world, seat),
                ended,
                "[other_ghost_talk] 喋りの知らせを送った"
            );
        } else {
            tracing::warn!(
                event = "other_ghost_talk_send_failed",
                seat = %speaker,
                ghost = %ghost,
                receiver = %seat,
                receiver_ghost = %seat_ghost_name(world, seat),
                ended,
                "[other_ghost_talk] 受け手の kanade へ喋りの知らせを送れなかった——次の受け手へ続ける"
            );
        }
    }
}

fn talk_references(
    world: &World,
    speaker: GhostSeatId,
    spoken: &SpokenTalk,
    ended: bool,
) -> Arc<[Arc<str>]> {
    let face = seat_face(world, speaker);
    let heard = spoken.heard.as_deref();
    Arc::new([
        Arc::from(face.name),
        Arc::from(face.sakura_name),
        Arc::from(spoken.kinds_wire(ended)),
        heard.map_or_else(|| Arc::from(""), |h| Arc::clone(&h.id)),
        Arc::clone(&spoken.script),
        heard.map_or_else(|| Arc::from(""), |h| Arc::clone(&h.references)),
    ])
}

#[cfg(test)]
#[path = "other_ghost_talk_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "other_ghost_talk_round_trip_tests.rs"]
mod round_trip_tests;
