//! 音量の動きと、出力へ書く大きさの計算。

#![cfg_attr(not(test), expect(dead_code, reason = "使うエンジンがまだ無い"))]

#[cfg(test)]
#[path = "gain_tests.rs"]
mod tests;

use crate::status::BusStatus;
use crate::types::Bus;

/// 1 回の区切りに動かす幅の上限（全幅は 1）。
const MAX_STEP: f32 = 1.0 / 3.0;

/// 時刻で決まる値の動き（百分率）。`start` までは `from`、`start + duration` からは `to`、間は直線。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ramp {
    pub from: f32,
    pub to: f32,
    pub start: i64,
    pub duration: i64,
}

impl Ramp {
    /// 動かない値。どの時刻でも `value`。
    pub(crate) fn fixed(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: 0,
            duration: 0,
        }
    }

    /// この動きを捨てて始める新しい動き。`start` が過去なら、その時刻の値から始まっていたものとする。
    pub(crate) fn fade_to(&self, to: f32, start: i64, duration: i64, now: i64) -> Self {
        Self {
            from: self.value(start.min(now)),
            to,
            start,
            duration,
        }
    }

    /// 時刻 `time` の値。
    pub(crate) fn value(&self, time: i64) -> f32 {
        let elapsed = i128::from(time) - i128::from(self.start);
        if elapsed < 0 {
            self.from
        } else if elapsed >= i128::from(self.duration) {
            self.to
        } else {
            let (from, to) = (f64::from(self.from), f64::from(self.to));
            (from + (to - from) * (elapsed as f64 / self.duration as f64)) as f32
        }
    }
}

/// 元の voice に書く大きさ。`tapered` は絞りの印。
pub(crate) fn voice_gain(volume: f32, tapered: bool) -> f32 {
    if tapered { 0.0 } else { volume / 100.0 }
}

/// 系統のサブミックスに書く大きさ。`duck` はダッキングの割合（百分率）で、BGM だけに掛かる。
pub(crate) fn bus_gain(bus: Bus, status: BusStatus, duck: f32) -> f32 {
    let duck = if bus == Bus::Bgm { duck } else { 100.0 };
    master_gain(status) * (duck / 100.0)
}

/// マスターに書く大きさ。
pub(crate) fn master_gain(status: BusStatus) -> f32 {
    if status.muted {
        0.0
    } else {
        status.volume / 100.0
    }
}

/// 前に書いた大きさ `previous` から `target` へ、1 回の区切りに動かしてよい所まで動かした値（割合）。
/// 作ったばかりの voice の初めの値には使わない。
pub(crate) fn limit_step(previous: f32, target: f32) -> f32 {
    target.clamp(previous - MAX_STEP, previous + MAX_STEP)
}
