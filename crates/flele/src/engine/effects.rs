//! 加工の命令・定位の移り・測った音量の答え・省いた物の記録。

use super::core::{Core, no_such_sound};
use super::sound::SoundEntry;
use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::{Effects, Loudness, Muffle, Placement};
use crate::output::{Output, VoiceId};
use crate::types::{Error, SoundId};

/// 定位の移りで行列を書く回数。
const BLEND_STEPS: u8 = 3;

/// 音 1 つの加工の、変える欄と新しい値。値は検査を通っている。
pub(crate) enum EffectChange {
    Placement(Option<Placement>),
    Equalizer(Vec<f32>),
    Preamp(f32),
    Muffle(Option<Muffle>),
    Metered(bool),
}

/// 音の加工に渡す値。左右と距離の減衰は、割り振りの行列に入る。
pub(super) fn voice_effects(effects: &Effects) -> VoiceEffects {
    VoiceEffects {
        equalizer: effects.equalizer.clone(),
        preamp: effects.preamp,
        muffle: effects.muffle,
        // 0 なら距離のこもりは素通し。
        distance: effects
            .placement
            .map_or(0.0, |placement| placement.distance),
        metered: effects.metered,
    }
}

/// 元の voice に書いた割り振りの行列と、定位の移りの残り。
pub(super) struct Blend {
    written: Vec<f32>,
    /// 行き先に着くまでに、あと何回書くか。
    left: u8,
    /// 今の区切りの分を、もう進めた。
    stepped: bool,
}

impl Blend {
    pub(super) fn new(written: Vec<f32>) -> Self {
        Self {
            written,
            left: 0,
            stepped: false,
        }
    }

    /// 行き先の行列を 1 回で書いた。
    pub(super) fn jump(&mut self, target: Vec<f32>) {
        self.written = target;
        self.left = 0;
    }

    /// 書いてある行列から `target` へ移り始める。
    fn begin(&mut self, target: &[f32]) {
        self.left = if self.written == target {
            0
        } else {
            BLEND_STEPS
        };
    }

    pub(super) fn is_moving(&self) -> bool {
        self.left > 0
    }

    /// 次の区切りの合図が要るか。着いた後も、今の区切りが終わるまでは要る。
    pub(super) fn needs_tick(&self) -> bool {
        self.is_moving() || self.stepped
    }

    /// 残りの回数で `target` に着くように 1 回分進めた行列。
    fn step(&mut self, target: &[f32]) -> &[f32] {
        let rest = f32::from(self.left - 1) / f32::from(self.left);
        for (value, target) in self.written.iter_mut().zip(target) {
            // 最後の回は `rest` が 0 で、ちょうど `target` になる。
            *value = target - (target - *value) * rest;
        }
        self.left -= 1;
        self.stepped = true;
        &self.written
    }
}

impl SoundEntry {
    /// 定位の移りを、1 回の区切りに 1 回だけ進める。行列を書いたら `true`。
    pub(super) fn step_blend(
        &mut self,
        voice: VoiceId,
        output: &mut dyn Output,
        new_quantum: bool,
    ) -> bool {
        self.blend.stepped &= !new_quantum;
        if self.blend.stepped || !self.blend.is_moving() {
            return false;
        }
        let Some(target) = self.destination(&output.format()) else {
            return false;
        };
        output.set_voice_matrix(voice, self.blend.step(&target));
        true
    }
}

impl Core {
    pub(super) fn loudness(&self, id: SoundId) -> Result<Option<Loudness>, Error> {
        let sound = self.sounds.get(&id).ok_or_else(|| no_such_sound(id))?;
        // 失ってから入れ替えるまでの間も、デバイスは無い。
        let device = self
            .output
            .as_deref()
            .filter(|_| !self.silent && self.failure.is_none());
        let Some(output) = device.filter(|_| sound.effects.metered && !sound.is_loading()) else {
            return Ok(None);
        };
        let silence = Loudness {
            value: 0.0,
            time: self.now,
        };
        Ok(match sound.voice {
            // 加工を省いた voice には、出力が `None` を返す。
            Some(voice) => output
                .loudness(voice)
                .map(|measured| if sound.paused { silence } else { measured }),
            None => (!self.sound_effects_omitted).then_some(silence),
        })
    }

    pub(super) fn set_effect(&mut self, id: SoundId, change: EffectChange) -> Result<(), Error> {
        let effects = &mut self.sound_mut(id)?.effects;
        let moved = matches!(&change, EffectChange::Placement(to) if *to != effects.placement);
        match change {
            EffectChange::Placement(placement) => effects.placement = placement,
            EffectChange::Equalizer(gains) => effects.equalizer = gains,
            EffectChange::Preamp(gain) => effects.preamp = gain,
            EffectChange::Muffle(muffle) => effects.muffle = muffle,
            EffectChange::Metered(metered) => effects.metered = metered,
        }
        if let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output)
            && let Some(voice) = sound.voice
        {
            if moved && sound.playing().is_none() {
                sound.apply_routing(voice, &mut **output);
            } else if moved && let Some(target) = sound.destination(&output.format()) {
                sound.blend.begin(&target);
            }
            output.set_voice_effects(voice, &voice_effects(&sound.effects));
            self.uncommitted = true;
        }
        Ok(())
    }
}
