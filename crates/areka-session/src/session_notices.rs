//! 層の間の知らせの、セッションの受け手。

use std::sync::mpsc::Receiver;

use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use bevy_ecs::prelude::{IntoScheduleConfigs, World};
use bevy_ecs::schedule::Schedules;

use crate::body_systems::BodySystems;

struct SessionNotices(Receiver<LayerNotice>);

/// 知らせの受け手を登録する（プロセスに 1 回）。
pub(crate) fn register_notice_receiver(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(SessionNotices(inbox));
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        drain_session_notices.in_set(LayerNoticeOrder::Session),
    );
}

fn drain_session_notices(world: &mut World) {
    let notices: Vec<_> = world.non_send::<SessionNotices>().0.try_iter().collect();
    for notice in notices {
        match notice {
            LayerNotice::SkinPhaseEnded { seat, kind, dir } => {
                crate::reload::skin_phase_ended(world, seat, kind, &dir);
            }
            LayerNotice::SeatWindowsChanged { seat } => {
                let body = BodySystems::of(world);
                (body.after_char_pointer)(world, seat);
                (body.after_balloon_pointer)(world, seat);
                crate::ghost_swap::windows::sync_seat(world, seat);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "session_notices_tests.rs"]
mod tests;
