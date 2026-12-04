//! アプリの終わりに全部の席を降ろす繰り返し（`run()` の後の後始末と OS のセッションの終了が共有する）。

use areka_kanade::{CloseReason, WaitBudget};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use bevy_ecs::world::World;

use crate::ghost_quit::QuitSeat;
use crate::ghost_session::ghost_seats::{seat_names, seat_origin};
use crate::ghost_session::{GhostSeatOrigin, GhostSeats, GhostSession};

/// 降ろすために席から取り出したセッション。
pub struct SeatToDown {
    pub seat: GhostSeatId,
    pub session: GhostSession,
    /// アプリの終わりを起こした席か（その席の kanade は終了の握手で止まっている）。
    pub quit: bool,
}

/// 全部の席を降ろした結果。
pub struct SeatsDown {
    /// 全部の席が降りたか（最初の失敗を返す・失敗しても残りの席は降ろす）。
    pub result: windows::core::Result<()>,
    /// どれかの席で上限に達して SHIORI の待ちを打ち切ったか。
    pub shiori_cut: bool,
}

/// 起動の席（由来が起動の席のうち最も先に起きた席）。名前と倒れた旗はこの席から読む。
pub fn startup_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|&seat| seat_origin(world, seat) == Some(GhostSeatOrigin::Startup))
}

/// 席を残したまま全部のセッションを、降ろす順（終わりを起こした席 → 残りを起きた順）に取り出す。
pub fn take_seats_for_exit(world: &mut World) -> Vec<SeatToDown> {
    let quit = world.get_resource::<QuitSeat>().map(|q| q.0);
    let Some(index) = world.get_resource::<GhostSeatIndex>() else {
        return Vec::new();
    };
    let mut order: Vec<GhostSeatId> = index.in_boot_order().collect();
    if let Some(at) = quit.and_then(|q| order.iter().position(|&s| s == q)) {
        let first = order.remove(at);
        order.insert(0, first);
    }
    let Some(mut seats) = world.get_non_send_mut::<GhostSeats>() else {
        return Vec::new();
    };
    order
        .into_iter()
        .filter_map(|seat| {
            seats.take(seat).map(|session| SeatToDown {
                seat,
                session,
                quit: quit == Some(seat),
            })
        })
        .collect()
}

/// 取り出した順に全部の席を降ろし、席ごとに 1 行を記録する。
///
/// どの席も今の降ろし方（ticker → kanade の強制終了で `OnClose` の通知 → SHIORI → seriko）で降ろす。
/// 終わりを起こした席の kanade は握手で止まっているので強制終了は空振りし、ほかの席は台詞を待たずに降りる。
/// `budget` が在れば（OS のセッションの終了）同じ 1 つの期限を順に渡す（先に全部へ強制終了を送ってから
/// 待つ形を取らないのは、降ろし途中の kanade へ送り直すと `OnClose` が 2 度届くため）。
pub fn shutdown_all_seats(
    seats: Vec<SeatToDown>,
    reason: CloseReason,
    budget: Option<WaitBudget>,
) -> SeatsDown {
    let mut result = Ok(());
    let mut shiori_cut = false;
    for SeatToDown {
        seat,
        session,
        quit,
    } in seats
    {
        let ghost = seat_names(&session).name;
        let (down, cut) = match budget {
            Some(budget) => session.shutdown_within(reason, budget),
            None => (session.shutdown(reason), None),
        };
        shiori_cut |= cut.is_some();
        let path = if quit { "handshake" } else { "force_quit" };
        match &down {
            Ok(()) => tracing::info!(
                event = "seat_shut_down",
                seat = %seat,
                ghost = ghost.as_str(),
                reason = reason.as_ref_str(),
                path,
                shiori_cut = cut.is_some(),
                "アプリの終わりに席のゴーストを降ろした"
            ),
            Err(err) => tracing::error!(
                event = "seat_shut_down_failed",
                seat = %seat,
                ghost = ghost.as_str(),
                reason = reason.as_ref_str(),
                path,
                error = %err,
                "アプリの終わりに席のゴーストを降ろせなかった（残りの席は続けて降ろす）"
            ),
        }
        if result.is_ok() {
            result = down;
        }
    }
    SeatsDown { result, shiori_cut }
}

#[cfg(test)]
#[path = "ghost_seats_shutdown_tests.rs"]
mod tests;
