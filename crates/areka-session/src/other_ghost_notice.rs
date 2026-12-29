//! 周りへの知らせ: 受け手の絞り・5 つのイベントの Reference の組み立て・送り。

use areka_kanade::{ChangeOrigin, KanadeMsg, ShioriMethod};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use bevy_ecs::world::World;

use crate::ghost_call::CallTarget;
use crate::ghost_session::GhostSeats;
use crate::ghost_swap::withhold_event;
use crate::ghost_switch::switch_in_flight;
use crate::seat_arrival::{GhostFace, is_call_booting};
use crate::seat_closing::is_closing;

/// 周りへの知らせの受け手（起きた順）。セッションを持ち、止まりかけ・切り替え中・呼び出しの起動の途中でなく、`exclude` に無い席。
pub(crate) fn recipients(world: &World, exclude: &[GhostSeatId]) -> Vec<GhostSeatId> {
    let (Some(seats), Some(index)) = (
        world.get_non_send::<GhostSeats>(),
        world.get_resource::<GhostSeatIndex>(),
    ) else {
        return Vec::new();
    };
    seats
        .in_boot_order(index)
        .map(|(seat, _)| seat)
        .filter(|&seat| {
            !exclude.contains(&seat)
                && !is_closing(world, seat)
                && switch_in_flight(world, seat).is_none()
                && !is_call_booting(world, seat)
        })
        .collect()
}

/// `OnGhostCalling` の Reference（Ref0〜3＝呼ばれる側）。
pub(crate) fn calling_refs(target: &CallTarget, origin: ChangeOrigin) -> Vec<String> {
    vec![
        target.sakura_name.clone().unwrap_or_default(),
        origin.as_ref_str().to_owned(),
        target.name.clone(),
        std::path::absolute(&target.dir)
            .unwrap_or_else(|_| target.dir.clone())
            .display()
            .to_string(),
    ]
}

/// `OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed` の Reference（Ref0〜7）。
pub(crate) fn arrived_refs(face: &GhostFace, script: Option<&str>) -> Vec<String> {
    let mut refs = vec![String::new(); 8];
    refs[0] = face.sakura_name.clone();
    refs[1] = script.unwrap_or_default().to_owned();
    refs[2] = face.name.clone();
    refs[7] = face.shell_folder.clone();
    refs
}

/// `OnOtherGhostChanged` の Reference（Ref0〜15）。
pub(crate) fn changed_refs(
    prev: &GhostFace,
    prev_script: Option<&str>,
    now: &GhostFace,
    now_script: Option<&str>,
) -> Vec<String> {
    let mut refs = vec![String::new(); 16];
    refs[0] = prev.sakura_name.clone();
    refs[1] = now.sakura_name.clone();
    refs[2] = prev_script.unwrap_or_default().to_owned();
    refs[3] = now_script.unwrap_or_default().to_owned();
    refs[4] = prev.name.clone();
    refs[5] = now.name.clone();
    refs[14] = prev.shell_folder.clone();
    refs[15] = now.shell_folder.clone();
    refs
}

/// 席の kanade へイベントを GET・答えの受け手なしで送る（台本が順番待ちの隠れている席へは送らない）。
pub(crate) fn send_get(
    world: &World,
    seat: GhostSeatId,
    id: &'static str,
    refs: Vec<String>,
) -> bool {
    if withhold_event(world, seat, id) {
        return false;
    }
    let sent = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|session| session.kanade())
        .is_some_and(|k| {
            k.send(KanadeMsg::RaiseEvent {
                id: id.to_owned(),
                references: refs,
                method: ShioriMethod::Get,
                reply: None,
            })
            .is_ok()
        });
    if sent {
        tracing::debug!(
            event = "other_ghost_notice_sent",
            notice = id,
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            "[other_ghost_notice] 周りへの知らせを送った"
        );
    } else {
        tracing::warn!(
            event = "other_ghost_notice_send_failed",
            notice = id,
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            "[other_ghost_notice] 周りへの知らせを送れなかった（kanade が居ない）——次の受け手へ続ける"
        );
    }
    sent
}

/// 起きているゴーストの全員へ同じイベントを GET で送る。Reference は記録しない。
pub fn send_get_to_all(world: &World, id: &'static str, refs: &[String]) {
    let Some(index) = world.get_resource::<GhostSeatIndex>() else {
        return;
    };
    let to = recipients(world, &[]);
    for seat in index.in_boot_order() {
        if to.contains(&seat) {
            send_get(world, seat, id, refs.to_vec());
        } else {
            tracing::info!(
                event = "event_skipped_seat",
                notice = id,
                seat = %seat,
                ghost = %seat_ghost_name(world, seat),
                "[other_ghost_notice] 起動・終了・切り替えの途中のゴーストへイベントを送らない"
            );
        }
    }
}

/// 受け手へ起きた順に同じ知らせを送り、送れた数を返す。
pub(crate) fn send_to_recipients(
    world: &World,
    exclude: &[GhostSeatId],
    id: &'static str,
    refs: Vec<String>,
) -> usize {
    let to = recipients(world, exclude);
    if to.is_empty() {
        tracing::debug!(
            event = "other_ghost_notice_none",
            notice = id,
            "[other_ghost_notice] 周りへの知らせの受け手が居ない"
        );
        return 0;
    }
    to.into_iter()
        .filter(|&seat| send_get(world, seat, id, refs.clone()))
        .count()
}

#[cfg(test)]
#[path = "other_ghost_notice_tests.rs"]
mod tests;
