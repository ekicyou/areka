//! フィルタの段の係数と、段の列を掛ける計算。
//!
//! 段は Andrew Simper の状態変数フィルタ（SVF）。計算は音声のスレッドで動くので、確保も panic もしない。

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "使い手の音の加工を、元の voice にまだ挿していない"
    )
)]

#[cfg(test)]
#[path = "section_tests.rs"]
mod tests;

use std::f32::consts::{PI, SQRT_2};
use std::f64;

/// まとめて掛ける段の数。
pub(crate) const GROUP: usize = 8;

/// これより小さい状態は 0 にする。無音の間に、桁の小さすぎる数で計算が遅くなるのを防ぐ。
pub(super) const NEGLIGIBLE: f32 = 1e-15;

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

    /// EQ の 1 帯域の、`frequency` での大きさ（dB）と、`gain` を 1 dB 上げたときの大きさの増え方。
    pub(crate) fn bell_response(&self, frequency: f32, sample_rate: f32) -> (f64, f64) {
        let x = (f64::from(frequency) / f64::from(sample_rate) * f64::consts::PI).tan()
            / f64::from(self.g);
        let k = f64::from(self.k);
        let across = (1.0 - x * x).powi(2);
        let above = (x * (k + f64::from(self.m1))).powi(2);
        let below = (x * k).powi(2);
        let (top, bottom) = (across + above, across + below);
        (
            10.0 * (top / bottom).log10(),
            0.5 * (above / top + below / bottom),
        )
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

    /// 状態によらず、入った音をそのまま出すか。
    pub(crate) fn is_open(&self) -> bool {
        (self.m0, self.m1, self.m2) == (1.0, 0.0, 0.0)
    }

    /// 自分と `other` が、中心の周波数の違う EQ の帯域か。
    pub(crate) fn is_another_band(&self, other: &Self) -> bool {
        let is_bell = |section: &Self| (section.m0, section.m2) == (1.0, 0.0) && !section.is_open();
        is_bell(self) && is_bell(other) && self.g != other.g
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
        pass(self.steps(group), sample)
    }

    fn steps<'a>(&'a mut self, group: &'a [Coefficients; GROUP]) -> impl Iterator<Item = Step<'a>> {
        group.iter().zip(self.ic1.iter_mut().zip(&mut self.ic2))
    }

    /// `index` 番目の段の状態を消す。
    pub(crate) fn clear(&mut self, index: usize) {
        for values in [&mut self.ic1, &mut self.ic2] {
            if let Some(value) = values.get_mut(index) {
                *value = 0.0;
            }
        }
    }

    fn drop_negligible(&mut self) {
        for value in self.ic1.iter_mut().chain(&mut self.ic2) {
            if value.abs() < NEGLIGIBLE {
                *value = 0.0;
            }
        }
    }
}

/// 1 段の係数と、その段の 2 つの状態。
type Step<'a> = (&'a Coefficients, (&'a mut f32, &'a mut f32));

/// 1 サンプルを、渡された段に順に通す。
fn pass<'a>(steps: impl Iterator<Item = Step<'a>>, sample: f32) -> f32 {
    steps.fold(sample, |v0, (c, (ic1, ic2))| {
        let v3 = v0 - *ic2;
        let v1 = c.a1 * *ic1 + c.a2 * v3;
        let v2 = *ic2 + c.a2 * *ic1 + c.a3 * v3;
        *ic1 = 2.0 * v1 - *ic1;
        *ic2 = 2.0 * v2 - *ic2;
        c.m0 * v0 + c.m1 * v1 + c.m2 * v2
    })
}

/// 1 サンプルの計算に使う形へ直した段。
#[derive(Clone, Copy)]
struct Coefficients<T = f32> {
    a1: T,
    a2: T,
    a3: T,
    m0: T,
    m1: T,
    m2: T,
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
    #[cfg(target_arch = "x86_64")]
    if samples.len() >= GROUP * states.len() {
        // SAFETY: 呼び先が求めるのは SSE だけで、x86_64 では SSE がいつも使える。
        unsafe { staggered::process(&group, states, samples) };
    } else {
        plain(&group, states, samples);
    }
    #[cfg(not(target_arch = "x86_64"))]
    plain(&group, states, samples);
    states.iter_mut().for_each(GroupState::drop_negligible);
}

/// 1 サンプルずつ、全部の段に通す形。
fn plain(group: &[Coefficients; GROUP], states: &mut [GroupState], samples: &mut [f32]) {
    for frame in samples.chunks_exact_mut(states.len().max(1)) {
        for (state, sample) in states.iter_mut().zip(frame) {
            *sample = state.tick(group, *sample);
        }
    }
}

/// 段ごとに 1 サンプルずつずらして、8 段を同時に進める形。演算の順は [`pass`] と同じなので、結果のビットも同じ。
#[cfg(target_arch = "x86_64")]
mod staggered {
    use std::arch::x86_64::{
        __m128, _mm_add_ps, _mm_cvtss_f32, _mm_move_ss, _mm_mul_ps, _mm_set_ss, _mm_set1_ps,
        _mm_setr_ps, _mm_shuffle_ps, _mm_sub_ps,
    };

    use super::{Coefficients, GROUP, GroupState, pass};

