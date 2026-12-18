//! 席ごとの他のゴーストとの線と喋りの知らせの値（席の表の 1 項目・記憶に書かない）。

use std::sync::mpsc::Receiver;

use areka_placement::seat::{
    GhostSeatForgetters, GhostSeatId, forget_in_seat_map, in_seat_map, in_seat_map_mut,
    put_in_seat_map, seats_in_map,
};
use areka_runtime::other_ghost_cue::{OtherGhostCue, TalkNoticeMode};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

/// 席ごとの線の受信端と喋りの知らせの値。
pub(crate) struct OtherGhostLink {
    rx: Receiver<OtherGhostCue>,
    notice: TalkNoticeMode,
}

/// 起動は席を据えるより先に走るので、起動で作った受信端は席を据えるまでここで預かる。
struct PendingOtherGhostLine(Receiver<OtherGhostCue>);

/// 起動で作った受信端を、席が決まるまで預ける（前に預けた分は落ちる）。
pub(crate) fn hold(world: &mut World, rx: Receiver<OtherGhostCue>) {
    world.insert_non_send(PendingOtherGhostLine(rx));
}

/// 預けた受信端で席の項目を作り直す（値は切・前の線は落ちる・預かりが無ければ何もしない）。
pub(crate) fn bind(world: &mut World, seat: GhostSeatId) {
    let Some(PendingOtherGhostLine(rx)) = world.remove_non_send::<PendingOtherGhostLine>() else {
        return;
    };
    put_in_seat_map(
        world,
        seat,
        OtherGhostLink {
            rx,
            notice: TalkNoticeMode::Off,
        },
    );
}

/// 汲み取りの系を入力の段（`dispatch_pointer_events` の後）へ、項目の後始末を席の忘れの口へ登録する。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_other_ghost_lines.after(dispatch_pointer_events),
    );
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget_in_seat_map::<OtherGhostLink>);
}

/// 席の喋りの知らせの値（項目が無ければ切）。
pub(crate) fn notice_mode(world: &World, seat: GhostSeatId) -> TalkNoticeMode {
    in_seat_map::<OtherGhostLink>(world, seat).map_or(TalkNoticeMode::Off, |link| link.notice)
}

/// 席を起きた順に回り、各席の線を汲んで扱う（Input の系）。
pub(crate) fn drain_other_ghost_lines(world: &mut World) {
    for seat in seats_in_map::<OtherGhostLink>(world) {
        let cues: Vec<OtherGhostCue> = in_seat_map::<OtherGhostLink>(world, seat)
            .map(|link| link.rx.try_iter().collect())
            .unwrap_or_default();
        for cue in cues {
            handle(world, seat, cue);
        }
    }
}

fn handle(world: &mut World, seat: GhostSeatId, cue: OtherGhostCue) {
    match cue {
        OtherGhostCue::SetTalkNotice(mode) => {
            if let Some(link) = in_seat_map_mut::<OtherGhostLink>(world, seat) {
                link.notice = mode;
            }
        }
        OtherGhostCue::Send(_) | OtherGhostCue::Began(_) | OtherGhostCue::Ended(_) => {
            tracing::debug!(
                event = "other_ghost_cue_unhandled",
                seat = %seat,
                cue = ?cue,
                "受ける側の無い線の値を捨てた"
            );
        }
    }
}

#[cfg(test)]
#[path = "other_ghost_line_tests.rs"]
mod tests;
