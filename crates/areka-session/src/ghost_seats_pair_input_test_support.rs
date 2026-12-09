//! 2 体の World の席ごとに、入力の偽の結線（マウス・選択肢・中断）を据えるテストの支え。

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use areka_runtime::talk_clock::TalkClock;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use areka_runtime::user_break_cue::NoUserBreakSignal;
use bevy_ecs::world::World;
use dola::TimePoint;

/// 席の偽の入力の結線の端。
pub struct FakeInputEnds {
    /// マウスと中断が送る偽の kanade の受け端。
    pub kanade: Receiver<KanadeMsg>,
    /// 選択肢の配り口が送る偽の dispatcher の受け端。
    pub dispatcher: Receiver<DispatcherMsg>,
    /// 中断の旗の線の送り口。
    pub no_user_break: Sender<NoUserBreakSignal>,
    /// 中断の「隠せ」の受け端。
    pub lifecycle: Receiver<TalkLifecycleSignal>,
}

/// 本番と同じ結線の口で席の入力の結線を作り、席の表へ移して端を返す。
pub fn put_fake_input_for_test(world: &mut World, seat: GhostSeatId) -> FakeInputEnds {
    let (kanade_tx, kanade) = mpsc::channel();
    let (dispatcher_tx, dispatcher) = mpsc::channel();
    let (no_user_break, flag_rx) = mpsc::channel();
    let (lifecycle_tx, lifecycle) = mpsc::channel();
    areka_input::wire_mouse_input(world, kanade_tx.clone(), "");
    areka_input::balloon::wire_balloon_choice(world);
    areka_input::choice_drain::wire_choice_drain(world, dispatcher_tx);
    areka_input::user_break::wire_user_break(
        world,
        flag_rx,
        lifecycle_tx,
        kanade_tx,
        TalkClock::new(Arc::new(|| TimePoint::ZERO)),
    );
    areka_input::seat_route::bind_pending_input(world, seat);
    FakeInputEnds {
        kanade,
        dispatcher,
        no_user_break,
        lifecycle,
    }
}

#[cfg(test)]
#[path = "ghost_seats_pair_input_tests.rs"]
mod tests;
