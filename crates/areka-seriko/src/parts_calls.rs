//! parts の子: 部品の働きのコマの配線。
//!
//! 部品 1 つの時計（入れ物の clocks）と部品の欄を一緒に [`CallPlays`] として貸し、[`run_calls`] で
//! 当てる（相手は同じ部品の面の animation）。呼ぶのは引き金の後と、抽選・`always` の始まりの後の 2 回、
//! コマを置く前（一番上と同じ・同じ時刻の 2 度目の開始の止めはこの順が前提）。`Residual`（終わって最後のコマを
//! 残したもの）は再生中に数えない。呼ばれるだけ（`never`）の時計は、抽選で始まった時計と同じく、
//! 部品が見えない間も捨てない（見えなかった間も進んでいた扱い・parts の `drop_transient_where`）。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use areka_emo_compose::{PartKey, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::{ClockKey, Label, PartAnim, PartClocks, progress, push_part, unwrite, write_always};
use crate::calls::{CallOutcome, CallPlays, run_calls};
use crate::origin::CellHistory;
use crate::pace::{LapLength, Pace};
use crate::state::Slot;
use crate::table::{FrameAct, LoopAnimation, LoopTrigger};
use crate::timeline::LoopRng;

/// 呼び出しの相手を選ぶ乱数と、始めた再生の待ちを選ぶ乱数。
pub(super) struct Draws<'r> {
    pub(super) pick: &'r mut LoopRng,
    pub(super) wait: &'r mut LoopRng,
}

/// 部品 1 つの時計と欄を Calls へ貸す口。
struct PartPlays<'a> {
    clocks: &'a mut BTreeMap<ClockKey, PartAnim>,
    /// 止めた `always`（面を出すまで始め直さない）。
    stopped: &'a mut BTreeSet<ClockKey>,
    pattern: &'a mut PatternState,
    part: PartKey,
    scope: &'a ActorKey,
    slot: Slot,
    anims: &'a [LoopAnimation],
    history: &'a mut CellHistory,
    wait: &'a mut LoopRng,
    started: Vec<u32>,
}

impl PartPlays<'_> {
    /// 欄 `animation` の今の時計を時刻 `at` で置き換えた・外した控えを足す。
    fn record(&mut self, animation: u32, at: TimePoint) {
        let key = (self.part, animation);
        let always = self
            .anims
            .iter()
            .any(|a| a.id == animation && matches!(a.trigger, LoopTrigger::Always { .. }));
        push_part(
            self.history,
            key,
            always,
            self.clocks.get(&key).copied(),
            at,
        );
    }
}

impl CallPlays for PartPlays<'_> {
    fn playing(&self, animation: u32) -> Option<(TimePoint, Option<TimePoint>)> {
        match self.clocks.get(&(self.part, animation)) {
            Some(&PartAnim::Playing {
                started_at,
                acts_through,
                ..
            }) => Some((started_at, acts_through)),
            _ => None,
        }
    }

    fn pace(&self, animation: u32) -> Option<Pace> {
        match self.clocks.get(&(self.part, animation)) {
            Some(&PartAnim::Playing { pace, .. }) => Some(pace),
            _ => None,
        }
    }

    fn raise_acts_through(&mut self, now: TimePoint) {
        let part = self.part;
        for clock in self.clocks.range_mut((part, 0)..=(part, u32::MAX)) {
            if let (_, PartAnim::Playing { acts_through, .. }) = clock {
                *acts_through = Some(acts_through.map_or(now, |t| t.max(now)));
            }
        }
    }

    fn start(&mut self, animation: u32, at: TimePoint) {
        self.record(animation, at);
        let key = (self.part, animation);
        let pace = self
            .anims
            .iter()
            .find(|a| a.id == animation)
            .map_or(Pace::REST, |a| Pace::start(a, at, self.wait));
        self.clocks.insert(
            key,
            PartAnim::Playing {
                started_at: at,
                acts_through: None,
                pace,
            },
        );
        self.stopped.remove(&key);
        self.started.push(animation);
        tracing::debug!(
            scope = self.scope.as_str(),
            slot = ?self.slot,
            part = %Label(self.part),
            animation_id = animation,
            %at,
            "seriko: part 呼び出しで再生を始めた（頭から・要件 3.1・3.8）"
        );
    }

    fn stop(&mut self, animation: u32, always: bool, at: TimePoint) {
        self.record(animation, at);
        let key = (self.part, animation);
        self.clocks.remove(&key);
        unwrite(self.pattern, self.part, animation);
        if always {
            self.stopped.insert(key);
        }
        tracing::debug!(
            scope = self.scope.as_str(),
            slot = ?self.slot,
            part = %Label(self.part),
            animation_id = animation,
            always,
            "seriko: part 呼び出しで再生を止めた（-1 と同じ・要件 4.1・3.8）"
        );
    }

    fn each_playing(&self, f: impl FnMut(u32)) {
        self.clocks
            .range((self.part, 0)..=(self.part, u32::MAX))
            .filter(|(_, c)| matches!(c, PartAnim::Playing { .. }))
            .map(|(&(_, id), _)| id)
            .for_each(f);
    }
}

