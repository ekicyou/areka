//! コマの待ちの範囲と `always` の周の長さの値。

use crate::table::{LoopAnimation, LoopFrame, LoopTrigger};
use crate::timeline::{LoopRng, elapsed_since, lap_of};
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

    /// 再生の始めの選び（範囲を持つ animation だけ `wait_rng` を 1 回引く）。
    pub(crate) fn start(anim: &LoopAnimation, at: TimePoint, wait_rng: &mut LoopRng) -> Pace {
        let key = anim
            .has_range()
            .then(|| u64::from(wait_rng(u32::MAX)) << 32 | u64::from(anim.id));
        Pace {
            key,
            lap_start: at,
            ..Pace::REST
        }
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

    /// 錨を `now` を含む周まで進める（範囲つきの `always` の時計だけに呼ぶ）。
    pub(crate) fn advance(&mut self, frames: &[LoopFrame], now: TimePoint) {
        for _ in 0..PACE_CATCH_UP_LAPS {
            let total = self.lap_total(frames, self.lap);
            if total == TimeSpan::ZERO {
                tracing::debug!("seriko: 待ちの合計が 0 の周に来たので、今の時刻から周を置き直す");
                return self.re_anchor(now);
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

    /// 時刻 at が何周目の頭から何だけ経ったか（固定は割り算・範囲つきは錨から）。
    pub(crate) fn locate(
        &self,
        anim: &LoopAnimation,
        started_at: TimePoint,
        at: TimePoint,
    ) -> (u64, TimeSpan) {
        let elapsed = elapsed_since(at, started_at);
        match anim.trigger {
            LoopTrigger::Always {
                lap: LapLength::Fixed(period),
                ..
            } => lap_of(elapsed, period),
            LoopTrigger::Always {
                lap: LapLength::Paced,
                ..
            } if self.key.is_some() => self.locate_from_anchor(&anim.frames, at),
            LoopTrigger::Always {
                lap: LapLength::Paced,
                ..
            } => match self.lap_total(&anim.frames, 0) {
                TimeSpan::ZERO => (0, elapsed),
                period => lap_of(elapsed, period),
            },
            _ => (0, elapsed),
        }
    }

    fn locate_from_anchor(&self, frames: &[LoopFrame], at: TimePoint) -> (u64, TimeSpan) {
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
        (lap, elapsed_since(at, start))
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
