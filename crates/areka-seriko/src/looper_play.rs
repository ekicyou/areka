//! 一番上の再生 1 本の進行と、再生全部を時刻のコマへ進める処理。

use std::collections::{HashMap, HashSet};

use areka_emo_compose::PatternState;
use dola::TimePoint;
use dola::cue::ActorKey;

use super::exclusive::{ExclusiveEndCause, log_exclusive_end};
use super::{
    Playback, SlotPlayback, log_play_end, push_top, put_top_always, put_visible, top_clock,
};
use crate::origin::{CellClock, CellHistory};
use crate::pace::LapLength;
use crate::state::Slot;
use crate::stop_log::{StopCause, log_top_stop};
use crate::table::{LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{FrameStatus, current_frame_index, elapsed_since, frame_at, stop_frame};

/// 一番上の再生 1 本（`always` 以外の `play`）の時刻 `at` のコマを欄へ置く。終えていれば
/// （負の番号で止まった・末尾に着いた）再生を捨てて終わりを記録し、`history` に足す。刻みの進行と、
/// 引き金が終えた再生を入れ替えるとき（[`fire_top_triggers`]）の両方がここを通る。
#[allow(clippy::too_many_arguments)]
pub(super) fn put_top_play(
    new_pattern: &mut PatternState,
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    warned_negative: &mut HashSet<(ActorKey, Slot, u32)>,
    key: &(ActorKey, Slot),
    anim: &LoopAnimation,
    play: Playback,
    at: TimePoint,
    history: &mut CellHistory,
) {
    let (scope, slot, anim_id) = (&key.0, key.1, anim.id);
    let Playback {
        started_at, pace, ..
    } = play;
    let elapsed = elapsed_since(at, started_at);
    let ended = Some(CellClock::Play { started_at, pace });
    let is_talk = matches!(anim.trigger, LoopTrigger::Talk { .. });
    match frame_at(&anim.frames, &pace, elapsed) {
        // 先頭デッドライン未到達＝ベース露出。再発火時はここで残留コマが即時クリアされる。
        FrameStatus::Pending => {
            new_pattern.remove(anim_id);
        }
        // 現在コマ 1 枚を搬送。Active は再生継続、FinishedResidual は残留のうえ playback 除去。
        // 働きのコマなら前の描くコマを置く。
        FrameStatus::Active(i) | FrameStatus::FinishedResidual(i) => {
            put_visible(new_pattern, anim, i);
            // 末尾非負到達（FinishedResidual）＝もう「再生中」ではない → playback のみ除去
            // （コマは残す・IdleResidual へ）。Active は再生継続でここは通らない。
            let is_last = i == anim.frames.len() - 1;
            if is_last {
                if let Some(pb) = playback.get_mut(key) {
                    pb.remove(&anim_id);
                }
                push_top(history, anim_id, ended, at);
                log_play_end!(
                    is_talk,
                    scope = scope.as_str(),
                    slot = ?slot,
                    animation_id = anim_id,
                    "seriko: loop 末尾残留（最終コマ保持・再抽選対象へ）"
                );
                log_exclusive_end(key, anim, ExclusiveEndCause::Finished);
            }
        }
        // 負 surface（`-1` 等）→ コマ除去＋playback 除去でベース復帰。
        FrameStatus::Stopped => {
            // `-1` は正典駆動、それ以外の負値は初回のみ warn!（自アニメ停止扱い・他アニメ停止は非駆動）。
            if let Some(i) = current_frame_index(&anim.frames, &pace, 0, elapsed)
                .and_then(|i| stop_frame(&anim.frames, i))
            {
                let sid_val = anim.frames[i].surface_id;
                if sid_val != -1 {
                    let wkey = (scope.clone(), slot, anim_id);
                    if warned_negative.insert(wkey) {
                        tracing::warn!(
                            scope = scope.as_str(),
                            slot = ?slot,
                            animation_id = anim_id,
                            surface_id = sid_val,
                            "seriko: loop `-1` 以外の負 surface（自アニメ停止扱い・他アニメ停止 `-2` は非駆動）"
                        );
                    }
                }
            }
            new_pattern.remove(anim_id);
            if let Some(pb) = playback.get_mut(key) {
                pb.remove(&anim_id);
            }
            push_top(history, anim_id, ended, at);
            log_play_end!(
                is_talk,
                scope = scope.as_str(),
                slot = ?slot,
                animation_id = anim_id,
                "seriko: loop 停止（負 surface でベース復帰）"
            );
            log_exclusive_end(key, anim, ExclusiveEndCause::Stopped);
        }
    }
}

/// 面の段 `key` の範囲つきの `always` の再生の周の錨を、評価の時刻 `now` を含む周まで進める。評価 1 回に
/// つき 1 回、その評価のどの読み手（引き金・働きのコマ・コマを置く所・起点）よりも前に呼ぶ（一番上の錨を
/// 進めるのはここだけ）。
pub(super) fn advance_top_anchors(
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    key: &(ActorKey, Slot),
    anims: &[LoopAnimation],
    now: TimePoint,
) {
    let Some(plays) = playback.get_mut(key) else {
        return;
    };
    for anim in anims {
        if let LoopTrigger::Always {
            lap: LapLength::Paced,
            ..
        } = anim.trigger
            && let Some(play) = plays.get_mut(&anim.id)
        {
            play.pace.advance(&anim.frames, now);
        }
    }
}

/// 着せ替えか乗っている名前から外れて、進行が止める再生か。
pub(super) fn undressed(anim: &LoopAnimation, gates: &SlotGates<'_>) -> bool {
    !anim.may_continue(gates)
        || matches!(anim.trigger, LoopTrigger::BindRandom { .. })
            && !gates.binds.contains(anim.gate)
}

/// 一番上の再生を全部（`skip` を除く）時刻 `at` のコマへ進めて欄へ置く。表に無い・着せ替えから外れた
/// 再生は止め、終えた再生は捨てて記録する（乗っている名前が外れて止めた記録は出さない・`lent` は離れた名前が貸していた組）。刻みの進行と
/// 作り直し（[`LoopRuntime::refresh`]）が通る。
#[allow(clippy::too_many_arguments)]
pub(super) fn advance_top_plays(
    new_pattern: &mut PatternState,
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    warned_negative: &mut HashSet<(ActorKey, Slot, u32)>,
    key: &(ActorKey, Slot),
    (anims, gates): (&[LoopAnimation], &SlotGates<'_>),
    skip: &[u32],
    (at, lent): (TimePoint, &[u32]),
    history: &mut CellHistory,
    ids: &mut Vec<u32>,
) {
    let (scope, slot) = (&key.0, key.1);
    // 再生中 animation id を昇順で処理（決定論の warn! 順）。
    ids.clear();
    if let Some(pb) = playback.get(key) {
        ids.extend(pb.keys().copied().filter(|id| !skip.contains(id)));
    }
    ids.sort_unstable();

    for &anim_id in ids.iter() {
        let Some(&play) = playback.get(key).and_then(|pb| pb.get(&anim_id)) else {
            continue;
        };
        let started_at = play.started_at;
        let Some(anim) = anims.iter().find(|a| a.id == anim_id) else {
            // 防御: 表に無い（surface 変化直後の齟齬等）→ playback もコマも落とす。
            log_top_stop(StopCause::NotInTable, scope, slot, anim_id, None);
            if let Some(pb) = playback.get_mut(key) {
                pb.remove(&anim_id);
            }
            push_top(
                history,
                anim_id,
                Some(CellClock::Play {
                    started_at,
                    pace: play.pace,
                }),
                at,
            );
            new_pattern.remove(anim_id);
            continue;
        };

        // 着せ替えから外れた再生は、繰り返しでも呼び出しで始まったものでも止める。状態側の除去（`commit_bind` の
        // `drop_residual_frames`）は再生を触らないので、ここで止めないと下の進行が同じコマを置き直す。
        if undressed(anim, gates) {
            let prior = top_clock(anims, anim_id, Some(&play), new_pattern);
            push_top(history, anim_id, prior, at);
            new_pattern.remove(anim_id);
            if let Some(pb) = playback.get_mut(key) {
                pb.remove(&anim_id);
            }
            log_exclusive_end(key, anim, ExclusiveEndCause::GateClosed);
            if anim.stopped_by_script(gates, lent) {
                tracing::info!(
                    scope = scope.as_str(),
                    slot = ?slot,
                    animation_id = anim_id,
                    "seriko: loop bind から外れた ID の再生を停止（保持コマ除去・bindopt 7.3）"
                );
            }
            continue;
        }

        // `always` は周の頭へ戻って続く（末尾でも負の番号でも再生を捨てない）。
        if matches!(anim.trigger, LoopTrigger::Always { .. }) {
            // 出来事の時刻で生まれた再生は刻みより僅かに後に始まりうるので 0 で止める。
            put_top_always(new_pattern, anim, &play.pace, started_at, at);
            continue;
        }

        put_top_play(
            new_pattern,
            playback,
            warned_negative,
            key,
            anim,
            play,
            at,
            history,
        );
    }
}
