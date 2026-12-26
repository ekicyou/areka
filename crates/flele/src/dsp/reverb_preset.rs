//! XAudio2 のリバーブに渡す値の構造体。

use windows_core::BOOL;

/// `xaudio2fx.h` の同じ名前の構造体（1 バイト詰め）。
#[expect(non_snake_case, reason = "SDK の名前のまま")]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "リバーブを組み立てるまで使い手が無い")
)]
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub(crate) struct XAUDIO2FX_REVERB_PARAMETERS {
    pub WetDryMix: f32,
    pub ReflectionsDelay: u32,
    pub ReverbDelay: u8,
    pub RearDelay: u8,
    pub SideDelay: u8,
    pub PositionLeft: u8,
    pub PositionRight: u8,
    pub PositionMatrixLeft: u8,
    pub PositionMatrixRight: u8,
    pub EarlyDiffusion: u8,
    pub LateDiffusion: u8,
    pub LowEQGain: u8,
    pub LowEQCutoff: u8,
    pub HighEQGain: u8,
    pub HighEQCutoff: u8,
    pub RoomFilterFreq: f32,
    pub RoomFilterMain: f32,
    pub RoomFilterHF: f32,
    pub ReflectionsGain: f32,
    pub ReverbGain: f32,
    pub DecayTime: f32,
    pub Density: f32,
    pub RoomSize: f32,
    pub DisableLateField: BOOL,
}

#[cfg(test)]
#[path = "reverb_preset_tests.rs"]
mod tests;
