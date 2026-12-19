//! 排他のアニメーションの開始の門・相手の停止・終了の記録（状態を持たず、再生の表と面の表から毎回求める）。

use areka_emo_compose::{Cell, PatternState};
use areka_sakura::ActorKey;
use dola::{TimePoint, TimeSpan};

use super::play::undressed;
use super::{Playback, SlotPlayback, push_top, top_clock};
use crate::origin::{CellClock, CellHistory};
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{FrameStatus, elapsed_since, frame_at, is_stop_frame};

/// 排他のアニメーションの再生が終わった原因。
#[derive(Clone, Copy, Debug)]
pub(super) enum ExclusiveEndCause {
    Finished,
    Stopped,
    Called,
    GateClosed,
    SurfaceChanged,
    Evicted,
    Replaced,
}

/// `anim` の再生 `play` が時刻 `at` に再生しているか（`always` は始まっていれば常に・ほかは最後のコマを過ぎる
/// か `-1` に着くまで）。
fn playing_at(anim: &LoopAnimation, play: &Playback, at: TimePoint) -> bool {
    if play.started_at > at {
        return false;
    }
    matches!(anim.trigger, LoopTrigger::Always { .. })
        || matches!(
            frame_at(&anim.frames, &play.pace, elapsed_since(at, play.started_at)),
            FrameStatus::Pending | FrameStatus::Active(_)
        )
}

/// `x` が時刻 `at` に再生している排他のアニメーションか（門 `gates` が閉じて進行が止める再生は数えない）。
fn holds(x: &LoopAnimation, plays: &SlotPlayback, gates: &SlotGates<'_>, at: TimePoint) -> bool {
    x.options.exclusive.is_some()
        && !undressed(x, gates)
        && plays.get(&x.id).is_some_and(|p| playing_at(x, p, at))
}

/// 時刻 `at` に `candidate` の開始を止める、再生中の排他のアニメーションの ID（一番上の再生だけを見る）。
pub(super) fn holder_at(
    plays: &SlotPlayback,
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    surface_id: u32,
    candidate: &LoopAnimation,
    at: TimePoint,
) -> Option<u32> {
    table
        .animations(surface_id)
        .iter()
        .find(|x| holds(x, plays, gates, at) && table.excludes(surface_id, x, candidate))
        .map(|x| x.id)
}

/// 再生 `play` が `-1` に着くか最後のコマを過ぎる時刻（`always` は終わらないので `None`）。
fn end_of(anim: &LoopAnimation, play: &Playback) -> Option<TimePoint> {
    if matches!(anim.trigger, LoopTrigger::Always { .. }) {
        return None;
    }
    let mut acc = TimeSpan::ZERO;
    for (i, f) in anim.frames.iter().enumerate() {
        acc = acc + play.pace.wait(0, i, f.wait);
        if is_stop_frame(f) {
            break;
        }
    }
    play.started_at.checked_add(acc)
}

/// 門が開いた `candidate` を始める時刻: `candidate` を相手にする排他の再生が `at` までに終わった時刻の最も
/// 遅いもの（無ければ `at`）。終わりは、まだ `plays` に残る再生の最後のコマを過ぎた時刻、門 `gates` が
/// 閉じた再生の `at`、この評価で止めて `history` に残る時計の時刻。
pub(super) fn reopened_at(
    plays: &SlotPlayback,
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    history: &CellHistory,
    surface_id: u32,
    candidate: &LoopAnimation,
    at: TimePoint,
) -> TimePoint {
    let end = |x: &LoopAnimation| {
        let play = plays.get(&x.id);
        let stopped = history.0.iter().filter(|r| {
            r.level.is_none()
                && r.animation == x.id
                && matches!(
                    r.prior,
                    Some(CellClock::Play { .. } | CellClock::Always { .. })
                )
        });
        play.and_then(|p| end_of(x, p))
            .into_iter()
            .chain(play.filter(|_| undressed(x, gates)).map(|_| at))
            .chain(stopped.map(|r| r.at))
            .filter(|&end| end <= at)
            .max()
    };
    table
        .animations(surface_id)
        .iter()
        .filter(|x| table.excludes(surface_id, x, candidate))
        .filter_map(end)
        .max()
        .unwrap_or(at)
}

/// 時刻 `at` に再生している排他のアニメーションの相手の再生とコマを外す（`always` の相手は欄を消えている
/// にする）。外す物が無ければ何もしない。
pub(super) fn settle(
    plays: &mut SlotPlayback,
    pattern: &mut PatternState,
    history: &mut CellHistory,
    key: &(ActorKey, Slot),
    (table, gates): (&AnimationTable, &SlotGates<'_>),
    surface_id: u32,
    at: TimePoint,
) {
    let anims = table.animations(surface_id);
    for x in anims {
        if !holds(x, plays, gates, at) {
            continue;
        }
        for y in anims.iter().filter(|y| table.excludes(surface_id, x, y)) {
            let always = matches!(y.trigger, LoopTrigger::Always { .. });
            let cell = pattern.cell(None, y.id);
            let shown = if always {
                cell != Cell::Blank
            } else {
                cell != Cell::Rest
            };
            let play = plays.get(&y.id).copied();
            if play.is_none() && !shown {
                continue;
            }
            push_top(
                history,
                y.id,
                top_clock(anims, y.id, play.as_ref(), pattern),
                at,
            );
            plays.remove(&y.id);
            if always {
                pattern.set_blank(y.id);
            } else {
                pattern.remove(y.id);
            }
            tracing::info!(
                scope = key.0.as_str(),
                slot = ?key.1,
                animation_id = x.id,
                stopped = y.id,
                "seriko: 排他のアニメーションが相手を止めた"
            );
            if play.is_some() {
                log_exclusive_end(key, y, ExclusiveEndCause::Evicted);
            }
        }
    }
}

/// `anim` が排他のアニメーションなら、その再生の終了を記録する。
pub(super) fn log_exclusive_end(
    key: &(ActorKey, Slot),
    anim: &LoopAnimation,
    cause: ExclusiveEndCause,
) {
    if anim.options.exclusive.is_some() {
        log_end(key, anim.id, cause);
    }
}

/// 排他のアニメーション `animation_id` の再生の終了を記録する。
pub(super) fn log_end(key: &(ActorKey, Slot), animation_id: u32, cause: ExclusiveEndCause) {
    tracing::info!(
        scope = key.0.as_str(),
        slot = ?key.1,
        animation_id,
        ?cause,
        "seriko: 排他のアニメーションが終わった"
    );
}

#[cfg(test)]
#[path = "looper_exclusive_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "looper_exclusive_end_tests.rs"]
mod end_tests;

#[cfg(test)]
#[path = "looper_exclusive_scope_tests.rs"]
mod scope_tests;
