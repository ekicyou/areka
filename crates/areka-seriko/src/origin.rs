//! 後から見えた部品の起点の計算と、評価 1 回ぶんの時計の控え。

use std::ops::ControlFlow;

use areka_emo_compose::PartKey;
use dola::{TimePoint, TimeSpan};

use crate::pace::{LapLength, Pace};
use crate::table::{LoopAnimation, LoopFrame, LoopTrigger};
use crate::timeline::{AlwaysView, FrameStatus, always_visible, frame_at, visible_frame};

/// 欄 1 つの時刻ごとの見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellView {
    /// 載っていない。
    Rest,
    /// 描くコマ（コマの番号）。
    Frame(usize),
    /// 消えている。
    Blank,
}

/// 欄 1 つの時計（起点の材料・選び `pace` は持ち主の再生の写しで、錨はここでは進めない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellClock {
    /// 再生（抽選・3 語・呼ばれた再生）。
    Play { started_at: TimePoint, pace: Pace },
    /// `always`（周期・回数は表から引く）。
    Always { started_at: TimePoint, pace: Pace },
    /// 末尾で保っている（時刻を持たない）。
    Holding { frame_index: usize },
}

/// この評価で終えた・置き換えた時計の控え 1 件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Replaced {
    pub level: Option<PartKey>,
    pub animation: u32,
    /// 前の時計（無かったなら `None`＝前の見え方は `prior_view`）。
    pub prior: Option<CellClock>,
    /// 時計が無かったときの、前の見え方（末尾で保っていたコマなど）。
    pub prior_view: CellView,
    /// 終えた・置き換えた時刻。
    pub at: TimePoint,
}

/// 評価 1 回ぶんの控え（使い回す・評価の頭で空にする）。
#[derive(Debug, Default)]
pub(crate) struct CellHistory(pub(crate) Vec<Replaced>);

impl CellHistory {
    /// 控えを 1 件足す（同じ欄の控えは時刻の順に足す）。
    pub(crate) fn push(&mut self, replaced: Replaced) {
        self.0.push(replaced);
    }

    /// 控えを空にする（評価の頭）。
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

/// 段と animation の番号から、今の時計とこの評価の控えを引く口。
pub(crate) trait CellClocks {
    /// 段 `level`（一番上は `None`）の animation `animation` の今の時計（無ければ `None`）。
    fn clock(&self, level: Option<PartKey>, animation: u32) -> Option<CellClock>;
    /// この評価の控え。
    fn history(&self) -> &CellHistory;
}

/// 区間の頭（`None`＝控えの外まで成り立ち続けている）。
///
/// 欄（段 `level`・`anim`）の見え方が `holds` を満たし続けている区間の頭を、今の時計のコマの境目
/// （`always` は周の境目を含む）→ 時計の開始 → 控えの前の時計の境目 → その開始の順に後ろへたどって
/// 求める。時計の無い間は載っていない。今成り立っていなければ `now`。
pub(crate) fn held_since(
    anim: &LoopAnimation,
    now_clock: Option<CellClock>,
    history: &CellHistory,
    level: Option<PartKey>,
    now: TimePoint,
    holds: impl Fn(CellView) -> bool,
) -> Option<TimePoint> {
    let mut walk = Walk {
        holds,
        upper: now.as_ticks().saturating_add(1),
        head: None,
        now,
    };
    let records = history
        .0
        .iter()
        .rev()
        .filter(|r| r.level == level && r.animation == anim.id);
    let (ControlFlow::Break(head) | ControlFlow::Continue(head)) =
        walk.back(anim, now_clock, records);
    head
}

/// 起点の式: max(下限, 親の起点, 区間の頭)。
pub(crate) fn origin_of(
    floor: TimePoint,
    parent: Option<TimePoint>,
    held: Option<TimePoint>,
) -> TimePoint {
    [parent, held]
        .into_iter()
        .flatten()
        .fold(floor, TimePoint::max)
}

/// 後ろへのたどりの途中の状態。
struct Walk<F> {
    holds: F,
    /// まだ確かめていない区間の上端（この刻みを含まない）。
    upper: i64,
    /// 成り立つと分かった最も早い境目。
    head: Option<TimePoint>,
    now: TimePoint,
}

impl<F: Fn(CellView) -> bool> Walk<F> {
    fn back<'a>(
        &mut self,
        anim: &LoopAnimation,
        now_clock: Option<CellClock>,
        mut records: impl Iterator<Item = &'a Replaced>,
    ) -> ControlFlow<Option<TimePoint>, Option<TimePoint>> {
        let (mut clock, mut view) = (now_clock, CellView::Rest);
        loop {
            let below = match clock {
                Some(
                    c @ (CellClock::Play { started_at, .. } | CellClock::Always { started_at, .. }),
                ) => {
                    let start = started_at.as_ticks();
                    for b in bounds(anim, c, self.upper - 1 - start) {
                        self.step(start + b, view_at(anim, c, b))?;
                    }
                    CellView::Rest
                }
                Some(CellClock::Holding { frame_index }) => drawn(anim, frame_index),
                None => view,
            };
            let Some(r) = records.next() else {
                return ControlFlow::Continue(self.open(below));
            };
            self.step(r.at.as_ticks(), below)?;
            (clock, view) = (r.prior, r.prior_view);
        }
    }

