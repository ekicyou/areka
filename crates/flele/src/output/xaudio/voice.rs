//! XAudio2 の元の voice の包み。

#[cfg(test)]
#[path = "voice_tests.rs"]
mod tests;

use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::ptr::without_provenance_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_core::{Error, HRESULT, IUnknown, Result};

use super::callback::VoiceCallback;
use super::effect::{Effect, LoudnessReader, with_chain};
use crate::bindings::{
    E_INVALIDARG, E_POINTER, IXAudio2, IXAudio2SourceVoice, IXAudio2SubmixVoice, IXAudio2Voice,
    WAVE_FORMAT_IEEE_FLOAT, WAVEFORMATEX, XAUDIO2_BUFFER, XAUDIO2_COMMIT_NOW, XAUDIO2_EFFECT_CHAIN,
    XAUDIO2_END_OF_STREAM, XAUDIO2_SEND_DESCRIPTOR, XAUDIO2_VOICE_SENDS, XAUDIO2_VOICE_STATE,
};
use crate::dsp::equalizer::solve;
use crate::dsp::section::Section;
use crate::dsp::sound_chain::{ChainParams, SoundChain, VoiceEffects};
use crate::effects::Loudness;
use crate::output::{OutputEventSender, VoiceId, VoiceSpec};
use crate::stream::Block;

/// 既定の 2.0 のままだと、それより速い比を頼んでも誤りにならず、2 倍で鳴る。
const MAX_RATIO: f32 = 4.0;

/// 元の voice に挿した音の加工へ、値を渡して結果を受ける側。
struct SoundEffect {
    /// 出力の周波数。加工は、ファイルの周波数でなくこの周波数で動く。
    rate: f32,
    /// `sections` の元にした EQ の列。
    equalizer: Vec<f32>,
    sections: Vec<Section>,
    metered: bool,
    loudness: LoudnessReader,
    abnormal: Arc<AtomicBool>,
}

impl SoundEffect {
    /// `effects` を最初のサンプルから掛ける加工の部品と、その相手。
    fn create(effects: &VoiceEffects, rate: f32, clock: fn() -> i64) -> (IUnknown, Self) {
        let sections = solve(&effects.equalizer, rate);
        let chain = SoundChain::new(&ChainParams::new(effects, &sections, rate));
        let abnormal = Arc::new(AtomicBool::new(false));
        let (unit, loudness) = Effect::create(chain, clock, Arc::clone(&abnormal));
        let effect = Self {
            rate,
            equalizer: effects.equalizer.clone(),
            sections,
            metered: effects.metered,
            loudness,
            abnormal,
        };
        (unit, effect)
    }
}

/// 元の voice と、それが読むメモリの持ち主。手放すと voice を壊す。
pub(super) struct SourceVoice {
    raw: IXAudio2SourceVoice,
    channels: u32,
    /// XAudio2 は、入れたブロックを写さずに読む。
    blocks: Vec<Arc<Block>>,
    /// 入れたフレームの数。
    submitted: u64,
    /// 最後のブロックを入れた。
    complete: bool,
    /// `frames_played` が返した、いちばん大きい値。
    played: Cell<u64>,
    /// 加工なしで作った voice では `None`。
    effect: Option<SoundEffect>,
    _callback: Arc<VoiceCallback>,
}

