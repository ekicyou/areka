//! 降りる席あてのインストールの仕掛かりを捨てて記録する席の消し方。

use areka_placement::seat::GhostSeatId;
use areka_session::ghost_session::ghost_seats::{orderless_target_seat, unseating_ghost_name};
use bevy_ecs::world::World;

use super::desk::with_desk;

/// 席の表から消えた席あての、待っている依頼・取得を待つ URL・手元のイベントの頼みを捨てて記録する。
/// 席が 1 つも残らなければ、席を持たない分も捨てる（宛先が無い）。走っている依頼の結果は窓口が後で捨てる。
pub(crate) fn forget_install_seat(world: &mut World, seat: GhostSeatId) {
    let ghost = unseating_ghost_name(world).to_owned();
    let none_left = orderless_target_seat(world).is_none();
    with_desk(world, |desk| {
        for target in [Some(seat), None] {
            if target.is_none() && !none_left {
                continue;
            }
            let orders = desk.queue.len();
            desk.queue.retain(|o| o.seat != target);
            let orders = orders - desk.queue.len();
            let urls = desk.fetch_queue.len() + desk.fetched.len();
            desk.fetch_queue.retain(|(s, _)| *s != target);
            desk.fetched.retain(|(s, _)| *s != target);
            let urls = urls - desk.fetch_queue.len() - desk.fetched.len();
            let held = desk.held.take_if(|h| h.seat == target).map(|h| h.id);
            for (kind, stage, count) in [
                ("install_order", "queued", orders),
                ("install_url", "queued", urls),
                ("install_event", "held", usize::from(held.is_some())),
            ] {
                if count == 0 {
                    continue;
                }
                if target.is_some() {
                    drop_work(seat, &ghost, kind, stage, count);
                } else {
                    tracing::warn!(
                        event = "orderless_dropped",
                        seat = %seat,
                        ghost,
                        kind,
                        stage,
                        count,
                        "[install] 席が 1 つも残らないので、席を持たない仕掛かりを捨てました"
                    );
                }
            }
        }
        if desk.busy && desk.order_seat == Some(seat) {
            drop_work(seat, &ghost, "install_order", "running", 1);
        }
    });
}

fn drop_work(seat: GhostSeatId, ghost: &str, kind: &str, stage: &str, count: usize) {
    tracing::info!(
        event = "seat_work_dropped",
        seat = %seat,
        ghost,
        kind,
        stage,
        unread = count,
        "[install] 降りる席あてのインストールの仕掛かりを捨てました"
    );
}

#[cfg(test)]
#[path = "seat_gone_tests.rs"]
mod tests;
