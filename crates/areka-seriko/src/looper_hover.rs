//! looper の子: 乗るたびの始め直し（乗った名前に結び付いた animation の印を捨てる）。

use std::collections::HashMap;

use areka_sakura::ActorKey;
use dola::TimePoint;

use super::SlotPlayback;
use super::top_calls::StoppedAlways;
use crate::parts::PartClocks;
use crate::state::{ScopeStates, Slot};
use crate::table::{AnimationTable, LoopTrigger};
use crate::timeline::{FrameStatus, elapsed_since, frame_at};
use crate::trigger::Armed;

/// スコープ → 最後に始め直した（乗っている名前, 乗った時刻）。
pub(super) type HoverSeen = HashMap<ActorKey, (Box<str>, TimePoint)>;

/// `key` のシェルの面で、乗っている名前か乗った時刻が控え `seen` と違えば（新しく乗った）、その名前に結び付いた
/// animation の `runonce` の印と止めた `always` の印を、一番上の面と全部の部品で捨てて控えを書き換える。時刻 `at` に
/// 再生中の 1 回の形は捨てない。離れていれば控えを消すだけ。
#[allow(clippy::too_many_arguments)]
pub(super) fn renew_hovered(
    seen: &mut HoverSeen,
    armed: &mut HashMap<(ActorKey, Slot), Armed>,
    stopped_always: &mut StoppedAlways,
    parts: &mut PartClocks,
    playback: &HashMap<(ActorKey, Slot), SlotPlayback>,
    key: &(ActorKey, Slot),
    table: &AnimationTable,
    states: &ScopeStates,
    at: TimePoint,
) {
    let (scope, Slot::Shell) = key else {
        return;
    };
    let (Some(region), Some(since)) = (states.hover_region(scope), states.hover_since(scope))
    else {
        seen.remove(scope);
        return;
    };
    if seen
        .get(scope)
        .is_some_and(|(r, s)| **r == *region && *s == since)
    {
        return;
    }
    seen.insert(scope.clone(), (region.into(), since));
    parts.forget_hovered(key, table, region, at);
    let Some(sid) = states.surface_of(scope, Slot::Shell) else {
        return;
    };
    let plays = playback.get(key);
    for anim in (table.animations(sid).iter()).filter(|a| a.hover.as_deref() == Some(region)) {
        let playing = anim.trigger == LoopTrigger::Runonce
            && plays.and_then(|pb| pb.get(&anim.id)).is_some_and(|p| {
                matches!(
                    frame_at(&anim.frames, &p.pace, elapsed_since(at, p.started_at)),
                    FrameStatus::Pending | FrameStatus::Active(_)
                )
            });
        if playing {
            continue;
        }
        stopped_always.remove(&(scope.clone(), Slot::Shell, anim.id));
        if let Some(state) = armed.get_mut(key) {
            state.forget(anim.id);
        }
    }
}
