//! コマの待ちの範囲と `always` の周の長さの値。

use crate::table::{LoopAnimation, LoopFrame, LoopTrigger};
use crate::timeline::{LoopRng, elapsed_since, lap_of, stop_frame};
use areka_parsers::shell::PatternWait;
use dola::{TimePoint, TimeSpan};

/// コマの待ち（最小と最大・ミリ秒）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameWait {
    min_ms: u32,
    max_ms: u32,
}

impl FrameWait {
    /// 固定の待ち。
    pub const fn fixed(ms: u32) -> Self {
        Self {
            min_ms: ms,
            max_ms: ms,
        }
    }

    /// 最小。
    pub const fn min(self) -> TimeSpan {
        TimeSpan::from_millis(self.min_ms)
    }

    /// 最大。
    pub const fn max(self) -> TimeSpan {
        TimeSpan::from_millis(self.max_ms)
    }

    /// 最小と最大が同じか。
    pub const fn is_fixed(self) -> bool {
        self.min_ms == self.max_ms
    }
}

impl From<PatternWait> for FrameWait {
    fn from(w: PatternWait) -> Self {
        Self {
            min_ms: w.min(),
            max_ms: w.max(),
        }
    }
}

/// `always` の 1 周の長さ（固定の周期か、再生ごとに待ちを選ぶ周か）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LapLength {
    /// 固定の周期（0 より長い）。
    Fixed(TimeSpan),
    /// 範囲を持つコマの待ちを周ごとに選ぶ。
    Paced,
}

/// 範囲つきの `always` の錨を 1 回の評価で進める周の上限。
pub(crate) const PACE_CATCH_UP_LAPS: u64 = 1024;

/// 再生 1 回ぶんの待ちの選び（種と、範囲つきの `always` の周の錨）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pace {
    key: Option<u64>,
    lap: u64,
    lap_start: TimePoint,
    first_lap: u64,
}

impl Pace {
    /// 全部のコマを最小で読む静止の選び。
    pub(crate) const REST: Pace = Pace {
        key: None,
        lap: 0,
        lap_start: TimePoint::ZERO,
        first_lap: 0,
    };

    /// 再生の始めの選び（範囲を持つ animation だけ `wait_rng` を 1 回引く・持たなければ静止の選び）。
    pub(crate) fn start(anim: &LoopAnimation, at: TimePoint, wait_rng: &mut LoopRng) -> Pace {
        if !anim.has_range() {
            return Pace::REST;
        }
        Pace {
            key: Some(u64::from(wait_rng(u32::MAX)) << 32 | u64::from(anim.id)),
            lap_start: at,
            ..Pace::REST
        }
    }

