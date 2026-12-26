//! 系統ごとのリバーブの状態・切り替え・残響の時計。

use super::core::Core;
use super::finish::Taper;
use super::gain::Written;
use crate::effects::{Reverb, ReverbPreset};
use crate::output::{EffectKind, Output};
use crate::types::Bus;

/// 系統 1 つの、呼び手が決めた響きと、今の出力に在る響き。
///
/// 道を足す・外すと出力が元の音の大きさを 1 に戻すので、道が無い間は、書いた大きさもいつも 1 にしておく。
pub(super) struct BusReverb {
    bus: Bus,
    pub(super) wanted: Option<Reverb>,
    /// 今の出力に道が在る。中の響きは使えないこともある。
    attached: bool,
    /// 道の中の、鳴らしてよい響き。替え損ねた物と、壊れたと知らされた物は含まない。
    live: Option<ReverbPreset>,
    /// 今の頼みへの切り替えに失敗した。`wanted` の種類が変わるか、出力が新しくなるまで試し直さない。
    failed: bool,
    dry: Written,
    wet: Written,
    /// 替えるか外す前に、響きを絞っている。
    pub(super) fading: Option<Taper>,
}

impl BusReverb {
    pub(super) fn new(bus: Bus) -> Self {
        Self {
            bus,
            wanted: None,
            attached: false,
            live: None,
            failed: false,
            dry: Written::new(1.0),
            wet: Written::new(0.0),
            fading: None,
        }
    }

    /// 出力が新しくなった。響きは、鳴っている音の無い系統として、最初の voice より先に付け直される。
    pub(super) fn forget_output(&mut self) {
        *self = Self {
            wanted: self.wanted,
            ..Self::new(self.bus)
        };
    }

    fn request(&mut self, wanted: Option<Reverb>) {
        let preset = |reverb: Option<Reverb>| reverb.map(|reverb| reverb.preset);
        if preset(wanted) != preset(self.wanted) {
            self.failed = false;
            // 外せるのは元の音の大きさが 1 に着いてからなので、替えるための絞りの残りでは足りない。
            if wanted.is_none() {
                self.fading = None;
            }
        }
        self.wanted = wanted;
    }

    /// 頼みに合わせるために `Output::set_bus_reverb` へ渡す値。合っているか、失敗した後なら `None`。
    fn pending(&self) -> Option<Option<ReverbPreset>> {
        let preset = self.wanted.map(|reverb| reverb.preset);
        let settled = if preset.is_some() {
            preset == self.live
        } else {
            !self.attached
        };
        (!settled && !self.failed).then_some(preset)
    }

    /// 元の音と響きの大きさ。`muted` は系統のミュート。
    fn target(&self, muted: bool) -> (f32, f32) {
        match self.wanted {
            Some(Reverb { preset, mix }) if !self.failed => {
                let sounds = self.live == Some(preset) && !muted;
                let mix = mix / 100.0;
                (1.0 - mix, if sounds { mix } else { 0.0 })
            }
            _ => (1.0, 0.0),
        }
    }

    fn write(&self, output: &mut dyn Output) {
        output.set_bus_mix(self.bus, self.dry.value, self.wet.value);
    }
}

impl Core {
    pub(super) fn set_reverb(&mut self, bus: Bus, reverb: Option<Reverb>) {
        self.reverbs[bus as usize].request(reverb);
    }

    /// 在る響きを全部、同じ種類の新しい物に替えさせる。
    pub(super) fn renew_reverbs(&mut self) {
        for reverb in &mut self.reverbs {
            reverb.live = None;
        }
    }

    /// 鳴っている音が無い系統の響きを、絞らずに、その場で頼みに合わせる。
    /// 大きさを効かせるのは呼び手。
    pub(super) fn settle_idle_reverbs(&mut self) {
        for index in 0..self.reverbs.len() {
            if !self.buses[index].is_idle(&self.sounds, &self.tapering) {
                continue;
            }
            // 途中だった絞りの回数を、次に鳴っている間の切り替えへ持ち越さない。
            self.reverbs[index].fading = None;
            // 失った出力は入れ替えを待っていて、付けようとしても失敗する。
            if self.failure.is_some() {
                continue;
            }
            if let Some(preset) = self.reverbs[index].pending() {
                self.switch_reverb(index, preset);
            }
            let reverb = &mut self.reverbs[index];
            let (dry, wet) = reverb.target(self.buses[index].status.muted);
            if let Some(output) = &mut self.output
                && reverb.dry.jump(dry) | reverb.wet.jump(wet)
            {
                reverb.write(&mut **output);
                self.uncommitted = true;
            }
        }
    }

    /// 鳴っている系統の響きの切り替えを 1 回分進めて、大きさを書く。効かせるのは呼び手。
    /// 次の区切りの合図が要るなら `true`。
    pub(super) fn step_reverbs(&mut self, new_quantum: bool, now: i64) -> bool {
        // 切り替えは途中で `commit` するので、一緒に効かせる大きさより先に、全部の系統の分を済ませる。
        for index in 0..self.reverbs.len() {
            let reverb = &mut self.reverbs[index];
            let Some(preset) = reverb.pending() else {
                reverb.fading = None;
                continue;
            };
            let ready =
                !reverb.attached || reverb.fading.get_or_insert_default().pass(new_quantum, now);
            if ready {
                self.switch_reverb(index, preset);
            }
        }
        let Some(output) = &mut self.output else {
            return false;
        };
        let mut moving = false;
        for (reverb, level) in self.reverbs.iter_mut().zip(&self.buses) {
            let (dry, wet) = reverb.target(level.status.muted);
            let written = [
                reverb.dry.step(dry, new_quantum),
                reverb.wet.step(wet, new_quantum),
            ];
            if written.iter().any(Option::is_some) {
                reverb.write(&mut **output);
                self.uncommitted = true;
            }
            moving |=
                reverb.fading.is_some() || reverb.dry.needs_tick(dry) || reverb.wet.needs_tick(wet);
        }
        moving
    }

    /// 道を足すか、中の響きを替えるか、道を外す。失敗したら、響き無しで続ける。
    fn switch_reverb(&mut self, index: usize, preset: Option<ReverbPreset>) {
        let reverb = &mut self.reverbs[index];
        let Some(output) = &mut self.output else {
            return;
        };
        // 絞り終えていれば、もうこの大きさになっている。鳴っていないときと、合図が来ないときだけ動く。
        if reverb.wet.jump(0.0) | (preset.is_none() && reverb.dry.jump(1.0)) {
            reverb.write(&mut **output);
            self.uncommitted = true;
        }
        reverb.fading = None;
        self.commit();
        let (reverb, Some(output)) = (&mut self.reverbs[index], &mut self.output) else {
            return;
        };
        match output.set_bus_reverb(reverb.bus, preset) {
            Ok(()) => {
                reverb.attached = preset.is_some();
                reverb.live = preset;
            }
            Err(error) => {
                reverb.live = None;
                reverb.failed = true;
                self.log_omission(EffectKind::Reverb, &error);
            }
        }
    }
}