    /// `[start, upper)` の見え方 `view` を確かめる（空の区間は飛ばす）。
    fn step(&mut self, start: i64, view: CellView) -> ControlFlow<Option<TimePoint>> {
        if start >= self.upper {
            return ControlFlow::Continue(());
        }
        if !(self.holds)(view) {
            return ControlFlow::Break(Some(self.head.unwrap_or(self.now)));
        }
        self.upper = start;
        self.head = Some(TimePoint::from_ticks(start));
        ControlFlow::Continue(())
    }

    /// 控えの外へ続く見え方 `view` を確かめる。
    fn open(&self, view: CellView) -> Option<TimePoint> {
        if (self.holds)(view) {
            None
        } else {
            Some(self.head.unwrap_or(self.now))
        }
    }
}

/// 時計の開始から `last` までの、見え方が替わりうる経過（刻み・降順・0 を含む）。
fn bounds(anim: &LoopAnimation, clock: CellClock, last: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if last < 0 {
        return out;
    }
    match (clock, anim.trigger) {
        (
            CellClock::Always { started_at, pace },
            LoopTrigger::Always {
                lap: LapLength::Paced,
                ..
            },
        ) if pace.picks() => paced_bounds(anim, started_at, pace, last, &mut out),
        (CellClock::Always { pace, .. }, LoopTrigger::Always { lap, laps }) => {
            let deadlines = deadlines(&anim.frames, &pace, 0);
            let p = anim.lap_period(lap).as_ticks().max(1);
            let lap_bounds = |lap: i64, out: &mut Vec<i64>| {
                let base = lap * p;
                out.push(base);
                out.extend(
                    deadlines
                        .iter()
                        .filter(|&&t| t < p)
                        .map(|&t| base + t)
                        .filter(|&b| b <= last),
                );
            };
            let mut lap = last / p;
            if let Some(end) = laps.and_then(|n| p.checked_mul(i64::from(n.get())))
                && end <= last
            {
                out.push(end);
                lap = end / p - 1;
            }
            lap_bounds(lap, &mut out);
            if lap >= 2 {
                // 2 周目からは同じ見え方を繰り返すので、1 周ぶん成り立てば 2 周目の頭まで成り立つ。
                lap_bounds(lap - 1, &mut out);
                out.push(p);
            }
            if lap >= 1 {
                lap_bounds(0, &mut out);
            }
        }
        (CellClock::Play { pace, .. } | CellClock::Always { pace, .. }, _) => {
            out.push(0);
            out.extend(
                deadlines(&anim.frames, &pace, 0)
                    .into_iter()
                    .filter(|&t| t <= last),
            );
        }
        (CellClock::Holding { .. }, _) => {}
    }
    out.sort_unstable_by(|a, b| b.cmp(a));
    out.dedup();
    out
}

