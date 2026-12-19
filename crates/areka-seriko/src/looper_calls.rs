//! 一番上の面の働きのコマの配線。
//!
//! 面の段の再生の表と作りかけの欄を一緒に [`CallPlays`] として貸し、[`run_calls`] で当てる。呼ぶ所は
//! 2 つ: 引き金の判定（`fire_top_triggers`）が開始の時刻ごとにその時刻まで当て（順はその doc の
//! 「同じ時刻 T の中の順」）、刻みと合図は引き金の後と、抽選・`always` の始まりの後（今の時刻に始まる
//! 再生の頭のコマ）の 2 回、コマを置く前に今の時刻まで当てる（今の時刻に始まる再生に、それより前の
//! 呼び出しを当てない。同じ時刻の 2 度目の開始の止めはこの順が前提）。
//! 欄に置くのは描くコマだけ（働きのコマは絵を重ねず、前の絵を残す）。

use std::collections::{BTreeSet, HashMap, HashSet};

use areka_emo_compose::PatternState;
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::exclusive::{ExclusiveEndCause, holder_at, log_exclusive_end, reopened_at, settle};
use super::{LoopRuntime, Playback, SlotPlayback, put_frame};
use crate::calls::{CallOutcome, CallPlays, run_calls};
use crate::origin::{CellClock, CellHistory, CellView, Replaced};
use crate::output::DisplayCommand;
use crate::pace::Pace;
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{AlwaysView, LoopRng, always_visible, visible_frame};

/// 止めた `always` の印（スコープ, 面の段, animation）。印がある間は始め直さず、面を出したときに消す。
pub(super) type StoppedAlways = HashSet<(ActorKey, Slot, u32)>;

/// ずれの持ち主: (スコープ, 面の段) ごとの
/// 今のずれ（無ければ 0）と、まだ出していないずれの命令。ずれは `PatternState` に入れない（書き出しに
/// 写らない）。
#[derive(Default)]
pub(super) struct Shifts {
    now: HashMap<(ActorKey, Slot), (i64, i64)>,
    outbox: Vec<DisplayCommand>,
}

impl Shifts {
    /// `keep` に無いスコープの今のずれを捨てる。
    pub(super) fn retain_scopes(&mut self, keep: &BTreeSet<ActorKey>) {
        self.now.retain(|(scope, _), _| keep.contains(scope));
    }

    /// 一番上と部品を合わせた結果に move があれば、その段のずれにする（部品の move もキャラクター
    /// 全体のずれ）。
    pub(super) fn apply(&mut self, scope: &ActorKey, slot: Slot, outcome: CallOutcome) {
        if let Some((_, x, y)) = outcome.shift {
            self.set(scope, slot, (x, y));
        }
    }

    /// 面を出した（同じ面の出し直し・シェルの差し替えを含む）: 0 へ戻す。終わり・`stop`・`-1` では
    /// 呼ばない。
    pub(super) fn reset(&mut self, scope: &ActorKey, slot: Slot) {
        self.set(scope, slot, (0, 0));
    }

    /// まだ出していない命令を積んだ順に `out` へ出す（積み場の容量は残す）。
    pub(super) fn drain_into(&mut self, out: &mut impl FnMut(DisplayCommand)) {
        self.outbox.drain(..).for_each(out);
    }

    /// 値が変わったときだけ命令を積む（同じ値は繰り返さない）。
    fn set(&mut self, scope: &ActorKey, slot: Slot, xy: (i64, i64)) {
        let key = (scope.clone(), slot);
        if self.now.get(&key).copied().unwrap_or((0, 0)) == xy {
            return;
        }
        if xy == (0, 0) {
            self.now.remove(&key);
        } else {
            self.now.insert(key, xy);
        }
        let (scope, (x, y)) = (scope.clone(), xy);
        tracing::debug!(
            scope = scope.as_str(),
            ?slot,
            x,
            y,
            "seriko: ずれが変わった"
        );
        self.outbox.push(match slot {
            Slot::Shell => DisplayCommand::MoveShift { scope, x, y },
            Slot::Balloon => DisplayCommand::MoveShiftBalloon { scope, x, y },
        });
    }
}