/// 部品 `part` の働きのコマを `now` まで当てる（相手の選びは `draws.pick`・始めた再生の待ちは
/// `draws.wait`）。結果と、呼び出しで始まった animation の番号を返す。
/// 働きのコマを持たない部品は何もしない（当てるものが無い・当て終えた印も付けない）。始め・止めは
/// `history` に足す。
#[allow(clippy::too_many_arguments)]
pub(super) fn run_part_calls(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    stopped: &mut BTreeSet<ClockKey>,
    pattern: &mut PatternState,
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    anims: &[LoopAnimation],
    now: TimePoint,
    draws: &mut Draws<'_>,
    history: &mut CellHistory,
) -> (CallOutcome, Vec<u32>) {
    let acts = |a: &LoopAnimation| {
        a.frames
            .iter()
            .any(|f| !matches!(f.act, FrameAct::Draw | FrameAct::Inert))
    };
    if !anims.iter().any(acts) {
        return (CallOutcome::default(), Vec::new());
    }
    let mut plays = PartPlays {
        clocks,
        stopped,
        pattern,
        part,
        scope,
        slot,
        anims,
        history,
        wait: &mut *draws.wait,
        started: Vec::new(),
    };
    let outcome = run_calls(
        &mut plays,
        |id| anims.iter().find(|a| a.id == id),
        now,
        draws.pick,
    );
    (outcome, plays.started)
}

/// 時計 1 本の今のコマを `now` で欄へ置く: `always` は周の答え（時計が無ければ経過 0＝載せない）、
/// ほかは刻みの進行（[`progress`]）。
#[allow(clippy::too_many_arguments)]
pub(super) fn place(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    warned_negative: &mut HashSet<(ActorKey, Slot, ClockKey)>,
    pattern: &mut PatternState,
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    anim: &LoopAnimation,
    now: TimePoint,
    history: &mut CellHistory,
) {
    let LoopTrigger::Always { laps, .. } = anim.trigger else {
        progress(
            clocks,
            warned_negative,
            pattern,
            scope,
            slot,
            part,
            anim,
            now,
            history,
        );
        return;
    };
    if let Some(&PartAnim::Playing {
        started_at, pace, ..
    }) = clocks.get(&(part, anim.id))
    {
        write_always(pattern, part, anim, laps, (pace, started_at), now);
    }
}

/// 部品 `part` の範囲つきの `always` の時計の周の錨を、評価の時刻 `now` を含む周まで進める。部品 1 つの
/// 評価につき 1 回、その評価のどの読み手（引き金・働きのコマ・コマを置く所・起点）よりも前に呼ぶ（部品の
/// 錨を進めるのはここだけ）。
pub(super) fn advance_anchors(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    part: PartKey,
    anims: &[LoopAnimation],
    now: TimePoint,
) {
    for anim in anims {
        if let LoopTrigger::Always {
            lap: LapLength::Paced,
            ..
        } = anim.trigger
            && let Some(PartAnim::Playing { pace, .. }) = clocks.get_mut(&(part, anim.id))
        {
            pace.advance(&anim.frames, now);
        }
    }
}

/// `always` の時計が無ければ `at` で作る（生まれたら `debug!`・範囲を持てば `wait` を 1 回引く）。`at` が無い
/// （窓が閉じている）ときは作らない（経過 0＝欄に載せない）。
#[allow(clippy::too_many_arguments)]
pub(super) fn always_start(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    (part, anim): (PartKey, &LoopAnimation),
    at: Option<TimePoint>,
    wait: &mut LoopRng,
    scope: &ActorKey,
    slot: Slot,
    finite: bool,
) {
    let key = (part, anim.id);
    if let Some(PartAnim::Playing { .. }) = clocks.get(&key) {
        return;
    }
    let Some(at) = at else {
        return;
    };
    clocks.insert(
        key,
        PartAnim::Playing {
            started_at: at,
            acts_through: None,
            pace: Pace::start(anim, at, wait),
        },
    );
    tracing::debug!(
        scope = scope.as_str(),
        slot = ?slot,
        part = %Label(key.0),
        animation_id = key.1,
        finite,
        "seriko: part always の時計が生まれた"
    );
}

impl PartClocks {
    /// 面を出した: `scope` の `slot` の面の、呼び出しで止めた
    /// `always` の印を消す。消したら真。
    pub(crate) fn on_surface_shown(&mut self, scope: &ActorKey, slot: Slot) -> bool {
        self.clocks
            .get_mut(scope)
            .and_then(|c| c.get_mut(&slot))
            .is_some_and(|c| {
                let had = !c.stopped.is_empty();
                c.stopped.clear();
                had
            })
    }
}
