//! 表示倍率の 2 つの値をゴーストの層へ書き、書けたときだけ席の表示倍率の相へ知らせる口。

use std::sync::mpsc::Receiver;

use areka_emo_present::DisplayZoom;
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_sylphya::{Kvs, PersistKey, PersistScope, WriteOutcome};
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::world::{WakingSender, waking_channel};

use crate::frame::RuntimeWiring;

/// 席へ知らせる表示倍率の値の変わり（値そのものを運ぶ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalingChange {
    Shell(DisplayZoom),
    BalloonSync(bool),
}

impl ScalingChange {
    fn entry(self) -> (String, String) {
        match self {
            ScalingChange::Shell(zoom) => (
                PersistKey::DisplayZoom.to_canonical_key(),
                zoom.percent().to_string(),
            ),
            ScalingChange::BalloonSync(on) => {
                (PersistKey::BalloonSync.to_canonical_key(), on.to_string())
            }
        }
    }
}

/// 席の表示倍率の相への送り口（Clone + Send）。
#[derive(Clone, Debug)]
pub struct ScalingSender {
    tx: WakingSender<ScalingChange>,
    seat: Option<GhostSeatId>,
}

impl ScalingSender {
    /// 席の受け口と対の送り口を作る。
    pub(crate) fn channel(seat: Option<GhostSeatId>) -> (ScalingSender, Receiver<ScalingChange>) {
        let (tx, rx) = waking_channel();
        (ScalingSender { tx, seat }, rx)
    }

    fn closed(seat: GhostSeatId) -> ScalingSender {
        ScalingSender::channel(Some(seat)).0
    }
}

/// ゴーストの層へ書き、書けたときだけ席へ知らせて次のフレームを起こす。
///
/// 置き場の書きを待つので UI スレッドの外で呼ぶ。
pub fn write_scaling(kvs: &Kvs, seat: &ScalingSender, change: ScalingChange) -> WriteOutcome {
    let (key, value) = change.entry();
    let outcome = kvs.put(PersistScope::Ghost, &[(&key, &value)]);
    notify_if_written(outcome, seat, change)
}

pub(crate) fn notify_if_written(
    outcome: WriteOutcome,
    seat: &ScalingSender,
    change: ScalingChange,
) -> WriteOutcome {
    if outcome == WriteOutcome::Written && seat.tx.send(change).is_err() {
        log_dropped(seat, change);
    }
    outcome
}

/// 席の送り口。結線の無い席では受け口の閉じた送り口を返す。
pub fn seat_scaling_sender(world: &World, seat: GhostSeatId) -> ScalingSender {
    match in_seat_map::<RuntimeWiring>(world, seat) {
        Some(wiring) => ScalingSender {
            seat: Some(seat),
            ..wiring.scaling_sender()
        },
        None => ScalingSender::closed(seat),
    }
}

fn log_dropped(seat: &ScalingSender, change: ScalingChange) {
    debug!(
        event = "scaling_notice_dropped",
        seat = seat.seat.map(GhostSeatId::get),
        change = ?change,
        "表示倍率の知らせの受け口が無いので送らなかった（覚えた値は次の起動で効く）"
    );
}

#[cfg(test)]
#[path = "scaling_write_tests.rs"]
mod tests;
