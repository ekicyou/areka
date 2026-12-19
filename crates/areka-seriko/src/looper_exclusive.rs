//! 排他のアニメーションの開始の門・相手の停止・終了の記録（状態を持たず、再生の表と面の表から毎回求める）。

use areka_emo_compose::{Cell, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::{Playback, SlotPlayback, push_top, top_clock};
use crate::origin::CellHistory;
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger};
use crate::timeline::{FrameStatus, elapsed_since, frame_at};

/// 排他のアニメーションの再生が終わった原因。
#[expect(
    dead_code,
    reason = "再生が外れる所の呼び手が付くまで追い出しだけが作られる"
)]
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

/// `plays` の中で時刻 `at` に再生している排他のアニメーション（表の順）。
fn holders<'a>(
    plays: &'a SlotPlayback,
    anims: &'a [LoopAnimation],
    at: TimePoint,
) -> impl Iterator<Item = &'a LoopAnimation> + 'a {
    anims.iter().filter(move |x| {
        x.options.exclusive.is_some() && plays.get(&x.id).is_some_and(|p| playing_at(x, p, at))
    })
}

/// 時刻 `at` に `candidate` の開始を止める、再生中の排他のアニメーションの ID（一番上の再生だけを見る）。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "開始の門の呼び手が付くまで試験だけが使う")
)]
pub(super) fn holder_at(
    plays: &SlotPlayback,
    table: &AnimationTable,
    surface_id: u32,
    candidate: &LoopAnimation,
    at: TimePoint,
) -> Option<u32> {
    holders(plays, table.animations(surface_id), at)
        .find(|x| table.excludes(surface_id, x, candidate))
        .map(|x| x.id)
}

/// 時刻 `at` に再生している排他のアニメーションの相手の再生とコマを外す（`always` の相手は欄を消えている
/// にする）。外す物が無ければ何もしない。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "進行と開始の呼び手が付くまで試験だけが使う")
)]
pub(super) fn settle(
    plays: &mut SlotPlayback,
    pattern: &mut PatternState,
    history: &mut CellHistory,
    key: &(ActorKey, Slot),
    table: &AnimationTable,
    surface_id: u32,
    at: TimePoint,
) {
    let anims = table.animations(surface_id);
    for x in anims {
        if x.options.exclusive.is_none() || !plays.get(&x.id).is_some_and(|p| playing_at(x, p, at))
        {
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
            if play.is_some() && y.options.exclusive.is_some() {
                log_exclusive_end(key, y.id, ExclusiveEndCause::Evicted);
            }
        }
    }
}

/// 排他のアニメーションの終了を記録する。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "相手の停止の呼び手が付くまで試験だけが使う")
)]
pub(super) fn log_exclusive_end(
    key: &(ActorKey, Slot),
    animation_id: u32,
    cause: ExclusiveEndCause,
) {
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
