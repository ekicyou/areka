//! コマの待ちの範囲と `always` の周の長さの値。

use areka_parsers::shell::PatternWait;
use dola::TimeSpan;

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