    /// `samples` は 8 フレーム以上であること。
    #[target_feature(enable = "sse")]
    pub(super) fn process(
        group: &[Coefficients; GROUP],
        states: &mut [GroupState],
        samples: &mut [f32],
    ) {
        let &[a, b, c, d, e, f, g, h] = group;
        let (low, high) = (gather([a, b, c, d]), gather([e, f, g, h]));
        let channels = states.len().max(1);
        let end = samples.len() / channels * channels;
        let delay = (GROUP - 1) * channels;
        for (channel, state) in states.iter_mut().enumerate() {
            // `waiting[i]` は、段 `i` に次に入る値。段 0 には、いつも新しいサンプルが入る。
            let mut waiting = [0.0; GROUP];
            let slots = waiting.iter_mut().enumerate().skip(1).rev();
            let first = samples.iter().skip(channel).step_by(channels);
            for ((passed, value), &sample) in slots.zip(first) {
                *value = pass(state.steps(group).take(passed), sample);
            }

            let [mut low_in, mut high_in] = load(waiting);
            let [mut low_ic1, mut high_ic1] = load(state.ic1);
            let [mut low_ic2, mut high_ic2] = load(state.ic2);
            for entering in (delay + channel..end).step_by(channels) {
                // 添え字は必ず中に入る。`[]` で書くと、panic する道が残る。
                if let Some(&sample) = samples.get(entering) {
                    low_in = _mm_move_ss(low_in, _mm_set_ss(sample));
                }
                let low_out = step(&low, &mut low_ic1, &mut low_ic2, low_in);
                let high_out = step(&high, &mut high_ic1, &mut high_ic2, high_in);
                low_in = _mm_shuffle_ps::<0b10_01_00_11>(low_out, low_out);
                let turned = _mm_shuffle_ps::<0b10_01_00_11>(high_out, high_out);
                high_in = _mm_move_ss(turned, low_in);
                if let Some(output) = samples.get_mut(entering - delay) {
                    *output = _mm_cvtss_f32(turned);
                }
            }
            state.ic1 = store([low_ic1, high_ic1]);
            state.ic2 = store([low_ic2, high_ic2]);

            let waiting = store([low_in, high_in]);
            let rest = waiting.into_iter().enumerate().skip(1).rev();
            let last = samples.iter_mut().skip(end - delay + channel);
            for ((passed, value), output) in rest.zip(last.step_by(channels)) {
                *output = pass(state.steps(group).skip(passed), value);
            }
        }
    }

    #[inline(always)]
    #[target_feature(enable = "sse")]
    fn step(c: &Coefficients<__m128>, ic1: &mut __m128, ic2: &mut __m128, v0: __m128) -> __m128 {
        let two = _mm_set1_ps(2.0);
        let v3 = _mm_sub_ps(v0, *ic2);
        let v1 = _mm_add_ps(_mm_mul_ps(c.a1, *ic1), _mm_mul_ps(c.a2, v3));
        let v2 = _mm_add_ps(
            _mm_add_ps(*ic2, _mm_mul_ps(c.a2, *ic1)),
            _mm_mul_ps(c.a3, v3),
        );
        *ic1 = _mm_sub_ps(_mm_mul_ps(two, v1), *ic1);
        *ic2 = _mm_sub_ps(_mm_mul_ps(two, v2), *ic2);
        _mm_add_ps(
            _mm_add_ps(_mm_mul_ps(c.m0, v0), _mm_mul_ps(c.m1, v1)),
            _mm_mul_ps(c.m2, v2),
        )
    }

    #[target_feature(enable = "sse")]
    fn gather([a, b, c, d]: [Coefficients; 4]) -> Coefficients<__m128> {
        Coefficients {
            a1: _mm_setr_ps(a.a1, b.a1, c.a1, d.a1),
            a2: _mm_setr_ps(a.a2, b.a2, c.a2, d.a2),
            a3: _mm_setr_ps(a.a3, b.a3, c.a3, d.a3),
            m0: _mm_setr_ps(a.m0, b.m0, c.m0, d.m0),
            m1: _mm_setr_ps(a.m1, b.m1, c.m1, d.m1),
            m2: _mm_setr_ps(a.m2, b.m2, c.m2, d.m2),
        }
    }

    #[target_feature(enable = "sse")]
    fn load([a, b, c, d, e, f, g, h]: [f32; GROUP]) -> [__m128; 2] {
        [_mm_setr_ps(a, b, c, d), _mm_setr_ps(e, f, g, h)]
    }

    #[target_feature(enable = "sse")]
    fn store([low, high]: [__m128; 2]) -> [f32; GROUP] {
        [
            _mm_cvtss_f32(low),
            _mm_cvtss_f32(_mm_shuffle_ps::<1>(low, low)),
            _mm_cvtss_f32(_mm_shuffle_ps::<2>(low, low)),
            _mm_cvtss_f32(_mm_shuffle_ps::<3>(low, low)),
            _mm_cvtss_f32(high),
            _mm_cvtss_f32(_mm_shuffle_ps::<1>(high, high)),
            _mm_cvtss_f32(_mm_shuffle_ps::<2>(high, high)),
            _mm_cvtss_f32(_mm_shuffle_ps::<3>(high, high)),
        ]
    }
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
