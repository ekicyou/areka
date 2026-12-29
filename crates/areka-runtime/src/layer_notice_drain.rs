//! 層の間の知らせの取り出し（段を回す関数と、刻みの中で回す系）。

use areka_interface::layer_notice::{
    LayerNoticeDrain, LayerNoticeOrder, LayerNoticeSubscribers, note_tick_finished, settle,
    tick_running, unsettled,
};
use bevy_ecs::prelude::{IntoScheduleConfigs, Resource, World};
use bevy_ecs::schedule::{Schedules, SingleThreadedExecutor};
use tracing::error;
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;
use wintf::ecs::world::FrameCount;
use wintf::ecs::{FrameFinalize, Input, Update, update_typewriters};

use crate::frame::frame_system;

/// 1 回の取り出しで段を回す回数の上限。
const MAX_ROUNDS: u32 = 8;

/// 取り出しの段を回している間だけ在る旗。
#[derive(Resource)]
struct Draining;

/// 刻みの外で送った知らせを、受け手の処理が終わるまで取り出す（刻みの外の手続きが、戻る前に呼ぶ）。
///
/// 刻みが走っている間と、取り出しの最中は、何もせずに戻る。
pub fn drain_layer_notices(world: &mut World) {
    if !tick_running(world) {
        drain(world);
    }
}

/// 取り出しの段と、刻みの中の系を登録する（毎フレームの相は登録しない）。
pub(crate) fn register(world: &mut World) {
    // 終えた刻みの番号は、列が在る刻みでだけ控えられる。
    world.init_resource::<LayerNoticeSubscribers>();
    let mut schedules = world.resource_mut::<Schedules>();
    schedules
        .entry(LayerNoticeDrain)
        .set_executor(SingleThreadedExecutor::new())
        .configure_sets(
            (
                LayerNoticeOrder::Input,
                LayerNoticeOrder::Session,
                LayerNoticeOrder::Body,
            )
                .chain(),
        );
    schedules.add_systems(Input, drain_at_tick_head.before(drain_task_pool_commands));
    schedules.add_systems(
        Update,
        (
            drain_before_frame
                .after(update_typewriters)
                .before(frame_system),
            drain_after_frame.after(frame_system),
        ),
    );
    schedules.add_systems(FrameFinalize, close_tick);
}

fn drain(world: &mut World) {
    if world.contains_resource::<Draining>() {
        return;
    }
    let Some(mut told) = unsettled(world) else {
        return;
    };
    world.insert_resource(Draining);
    for _ in 0..MAX_ROUNDS {
        world.run_schedule(LayerNoticeDrain);
        match unsettled(world) {
            Some(now) if now != told => told = now,
            _ => {
                settle(world);
                world.remove_resource::<Draining>();
                return;
            }
        }
    }
    world.remove_resource::<Draining>();
    error!(
        event = "layer_notice_drain_not_settled",
        count = told.count,
        rounds = MAX_ROUNDS,
        "知らせの受け手が知らせを送り続けるので、取り出しを打ち切りました"
    );
}

/// 前の刻みより前から残っている知らせを、誤りとして記録してから取り出す。
fn drain_at_tick_head(world: &mut World) {
    let frame = world.get_resource::<FrameCount>().map(|f| f.0);
    if let (Some(left), Some(frame)) = (unsettled(world), frame)
        && left.since_frame != frame
    {
        error!(
            event = "layer_notice_left_undrained",
            count = left.count,
            since_frame = left.since_frame,
            frame,
            "取り出されていない知らせが、刻みの始まる前から残っていました"
        );
    }
    drain(world);
}

/// `Input` と終わる相で送った知らせを、毎フレームの相の前に取り出す（終わる相は、捌いた通知 1 件ごとにも直接呼ぶ）。
pub fn drain_before_frame(world: &mut World) {
    drain(world);
}

fn drain_after_frame(world: &mut World) {
    drain(world);
}

fn close_tick(world: &mut World) {
    note_tick_finished(world);
}

#[cfg(test)]
#[path = "layer_notice_drain_tests.rs"]
mod tests;
