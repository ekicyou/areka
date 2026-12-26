//! 系統ごとのリバーブの状態・切り替え・残響の時計。

use super::core::Core;
use super::finish::Taper;
use super::gain::Written;
use crate::dsp::reverb_preset::native;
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
    /// 替えるか、外すか、閉じる前に、響きを絞っている。
    pub(super) fading: Option<Taper>,
    /// 系統の音が最後に鳴り終わった時刻。響きを替えるか外すと、前の残響ごと忘れる。
    sounding_at: Option<i64>,
    /// 道の中の響きの、残響の長さ。使えなくなった響きも、替えるまでは鳴り続ける。
    tail: i64,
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
            sounding_at: None,
            tail: 0,
        }
    }

    /// 系統の voice が、時刻 `time` に鳴り終わった。
    pub(super) fn sounded(&mut self, time: i64) {
        self.sounding_at = self.sounding_at.max(Some(time));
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
    /// 系統ごとの、残響が鳴り終わる時刻。残響の無い系統と、時計で進む出力では `None`。
    fn tail_ends(&self) -> [Option<i64>; 4] {
        self.reverbs.each_ref().map(|reverb| {
            // `sounding_at` は `self.now` より後のことがあるので、長さ 0 の残響も、数えれば鳴っていることになる。
            let counts = !self.silent && reverb.tail > 0;
            let sounding_at = reverb.sounding_at.filter(|_| counts)?;
            Some(sounding_at + reverb.tail)
        })
    }

    /// 全部の系統の残響が鳴り終わる時刻。
    pub(super) fn last_tail_end(&self) -> Option<i64> {
        self.tail_ends().into_iter().flatten().max()
    }

    /// 時刻 `now` に、系統ごとに、動いている voice（絞っている物を含む）か残響が在るか。
    pub(super) fn sounding(&self, now: i64) -> [bool; 4] {
        let mut sounding = self.tail_ends().map(|end| end.is_some_and(|end| now < end));
        let playing = self
            .sounds
            .values()
            .filter(|sound| sound.playing().is_some())
            .map(|sound| sound.bus);
        for bus in playing.chain(self.tapering.iter().map(|voice| voice.bus)) {
            sounding[bus as usize] = true;
        }
        sounding
    }

    pub(super) fn set_reverb(&mut self, bus: Bus, reverb: Option<Reverb>) {
        self.reverbs[bus as usize].request(reverb);
    }

    /// 在る響きを全部、同じ種類の新しい物に替えさせる。
    pub(super) fn renew_reverbs(&mut self) {
        for reverb in &mut self.reverbs {
            reverb.live = None;
        }
    }

    /// 音も残響も鳴っていない系統の響きを、絞らずに、その場で頼みに合わせる。
    /// 大きさを効かせるのは呼び手。
    pub(super) fn settle_idle_reverbs(&mut self, sounding: [bool; 4]) {
        if self.closing {
            return;
        }
        for (index, sounding) in sounding.into_iter().enumerate() {
            if sounding {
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

    /// 鳴っている系統の響きの切り替えを、1 回分進める。
    ///
    /// 途中で `commit` するので、一緒に効かせる大きさを書くより先に呼ぶ。残響の間に替えた系統は
    /// 鳴り止むので、`write_idle_levels` よりも先に呼ぶ。
    pub(super) fn step_switches(&mut self, new_quantum: bool, now: i64) {
        if self.closing {
            return;
        }
        for (index, sounding) in self.sounding(now).into_iter().enumerate() {
            if !sounding {
                continue;
            }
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
    }

    /// 閉じる前に、聞こえている響きの絞りを 1 回分進める。まだ絞っているなら `true`。
    pub(super) fn fade_reverbs_out(&mut self, new_quantum: bool, now: i64) -> bool {
        let mut waits = false;
        for (index, sounding) in self.sounding(now).into_iter().enumerate() {
            let reverb = &mut self.reverbs[index];
            if !sounding || !reverb.wet.needs_tick(0.0) {
                reverb.fading = None;
                continue;
            }
            if !reverb.fading.get_or_insert_default().pass(new_quantum, now) {
                waits = true;
                continue;
            }
            // 合図が来ないまま締め切りになった。まだ絞っている voice が在っても、絞りを始め直さない。
            reverb.fading = None;
            if let Some(output) = &mut self.output
                && reverb.wet.jump(0.0)
            {
                reverb.write(&mut **output);
                self.uncommitted = true;
                self.commit();
            }
        }
        waits
    }

    /// 響きの大きさを 1 回分動かす。効かせるのは呼び手。次の区切りの合図が要るなら `true`。
    pub(super) fn step_reverbs(&mut self, new_quantum: bool) -> bool {
        let Some(output) = &mut self.output else {
            return false;
        };
        let mut moving = false;
        for (reverb, level) in self.reverbs.iter_mut().zip(&self.buses) {
            let (dry, wet) = if self.closing {
                // 元の音は、下げてあった分を上げると、聞こえなかった音が一瞬聞こえる。
                (reverb.dry.value, 0.0)
            } else {
                reverb.target(level.status.muted)
            };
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
        reverb.sounding_at = None;
        reverb.tail = 0;
        match output.set_bus_reverb(reverb.bus, preset) {
            Ok(()) => {
                reverb.tail = preset.map_or(0, |preset| native(preset).1);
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
