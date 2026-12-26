//! 中継とリバーブのサブミックスの組み立て・差し替え・取り外し。

#[cfg(test)]
#[path = "reverb_tests.rs"]
mod tests;

use std::mem::ManuallyDrop;

use windows_core::{HRESULT, IUnknown, Result};

use super::effect::insert;
use super::{MixVoice, submix};
use crate::bindings::{
    E_POINTER, IXAudio2, IXAudio2SubmixVoice, IXAudio2Voice, XAUDIO2_COMMIT_NOW,
    XAUDIO2_SEND_DESCRIPTOR, XAUDIO2_VOICE_DETAILS, XAUDIO2_VOICE_SENDS,
};
use crate::dsp::reverb_preset::{XAUDIO2FX_REVERB_PARAMETERS, native};
use crate::dynlib::Library;
use crate::effects::ReverbPreset;

/// 中継とリバーブのチャンネル数。
const CHANNELS: u32 = 2;
/// OS のリバーブが受ける、いちばん高い周波数。
const REVERB_RATE: u32 = 48_000;

type CreateAudioReverb = unsafe extern "system" fn(*mut Option<IUnknown>) -> HRESULT;

/// 系統からマスターへ、響きを通って戻る道。手放すと、送り元から順に壊す。
///
/// 送り先は同じ周波数でそろえる決まりなので、周波数の違うリバーブへは、系統から直に送れない。
pub(super) struct ReverbPath {
    relay: MixVoice<IXAudio2SubmixVoice>,
    reverb: MixVoice<IXAudio2SubmixVoice>,
}

impl ReverbPath {
    /// 響きの大きさが 0 の道を作り、`bus` をつなぐ。`bus` からマスターへの行列は既定値に戻る。
    ///
    /// 失敗したら、作りかけた物を壊し、`bus` の送り先をマスターだけにして返す。
    ///
    /// # Safety
    ///
    /// `bus` と `master` は `engine` が作り、まだ壊していないこと。`library` は `engine` を作った DLL で、
    /// 戻り値より後に手放すこと。
    pub(super) unsafe fn attach(
        engine: &IXAudio2,
        library: &Library,
        bus: &MixVoice<IXAudio2SubmixVoice>,
        master: &IXAudio2Voice,
        preset: ReverbPreset,
    ) -> Result<Self> {
        let mut details = XAUDIO2_VOICE_DETAILS::default();
        // SAFETY: `bus` が有効なことは呼び手が守る。`details` は書き込める。
        unsafe { bus.0.GetVoiceDetails(&mut details) };
        let channels = details.InputChannels;

        let reverb = submix(engine, CHANNELS, REVERB_RATE, 3)?;
        let relay = submix(engine, CHANNELS, details.InputSampleRate, 1)?;
        let path = Self { relay, reverb };
        path.replace(library, preset)?;
        // SAFETY: どの voice も壊す前で、行列の相手は、作ったときか直前に決めた送り先。
        unsafe {
            path.set_wet(master, channels, 0.0, XAUDIO2_COMMIT_NOW as u32)?;
            route(&path.relay.0, &[&path.reverb.0])?;
            route(&bus.0, &[master, &path.relay.0])?;
            bus.set_matrix(
                &path.relay.0,
                channels,
                &to_relay(channels),
                XAUDIO2_COMMIT_NOW as u32,
            )
            .inspect_err(|_| {
                if let Err(error) = detach(bus, master) {
                    tracing::debug!(%error, "[output] failed to undo the reverb of a bus");
                }
            })?;
        }
        Ok(path)
    }

    /// 中のリバーブを新しい物に替え、前の残響を捨てる。送り先と響きの大きさは変えない。
    pub(super) fn replace(&self, library: &Library, preset: ReverbPreset) -> Result<()> {
        let unit = create_unit(library)?;
        let (params, _) = native(preset);
        // SAFETY: `reverb` は壊す前の voice で、値は、直前に挿した OS のリバーブが受ける構造体。
        // XAudio2 は `params` を呼び出しの中で写す。
        unsafe {
            insert(&self.reverb.0, unit, CHANNELS)?;
            self.reverb.0.SetEffectParameters(
                0,
                (&raw const params).cast(),
                size_of::<XAUDIO2FX_REVERB_PARAMETERS>() as u32,
                XAUDIO2_COMMIT_NOW as u32,
            )
        }
        .ok()
    }

    /// `channels` は `master` のチャンネル数。
    ///
    /// # Safety
    ///
    /// `master` は、この道を作ったときのマスターで、まだ壊していないこと。
    pub(super) unsafe fn set_wet(
        &self,
        master: &IXAudio2Voice,
        channels: u32,
        wet: f32,
        operation_set: u32,
    ) -> Result<()> {
        // SAFETY: `master` が有効な送り先であることは呼び手が守る。
        unsafe {
            self.reverb
                .set_matrix(master, CHANNELS, &to_master(channels, wet), operation_set)
        }
    }
}

/// `bus` の送り先をマスターだけに戻す。そこへの行列も既定値に戻る。
///
/// # Safety
///
/// `bus` と `master` は、まだ壊していないこと。
pub(super) unsafe fn detach(
    bus: &MixVoice<IXAudio2SubmixVoice>,
    master: &IXAudio2Voice,
) -> Result<()> {
    // SAFETY: 呼び手が守る。
    unsafe { route(&bus.0, &[master]) }
}

fn create_unit(library: &Library) -> Result<IUnknown> {
    // SAFETY: 型は SDK の `xaudio2fx.h` の宣言と同じ。呼ぶのは `library` が生きているこの関数の中だけ。
    let create: CreateAudioReverb = unsafe { library.get(c"CreateAudioReverb") }?;
    let mut unit = None;
    // SAFETY: `unit` は書き込める。
    unsafe { create(&mut unit) }.ok()?;
    unit.ok_or_else(|| E_POINTER.into())
}

/// `voice` の送り先を `targets` に替える。送り先への行列は既定値に戻る。
///
/// # Safety
///
/// どの voice も同じ `IXAudio2` が作り、まだ壊していないこと。
unsafe fn route(voice: &IXAudio2Voice, targets: &[&IXAudio2Voice]) -> Result<()> {
    let mut sends: Vec<_> = targets
        .iter()
        .map(|&target| XAUDIO2_SEND_DESCRIPTOR {
            Flags: 0,
            pOutputVoice: ManuallyDrop::new(Some(target.clone())),
        })
        .collect();
    let sends = XAUDIO2_VOICE_SENDS {
        SendCount: sends.len() as u32,
        pSends: sends.as_mut_ptr(),
    };
    // SAFETY: voice が有効なことは呼び手が守る。`sends` は呼び出しの間だけ読まれる。
    unsafe { voice.SetOutputVoices(Some(&sends)) }.ok()
}

/// 系統の前左と前右を中継へ渡す行列。並びは `VoiceSpec::matrix` と同じ。
fn to_relay(channels: u32) -> Vec<f32> {
    let channels = channels as usize;
    let mut matrix = vec![0.0; channels * 2];
    matrix[0] = 1.0;
    // 1 チャンネルなら、右にも同じ音を渡す。
    matrix[channels + usize::from(channels > 1)] = 1.0;
    matrix
}

/// 響きを `wet` 倍して、マスターの前左と前右へ返す行列。並びは `VoiceSpec::matrix` と同じ。
fn to_master(channels: u32, wet: f32) -> Vec<f32> {
    if channels == 1 {
        return vec![wet / 2.0; 2];
    }
    let mut matrix = vec![0.0; channels as usize * 2];
    matrix[0] = wet;
    matrix[3] = wet;
    matrix
}
