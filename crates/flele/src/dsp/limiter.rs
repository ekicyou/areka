//! マスターに掛けるリミッターの中身（先読みで下げ幅を決め、入り切りを重ねてつなぐ）。

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "マスターに挿すまで使い手が無い")
)]

#[cfg(test)]
#[path = "limiter_tests.rs"]
mod tests;

use std::collections::VecDeque;

use super::Processor;

/// 倍率 1.0。整数で足し引きするので、何時間動かしても平均に丸めの誤差がたまらない。
const ONE: u32 = 1 << 30;

/// マスターに挿すリミッター。全部のチャンネルに同じ倍率を掛ける。
pub(crate) struct Limiter {
    on: bool,
    /// 作った後か [`prepare`](Processor::prepare) の後に、音を 1 度でも通したか。
    started: bool,
    /// 入れてから進んだフレーム数。先読みを満たし、続けて重ね終えると止まる。切ると重ねた分を戻る。
    position: usize,
    /// 重ねるフレーム数。
    fade: usize,
    channels: usize,
    gain: Gain,
    /// 先読みの間のサンプル。
    delay: Vec<f32>,
    /// `delay` と `gain.recent` の、最も古いフレームの場所。
    cursor: usize,
}

impl Limiter {
    pub(crate) fn new(on: bool) -> Self {
        Self::with_format(on, 1, 1)
    }

    fn with_format(on: bool, sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate as usize;
        let look_ahead = (sample_rate / 200).max(1);
        let mut limiter = Self {
            on,
            started: false,
            position: 0,
            fade: (sample_rate / 100).max(1),
            channels,
            gain: Gain::new(look_ahead, sample_rate / 5),
            delay: vec![0.0; look_ahead * channels],
            cursor: 0,
        };
        limiter.jump();
        limiter
    }

    fn look_ahead(&self) -> usize {
        self.gain.recent.len()
    }

    /// 重ねずに、`on` の行き先へ着く。
    fn jump(&mut self) {
        self.position = if self.on {
            self.look_ahead() + self.fade
        } else {
            0
        };
    }

    fn clear(&mut self) {
        self.gain.clear();
        self.delay.fill(0.0);
    }

    /// `frame` を先読みへ入れ、出す音に書き換える。
    fn limit(&mut self, frame: &mut [f32]) {
        // `max` は数でない値を捨てる。ここでは大きさを見るだけで、サンプルはそのまま通る。
        let peak = frame.iter().fold(0.0, |peak: f32, x| peak.max(x.abs()));
        let gain = self.gain.next(peak, self.cursor);
        let faded = self.position.saturating_sub(self.look_ahead());
        let delayed = &mut self.delay[self.cursor * self.channels..][..self.channels];
        for (sample, delayed) in frame.iter_mut().zip(delayed) {
            let dry = *sample;
            let wet = std::mem::replace(delayed, dry) * gain;
            let mixed = if faded == 0 {
                dry
            } else if faded == self.fade {
                wet
            } else {
                dry + (wet - dry) * (faded as f32 / self.fade as f32)
            };
            // 無限大を 1.0 に切ると、加工の殻が異常に気づけない。
            *sample = if mixed.is_finite() {
                mixed.clamp(-1.0, 1.0)
            } else {
                mixed
            };
        }
        self.cursor = (self.cursor + 1) % self.look_ahead();
    }
}

impl Processor for Limiter {
    /// 0 なら切り、ほかは入れる。
    type Params = u32;

    fn prepare(&mut self, sample_rate: u32, channels: usize) {
        *self = Self::with_format(self.on, sample_rate, channels);
    }

    fn set_params(&mut self, params: &u32) {
        self.on = *params != 0;
        if !self.started {
            self.jump();
        }
    }

    fn process(&mut self, samples: &mut [f32]) -> Option<f32> {
        self.started = true;
        let look_ahead = self.look_ahead();
        for frame in samples.chunks_exact_mut(self.channels) {
            if self.on {
                self.position = (self.position + 1).min(look_ahead + self.fade);
            } else {
                if self.position == 0 {
                    break;
                }
                self.position -= 1;
                if self.position <= look_ahead {
                    self.position = 0;
                    self.clear();
                    break;
                }
            }
            self.limit(frame);
        }
        None
    }

    fn reset(&mut self) {
        self.clear();
        if self.position <= self.look_ahead() {
            self.position = 0;
        }
    }
}

/// 大きさの列から、先読みの分だけ前もって下がる倍率を求める。
struct Gain {
    /// 先読みの間の最小値の候補（入れたフレームの番号と、要る倍率）。どちらも小さい順に並ぶ。
    lowest: VecDeque<(u64, u32)>,
    frame: u64,
    /// 平均する前の倍率。下がるのはすぐ、戻りは 1 フレームに `recovery` ずつ。
    held: u32,
    recovery: u32,
    /// 最近の `held`。長さは先読みのフレーム数。
    recent: Vec<u32>,
    /// `recent` の合計。
    sum: u64,
}

impl Gain {
    /// `recovery` は、0 から 1 まで戻るフレーム数。
    fn new(look_ahead: usize, recovery: usize) -> Self {
        let mut gain = Self {
            lowest: VecDeque::with_capacity(look_ahead + 1),
            frame: 0,
            held: ONE,
            recovery: ONE.div_ceil(recovery.max(1) as u32),
            recent: vec![ONE; look_ahead],
            sum: 0,
        };
        gain.clear();
        gain
    }

    fn clear(&mut self) {
        self.lowest.clear();
        self.held = ONE;
        self.recent.fill(ONE);
        self.sum = self.full();
    }

    /// `recent` が全部 1.0 のときの合計。
    fn full(&self) -> u64 {
        self.recent.len() as u64 * u64::from(ONE)
    }

    /// 大きさ `peak` のフレームを入れ、先読みの分だけ前に入れたフレームに掛ける倍率を返す。
    fn next(&mut self, peak: f32, cursor: usize) -> f32 {
        let needed = if peak > 1.0 {
            (ONE as f32 / peak) as u32
        } else {
            ONE
        };
        while self.lowest.back().is_some_and(|&(_, gain)| gain >= needed) {
            self.lowest.pop_back();
        }
        // 出すフレームそのものも含めるので、先読みより 1 つ長い。
        let window = self.recent.len() as u64;
        while (self.lowest.front()).is_some_and(|&(frame, _)| frame + window < self.frame) {
            self.lowest.pop_front();
        }
        self.lowest.push_back((self.frame, needed));
        self.frame += 1;

        let lowest = self.lowest.front().map_or(ONE, |&(_, gain)| gain);
        self.held = (self.held + self.recovery).min(lowest);
        let oldest = std::mem::replace(&mut self.recent[cursor], self.held);
        self.sum = self.sum - u64::from(oldest) + u64::from(self.held);
        (self.sum as f64 / self.full() as f64) as f32
    }
}