    /// コマ `frame` が時刻 `at` にちょうど今のコマになる開始の時刻と選び。
    /// `frame` より前に止めるコマ（`-1`）がある・時刻が引けないときは `None`。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "shared-index の引き継ぎが呼ぶまで")
    )]
    pub(crate) fn start_at_frame(
        anim: &LoopAnimation,
        frame: usize,
        at: TimePoint,
        wait_rng: &mut LoopRng,
    ) -> Option<(TimePoint, Pace)> {
        let head = anim.frames.get(..=frame)?;
        if !matches!(anim.trigger, LoopTrigger::Always { .. })
            && stop_frame(&anim.frames, frame).is_some()
        {
            return None;
        }
        let mut pace = Pace::start(anim, at, wait_rng);
        let to_frame = head
            .iter()
            .enumerate()
            .try_fold(TimeSpan::ZERO, |sum, (k, f)| {
                sum.checked_add(pace.wait(0, k, f.wait))
            })?;
        let started_at = TimePoint::from_ticks(at.as_ticks().checked_sub(to_frame.as_ticks())?);
        if pace.picks() {
            pace.lap_start = started_at;
        }
        Some((started_at, pace))
    }

    /// 周 `lap` のコマ `k` の待ち（固定はその値・範囲は最小以上最大以下を 1 ミリ秒刻みで）。
    pub(crate) fn wait(&self, lap: u64, k: usize, w: FrameWait) -> TimeSpan {
        let Some(key) = self.key.filter(|_| !w.is_fixed()) else {
            return w.min();
        };
        let bits = splitmix(splitmix(splitmix(key) ^ lap) ^ k as u64);
        let width = u64::from(w.max_ms - w.min_ms) + 1;
        let pick = ((u128::from(bits) * u128::from(width)) >> 64) as u32;
        TimeSpan::from_millis(w.min_ms + pick)
    }

    /// 周 `lap` の待ちの合計。
    pub(crate) fn lap_total(&self, frames: &[LoopFrame], lap: u64) -> TimeSpan {
        frames
            .iter()
            .enumerate()
            .fold(TimeSpan::ZERO, |sum, (k, f)| {
                sum + self.wait(lap, k, f.wait)
            })
    }

    /// 錨を `now` を含む周まで進める（範囲つきの `always` の時計だけに呼ぶ）。同じ `now` で呼び直しても
    /// 錨は変わらない（待ちの合計が 0 の周は、頭が `now` より前のときだけ `now` から置き直す）。
    pub(crate) fn advance(&mut self, frames: &[LoopFrame], now: TimePoint) {
        for _ in 0..PACE_CATCH_UP_LAPS {
            let total = self.lap_total(frames, self.lap);
            if total == TimeSpan::ZERO {
                if self.lap_start < now {
                    tracing::debug!(
                        "seriko: 待ちの合計が 0 の周に来たので、今の時刻から周を置き直す"
                    );
                    self.re_anchor(now);
                }
                return;
            }
            let end = self.lap_start + total;
            if now < end {
                return;
            }
            self.lap += 1;
            self.lap_start = end;
        }
        if now >= self.lap_start + self.lap_total(frames, self.lap) {
            tracing::debug!(
                "seriko: 周の錨が {PACE_CATCH_UP_LAPS} 周より遅れたので、今の時刻から周を置き直す"
            );
            self.re_anchor(now);
        }
    }

    fn re_anchor(&mut self, now: TimePoint) {
        self.lap += 1;
        self.lap_start = now;
        self.first_lap = self.lap;
    }

    /// 範囲から待ちを選ぶ選びか（静止の選びでないか）。
    pub(crate) const fn picks(&self) -> bool {
        self.key.is_some()
    }

    /// 時刻 at が何周目の頭から何だけ経ったか（周の頭は [`Pace::lap_head`]）。
    pub(crate) fn locate(
        &self,
        anim: &LoopAnimation,
        started_at: TimePoint,
        at: TimePoint,
    ) -> (u64, TimeSpan) {
        let (lap, head) = self.lap_head(anim, started_at, at);
        (lap, elapsed_since(at, head))
    }

    /// 時刻 at を含む周の番号と頭の時刻（固定は割り算・範囲つきは錨から前後へ数える・静止の選びは
    /// [`LoopAnimation::lap_period`] で割る・`always` でなければ周 0 の頭 `started_at`）。
    ///
    /// 範囲つきは置き直した周より前へ戻らず、錨から [`PACE_CATCH_UP_LAPS`] 周より先は数えない。
    pub(crate) fn lap_head(
        &self,
        anim: &LoopAnimation,
        started_at: TimePoint,
        at: TimePoint,
    ) -> (u64, TimePoint) {
        match anim.trigger {
            LoopTrigger::Always {
                lap: LapLength::Paced,
                ..
            } if self.picks() => self.head_from_anchor(&anim.frames, at),
            LoopTrigger::Always { lap, .. } => {
                let (n, in_lap) = lap_of(elapsed_since(at, started_at), anim.lap_period(lap));
                (n, at.max(started_at) - in_lap)
            }
            _ => (0, started_at),
        }
    }

    /// 範囲つきの周 `lap`（頭 `head`）の前の周と頭（置き直した最初の周なら `None`）。
    pub(crate) fn lap_before(
        &self,
        frames: &[LoopFrame],
        (lap, head): (u64, TimePoint),
    ) -> Option<(u64, TimePoint)> {
        (lap > self.first_lap).then(|| (lap - 1, head - self.lap_total(frames, lap - 1)))
    }

    fn head_from_anchor(&self, frames: &[LoopFrame], at: TimePoint) -> (u64, TimePoint) {
        let (mut lap, mut start) = (self.lap, self.lap_start);
        for _ in 0..PACE_CATCH_UP_LAPS {
            if at < start {
                if lap == self.first_lap {
                    break;
                }
                lap -= 1;
                start = start - self.lap_total(frames, lap);
                continue;
            }
            let total = self.lap_total(frames, lap);
            if total == TimeSpan::ZERO || at < start + total {
                break;
            }
            lap += 1;
            start = start + total;
        }
        (lap, start)
    }
}

/// SplitMix64 の 1 歩（黄金比の定数で進めて雪崩で混ぜる）。
const fn splitmix(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