/// 範囲つきの `always` の境目: 今の周・前の周・最初の周を錨から引く。間の周は前の周で代表させ（前の周が
/// 成り立てば間の周も同じ並びの見え方で成り立つと読む）、最初の周の次の周の頭を 1 点だけ確かめる。
/// 範囲つきの `always` は回数を持たない（表が組まない）。
fn paced_bounds(
    anim: &LoopAnimation,
    started_at: TimePoint,
    pace: Pace,
    last: i64,
    out: &mut Vec<i64>,
) {
    let frames = &anim.frames;
    let offset = |t: TimePoint| t.as_ticks().saturating_sub(started_at.as_ticks());
    let lap_bounds = |(lap, head): (u64, TimePoint), out: &mut Vec<i64>| {
        let total = pace.lap_total(frames, lap).as_ticks();
        let base = offset(head);
        out.push(base);
        out.extend(
            deadlines(frames, &pace, lap)
                .into_iter()
                .filter(|&t| t < total)
                .map(|t| base.saturating_add(t)),
        );
    };
    let now = pace.lap_head(
        anim,
        started_at,
        TimePoint::from_ticks(started_at.as_ticks().saturating_add(last)),
    );
    let first = pace.lap_head(anim, started_at, started_at);
    lap_bounds(now, out);
    if let Some(before) = pace.lap_before(frames, now) {
        lap_bounds(before, out);
        if first.0 < before.0 {
            out.push(offset(first.1 + pace.lap_total(frames, first.0)));
            lap_bounds(first, out);
        }
    }
    out.push(0);
    out.retain(|&b| (0..=last).contains(&b));
}

/// 選び `pace` の周 `lap` の、周の頭からのコマの切り替えの時刻の列（刻み）。
fn deadlines(frames: &[LoopFrame], pace: &Pace, lap: u64) -> Vec<i64> {
    frames
        .iter()
        .enumerate()
        .scan(0i64, |acc, (k, f)| {
            *acc = acc.saturating_add(pace.wait(lap, k, f.wait).as_ticks());
            Some(*acc)
        })
        .collect()
}

/// 時計の開始から経過 `elapsed`（刻み）の見え方（時計が持つ選びで読む）。
fn view_at(anim: &LoopAnimation, clock: CellClock, elapsed: i64) -> CellView {
    let span = TimeSpan::try_from_ticks(elapsed).unwrap_or(TimeSpan::ZERO);
    match (clock, anim.trigger) {
        (CellClock::Always { started_at, pace }, LoopTrigger::Always { laps, .. }) => {
            let rest = always_visible(&anim.frames, &Pace::REST, laps, (0, TimeSpan::ZERO));
            let at = pace.locate(anim, started_at, started_at + span);
            match always_visible(&anim.frames, &pace, laps, at) {
                now if now == rest => CellView::Rest,
                Some(AlwaysView::Frame(d)) => CellView::Frame(d),
                Some(AlwaysView::Nothing) => CellView::Blank,
                None => CellView::Rest,
            }
        }
        (CellClock::Play { pace, .. } | CellClock::Always { pace, .. }, _) => {
            match frame_at(&anim.frames, &pace, span) {
                FrameStatus::Active(i) | FrameStatus::FinishedResidual(i) => drawn(anim, i),
                FrameStatus::Pending | FrameStatus::Stopped => CellView::Rest,
            }
        }
        (CellClock::Holding { frame_index }, _) => drawn(anim, frame_index),
    }
}

/// コマ `i` の代わりに欄に置く描くコマ（無ければ載っていない）。
fn drawn(anim: &LoopAnimation, i: usize) -> CellView {
    visible_frame(&anim.frames, i).map_or(CellView::Rest, CellView::Frame)
}

#[cfg(test)]
#[path = "origin_tests.rs"]
mod tests;