impl LoopRuntime {
    /// まだ出していないずれの命令を積んだ順に `out` へ出す（刻みは [`LoopRuntime::tick_into`] が `Show` の
    /// 後に付け、合図は actor が合図 1 件の処理の後に出す）。
    pub(crate) fn drain_shifts(&mut self, out: &mut impl FnMut(DisplayCommand)) {
        self.shifts.drain_into(out);
    }

    #[cfg(test)]
    pub(crate) fn take_shifts(&mut self) -> Vec<DisplayCommand> {
        let mut taken = Vec::new();
        self.drain_shifts(&mut |command| taken.push(command));
        taken
    }
}

/// 一番上の面の段の再生の表と欄を Calls へ貸す口。
struct TopPlays<'a> {
    plays: &'a mut SlotPlayback,
    pattern: &'a mut PatternState,
    stopped: &'a mut StoppedAlways,
    key: &'a (ActorKey, Slot),
    face: (&'a AnimationTable, &'a SlotGates<'a>, u32),
    history: &'a mut CellHistory,
    wait: &'a mut LoopRng,
    started: Vec<u32>,
}

/// 一番上の欄 `id` の今の時計。再生が無く末尾のコマを保っていれば `Holding`（`always` は保たない）。
pub(super) fn top_clock(
    anims: &[LoopAnimation],
    id: u32,
    play: Option<&Playback>,
    pattern: &PatternState,
) -> Option<CellClock> {
    let anim = anims.iter().find(|a| a.id == id);
    let always = anim.is_some_and(|a| matches!(a.trigger, LoopTrigger::Always { .. }));
    match play {
        Some(p) if always => Some(CellClock::Always {
            started_at: p.started_at,
            pace: p.pace,
        }),
        Some(p) => Some(CellClock::Play {
            started_at: p.started_at,
            pace: p.pace,
        }),
        None if always => None,
        None => anim
            .filter(|a| pattern.holds(None, a.id))
            .and_then(|a| a.frames.len().checked_sub(1))
            .map(|frame_index| CellClock::Holding { frame_index }),
    }
}

/// 一番上の欄 `animation` の時計 `prior` を時刻 `at` で終えた・置き換えた・外した控えを足す。
pub(super) fn push_top(
    history: &mut CellHistory,
    animation: u32,
    prior: Option<CellClock>,
    at: TimePoint,
) {
    history.push(Replaced {
        level: None,
        animation,
        prior,
        prior_view: CellView::Rest,
        at,
    });
}

