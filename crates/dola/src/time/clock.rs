//! ただ 1 つの時計（Windows の時だけ）
#![cfg(windows)]

use crate::bindings::QueryUnbiasedInterruptTimePrecise;

use super::TimePoint;

/// 今の時刻。眠り（スリープ・休止）の間は進まない。プロセスごとの起点も倍率も持たない。
pub fn now() -> TimePoint {
    let mut ticks = 0u64;
    // SAFETY: `ticks` は書き込める有効な u64 で、呼び出しの間だけ生きている。
    unsafe { QueryUnbiasedInterruptTimePrecise(&mut ticks) };
    TimePoint::from_ticks(i64::try_from(ticks).unwrap_or(i64::MAX))
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
