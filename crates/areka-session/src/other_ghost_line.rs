//! 席ごとの他のゴーストとの線と喋りの知らせの値（席の表の 1 項目・記憶に書かない）。

use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use areka_placement::seat::{
    GhostSeatForgetters, GhostSeatId, in_seat_map, in_seat_map_mut, put_in_seat_map,
    seat_ghost_name, seats_in_map, take_from_seat_map,
};
use areka_runtime::other_ghost_cue::{OtherGhostCue, TalkNoticeMode};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

use crate::other_ghost_raise::{PendingTag, on_send, poll};
use crate::other_ghost_talk::{on_began, on_ended};

/// 席ごとの線の受信端と喋りの知らせの値と、結果を待つタグの控え。
pub(crate) struct OtherGhostLink {
    rx: Receiver<OtherGhostCue>,
    notice: TalkNoticeMode,
    pub(crate) pending: Vec<PendingTag>,
}

/// 起動は席を据えるより先に走るので、起動で作った受信端は席を据えるまでここで預かる。
struct PendingOtherGhostLine(Receiver<OtherGhostCue>);

/// 起動で作った受信端を、席が決まるまで預ける（前に預けた分は落ちる）。
pub(crate) fn hold(world: &mut World, rx: Receiver<OtherGhostCue>) {
    world.insert_non_send(PendingOtherGhostLine(rx));
}

/// 預けた受信端で席の項目を作り直す（値は切・控えは空・前の線は落ちる・預かりが無ければ何もしない）。
pub(crate) fn bind(world: &mut World, seat: GhostSeatId) {
    let Some(PendingOtherGhostLine(rx)) = world.remove_non_send::<PendingOtherGhostLine>() else {
        return;
    };
    forget(world, seat);
    put_in_seat_map(
        world,
        seat,
        OtherGhostLink {
            rx,
            notice: TalkNoticeMode::Off,
            pending: Vec::new(),
        },
    );
}

/// 席の項目を捨てる。残っていた控えがあれば宛先の数を記録する。
fn forget(world: &mut World, seat: GhostSeatId) {
    let Some(link) = take_from_seat_map::<OtherGhostLink>(world, seat) else {
        return;
    };
    if link.pending.is_empty() {
        return;
    }
    tracing::info!(
        event = "other_ghost_pending_dropped",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        tags = link.pending.len(),
        recipients = link.pending.iter().map(PendingTag::recipient_count).sum::<usize>(),
        "結果を待っていたタグの控えを捨てた"
    );
}

/// 汲み取りの系を入力の段（`dispatch_pointer_events` の後）へ、項目の後始末を席の忘れの口へ登録する。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_other_ghost_lines
            .after(dispatch_pointer_events)
            .after(InputSlot::AfterBalloonLeave),
    );
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget);
}

/// 席の喋りの知らせの値（項目が無ければ切）。
pub(crate) fn notice_mode(world: &World, seat: GhostSeatId) -> TalkNoticeMode {
    in_seat_map::<OtherGhostLink>(world, seat).map_or(TalkNoticeMode::Off, |link| link.notice)
}

/// 席を起きた順に回り、各席の線を汲んで扱い、最後に控えを見回る（Input の系）。
pub(crate) fn drain_other_ghost_lines(world: &mut World) {
    for seat in seats_in_map::<OtherGhostLink>(world) {
        let cues: Vec<OtherGhostCue> = in_seat_map::<OtherGhostLink>(world, seat)
            .map(|link| link.rx.try_iter().collect())
            .unwrap_or_default();
        for cue in cues {
            handle(world, seat, cue);
        }
    }
    poll(world);
}

fn handle(world: &mut World, seat: GhostSeatId, cue: OtherGhostCue) {
    match cue {
        OtherGhostCue::SetTalkNotice(mode) => {
            if let Some(link) = in_seat_map_mut::<OtherGhostLink>(world, seat) {
                link.notice = mode;
            }
        }
        OtherGhostCue::Send(send) => on_send(world, seat, send),
        OtherGhostCue::Began(spoken) => on_began(world, seat, &spoken),
        OtherGhostCue::Ended(spoken) => on_ended(world, seat, &spoken),
    }
}

#[cfg(test)]
#[path = "other_ghost_line_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "other_ghost_round_trip_tests.rs"]
mod round_trip_tests;

#[cfg(test)]
#[path = "other_ghost_world_test_support.rs"]
pub(crate) mod world_test_support;
