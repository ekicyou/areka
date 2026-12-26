//! フィルタの段の係数と、段の列を掛ける計算。
//!
//! 段は Andrew Simper の状態変数フィルタ（SVF）。計算は音声のスレッドで動くので、確保も panic もしない。

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "音の加工の中身を作るまで使い手が無い")
)]

#[cfg(test)]
#[path = "section_tests.rs"]
mod tests;

use std::f32::consts::{PI, SQRT_2};

/// まとめて掛ける段の数。
pub(crate) const GROUP: usize = 8;

/// これより小さい状態は 0 にする。無音の間に、桁の小さすぎる数で計算が遅くなるのを防ぐ。
const NEGLIGIBLE: f32 = 1e-15;

/// 作れる上限の周波数。
pub(crate) fn usable(sample_rate: f32) -> f32 {
    0.45 * sample_rate
}

/// フィルタの 1 段の値。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Section {
    g: f32,
    k: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl Section {
    /// 何も変えない段。
    pub(crate) const PASS_THROUGH: Self = Self {
        g: 0.0,
        k: SQRT_2,
        m0: 1.0,
        m1: 0.0,
        m2: 0.0,
    };

    /// EQ の 1 帯域。`center` を中心に `gain` dB だけ大きさを変える。
    pub(crate) fn bell(center: f32, q: f32, gain: f32, sample_rate: f32) -> Self {
        let a = 10_f32.powf(gain / 40.0);
        let k = 1.0 / (q * a);
        Self {
            g: tangent(center, sample_rate),
            k,
            m0: 1.0,
            m1: k * (a * a - 1.0),
            m2: 0.0,
        }
    }

    /// ローパス。境目が作れる上限より高ければ、上限を使う。
    pub(crate) fn low_pass(cutoff: f32, sample_rate: f32) -> Self {
        Self {
            g: tangent(cutoff, sample_rate),
            k: SQRT_2,
            m0: 0.0,
            m1: 0.0,
            m2: 1.0,
        }
    }

    /// ハイパス（バンドパスの下の端）。境目が作れる上限より高ければ、上限を使う。
    pub(crate) fn high_pass(cutoff: f32, sample_rate: f32) -> Self {
        Self {
            g: tangent(cutoff, sample_rate),
            k: SQRT_2,
            m0: 1.0,
            m1: -SQRT_2,
            m2: -1.0,
        }
    }

    /// `g` と `k` を残したまま素通しにした段。素通しとの間を、混ぜる割合だけで移すのに使う。
    pub(crate) fn opened(self) -> Self {
        Self {
            g: self.g,
            k: self.k,
            ..Self::PASS_THROUGH
        }
    }

    /// `to` へ直線で `t` だけ進んだ値。`t` が 1 以上なら、ちょうど `to`。
    pub(crate) fn toward(&self, to: &Self, t: f32) -> Self {
        if t >= 1.0 {
            return *to;
        }
        // 両端の重みつきの和では、変わらない値にも丸めの誤差が出る。
        let line = |from: f32, to: f32| from + (to - from) * t;
        Self {
            g: line(self.g, to.g),
            k: line(self.k, to.k),
            m0: line(self.m0, to.m0),
            m1: line(self.m1, to.m1),
            m2: line(self.m2, to.m2),
        }
    }
}

fn tangent(frequency: f32, sample_rate: f32) -> f32 {
    (PI * frequency.min(usable(sample_rate)) / sample_rate).tan()
}

/// 1 チャンネルの 8 段が、前のサンプルから持ち越す状態。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GroupState {
    ic1: [f32; GROUP],
    ic2: [f32; GROUP],
}

impl GroupState {
    fn tick(&mut self, group: &[Coefficients; GROUP], sample: f32) -> f32 {
        let states = self.ic1.iter_mut().zip(&mut self.ic2);
        group
            .iter()
            .zip(states)
            .fold(sample, |v0, (c, (ic1, ic2))| {
                let v3 = v0 - *ic2;
                let v1 = c.a1 * *ic1 + c.a2 * v3;
                let v2 = *ic2 + c.a2 * *ic1 + c.a3 * v3;
                *ic1 = 2.0 * v1 - *ic1;
                *ic2 = 2.0 * v2 - *ic2;
                c.m0 * v0 + c.m1 * v1 + c.m2 * v2
            })
    }

    fn drop_negligible(&mut self) {
        for value in self.ic1.iter_mut().chain(&mut self.ic2) {
            if value.abs() < NEGLIGIBLE {
                *value = 0.0;
            }
        }
    }
}

/// 1 サンプルの計算に使う形へ直した段。
#[derive(Clone, Copy)]
struct Coefficients {
    a1: f32,
    a2: f32,
    a3: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl Coefficients {
    fn new(section: Section) -> Self {
        let Section { g, k, m0, m1, m2 } = section;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            m0,
            m1,
            m2,
        }
    }
}

/// チャンネルを交互に並べた `samples` に、8 段を順に掛ける。チャンネルの数は `states` の長さ。
pub(crate) fn process(sections: &[Section; GROUP], states: &mut [GroupState], samples: &mut [f32]) {
    let group = sections.map(Coefficients::new);
    for frame in samples.chunks_exact_mut(states.len().max(1)) {
        for (state, sample) in states.iter_mut().zip(frame) {
            *sample = state.tick(&group, *sample);
        }
    }
    states.iter_mut().for_each(GroupState::drop_negligible);
}

/// 段の値を `from` から `to` へ `length` フレームで直線に移しながら、[`process`] と同じように掛ける。
///
/// `position` は、移り始めてから前の呼び出しまでに済んだフレームの数。`length` を過ぎた分は `to` のまま掛ける。
pub(crate) fn process_moving(
    from: &[Section; GROUP],
    to: &[Section; GROUP],
    position: usize,
    length: usize,
    states: &mut [GroupState],
    samples: &mut [f32],
) {
    let frames = samples.chunks_exact_mut(states.len().max(1));
    for (done, frame) in (position..).zip(frames) {
        let t = (done + 1) as f32 / length as f32;
        let mut sections = *from;
        for (section, to) in sections.iter_mut().zip(to) {
            *section = section.toward(to, t);
        }
        let group = sections.map(Coefficients::new);
        for (state, sample) in states.iter_mut().zip(frame) {
            *sample = state.tick(&group, *sample);
        }
    }
    states.iter_mut().for_each(GroupState::drop_negligible);
}
