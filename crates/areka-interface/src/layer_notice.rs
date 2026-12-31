//! 層の間の知らせ（下の層で起きた事を上の層へ伝える値）と、受け手の送り口の列。

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use areka_ghost::sink::BootKey;
use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::{Resource, SystemSet, World};
use bevy_ecs::schedule::ScheduleLabel;
use wintf::ecs::world::{FrameCount, TickWaker};

use crate::skin::SkinKind;

/// 層の間の知らせ（起きた事だけを表し、受け手にさせたい処理は表さない）。
#[derive(Clone, Debug)]
pub enum LayerNotice {
    /// 席の差し替えの相が終わった。
    SkinPhaseEnded {
        seat: GhostSeatId,
        kind: SkinKind,
        dir: PathBuf,
    },
    /// 席の窓が増減した。
    SeatWindowsChanged { seat: GhostSeatId },
    /// 実行系の結線が済んだ（席はまだ決まっていないことがある）。
    RuntimeWired {
        boot: BootKey,
        kanade: Sender<KanadeMsg>,
    },
    /// 席を据えた（実行系の無い席は `boot` が `None`）。
    SeatBound {
        seat: GhostSeatId,
        boot: Option<BootKey>,
    },
    /// 切替が終わった（`reached_target` が真なら切替先が定常に入った）。
    SwitchEnded {
        seat: GhostSeatId,
        reached_target: bool,
    },
    /// 席のゴーストが定常に入った。
    SeatSteady { seat: GhostSeatId },
    /// 切替で前のゴーストを降ろして窓を閉じ、印に従って起こすのを待たせた。
    SwitchBootHeld { seat: GhostSeatId },
    /// 終了が始まった（背景の仕事の門を全部閉じた後）。
    ExitStarted,
}

/// 取り出しの済んでいない知らせ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsettled {
    /// 知らせの数（受け手の数は掛けない）。
    pub count: u64,
    /// 最初の知らせを送ったフレーム番号。
    pub since_frame: u32,
}

#[derive(Default)]
struct State {
    senders: Vec<Sender<LayerNotice>>,
    unsettled: Option<Unsettled>,
    finished_frame: u32,
}

impl State {
    fn running(&self, frame: Option<u32>) -> bool {
        frame.is_some_and(|frame| frame != self.finished_frame)
    }
}

/// 知らせの受け手の送り口の列（1 つの受け手につき 1 本）。
#[derive(Resource, Default)]
pub struct LayerNoticeSubscribers(Mutex<State>);

impl LayerNoticeSubscribers {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 取り出しの段。
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct LayerNoticeDrain;

/// 取り出しの段の中の順（下の層が先）。
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LayerNoticeOrder {
    Input,
    Session,
    Body,
}

/// 知らせを全部の受け手へ送る（受け手の処理は待たない・受け手が無ければ何もしない）。
///
/// 刻みの外で送ったときは次の刻みを起こす。
pub fn tell(world: &World, notice: LayerNotice) {
    let Some(subscribers) = world.get_resource::<LayerNoticeSubscribers>() else {
        return;
    };
    let mut state = subscribers.lock();
    state.senders.retain(|tx| tx.send(notice.clone()).is_ok());
    if state.senders.is_empty() {
        return;
    }
    let frame = world.get_resource::<FrameCount>().map(|f| f.0);
    state
        .unsettled
        .get_or_insert(Unsettled {
            count: 0,
            since_frame: frame.unwrap_or(0),
        })
        .count += 1;
    if !state.running(frame) {
        TickWaker::new().wake();
    }
}

/// 受信端を作り、送り口を列へ足す（列が無ければ据える）。
pub fn subscribe(world: &mut World) -> Receiver<LayerNotice> {
    let (tx, rx) = channel();
    world.init_resource::<LayerNoticeSubscribers>();
    world
        .resource::<LayerNoticeSubscribers>()
        .lock()
        .senders
        .push(tx);
    rx
}

/// 取り出しの済んでいない知らせ（無ければ `None`）。
pub fn unsettled(world: &World) -> Option<Unsettled> {
    world
        .get_resource::<LayerNoticeSubscribers>()?
        .lock()
        .unsettled
}

/// 今までに送った知らせを、取り出しの済んだものにする。
pub fn settle(world: &World) {
    if let Some(subscribers) = world.get_resource::<LayerNoticeSubscribers>() {
        subscribers.lock().unsettled = None;
    }
}

/// 刻みが走っているか（[`FrameCount`] が、終えた刻みの番号と違う）。
///
/// [`FrameCount`] か送り口の列が無ければ偽。
pub fn tick_running(world: &World) -> bool {
    let frame = world.get_resource::<FrameCount>().map(|f| f.0);
    world
        .get_resource::<LayerNoticeSubscribers>()
        .is_some_and(|subscribers| subscribers.lock().running(frame))
}

/// 今の [`FrameCount`] を、終えた刻みの番号として控える。
pub fn note_tick_finished(world: &World) {
    if let (Some(subscribers), Some(frame)) = (
        world.get_resource::<LayerNoticeSubscribers>(),
        world.get_resource::<FrameCount>(),
    ) {
        subscribers.lock().finished_frame = frame.0;
    }
}

#[cfg(test)]
#[path = "layer_notice_tests.rs"]
mod tests;
