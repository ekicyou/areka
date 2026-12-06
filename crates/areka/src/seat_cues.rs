//! 台本のインストール・更新の要求を、受け口を作ったゴーストの席ごとに受ける器。
//!
//! 受け口は席を据えるより先に起動の中で作られるので、受け端は席を据えるまで預かり、席を据えるとき
//! [`bind_pending`] がその席の表へ移す。窓口の取り出しは [`take_install`]・[`take_update`] で席を起きた順に汲む。

use std::cell::RefCell;
use std::sync::mpsc::Receiver;

use areka_ghost::sink::BootCueSink;
use areka_placement::seat::{
    GhostSeatId, GhostSeatMap, forget_in_seat_map, in_seat_map, put_in_seat_map, seat_ghost_name,
    take_from_seat_map,
};
use bevy_ecs::world::World;
use tracing::warn;
use wintf::ecs::world::{WakingSender, waking_channel};

use crate::install::RawInstallRequest;
use crate::install::install_cue::InstallCueSink;
use crate::update::RawUpdateRequest;
use crate::update::update_cue::UpdateCueSink;

/// 席の台本の要求の受け端（席の表 `GhostSeatMap` に席ごとに置く）。
pub(crate) struct SeatCueInbox {
    /// 席のインストールの送り口の写し（メニューの選ぶ画面が席の注文として送る）。
    install_tx: WakingSender<RawInstallRequest>,
    install_rx: Receiver<RawInstallRequest>,
    update_rx: Receiver<RawUpdateRequest>,
}

/// 席を据えるまでの預かり（受け口を作る口は `&World` しか持たないので中を書き換えられる形にする）。
#[derive(Default)]
struct PendingSeatCues(RefCell<Option<SeatCueInbox>>);

/// 預かりの置き場を据える（プロセスに 1 回・窓口の登録と同じ時）。
pub(crate) fn register(world: &mut World) {
    world.insert_non_send(PendingSeatCues::default());
}

/// 受け口の列の 9・10 番目（インストール → 更新の順）を作り、受け端を預ける。預かりの置き場が無ければ
/// 受け端の無い送り口で作る（受け口が送れないことを記録する）。
pub(crate) fn cue_sinks(world: &World) -> [Box<dyn BootCueSink>; 2] {
    let (install_tx, install_rx) = waking_channel();
    let (update_tx, update_rx) = waking_channel();
    let sinks: [Box<dyn BootCueSink>; 2] = [
        Box::new(InstallCueSink::new(install_tx.clone())),
        Box::new(UpdateCueSink::new(update_tx)),
    ];
    if let Some(pending) = world.get_non_send::<PendingSeatCues>() {
        pending.0.replace(Some(SeatCueInbox {
            install_tx,
            install_rx,
            update_rx,
        }));
    }
    sinks
}

/// 預かった受け端をその席の表へ移す（ほかの席の受け端には触らない）。
pub(crate) fn bind_pending(world: &mut World, seat: GhostSeatId) {
    let inbox = world
        .get_non_send::<PendingSeatCues>()
        .and_then(|pending| pending.0.take());
    let Some(inbox) = inbox else {
        return;
    };
    // 古い台本の要求は新しい台本の受け口へ移せない（更新の送り口は台本の側だけが持つ）ので、捨てた数を残す。
    if let Some(old) = take_from_seat_map::<SeatCueInbox>(world, seat) {
        let install = old.install_rx.try_iter().count();
        let update = old.update_rx.try_iter().count();
        if install + update > 0 {
            warn!(
                event = "seat_cue_requests_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                install,
                update,
                "据え直す席の受け端に汲んでいない台本の要求が残っていたので捨てました"
            );
        }
    }
    put_in_seat_map(world, seat, inbox);
}

/// 席の受け端を消す（席の消し方として登録する）。
pub(crate) fn forget(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<SeatCueInbox>(world, seat);
}

/// 席のインストールの送り口（席に受け端が無ければ `None`）。
pub(crate) fn install_sender(
    world: &World,
    seat: GhostSeatId,
) -> Option<WakingSender<RawInstallRequest>> {
    in_seat_map::<SeatCueInbox>(world, seat).map(|inbox| inbox.install_tx.clone())
}

/// 届いているインストールの要求を、席を起きた順・席の中は届いた順に全件取り出す。
pub(crate) fn take_install(world: &World) -> Vec<(GhostSeatId, RawInstallRequest)> {
    take(world, |inbox| &inbox.install_rx)
}

/// 届いている更新の要求を、席を起きた順・席の中は届いた順に全件取り出す。
pub(crate) fn take_update(world: &World) -> Vec<(GhostSeatId, RawUpdateRequest)> {
    take(world, |inbox| &inbox.update_rx)
}

fn take<T>(world: &World, rx: impl Fn(&SeatCueInbox) -> &Receiver<T>) -> Vec<(GhostSeatId, T)> {
    world
        .get_non_send::<GhostSeatMap<SeatCueInbox>>()
        .map(|map| {
            map.iter()
                .flat_map(|(seat, inbox)| rx(inbox).try_iter().map(move |request| (seat, request)))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "seat_cues_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "seat_cues_tests.rs"]
mod tests;
