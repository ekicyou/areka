//! parts の子: 部品の引き金の配線。
//!
//! [`PartClocks`](super::PartClocks) の評価が部品 1 つごとに呼ぶ [`arm_part`]（構える）と
//! [`fire_part_triggers`]（判定して時計を作る）を置く。「いつ始めるか」の判定は `trigger.rs`、始まった
//! 時計のコマの進み方は親（抽選の時計と同じ経路）が持ち、ここは配線だけ。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use areka_emo_compose::{PartKey, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::part_calls::{Draws, run_part_calls};
use super::{ClockKey, Label, PartAnim, TopOrigin, progress, push_part, unwrite};
use crate::calls::CallOutcome;
use crate::origin::CellHistory;
use crate::pace::Pace;
use crate::state::Slot;
use crate::table::{LoopAnimation, SlotGates};
use crate::timeline::{FrameStatus, elapsed_since, frame_at};
use crate::trigger::{Armed, TalkWindow, log_fired};

/// `runonce`・`periodic`・`talk` を持つ部品なら引き金の状態を返す（無ければ `at` を見え始めの時刻と
/// して構える。呼び手は構えてある部品を先に外す）。3 語を持たない部品は `None`＝状態も記録も生まれない。
pub(super) fn arm_part<'s>(
    armed: &'s mut BTreeMap<PartKey, Armed>,
    anims: &[LoopAnimation],
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    at: TimePoint,
    open: bool,
) -> Option<&'s mut Armed> {
    if !anims.iter().any(LoopAnimation::has_word) {
        return None;
    }
    Some(armed.entry(part).or_insert_with(|| {
        tracing::debug!(
            scope = scope.as_str(),
            slot = ?slot,
            part = %Label(part),
            %at,
            "seriko: part trigger 部品が見えた（引き金を構えた）"
        );
        Armed::arm(at, open, None)
    }))
}

/// 部品 `part` の 3 語の animation を開始の時刻の順（同じ時刻は番号の順）に、その時刻までの部品の
/// 働きのコマを当ててから判定し、始まるものの時計を判定が返した開始の時刻（`runonce` は見え始め・
/// `periodic` は周の境目・`talk` は区切りの文字が現れた時刻で、`at` ではない）で作る。一番上の
/// `fire_top_triggers` と同じ形。始まった animation・働きのコマの結果・呼び出しで始まった
/// animation の番号を返す（`at` までのコマを置くのは呼び手）。
///
/// 「再生中か」は、開始の時刻までの働きのコマを当てた後の時計で、開始の時刻に測る: 時計がその時刻に
/// まだ終わり（負の番号で停止・末尾）でなければ再生中。呼び出しが止めた再生は再生中で
/// なく、呼び出しがちょうど開始の時刻に始めた再生は鳴らした扱いで入れ替えない。
/// 開始の時刻には終えていて、まだ片付けていない再生は、その時刻まで進めて片付けてから
/// （終わりの記録は 1 件）入れ替える。
///
/// `talk` はこの面の文字の窓（部品は文字の数えを持たず、面の数えを借りる）。着せ替えが要る animation は、
/// 控え `top.binds_on` に在る間だけ、有効になった時刻を起点に含めて判定する。hover の animation は、乗った時刻
/// `top.hovered` を起点に含める（一番上と同じ）。刻みと出来事の直後の評価で同じに判定する。乱数は引かない。始めない経路（隠れている・再生中・
/// 境目の前）は記録しない。終えた再生と、入れ替えた前の時計（無ければ末尾で保っているコマ）は
/// `history` に足す。
#[allow(clippy::too_many_arguments)]
pub(super) fn fire_part_triggers<'a>(
    state: &mut Armed,
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    stopped: &mut BTreeSet<ClockKey>,
    warned_negative: &mut HashSet<(ActorKey, Slot, ClockKey)>,
    pattern: &mut PatternState,
    anims: &'a [LoopAnimation],
    (scope, slot, part): (&ActorKey, Slot, PartKey),
    at: TimePoint,
    talk: Option<&TalkWindow<'_>>,
    (top, gates): (&TopOrigin<'_>, &SlotGates<'_>),
    draws: &mut Draws<'_>,
    history: &mut CellHistory,
    fired: &mut BTreeSet<ClockKey>,
) -> (Vec<&'a LoopAnimation>, CallOutcome, Vec<u32>) {
    let (mut due, mut starts) = (Vec::new(), Vec::new());
    for a in anims.iter().filter(|a| a.has_word() && a.hover_open(gates)) {
        state.next_starts_into(a, at, talk, (top.binds_on, top.hovered), &mut starts);
        due.extend(starts.iter().map(|&at| (at, a)));
    }
    due.sort_by_key(|&(at, a)| (at, a.id));
    let (mut started, mut outcome, mut called) = (Vec::new(), CallOutcome::default(), Vec::new());
    for (started_at, anim) in due {
        let (early, by_call) = run_part_calls(
            clocks, stopped, pattern, scope, slot, part, anims, started_at, draws, history,
        );
        outcome = outcome.then(early);
        called.extend(by_call);
        let key = (part, anim.id);
        let prev = match clocks.get(&key) {
            Some(&PartAnim::Playing {
                started_at, pace, ..
            }) => Some((started_at, pace)),
            _ => None,
        };
        let playing = prev.is_some_and(|(p, pace)| {
            p != started_at
                && matches!(
                    frame_at(&anim.frames, &pace, elapsed_since(started_at, p)),
                    FrameStatus::Pending | FrameStatus::Active(_)
                )
        });
        let Some(word) = state.commit(anim, started_at, playing, top.binds_on) else {
            continue;
        };
        if prev.map(|(p, _)| p) != Some(started_at) {
            if prev.is_some() {
                progress(
                    clocks,
                    warned_negative,
                    pattern,
                    scope,
                    slot,
                    part,
                    anim,
                    started_at,
                    history,
                );
            }
            push_part(history, key, false, clocks.get(&key).copied(), started_at);
            // 前の再生のコマは外す＝鳴り直した後は新しい再生の経過だけで決まる。
            unwrite(pattern, part, anim.id);
            clocks.insert(
                key,
                PartAnim::Playing {
                    started_at,
                    acts_through: None,
                    pace: Pace::start(anim, started_at, draws.wait),
                },
            );
        }
        log_fired(anim.id, word, started_at, scope, slot, Some(&Label(part)));
        fired.insert(key);
        started.push(anim);
    }
    (started, outcome, called)
}

