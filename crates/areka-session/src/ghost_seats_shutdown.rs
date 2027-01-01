//! アプリの終わりに全部の席を降ろす繰り返し（`run()` の後の後始末と OS のセッションの終了が共有する）。

use std::sync::Arc;
use std::time::{Duration, Instant};

use areka_ghost::{MAKOTO_TEARDOWN_GRACE, MAKOTO_UNLOAD_LIMIT, MakotoHost};
use areka_kanade::{CloseReason, WaitBudget};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use bevy_ecs::world::World;

use crate::ghost_quit::QuitSeat;
use crate::ghost_session::GhostSession;
use crate::ghost_session::ghost_seats::{seat_names, take_session};

/// 降ろすために席から取り出したセッション。
pub struct SeatToDown {
    pub seat: GhostSeatId,
    pub session: GhostSession,
    /// アプリの終わりを起こした席か（その席の kanade は終了の握手で止まっている）。
    pub quit: bool,
}

/// 席ごとの降ろしの結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatDownOutcome {
    pub seat: GhostSeatId,
    pub ghost: String,
    pub ok: bool,
    /// 上限に達して SHIORI の待ちを打ち切ったか。
    pub cut: bool,
}

/// 全部の席を降ろした結果。
pub struct SeatsDown {
    /// 全部の席が降りたか（最初の失敗を返す・失敗しても残りの席は降ろす）。
    pub result: windows_core::Result<()>,
    /// どれかの席で上限に達して SHIORI の待ちを打ち切ったか。
    pub shiori_cut: bool,
    /// 降ろした順の席ごとの結果。
    pub seats: Vec<SeatDownOutcome>,
    /// 降ろしを始めただけで、まだ待っていない MAKOTO の鎖（期限つきで降ろしたときだけ）。
    pub makoto: Vec<Arc<MakotoHost>>,
}

impl SeatsDown {
    /// きれいに降りなかった席と理由の語（打ち切りは降ろしの失敗より先の語）。
    pub fn unclean(&self) -> Vec<(GhostSeatId, &'static str)> {
        self.seats
            .iter()
            .filter_map(|s| match (s.cut, s.ok) {
                (true, _) => Some((s.seat, "session_end_deadline")),
                (false, false) => Some((s.seat, "down_failed")),
                (false, true) => None,
            })
            .collect()
    }
}

/// 後始末が名前を読む席（終わりを起こした席 → 交代モードの表示中の席 → 残りの最も先に起きた席・由来を問わない）。
pub fn lead_seat(world: &World) -> Option<GhostSeatId> {
    let index = world.get_resource::<GhostSeatIndex>()?;
    let quit = world.get_resource::<QuitSeat>().map(|q| q.0);
    quit.filter(|&q| index.in_boot_order().any(|seat| seat == q))
        .or_else(|| crate::ghost_swap::displayed_seat(world))
        .or_else(|| index.in_boot_order().next())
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
    order
        .into_iter()
        .filter_map(|seat| {
            take_session(world, seat).map(|session| SeatToDown {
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
/// 待つ形を取らないのは、降ろし途中の kanade へ送り直すと `OnClose` が 2 度届くため）。MAKOTO の DLL が
/// 降りるのは待たず、[`SeatsDown::makoto`] に載せて呼び手に任せる。
/// `budget` が無ければ、MAKOTO の DLL が降りるのを、全部の席を降ろした後にまとめて 1 回だけ待つ。
pub fn shutdown_all_seats(
    seats: Vec<SeatToDown>,
    reason: CloseReason,
    budget: Option<WaitBudget>,
) -> SeatsDown {
    match budget {
        Some(_) => {
            let makoto = makoto_chains(&seats);
            SeatsDown {
                makoto,
                ..down_in_order(seats, reason, budget)
            }
        }
        None => down_then_wait_makoto(seats, reason, MAKOTO_TEARDOWN_GRACE, MAKOTO_UNLOAD_LIMIT),
    }
}

/// 期限なしで全部の席を降ろし、残った MAKOTO の DLL を `unload_limit` まで待って終わらせる。
///
/// 応答を待つ猶予 `grace` も、降ろしの上限も、全部の席で 1 つずつ（席が増えても延びない）。
pub(crate) fn down_then_wait_makoto(
    seats: Vec<SeatToDown>,
    reason: CloseReason,
    grace: Duration,
    unload_limit: Duration,
) -> SeatsDown {
    let chains = makoto_chains(&seats);
    let reply_until = Instant::now() + grace;
    for chain in &chains {
        chain.begin_teardown(reply_until);
    }
    let down = down_in_order(seats, reason, None);
    let unload_until = Instant::now() + unload_limit;
    for chain in &chains {
        chain.wait_unloaded(unload_until);
    }
    down
}

/// 実行系の在る席の、MAKOTO の鎖の写し（席を降ろした後も待てる）。
fn makoto_chains(seats: &[SeatToDown]) -> Vec<Arc<MakotoHost>> {
    seats
        .iter()
        .filter_map(|seat| seat.session.ghost.runtime())
        .map(|runtime| Arc::clone(runtime.makoto()))
        .collect()
}

/// 渡された順に降ろす本体。MAKOTO の降ろしは始めるだけで、待つのは呼び手。
fn down_in_order(
    seats: Vec<SeatToDown>,
    reason: CloseReason,
    budget: Option<WaitBudget>,
) -> SeatsDown {
    let mut result = Ok(());
    let mut shiori_cut = false;
    let mut outcomes = Vec::new();
    for SeatToDown {
        seat,
        session,
        quit,
    } in seats
    {
        let ghost = seat_names(&session.ghost).name;
        let (down, cut) = match budget {
            Some(budget) => session.shutdown_within(reason, budget),
            None => (session.shutdown_leaving_makoto(reason), None),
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
        if let Some(cut) = &cut {
            tracing::warn!(
                event = "seat_shiori_cut",
                seat = %seat,
                ghost = ghost.as_str(),
                stage = cut.stage,
                "上限に達したので席のゴーストの SHIORI を待つのを打ち切った（起動中の印に残す）"
            );
        }
        outcomes.push(SeatDownOutcome {
            seat,
            ghost,
            ok: down.is_ok(),
            cut: cut.is_some(),
        });
        if result.is_ok() {
            result = down;
        }
    }
    SeatsDown {
        result,
        shiori_cut,
        seats: outcomes,
        makoto: Vec::new(),
    }
}

#[cfg(test)]
#[path = "ghost_seats_shutdown_tests.rs"]
mod tests;
