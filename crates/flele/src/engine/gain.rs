//! 音量の動きと、出力へ書く大きさの計算と書き込み。

#[cfg(test)]
#[path = "gain_tests.rs"]
mod tests;

use std::collections::BTreeMap;

use super::core::Core;
use super::finish::Tapering;
use super::sound::SoundEntry;
use crate::output::Output;
use crate::status::BusStatus;
use crate::types::{Bus, SoundId};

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

    /// `to` に着く時刻。
    pub(crate) fn end(&self) -> i64 {
        self.start.saturating_add(self.duration.max(0))
    }

    /// 時刻 `time` の後にも、続けて値が変わるか。まだ始まっていない動きは含まない。
    fn is_moving(&self, time: i64) -> bool {
        self.from != self.to && self.start <= time && time < self.end()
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

/// 出力に書いた大きさ。
pub(super) struct Written {
    pub(super) value: f32,
    /// 今の区切りが始まったときの値。区切りの中で何度書いても、ここから上限までしか動かさない。
    base: f32,
}

impl Written {
    pub(super) fn new(value: f32) -> Self {
        Self { value, base: value }
    }

    /// `target` へ近づける。書く値が変わったら、それを返す。
    pub(super) fn step(&mut self, target: f32, new_quantum: bool) -> Option<f32> {
        if new_quantum {
            self.base = self.value;
        }
        let value = limit_step(self.base, target);
        (value != std::mem::replace(&mut self.value, value)).then_some(value)
    }

    /// 段を踏まずに `target` にする。書く値が変わったら `true`。
    /// 動かす起点を残さないので、着いた値が効くのを合図で待たなくてよい。
    pub(super) fn jump(&mut self, target: f32) -> bool {
        std::mem::replace(self, Self::new(target)).value != target
    }

    /// 次の区切りの合図が要るか。`target` に着いた後も、書いた値が効く区切りまでは要る。
    /// 合図を止めると区切りの変わり目が分からず、次に動かす起点が古いまま残る。
    pub(super) fn needs_tick(&self, target: f32) -> bool {
        self.value != target || self.value != self.base
    }
}

/// 系統かマスターの、呼び手が決めた値と、出力に書いた大きさ。
pub(super) struct Level {
    /// マスターは `None`。
    bus: Option<Bus>,
    pub(super) status: BusStatus,
    written: Written,
}

impl Level {
    pub(super) fn new(bus: Option<Bus>) -> Self {
        Self {
            bus,
            status: BusStatus::default(),
            // 作ったばかりの出力の大きさ。
            written: Written::new(1.0),
        }
    }

    /// 出力が新しくなった。
    pub(super) fn forget_written(&mut self) {
        self.written = Self::new(None).written;
    }

    /// `duck` はダッキングの割合（百分率）。
    fn target(&self, duck: f32) -> f32 {
        match self.bus {
            Some(bus) => bus_gain(bus, self.status, duck),
            None => master_gain(self.status),
        }
    }

    fn write(&self, output: &mut dyn Output, gain: f32) {
        match self.bus {
            Some(bus) => output.set_bus_gain(bus, gain),
            None => output.set_master_gain(gain),
        }
    }

    pub(super) fn is_idle(
        &self,
        sounds: &BTreeMap<SoundId, SoundEntry>,
        tapering: &[Tapering],
    ) -> bool {
        !sounds
            .values()
            .filter(|sound| sound.playing().is_some())
            .map(|sound| sound.bus)
            .chain(tapering.iter().map(|voice| voice.bus))
            .any(|playing| self.bus.is_none_or(|bus| bus == playing))
    }
}

impl Core {
    /// 絞り終えた voice を片付け、音・系統・マスターの大きさのうち、変わった物を書いて、一緒に効かせる。
    ///
    /// 受け口に届いていた伝言を全部処理した後に、1 回だけ呼ぶ。
    pub(crate) fn flush(&mut self, now: i64) {
        let new_quantum = std::mem::take(&mut self.ticked);
        self.settle_tapers(new_quantum, self.now.max(now));
        self.watch_progress();
        if self.closing {
            self.settle_close();
        } else {
            self.settle_output(self.wants_sound());
        }
        // 出力を組み立てると、`self.now` が進む。
        let now = self.now.max(now);
        self.write_idle_levels(now);
        let reverbs_move = self.step_reverbs(new_quantum, now);
        let Some(output) = &mut self.output else {
            return;
        };
        // 書いた値は、次の区切りの頭で効く。
        let time = now + output.format().quantum;
        let mut moving = reverbs_move || !self.tapering.is_empty();
        for sound in self.sounds.values_mut() {
            let Some(voice) = sound.playing() else {
                // 移りの途中で止まった voice は、もう聞こえないので、行き先を 1 回で書く。
                if let Some(voice) = sound.voice.filter(|_| sound.blend.is_moving()) {
                    sound.apply_routing(voice, &mut **output);
                    self.uncommitted = true;
                }
                continue;
            };
            self.uncommitted |= sound.step_blend(voice, &mut **output, new_quantum);
            let tapered = sound.taper.is_some();
            let target = voice_gain(sound.volume.value(time), tapered);
            if let Some(gain) = sound.written.step(target, new_quantum) {
                output.set_voice_gain(voice, gain);
                self.uncommitted = true;
            }
            moving |= tapered
                || sound.written.needs_tick(target)
                || sound.volume.is_moving(time)
                || sound.blend.needs_tick();
        }
        for tapering in &mut self.tapering {
            if let Some(gain) = tapering.written.step(0.0, new_quantum) {
                output.set_voice_gain(tapering.voice, gain);
                self.uncommitted = true;
            }
        }
        for level in self.buses.iter_mut().chain([&mut self.master]) {
            let target = level.target(self.duck.ratio.value(time));
            if let Some(gain) = level.written.step(target, new_quantum) {
                level.write(&mut **output, gain);
                self.uncommitted = true;
            }
            moving |= level.written.needs_tick(target)
                || level.bus == Some(Bus::Bgm)
                    && self.duck.ratio.is_moving(time)
                    && !level.is_idle(&self.sounds, &self.tapering);
        }
        if moving != self.ticking {
            output.request_ticks(moving);
            self.ticking = moving;
        }
        self.commit();
        self.suspend_if_quiet(now);
    }

    /// 鳴っている音が無い系統とマスターは、雑音の心配が無いので、上限を掛けずに書き、響きもその場で替える。
    /// 効かせるのは呼び手。
    pub(super) fn write_idle_levels(&mut self, now: i64) {
        let Some(output) = &mut self.output else {
            return;
        };
        let duck = self.duck.ratio.value(now + output.format().quantum);
        for level in self.buses.iter_mut().chain([&mut self.master]) {
            if !level.is_idle(&self.sounds, &self.tapering) {
                continue;
            }
            let target = level.target(duck);
            if level.written.jump(target) {
                level.write(&mut **output, target);
                self.uncommitted = true;
            }
        }
        self.settle_idle_reverbs();
    }

    /// 次に、鳴っている音のフェードの始めの値を書く時刻。始まった後は、区切りの合図で書く。
    pub(super) fn next_fade_start(&self, quantum: i64) -> Option<i64> {
        self.sounds
            .values()
            .filter(|sound| sound.playing().is_some() && sound.volume.from != sound.volume.to)
            .map(|sound| sound.volume.start.saturating_sub(quantum))
            .filter(|&time| time > self.now)
            .min()
    }
}
