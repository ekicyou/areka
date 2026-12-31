//! 切替の終わりと定常到達の知らせを、更新とインストールの窓口へ渡す受け手。

use std::sync::mpsc::Receiver;

use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use bevy_ecs::prelude::{IntoScheduleConfigs, World};
use bevy_ecs::schedule::Schedules;

use crate::{install, update};

/// 2 つの窓口の知らせの受信端。
struct DeskNotices(Receiver<LayerNotice>);

/// 知らせの受け手を登録する（`register_body` から、プロセスに 1 回）。
pub(crate) fn register(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(DeskNotices(inbox));
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_notices.in_set(LayerNoticeOrder::Body),
    );
}

/// 届いている知らせを届いた順に窓口へ渡す（定常到達はインストール → 更新の順）。
fn take_notices(world: &mut World) {
    // インストールの窓口は定常到達で次の切替を頼むことがあり、頼まれた kanade はその後のイベントを捨てる。
    // 先に届く切替の終わりで更新の後送りの列を送り終えるため、2 つの窓口を 1 つの系で回す。
    let notices: Vec<_> = world.non_send::<DeskNotices>().0.try_iter().collect();
    for notice in notices {
        match notice {
            LayerNotice::SwitchEnded { reached_target, .. } => {
                update::desk::on_switch_end(world, reached_target);
            }
            LayerNotice::SeatSteady { .. } => {
                install::desk::on_steady(world);
                update::desk::on_steady(world);
            }
            _ => {}
        }
    }
}