impl SourceVoice {
    /// 止まった voice を、`spec` の値で作る。`effect_rate` は出力の周波数で、`None` なら加工を挿さない。
    ///
    /// # Safety
    ///
    /// `bus` は `engine` が作り、まだ壊していないこと。戻り値は、`bus` と `engine` より先に手放すこと。
    pub(super) unsafe fn new(
        engine: &IXAudio2,
        bus: &IXAudio2SubmixVoice,
        id: VoiceId,
        spec: &VoiceSpec,
        clock: fn() -> i64,
        events: OutputEventSender,
        effect_rate: Option<f32>,
    ) -> Result<Self> {
        let align = spec.channels * size_of::<f32>() as u16;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
            nChannels: spec.channels,
            nSamplesPerSec: spec.sample_rate,
            nAvgBytesPerSec: spec.sample_rate * u32::from(align),
            nBlockAlign: align,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let mut send = XAUDIO2_SEND_DESCRIPTOR {
            Flags: 0,
            pOutputVoice: ManuallyDrop::new(Some(IXAudio2Voice::from(bus.clone()))),
        };
        let sends = XAUDIO2_VOICE_SENDS {
            SendCount: 1,
            pSends: &mut send,
        };
        let callback = VoiceCallback::new(id, clock, events);
        let (unit, effect) = effect_rate
            .map(|rate| SoundEffect::create(&spec.effects, rate, clock))
            .unzip();
        let mut raw = None;
        let mut create = |chain: Option<*const XAUDIO2_EFFECT_CHAIN>| -> HRESULT {
            // SAFETY: 渡すポインターは全部、呼び出しの間生きている物を指す。送り先が有効なことは呼び手が守る。
            // `callback` は、成功すれば `Self` が voice を壊し終えるまで持ち、失敗すれば XAudio2 は覚えない。
            unsafe {
                engine.CreateSourceVoice(
                    &mut raw,
                    &format,
                    0,
                    MAX_RATIO,
                    &callback.interface(),
                    Some(&sends),
                    chain,
                )
            }
        };
        match unit {
            Some(unit) => with_chain(unit, spec.channels.into(), |chain| create(Some(chain))),
            None => create(None).ok(),
        }?;
        let voice = Self {
            raw: raw.ok_or_else(|| Error::from(E_POINTER))?,
            channels: spec.channels.into(),
            blocks: Vec::new(),
            submitted: 0,
            complete: false,
            played: Cell::new(0),
            effect,
            _callback: callback,
        };
        voice.set_gain(spec.gain, XAUDIO2_COMMIT_NOW as u32)?;
        voice.set_matrix(&spec.matrix, XAUDIO2_COMMIT_NOW as u32)?;
        voice.set_ratio(spec.ratio, XAUDIO2_COMMIT_NOW as u32)?;
        Ok(voice)
    }

    /// ブロックを、頭の `skip_frames` を飛ばして列の後ろに入れる。
    pub(super) fn submit(&mut self, block: Arc<Block>, skip_frames: u32) -> Result<()> {
        let buffer = buffer(&block, skip_frames)?;
        // SAFETY: `raw` は壊す前の voice。`buffer` は呼び出しの間だけ読まれる。それが指すサンプルは、
        // 成功すれば `blocks` が鳴り終わるまで生かし、失敗すれば XAudio2 は読まない。
        // `pcm` は `frames` × チャンネル数の長さ（`BlockMaker` が作る）なので、鳴らす範囲は `pcm` に収まる。
        unsafe { self.raw.SubmitSourceBuffer(&buffer, None) }.ok()?;
        self.submitted += u64::from(block.frames - skip_frames);
        self.complete = block.last;
        self.blocks.push(block);
        Ok(())
    }

    /// 鳴り終わったブロックを手放す。
    ///
    /// # Safety
    ///
    /// この voice の、`seq` のブロックの終わりの合図が届いた後であること。
    pub(super) unsafe fn block_done(&mut self, seq: u64) {
        self.blocks.retain(|block| block.seq != seq);
    }

    pub(super) fn start(&self, operation_set: u32) -> Result<()> {
        // SAFETY: `raw` は壊す前の voice。
        unsafe { self.raw.Start(0, operation_set) }.ok()
    }

    pub(super) fn stop(&self, operation_set: u32) -> Result<()> {
        // SAFETY: `raw` は壊す前の voice。
        unsafe { self.raw.Stop(0, operation_set) }.ok()
    }

    /// 鳴らし終えたフレームの数。減らない。最後のブロックの後に、次のブロックを入れないこと。
    pub(super) fn frames_played(&self) -> u64 {
        let mut state = XAUDIO2_VOICE_STATE::default();
        // SAFETY: `raw` は壊す前の voice で、`state` は書き込める。
        unsafe { self.raw.GetState(&mut state, 0) };
        // XAudio2 の数は、最後のブロックが終わると 0 に戻る。
        let played = if self.complete && state.BuffersQueued == 0 {
            self.submitted
        } else {
            state.SamplesPlayed
        };
        self.played.set(self.played.get().max(played));
        self.played.get()
    }