impl CallPlays for TopPlays<'_> {
    // 終わって最後のコマを残した再生は進行が表から外しているので、表に在れば再生中。
    fn playing(&self, animation: u32) -> Option<(TimePoint, Option<TimePoint>)> {
        self.plays
            .get(&animation)
            .map(|p| (p.started_at, p.acts_through))
    }

    fn pace(&self, animation: u32) -> Option<Pace> {
        self.plays.get(&animation).map(|p| p.pace)
    }

    fn raise_acts_through(&mut self, now: TimePoint) {
        for p in self.plays.values_mut() {
            p.acts_through = Some(p.acts_through.map_or(now, |t| t.max(now)));
        }
    }

    fn start(&mut self, animation: u32, at: TimePoint) {
        let (table, gates, surface_id) = self.face;
        let anims = table.animations(surface_id);
        let anim = anims.iter().find(|a| a.id == animation);
        if let Some(by) =
            anim.and_then(|a| holder_at(self.plays, (table, gates), surface_id, a, at))
        {
            tracing::debug!(
                scope = self.key.0.as_str(),
                slot = ?self.key.1,
                animation_id = animation,
                by,
                %at,
                "seriko: 排他のアニメーションの再生中ゆえ始めない（呼び出し）"
            );
            return;
        }
        let prior = top_clock(anims, animation, self.plays.get(&animation), self.pattern);
        push_top(self.history, animation, prior, at);
        let pace = anim.map_or(Pace::REST, |a| Pace::start(a, at, self.wait));
        self.plays.insert(
            animation,
            Playback {
                started_at: at,
                acts_through: None,
                pace,
            },
        );
        self.stopped
            .remove(&(self.key.0.clone(), self.key.1, animation));
        self.started.push(animation);
        tracing::debug!(
            scope = self.key.0.as_str(),
            slot = ?self.key.1,
            animation_id = animation,
            %at,
            "seriko: 呼び出しで再生を始めた（頭から）"
        );
        if anim.is_some_and(|a| a.options.exclusive.is_some()) {
            settle(
                self.plays,
                self.pattern,
                self.history,
                self.key,
                (table, gates),
                surface_id,
                at,
            );
        }
    }

    fn stop(&mut self, animation: u32, always: bool, at: TimePoint) {
        let anims = self.face.0.animations(self.face.2);
        let prior = top_clock(anims, animation, self.plays.get(&animation), self.pattern);
        push_top(self.history, animation, prior, at);
        if self.plays.remove(&animation).is_some()
            && let Some(anim) = anims.iter().find(|a| a.id == animation)
        {
            log_exclusive_end(self.key, anim, ExclusiveEndCause::Called);
        }
        self.pattern.remove(animation);
        if always {
            self.stopped
                .insert((self.key.0.clone(), self.key.1, animation));
        }
        tracing::debug!(
            scope = self.key.0.as_str(),
            slot = ?self.key.1,
            animation_id = animation,
            always,
            "seriko: 呼び出しで再生を止めた（-1 と同じ）"
        );
    }

    fn each_playing(&self, f: impl FnMut(u32)) {
        self.plays.keys().copied().for_each(f);
    }
}

