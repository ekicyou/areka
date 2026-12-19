//! 一番上の面の開始の順（手前の引き金 → その時刻の排他のアニメーション → ほか）と、抽選 1 本。

use std::collections::{HashMap, HashSet};

use areka_emo_compose::{BindSet, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::exclusive::{holder_at, settle};
use super::top_calls::{StoppedAlways, push_top, run_top_calls, start_always, top_clock};
use super::top_trigger::{fire_top_triggers, plan_top_triggers};
use super::{Playback, SlotPlayback, TickWork};
use crate::calls::CallOutcome;
use crate::origin::CellHistory;
use crate::pace::Pace;
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{FrameStatus, LoopRng, elapsed_since, frame_at, should_fire};
use crate::trigger::{Armed, BindsOn, TalkWindow};

/// 一番上の抽選の animation `anim` を 1 本引き、当たれば `now` に頭から始める。門 `gates` と着せ替え `binds` が
/// 始めさせないもの・再生中のもの・排他の門に当たるものは乱数を引かずに飛ばす。入れ替えた前の時計（無ければ
/// `pattern` の末尾で保っているコマ）は `history` に足す。始めたら真。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_top(
    anim: &LoopAnimation,
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    key: &(ActorKey, Slot),
    (table, gates, sid): (&AnimationTable, &SlotGates<'_>, u32),
    binds: &BindSet,
    pattern: &PatternState,
    history: &mut CellHistory,
    now: TimePoint,
    (rng, wait): (&mut LoopRng, &mut LoopRng),
) -> bool {
    if !anim.may_start(gates) {
        return false;
    }
    let k = match anim.trigger {
        LoopTrigger::Random { k } => k,
        LoopTrigger::BindRandom { k } if binds.contains(anim.id) => k,
        _ => return false,
    };
    // この刻みで `-1` か末尾に着いた再生は再生中と見なさない（働きのコマは今の時刻まで当て済み・部品と同じ見方）。
    let is_playing = playback.get(key).is_some_and(|pb| {
        holder_at(pb, (table, gates), sid, anim, now).is_some()
            || pb.get(&anim.id).is_some_and(|p| {
                matches!(
                    frame_at(&anim.frames, &p.pace, elapsed_since(now, p.started_at)),
                    FrameStatus::Pending | FrameStatus::Active(_)
                )
            })
    });
    if is_playing || !should_fire(k, rng) {
        return false;
    }
    let prev = playback.get(key).and_then(|pb| pb.get(&anim.id));
    let prior = top_clock(table.animations(sid), anim.id, prev, pattern);
    push_top(history, anim.id, prior, now);
    playback.entry(key.clone()).or_default().insert(
        anim.id,
        Playback {
            started_at: now,
            acts_through: None,
            pace: Pace::start(anim, now, wait),
        },
    );
    tracing::info!(
        scope = key.0.as_str(),
        slot = ?key.1,
        animation_id = anim.id,
        k,
        "seriko: loop 抽選発火（再生開始・先頭コマから）"
    );
    true
}

/// 一番上の面 `key` の、時刻 `now` までの開始を回す: `now` より前の引き金を時刻の順に → 今ある再生の `now` の
/// 働きのコマ → `now` の排他のアニメーション（`always`・抽選・ちょうどの引き金）を ID の順に → `now` のほかの
/// 引き金 → それらの頭の働きのコマ。排他のアニメーションを入れた時刻に相手を止めるので、同じ時刻の相手は門に
/// 当たり、開始の記録も頭のコマの働きも出ない。
///
/// 引き金は `state` が在るときだけ、`always` は窓が開いている（`open`）ときだけ、抽選は `lottery`（抽選の乱数と
/// 着せ替えの集合）が在るときだけ回す。排他でない抽選と `always` は呼び手が後で回す。
///
/// 返すのは [`fire_top_triggers`] と同じ 3 つ（働きのコマの結果と呼び出しで始まった番号は、この中の全部の
/// 働きのコマの分）。
#[allow(clippy::too_many_arguments)]
pub(super) fn start_top_at<'a>(
    mut state: Option<&mut Armed>,
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    pattern: &mut PatternState,
    warned_negative: &mut HashSet<(ActorKey, Slot, u32)>,
    key: &(ActorKey, Slot),
    now: TimePoint,
    talk: Option<&TalkWindow<'_>>,
    (binds_on, hovered): (Option<&BindsOn>, Option<TimePoint>),
    (stopped, face, pick, wait): (
        &mut StoppedAlways,
        (&'a AnimationTable, &SlotGates<'_>, u32),
        &mut LoopRng,
        &mut LoopRng,
    ),
    (open, mut lottery): (bool, Option<(&mut LoopRng, &BindSet)>),
    history: &mut CellHistory,
    work: &mut TickWork,
) -> (Vec<(&'a LoopAnimation, TimePoint)>, CallOutcome, Vec<u32>) {
    let (table, gates, sid) = face;
    work.due.clear();
    if let Some(state) = state.as_deref() {
        let words = table.animations(sid).iter();
        let anims = words.filter(|a| a.has_word() && a.may_start(gates));
        plan_top_triggers(state, anims, now, talk, (binds_on, hovered), work);
    }
    let due = &work.due;
    let before = due.partition_point(|e| e.0 < now);
    let rest = before + due[before..].partition_point(|e| e.0 == now && !e.1);
    let (mut fired, mut outcome, mut called) = (Vec::new(), CallOutcome::default(), Vec::new());
    macro_rules! fire {
        ($due:expr) => {
            if let Some(state) = state.as_deref_mut() {
                let (f, o, c) = fire_top_triggers(
                    state,
                    playback,
                    pattern,
                    warned_negative,
                    key,
                    $due,
                    binds_on,
                    (&mut *stopped, face, &mut *pick, &mut *wait),
                    history,
                );
                fired.extend(f);
                outcome = outcome.then(o);
                called.extend(c);
            }
        };
    }
    macro_rules! calls {
        () => {
            let (o, c) = run_top_calls(
                playback,
                pattern,
                stopped,
                key,
                face,
                now,
                (&mut *pick, &mut *wait),
                history,
            );
            outcome = outcome.then(o);
            called.extend(c);
        };
    }
    fire!(&due[..before]);
    calls!();
    for x in table
        .lottery_order(sid)
        .take_while(|a| a.options.exclusive.is_some())
    {
        let begun = match x.trigger {
            LoopTrigger::Always { .. } => {
                open && start_always(playback, stopped, face, hovered, key, x, now, wait, history)
            }
            LoopTrigger::Random { .. } | LoopTrigger::BindRandom { .. } => {
                lottery.as_mut().is_some_and(|(rng, binds)| {
                    draw_top(
                        x,
                        playback,
                        key,
                        face,
                        binds,
                        pattern,
                        history,
                        now,
                        (rng, &mut *wait),
                    )
                })
            }
            _ => {
                if let Some(i) = due[before..rest].iter().position(|e| e.2 == x.id) {
                    fire!(&due[before + i..=before + i]);
                }
                false
            }
        };
        if begun && let Some(plays) = playback.get_mut(key) {
            settle(plays, pattern, history, key, (table, gates), sid, now);
        }
    }
    fire!(&due[rest..]);
    calls!();
    (fired, outcome, called)
}
