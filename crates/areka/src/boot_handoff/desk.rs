//! 2 つ目の areka から届いた頼みを、届いた順に扱う進め役。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use areka_interface::seat_ghost::seat_kanade;
use areka_interface::swap_board::is_hidden;
use areka_placement::seat::GhostSeatId;
use areka_session::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use areka_session::boot_handoff::{
    BootDoor, GhostServed, call_blocked, running_seat, serve_ghost_point,
};
use areka_session::ghost_session::ghost_seats::{front_seat, is_steady};
use bevy_ecs::prelude::*;

use crate::seat_raise::{raise_all, raise_seat};

/// 1 件のゴーストの指定を扱えるようになるまで待つ上限。
const GHOST_WAIT_LIMIT: Duration = Duration::from_secs(60);

/// 扱い終えていない頼みの列（届いた順）。
#[derive(Resource, Default)]
pub(crate) struct HandoffDesk {
    works: VecDeque<Work>,
}

struct Work {
    ask: BootAsk,
    stage: Stage,
}

/// 頼みをどこまで扱ったか。
enum Stage {
    Fresh,
    /// ゴーストの指定を扱えるのを `until` まで待つ。
    Ghost {
        until: Instant,
        /// この段に入った時に、指定のゴーストが動いていた席。
        running: Option<GhostSeatId>,
    },
}

/// 見えている窓を手前へ出す手（出した枚数を返す）。
#[derive(Clone, Copy)]
struct Raise {
    all: fn(&mut World) -> usize,
    seat: fn(&mut World, GhostSeatId) -> usize,
}

/// 届いた頼みを箱から取り出して扱う（毎刻みの系・箱が無ければ何もしない）。
pub(crate) fn run(world: &mut World) {
    let Some(BootDoor(inbox)) = world.get_resource::<BootDoor>() else {
        return;
    };
    let asks = inbox.take_all();
    let raise = Raise {
        all: raise_all,
        seat: raise_seat,
    };
    step(world, asks, Instant::now(), raise);
}

/// [`run`] の中身（取り出した頼み・今の時刻・窓を出す手を引数で受ける）。
fn step(world: &mut World, asks: Vec<BootAsk>, now: Instant, raise: Raise) {
    world.init_resource::<HandoffDesk>();
    world.resource_scope(|world, mut desk: Mut<HandoffDesk>| {
        desk.accept(world, asks, raise);
        desk.advance(world, now, raise);
    });
}

impl HandoffDesk {
    /// 前の頼みが待っていても、届いた刻みに全部のゴーストの窓を 1 回手前へ出し、頼みを列へ足す。
    fn accept(&mut self, world: &mut World, asks: Vec<BootAsk>, raise: Raise) {
        if asks.is_empty() {
            return;
        }
        let windows = (raise.all)(world);
        for ask in asks {
            log_raised(ask.id, windows, None);
            self.works.push_back(Work {
                ask,
                stage: Stage::Fresh,
            });
        }
    }

    /// 先頭の頼みから順に、待ちに当たるまで進める。
    fn advance(&mut self, world: &mut World, now: Instant, raise: Raise) {
        while let Some(Work { ask, stage }) = self.works.front_mut() {
            if let Some(point) = &ask.ghost {
                let (until, running) = match *stage {
                    Stage::Ghost { until, running } => (until, running),
                    // 置き場を読む問いなので、刻みごとには聞かない。
                    Stage::Fresh => (now + GHOST_WAIT_LIMIT, running_seat(world, point)),
                };
                *stage = Stage::Ghost { until, running };
                match wait_reason(world, running) {
                    Some(_) if now < until => return,
                    Some(reason) => log_not_served(ask.id, point, reason),
                    None => serve(world, ask.id, point, raise),
                }
            }
            self.works.pop_front();
        }
    }
}

/// ゴーストの指定をまだ扱えない理由（扱えるなら `None`）。`running` は、そのゴーストが動いている席。
fn wait_reason(world: &World, running: Option<GhostSeatId>) -> Option<&'static str> {
    if running.is_some_and(|seat| !is_hidden(world, seat)) {
        return None;
    }
    let Some(front) = front_seat(world) else {
        return Some("no_front_seat");
    };
    // 切り替えの途中は前のゴーストの定常の印が残るので、印より先に見る。隠れたゴーストへの表示の切り替えも、
    // 先頭の席の実行系が降りている間は断られ、呼び出しの途中なら呼ばれたゴーストの番に置き換えられる。
    if call_blocked(world) {
        return Some("front_seat_busy");
    }
    if running.is_some() {
        return None;
    }
    // SHIORI の居ない席は定常に入らない。
    let settling = seat_kanade(world, front).is_some() && !is_steady(world, front);
    settling.then_some("front_seat_not_steady")
}

fn serve(world: &mut World, id: RequestId, point: &GhostPoint, raise: Raise) {
    let result = match serve_ghost_point(world, point) {
        GhostServed::Running(seat) => {
            log_raised(id, (raise.seat)(world, seat), Some(point));
            "running"
        }
        GhostServed::DisplaySwitched(_) => "display_switched",
        GhostServed::Called { .. } => "called",
        GhostServed::NotServed { reason } => return log_not_served(id, point, reason),
    };
    tracing::info!(
        event = "boot_request_ghost_served",
        id = ?id,
        value = ?point,
        result,
        "[boot_handoff] 頼まれたゴーストの指定を扱いました"
    );
}

fn log_not_served(id: RequestId, point: &GhostPoint, reason: &str) {
    tracing::warn!(
        event = "boot_request_ghost_served",
        id = ?id,
        value = ?point,
        result = "not_served",
        reason,
        "[boot_handoff] 頼まれたゴーストを呼べません"
    );
}

/// `named` は、全部の窓の後に一番手前へ出したゴーストの指定。
fn log_raised(id: RequestId, windows: usize, named: Option<&GhostPoint>) {
    tracing::info!(
        event = "boot_request_raised",
        id = ?id,
        windows,
        named = ?named,
        "[boot_handoff] 頼みが届いたので、見えているゴーストの窓を手前に出しました"
    );
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