/// 一番上の面の段 `key` の働きのコマを `now` まで当てる（相手の選びは `pick`・始めた再生の待ちは `wait`）。
/// 結果と、呼び出しで始まった animation の番号を返す（合図の更新はそのコマを置く）。再生が 1 つも無ければ
/// 何もしない。始め・止めは `history` に足す。排他の門 `face` に当たる相手は始めず、始めた排他の
/// アニメーションはその時刻に相手を止める。
#[allow(clippy::too_many_arguments)]
pub(super) fn run_top_calls(
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    pattern: &mut PatternState,
    stopped: &mut StoppedAlways,
    key: &(ActorKey, Slot),
    face: (&AnimationTable, &SlotGates<'_>, u32),
    now: TimePoint,
    (pick, wait): (&mut LoopRng, &mut LoopRng),
    history: &mut CellHistory,
) -> (CallOutcome, Vec<u32>) {
    let Some(plays) = playback.get_mut(key) else {
        return (CallOutcome::default(), Vec::new());
    };
    let mut top = TopPlays {
        plays,
        pattern,
        stopped,
        key,
        face,
        history,
        wait,
        started: Vec::new(),
    };
    let anims = face.0.animations(face.2);
    let outcome = run_calls(&mut top, |id| anims.iter().find(|a| a.id == id), now, pick);
    (outcome, top.started)
}

/// 今のコマ `i` の代わりに欄へ置く描くコマ（`i` 以下で最後の描くコマ・無ければ欄を外す）。
pub(super) fn put_visible(pattern: &mut PatternState, anim: &LoopAnimation, i: usize) {
    match visible_frame(&anim.frames, i) {
        Some(d) => put_frame(pattern, None, anim.id, &anim.frames[d]),
        None => pattern.remove(anim.id),
    }
}

/// 一番上の `always`（`started_at` に始まり選びが `pace`）の時刻 `at` の答えを欄へ置く: 経過 0 の答え
/// （静止の選び）と同じなら載せない／コマならコマ／何も出さないなら「消えている」。再生は末尾でも負の番号
/// でも捨てない（周の頭へ戻って続く）。
///
/// 今のコマが働きのコマなら、その周の最後の描くコマを置く。周の頭から働きのコマなら前の周の最後の
/// 描くコマを残し、1 周目なら欄を外す。
pub(super) fn put_top_always(
    pattern: &mut PatternState,
    anim: &LoopAnimation,
    pace: &Pace,
    started_at: TimePoint,
    at: TimePoint,
) {
    let LoopTrigger::Always { laps, .. } = anim.trigger else {
        return;
    };
    let frames = &anim.frames;
    // `None` は「欄を外す」（描くコマがまだ無い）。
    let rest = anim.always_rest(laps);
    match always_visible(frames, pace, laps, pace.locate(anim, started_at, at)) {
        now if now == rest => pattern.remove(anim.id),
        Some(AlwaysView::Frame(i)) => put_frame(pattern, None, anim.id, &frames[i]),
        Some(AlwaysView::Nothing) => pattern.set_blank(anim.id),
        None => pattern.remove(anim.id),
    }
}

/// 一番上 `surface_id` の `always` に再生が無ければ `at` で作る（排他のアニメーションを先に作る・[`start_always`]）。
/// 1 つでも作ったら真。
#[allow(clippy::too_many_arguments)]
pub(super) fn start_top_always(
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    stopped: &StoppedAlways,
    table: &AnimationTable,
    (gates, hovered): (&SlotGates<'_>, Option<TimePoint>),
    scope: &ActorKey,
    slot: Slot,
    surface_id: u32,
    at: TimePoint,
    wait: &mut LoopRng,
    history: &mut CellHistory,
) -> bool {
    let anims = table.animations(surface_id);
    let exclusive_first = anims.iter().filter(|a| a.options.exclusive.is_some());
    let key = (scope.clone(), slot);
    let mut any = false;
    for anim in exclusive_first.chain(anims.iter().filter(|a| a.options.exclusive.is_none())) {
        any |= start_always(
            playback,
            stopped,
            (table, gates, surface_id),
            hovered,
            &key,
            anim,
            at,
            wait,
            history,
        );
    }
    any
}

/// 一番上の `always` の `anim` に再生が無ければ `at` で作る（抽選の乱数は引かない・範囲を持てば待ちの乱数
/// `wait` を 1 回引く）。作ったら真。
/// 呼び出しで止めた印のあるものと、門 `gates` と排他の門が始めさせないものは作らない。排他が終わって門が
/// 開いたものは、その終わりの時刻（乗っている間ループは乗った時刻 `hovered` より前にしない）で作る。作った
/// 時計は `history` に足す。
#[allow(clippy::too_many_arguments)]
pub(super) fn start_always(
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    stopped: &StoppedAlways,
    (table, gates, surface_id): (&AnimationTable, &SlotGates<'_>, u32),
    hovered: Option<TimePoint>,
    key: &(ActorKey, Slot),
    anim: &LoopAnimation,
    at: TimePoint,
    wait: &mut LoopRng,
    history: &mut CellHistory,
) -> bool {
    if !matches!(anim.trigger, LoopTrigger::Always { .. })
        || !anim.may_start(gates)
        || stopped.contains(&(key.0.clone(), key.1, anim.id))
    {
        return false;
    }
    let slot_playback = playback.entry(key.clone()).or_default();
    if slot_playback.contains_key(&anim.id)
        || holder_at(slot_playback, (table, gates), surface_id, anim, at).is_some()
    {
        return false;
    }
    let from = reopened_at(slot_playback, (table, gates), history, surface_id, anim, at);
    let from = hovered
        .filter(|_| anim.hover.is_some())
        .map_or(from, |h| from.max(h));
    push_top(history, anim.id, None, from);
    slot_playback.insert(
        anim.id,
        Playback {
            started_at: from,
            acts_through: None,
            pace: Pace::start(anim, from, wait),
        },
    );
    tracing::debug!(
        scope = key.0.as_str(),
        slot = ?key.1,
        animation_id = anim.id,
        "seriko: loop 一番上の always の再生が生まれた"
    );
    true
}