/// 2 段目（新しく見えた部品 1 つ）: [`arm_part`] で起点 `origin` に構え、[`fire_part_triggers`] で `at` まで
/// 判定し、何か始まったら働きのコマを `at` まで当てる。始まった animation と呼び出しで始まった animation（呼び手が
/// 欄へ置く）と、働きのコマの結果を返す。何も始まらなければ `None`。
#[allow(clippy::too_many_arguments)]
pub(super) fn judge_part<'a>(
    armed: &mut BTreeMap<PartKey, Armed>,
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    stopped: &mut BTreeSet<ClockKey>,
    warned_negative: &mut HashSet<(ActorKey, Slot, ClockKey)>,
    pattern: &mut PatternState,
    anims: &'a [LoopAnimation],
    (scope, slot, part): (&ActorKey, Slot, PartKey),
    (origin, at, open): (TimePoint, TimePoint, bool),
    talk: Option<&TalkWindow<'_>>,
    (top, gates): (&TopOrigin<'_>, &SlotGates<'_>),
    draws: &mut Draws<'_>,
    history: &mut CellHistory,
    fired: &mut BTreeSet<ClockKey>,
) -> Option<(Vec<&'a LoopAnimation>, CallOutcome)> {
    let state = arm_part(armed, anims, scope, slot, part, origin, open)?;
    let who = (scope, slot, part);
    let (mut heads, early, mut called) = fire_part_triggers(
        state,
        clocks,
        stopped,
        warned_negative,
        pattern,
        anims,
        who,
        at,
        talk,
        (top, gates),
        draws,
        history,
        fired,
    );
    if heads.is_empty() {
        return None;
    }
    let (late, by_call) = run_part_calls(
        clocks, stopped, pattern, scope, slot, part, anims, at, draws, history,
    );
    called.extend(by_call);
    heads.extend(anims.iter().filter(|a| called.contains(&a.id)));
    Some((heads, early.then(late)))
}
