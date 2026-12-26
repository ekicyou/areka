//! 音の加工の中身（掛ける順・なめらかな移り・音量の測定・距離のこもり）。

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "元の voice に挿すまで使い手が無い")
)]

#[cfg(test)]
#[path = "sound_chain_tests.rs"]
mod tests;

use std::f32::consts::TAU;

use super::Processor;
use super::section::{self, GROUP, GroupState, NEGLIGIBLE, Section};
use crate::effects::Muffle;

const EQUALIZER_GROUPS: usize = 4;
/// EQ の後ろの 1 組は、こもらせるフィルタ。
const GROUPS: usize = EQUALIZER_GROUPS + 1;

/// エンジンが渡す音の加工の値。出力の周波数によらない。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct VoiceEffects {
    pub(crate) equalizer: Vec<f32>,
    pub(crate) preamp: f32,
    pub(crate) muffle: Option<Muffle>,
    pub(crate) distance: f32,
    pub(crate) metered: bool,
}

/// XAudio2 が写して音声のスレッドへ届ける値。`f32` と `u32` だけで、どのビットも有効。
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ChainParams {
    /// 振幅の倍率。
    preamp: f32,
    sections: [[Section; GROUP]; GROUPS],
    /// 距離のこもりが、1 サンプルで新しい音へ寄る割合。1 で素通し。
    distance: f32,
    metered: u32,
}

impl ChainParams {
    /// `equalizer` は、`effects` の EQ の列を [`solve`](super::equalizer::solve) に渡した結果。
    pub(crate) fn new(effects: &VoiceEffects, equalizer: &[Section], sample_rate: f32) -> Self {
        let mut sections = [[Section::PASS_THROUGH; GROUP]; GROUPS];
        let (bands, muffle) = sections.split_at_mut(EQUALIZER_GROUPS);
        for (slot, &band) in bands.as_flattened_mut().iter_mut().zip(equalizer) {
            *slot = band;
        }
        let [low_pass, high_pass, ..] = &mut muffle[0];
        match effects.muffle {
            None => {}
            Some(Muffle::LowPass { cutoff }) => {
                *low_pass = Section::low_pass(cutoff, sample_rate);
            }
            Some(Muffle::BandPass { low, high }) => {
                *low_pass = Section::low_pass(high, sample_rate);
                *high_pass = Section::high_pass(low, sample_rate);
            }
        }
        // 距離が 1 以下なら境目は無限大になり、割合はちょうど 1 になる。
        let cutoff = 20_000.0 / (effects.distance - 1.0).max(0.0);
        Self {
            preamp: 10_f32.powf(effects.preamp / 20.0),
            sections,
            distance: -(-TAU * cutoff / sample_rate).exp_m1(),
            metered: effects.metered.into(),
        }
    }
}

/// 元の voice に挿す音の加工の中身。
pub(crate) struct SoundChain {
    params: ChainParams,
    preamp: Ramp,
    groups: [Group; GROUPS],
    distance: Ramp,
    /// 距離のこもりが、チャンネルごとに最後に出したサンプル。
    distant: Vec<f32>,
    /// 新しい値へ移すフレーム数。距離のこもりだけは、この 3 倍。
    length: usize,
}

impl SoundChain {
    /// `params` を、移さずに最初のサンプルから掛ける。
    pub(crate) fn new(params: &ChainParams) -> Self {
        Self {
            params: *params,
            preamp: Ramp::new(params.preamp),
            groups: params.sections.map(Group::new),
            distance: Ramp::new(params.distance),
            distant: Vec::new(),
            length: 1,
        }
    }
}

impl Processor for SoundChain {
    type Params = ChainParams;

    fn prepare(&mut self, sample_rate: u32, channels: usize) {
        self.length = (sample_rate as usize / 100).max(1);
        for group in &mut self.groups {
            group.states = vec![GroupState::default(); channels];
        }
        self.distant = vec![0.0; channels];
    }

    fn set_params(&mut self, params: &ChainParams) {
        self.preamp.retarget(params.preamp, self.length);
        self.distance.retarget(params.distance, 3 * self.length);
        let sections = self.params.sections.iter().zip(&params.sections);
        for (group, (old, new)) in self.groups.iter_mut().zip(sections) {
            if old != new {
                group.retarget(new, self.length);
            }
        }
        self.params = *params;
    }

    fn process(&mut self, samples: &mut [f32]) -> Option<f32> {
        let channels = self.groups[0].channels();
        self.preamp.process(channels, samples);
        for group in &mut self.groups {
            group.process(samples);
        }
        let level = (self.params.metered != 0).then(|| loudness(channels, samples));
        self.move_away(channels, samples);
        level
    }

    fn reset(&mut self) {
        for group in &mut self.groups {
            group.states.fill(GroupState::default());
        }
        self.distant.fill(0.0);
    }
}