    pub(super) fn set_gain(&self, gain: f32, operation_set: u32) -> Result<()> {
        // SAFETY: `raw` は壊す前の voice。
        unsafe { self.raw.SetVolume(gain, operation_set) }.ok()
    }

    /// 並びは `VoiceSpec::matrix` と同じ。
    pub(super) fn set_matrix(&self, matrix: &[f32], operation_set: u32) -> Result<()> {
        let outputs = matrix.len() as u32 / self.channels;
        // SAFETY: `raw` は壊す前の voice。XAudio2 が読む `channels * outputs` 個は `matrix` の長さを超えない。
        // 送り先は 1 つなので、null でその送り先を指せる。
        // `operation_set` で後から効かせるときも、行列は呼び出しの中で写される（公式の文書に無い・実機で確かめた）。
        unsafe {
            self.raw.SetOutputMatrix(
                None::<&IXAudio2Voice>,
                self.channels,
                outputs,
                matrix.as_ptr(),
                operation_set,
            )
        }
        .ok()
    }

    pub(super) fn set_ratio(&self, ratio: f32, operation_set: u32) -> Result<()> {
        // SAFETY: `raw` は壊す前の voice。
        unsafe { self.raw.SetFrequencyRatio(ratio, operation_set) }.ok()
    }

    /// 失敗したら、前の値のまま鳴り続ける。加工の無い voice では何もしない。
    pub(super) fn set_effects(&mut self, effects: &VoiceEffects, operation_set: u32) -> Result<()> {
        let Some(effect) = &mut self.effect else {
            return Ok(());
        };
        if effect.equalizer != effects.equalizer {
            effect.sections = solve(&effects.equalizer, effect.rate);
            effect.equalizer.clone_from(&effects.equalizer);
        }
        let params = ChainParams::new(effects, &effect.sections, effect.rate);
        // SAFETY: `raw` は壊す前の voice で、`effect` が在れば、`new` が `Effect<SoundChain>` を 1 つだけ挿した。
        unsafe { Effect::<SoundChain>::set_params(&self.raw, &params, operation_set) }?;
        effect.metered = effects.metered;
        Ok(())
    }

    /// 加工が無いか、測るよう頼まれていなければ `None`。
    pub(super) fn loudness(&self) -> Option<Loudness> {
        let effect = self.effect.as_ref().filter(|effect| effect.metered)?;
        Some(effect.loudness.read())
    }

    /// 前に呼んだ後に、加工が異常な値を捨てて初めの状態に戻ったか。
    pub(super) fn take_reset(&self) -> bool {
        self.effect
            .as_ref()
            .is_some_and(|effect| effect.abnormal.swap(false, Ordering::Relaxed))
    }
}

impl Drop for SourceVoice {
    fn drop(&mut self) {
        // SAFETY: `raw` は `new` が作った voice で、壊すのはここの 1 回だけ。コールバックは `SourceVoice` に
        // 届かないので、コールバックの中からは呼ばれない。戻った後は、XAudio2 はブロックもコールバックも使わない。
        unsafe { self.raw.DestroyVoice() };
    }
}

fn buffer(block: &Block, skip_frames: u32) -> Result<XAUDIO2_BUFFER> {
    let length = block.frames.saturating_sub(skip_frames);
    if length == 0 {
        return Err(Error::new(E_INVALIDARG, "nothing to play"));
    }
    // 32 ビットのポインターに入らない番号（50 ミリ秒ずつで約 6.8 年分）は、別の番号に化けるので断る。
    let context = usize::try_from(block.seq)
        .map_err(|_| Error::new(E_INVALIDARG, "block number does not fit in a pointer"))?;
    Ok(XAUDIO2_BUFFER {
        Flags: if block.last {
            XAUDIO2_END_OF_STREAM as u32
        } else {
            0
        },
        AudioBytes: size_of_val(&*block.pcm) as u32,
        pAudioData: block.pcm.as_ptr().cast(),
        PlayBegin: skip_frames,
        PlayLength: length,
        pContext: without_provenance_mut(context),
        ..Default::default()
    })
}
