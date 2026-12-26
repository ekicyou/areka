//! 加工の命令・定位の移り・測った音量の答え・省いた物の記録。

use super::core::Core;
use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::{Effects, Muffle, Placement};
use crate::types::{Error, SoundId};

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

impl Core {
    pub(super) fn set_effect(&mut self, id: SoundId, change: EffectChange) -> Result<(), Error> {
        let effects = &mut self.sound_mut(id)?.effects;
        let moved = matches!(change, EffectChange::Placement(_));
        match change {
            EffectChange::Placement(placement) => effects.placement = placement,
            EffectChange::Equalizer(gains) => effects.equalizer = gains,
            EffectChange::Preamp(gain) => effects.preamp = gain,
            EffectChange::Muffle(muffle) => effects.muffle = muffle,
            EffectChange::Metered(metered) => effects.metered = metered,
        }
        if let (Some(sound), Some(output)) = (self.sounds.get(&id), &mut self.output)
            && let Some(voice) = sound.voice
        {
            if moved {
                sound.apply_routing(voice, &mut **output);
            }
            output.set_voice_effects(voice, &voice_effects(&sound.effects));
            self.uncommitted = true;
        }
        Ok(())
    }
}