impl SoundChain {
    /// 距離のこもりを掛ける。
    fn move_away(&mut self, channels: usize, samples: &mut [f32]) {
        for frame in samples.chunks_exact_mut(channels) {
            let a = self.distance.next();
            for (last, sample) in self.distant.iter_mut().zip(frame) {
                // 素通しの間も覚え続けて、かけ始めを滑らかにする。式のままでは丸めでビットが変わる。
                *last = if a == 1.0 {
                    *sample
                } else {
                    *last + a * (*sample - *last)
                };
                *sample = *last;
            }
        }
        for last in &mut self.distant {
            if last.abs() < NEGLIGIBLE {
                *last = 0.0;
            }
        }
    }
}

/// チャンネルごとの実効値の最大（0〜100）。
fn loudness(channels: usize, samples: &[f32]) -> f32 {
    let frames = (samples.len() as f32 / channels as f32).max(1.0);
    let squares = (0..channels).map(|channel| {
        let samples = samples.iter().skip(channel).step_by(channels);
        samples.map(|sample| sample * sample).sum::<f32>()
    });
    // `max` は数でない値を捨てるので、壊れた音でも 0〜100 に収まる。
    let loudest = squares.fold(0.0, f32::max);
    ((loudest / frames).sqrt() * 100.0).min(100.0)
}

/// 1 フレームごとに同じ幅で動く倍率。
struct Ramp {
    value: f32,
    to: f32,
    step: f32,
    left: usize,
}

impl Ramp {
    fn new(value: f32) -> Self {
        Self {
            value,
            to: value,
            step: 0.0,
            left: 0,
        }
    }

    fn retarget(&mut self, to: f32, length: usize) {
        if self.to != to {
            self.to = to;
            self.step = (to - self.value) / length as f32;
            self.left = length;
        }
    }

    fn process(&mut self, channels: usize, samples: &mut [f32]) {
        if self.left == 0 && self.value == 1.0 {
            return;
        }
        for frame in samples.chunks_exact_mut(channels) {
            let value = self.next();
            for sample in frame {
                *sample *= value;
            }
        }
    }

    /// 次のフレームの倍率。
    fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.value = if self.left == 0 {
                self.to
            } else {
                self.value + self.step
            };
        }
        self.value
    }
}

/// まとめて掛ける 8 段と、その値の移り。
struct Group {
    from: [Section; GROUP],
    to: [Section; GROUP],
    /// 移り始めてから済んだフレームの数。移っていなければ `None`。
    moving: Option<usize>,
    /// `from` から `to` へ移すフレーム数。
    length: usize,
    /// `to` に着いた後に向かう値と、そこへ移すフレーム数。
    next: Option<([Section; GROUP], usize)>,
    states: Vec<GroupState>,
}

impl Group {
    fn new(sections: [Section; GROUP]) -> Self {
        let mut group = Self {
            from: sections,
            to: sections,
            moving: None,
            length: 0,
            next: None,
            states: Vec::new(),
        };
        group.settle();
        group
    }

    fn channels(&self) -> usize {
        self.states.len().max(1)
    }

    fn retarget(&mut self, wanted: &[Section; GROUP], length: usize) {
        if let Some(position) = self.moving {
            let t = position as f32 / self.length as f32;
            for (from, to) in self.from.iter_mut().zip(&self.to) {
                *from = from.toward(to, t);
            }
        } else {
            self.from = self.to;
        }
        let mut bands = self.from.iter().zip(wanted);
        if bands.any(|(from, to)| from.is_another_band(to)) {
            // 中心の周波数を直線で動かすと、段にたまった低い音が高い音の雑音になって出る。
            let first = (length / 2).max(1);
            self.next = Some((*wanted, length - first));
            self.start(&[Section::PASS_THROUGH; GROUP], first);
        } else {
            self.next = None;
            self.start(wanted, length);
        }
    }

    /// `from` から `wanted` へ移し始める。素通しとの間は、混ぜる割合だけを動かす。
    fn start(&mut self, wanted: &[Section; GROUP], length: usize) {
        for ((from, to), wanted) in self.from.iter_mut().zip(&mut self.to).zip(wanted) {
            if from.is_open() {
                *from = wanted.opened();
            }
            *to = if wanted.is_open() {
                from.opened()
            } else {
                *wanted
            };
        }
        self.length = length;
        self.moving = Some(0);
    }

    fn process(&mut self, mut samples: &mut [f32]) {
        let channels = self.channels();
        while let Some(position) = self.moving {
            let left = (self.length - position) * channels;
            let (moving, rest) = samples.split_at_mut(left.min(samples.len()));
            section::process_moving(
                &self.from,
                &self.to,
                position,
                self.length,
                &mut self.states,
                moving,
            );
            if moving.len() < left {
                self.moving = Some(position + moving.len() / channels);
                return;
            }
            self.settle();
            samples = rest;
        }
        if self.to != [Section::PASS_THROUGH; GROUP] {
            section::process(&self.to, &mut self.states, samples);
        }
    }

    /// `to` に着く。素通しになった段は状態も消し、次に使うときに昔の音を鳴らさない。
    fn settle(&mut self) {
        self.moving = None;
        for (index, section) in self.to.iter_mut().enumerate() {
            if section.is_open() {
                *section = Section::PASS_THROUGH;
                for state in &mut self.states {
                    state.clear(index);
                }
            }
        }
        if let Some((next, length)) = self.next.take() {
            self.from = self.to;
            self.start(&next, length);
        }
    }
}
