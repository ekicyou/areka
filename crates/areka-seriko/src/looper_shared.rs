//! `shared-index` の引き継ぎ: `\s` で面を離れる時の控えと、入る時に同じ pattern 番号のコマから続ける置き方。

use areka_sakura::ActorKey;
use dola::TimePoint;

use super::exclusive::holder_at;
use super::{Playback, SlotPlayback, push_top};
use crate::origin::CellHistory;
use crate::pace::Pace;
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{FrameStatus, LoopRng, current_frame_index, elapsed_since, frame_at};

/// 面を離れた (スコープ, スロット) と時刻、控えた再生。控えは直後の作り直しの間だけ使う。
#[derive(Debug, Default)]
pub(super) struct SharedCarry {
    key: Option<((ActorKey, Slot), TimePoint)>,
    /// (animation ID, 控えた pattern 番号（`None` はまだ出していない）, 排他のアニメーションか)
    items: Vec<(u32, Option<u32>, bool)>,
}

impl SharedCarry {
    /// 離れる面の `anims` のうち、`shared-index` を持ち時刻 `at` に再生している再生の今の pattern 番号を控える。
    pub(super) fn capture(
        &mut self,
        key: &(ActorKey, Slot),
        plays: &SlotPlayback,
        anims: &[LoopAnimation],
        at: TimePoint,
    ) {
        self.items.clear();
        for anim in anims {
            let (Some(shared), Some(play)) = (&anim.options.shared_patterns, plays.get(&anim.id))
            else {
                continue;
            };
            if let Some(frame) = frame_now(anim, play, at) {
                self.items.push((
                    anim.id,
                    frame.and_then(|i| shared.get(i).copied()),
                    anim.options.exclusive.is_some(),
                ));
            }
        }
        self.key = (!self.items.is_empty()).then(|| (key.clone(), at));
    }

    /// 作り直しの頭で呼ぶ: 控えが `scope` の `slot` の時刻 `at` の物なら真（中身は [`SharedCarry::place`] が使う）。
    /// 違えば控えを捨てる。
    pub(super) fn claim(&mut self, scope: &ActorKey, slot: Slot, at: TimePoint) -> bool {
        let hit =
            (self.key.take()).is_some_and(|((s, sl), t)| s == *scope && sl == slot && t == at);
        if !hit {
            self.items.clear();
        }
        hit
    }

    /// 入った面 `surface_id` の同じ ID の animation が `shared-index` を持ち、控えと同じ pattern 番号のコマがあり、
    /// 門が開いていれば、そのコマが時刻 `at` に今のコマになる再生を置く（そのコマまでの働きは当て直さない）。
    pub(super) fn place(
        &mut self,
        key: &(ActorKey, Slot),
        plays: &mut SlotPlayback,
        (table, gates, surface_id): (&AnimationTable, &SlotGates<'_>, u32),
        at: TimePoint,
        wait: &mut LoopRng,
        history: &mut CellHistory,
    ) {
        for (id, carried, _) in self.items.drain(..) {
            let Some(anim) = table.animations(surface_id).iter().find(|a| a.id == id) else {
                continue;
            };
            let Some(shared) = &anim.options.shared_patterns else {
                continue;
            };
            if !anim.may_start(gates)
                || holder_at(plays, (table, gates), surface_id, anim, at).is_some()
            {
                continue;
            }
            let (pattern, start) = match carried {
                Some(p) => (
                    p,
                    (shared.iter().position(|&q| q == p))
                        .and_then(|j| Pace::start_at_frame(anim, j, at, wait)),
                ),
                None => match shared.first() {
                    Some(&p) => (p, Some((at, Pace::start(anim, at, wait)))),
                    None => continue,
                },
            };
            let Some((started_at, pace)) = start else {
                continue;
            };
            plays.insert(
                id,
                Playback {
                    started_at,
                    acts_through: Some(at),
                    pace,
                },
            );
            push_top(history, id, None, at);
            tracing::info!(
                scope = key.0.as_str(),
                slot = ?key.1,
                animation_id = id,
                pattern,
                "seriko: shared-index で前の面の続きから再生"
            );
        }
    }
}

/// `play` の時刻 `at` の今のコマ（`Some(None)` はまだ出していない・`None` は再生していない）。
fn frame_now(anim: &LoopAnimation, play: &Playback, at: TimePoint) -> Option<Option<usize>> {
    if play.started_at > at {
        return None;
    }
    if let LoopTrigger::Always { laps, .. } = anim.trigger {
        let last = anim.frames.len().checked_sub(1)?;
        let (lap, in_lap) = play.pace.locate(anim, play.started_at, at);
        if laps.is_some_and(|n| lap >= u64::from(n.get())) {
            return Some(Some(last));
        }
        return Some(
            current_frame_index(&anim.frames, &play.pace, lap, in_lap)
                .or((lap > 0).then_some(last)),
        );
    }
    match frame_at(&anim.frames, &play.pace, elapsed_since(at, play.started_at)) {
        FrameStatus::Pending => Some(None),
        FrameStatus::Active(i) => Some(Some(i)),
        FrameStatus::Stopped | FrameStatus::FinishedResidual(_) => None,
    }
}

#[cfg(test)]
#[path = "looper_shared_tests.rs"]
mod tests;
