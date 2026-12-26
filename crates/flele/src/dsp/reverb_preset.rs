// FAudio - XAudio Reimplementation for FNA
//
// Copyright (c) 2011-2024 Ethan Lee, Luigi Auriemma, and the MonoGame Team
//
// This software is provided 'as-is', without any express or implied warranty.
// In no event will the authors be held liable for any damages arising from
// the use of this software.
//
// Permission is granted to anyone to use this software for any purpose,
// including commercial applications, and to alter it and redistribute it
// freely, subject to the following restrictions:
//
// 1. The origin of this software must not be misrepresented; you must not
// claim that you wrote the original software. If you use this software in a
// product, an acknowledgment in the product documentation would be
// appreciated but is not required.
//
// 2. Altered source versions must be plainly marked as such, and must not be
// misrepresented as being the original software.
//
// 3. This notice may not be removed or altered from any source distribution.
//
// Ethan "flibitijibibo" Lee <flibitijibibo@flibitijibibo.com>
//
// The preset values and the I3DL2 conversion below are taken from FAudio
// (include/FAudioFX.h and ReverbConvertI3DL2ToNative9 in src/FAudioFX_reverb.c),
// rewritten in Rust and changed. This is not the original FAudio software.

//! XAudio2 のリバーブに渡す値の構造体と、I3DL2 のプリセットからの換算。

use windows_core::BOOL;

use crate::effects::ReverbPreset;

/// `xaudio2fx.h` の同じ名前の構造体（1 バイト詰め）。
#[expect(non_snake_case, reason = "SDK の名前のまま")]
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

/// プリセットをリバーブに渡す値に換算し、残響の長さ（100 ns 単位）と組にして返す。
///
/// 効きはいつも響きだけ（`WetDryMix` 100）。元の音との割合は呼び手が音量で作る。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "リバーブを組み立てるまで使い手が無い")
)]
pub(crate) fn native(preset: ReverbPreset) -> (XAUDIO2FX_REVERB_PARAMETERS, i64) {
    let [
        room,
        room_hf,
        decay_time,
        decay_hf_ratio,
        reflections,
        reflections_delay,
        reverb,
        reverb_delay,
        diffusion,
        density,
        hf_reference,
    ] = i3dl2(preset);

    // 倍精度の対数でないと、比が 0.1 の段がヘッダーの計算と 1 つずれる
    let step = (4.0 * f64::from(decay_hf_ratio).log10()).abs() as u8;
    let gain = 8 - step.min(8);
    let (low_eq_gain, high_eq_gain, decay_time) = if decay_hf_ratio >= 1.0 {
        (gain, 8, decay_time * decay_hf_ratio)
    } else {
        (8, gain, decay_time)
    };
    let reflections_delay = (reflections_delay * 1000.0).clamp(1.0, 299.0) as u32;
    let reverb_delay = (reverb_delay * 1000.0).min(84.0) as u8;
    let diffusion = (15.0 * diffusion / 100.0) as u8;

    let parameters = XAUDIO2FX_REVERB_PARAMETERS {
        WetDryMix: 100.0,
        ReflectionsDelay: reflections_delay,
        ReverbDelay: reverb_delay,
        RearDelay: 5,
        SideDelay: 5,
        PositionLeft: 6,
        PositionRight: 6,
        PositionMatrixLeft: 27,
        PositionMatrixRight: 27,
        EarlyDiffusion: diffusion,
        LateDiffusion: diffusion,
        LowEQGain: low_eq_gain,
        LowEQCutoff: 4,
        HighEQGain: high_eq_gain,
        HighEQCutoff: 6,
        RoomFilterFreq: hf_reference,
        RoomFilterMain: room / 100.0,
        RoomFilterHF: room_hf / 100.0,
        ReflectionsGain: reflections / 100.0,
        ReverbGain: reverb / 100.0,
        DecayTime: decay_time,
        Density: density,
        RoomSize: 100.0,
        DisableLateField: BOOL(0),
    };
    let delays = i64::from(reflections_delay) + i64::from(reverb_delay);
    let tail = (f64::from(decay_time) * 10_000_000.0).round() as i64 + delays * 10_000;
    (parameters, tail)
}

/// I3DL2 の値。順に Room・RoomHF・DecayTime・DecayHFRatio・Reflections・ReflectionsDelay・
/// Reverb・ReverbDelay・Diffusion・Density・HFReference。
#[rustfmt::skip]
fn i3dl2(preset: ReverbPreset) -> [f32; 11] {
    use ReverbPreset as P;
    match preset {
        P::Generic => [-1000.0, -100.0, 1.49, 0.83, -2602.0, 0.007, 200.0, 0.011, 100.0, 100.0, 5000.0],
        P::PaddedCell => [-1000.0, -6000.0, 0.17, 0.10, -1204.0, 0.001, 207.0, 0.002, 100.0, 100.0, 5000.0],
        P::Room => [-1000.0, -454.0, 0.40, 0.83, -1646.0, 0.002, 53.0, 0.003, 100.0, 100.0, 5000.0],
        P::Bathroom => [-1000.0, -1200.0, 1.49, 0.54, -370.0, 0.007, 1030.0, 0.011, 100.0, 60.0, 5000.0],
        P::LivingRoom => [-1000.0, -6000.0, 0.50, 0.10, -1376.0, 0.003, -1104.0, 0.004, 100.0, 100.0, 5000.0],
        P::StoneRoom => [-1000.0, -300.0, 2.31, 0.64, -711.0, 0.012, 83.0, 0.017, 100.0, 100.0, 5000.0],
        P::Auditorium => [-1000.0, -476.0, 4.32, 0.59, -789.0, 0.020, -289.0, 0.030, 100.0, 100.0, 5000.0],
        P::ConcertHall => [-1000.0, -500.0, 3.92, 0.70, -1230.0, 0.020, -2.0, 0.029, 100.0, 100.0, 5000.0],
        P::Cave => [-1000.0, 0.0, 2.91, 1.30, -602.0, 0.015, -302.0, 0.022, 100.0, 100.0, 5000.0],
        P::Arena => [-1000.0, -698.0, 7.24, 0.33, -1166.0, 0.020, 16.0, 0.030, 100.0, 100.0, 5000.0],
        P::Hangar => [-1000.0, -1000.0, 10.05, 0.23, -602.0, 0.020, 198.0, 0.030, 100.0, 100.0, 5000.0],
        P::CarpetedHallway => [-1000.0, -4000.0, 0.30, 0.10, -1831.0, 0.002, -1630.0, 0.030, 100.0, 100.0, 5000.0],
        P::Hallway => [-1000.0, -300.0, 1.49, 0.59, -1219.0, 0.007, 441.0, 0.011, 100.0, 100.0, 5000.0],
        P::StoneCorridor => [-1000.0, -237.0, 2.70, 0.79, -1214.0, 0.013, 395.0, 0.020, 100.0, 100.0, 5000.0],
        P::Alley => [-1000.0, -270.0, 1.49, 0.86, -1204.0, 0.007, -4.0, 0.011, 100.0, 100.0, 5000.0],
        P::Forest => [-1000.0, -3300.0, 1.49, 0.54, -2560.0, 0.162, -613.0, 0.088, 79.0, 100.0, 5000.0],
        P::City => [-1000.0, -800.0, 1.49, 0.67, -2273.0, 0.007, -2217.0, 0.011, 50.0, 100.0, 5000.0],
        P::Mountains => [-1000.0, -2500.0, 1.49, 0.21, -2780.0, 0.300, -2014.0, 0.100, 27.0, 100.0, 5000.0],
        P::Quarry => [-1000.0, -1000.0, 1.49, 0.83, -10000.0, 0.061, 500.0, 0.025, 100.0, 100.0, 5000.0],
        P::Plain => [-1000.0, -2000.0, 1.49, 0.50, -2466.0, 0.179, -2514.0, 0.100, 21.0, 100.0, 5000.0],
        P::ParkingLot => [-1000.0, 0.0, 1.65, 1.50, -1363.0, 0.008, -1153.0, 0.012, 100.0, 100.0, 5000.0],
        P::SewerPipe => [-1000.0, -1000.0, 2.81, 0.14, 429.0, 0.014, 648.0, 0.021, 80.0, 60.0, 5000.0],
        P::Underwater => [-1000.0, -4000.0, 1.49, 0.10, -449.0, 0.007, 1700.0, 0.011, 100.0, 100.0, 5000.0],
        P::SmallRoom => [-1000.0, -600.0, 1.10, 0.83, -400.0, 0.005, 500.0, 0.010, 100.0, 100.0, 5000.0],
        P::MediumRoom => [-1000.0, -600.0, 1.30, 0.83, -1000.0, 0.010, -200.0, 0.020, 100.0, 100.0, 5000.0],
        P::LargeRoom => [-1000.0, -600.0, 1.50, 0.83, -1600.0, 0.020, -1000.0, 0.040, 100.0, 100.0, 5000.0],
        P::MediumHall => [-1000.0, -600.0, 1.80, 0.70, -1300.0, 0.015, -800.0, 0.030, 100.0, 100.0, 5000.0],
        P::LargeHall => [-1000.0, -600.0, 1.80, 0.70, -2000.0, 0.030, -1400.0, 0.060, 100.0, 100.0, 5000.0],
        P::Plate => [-1000.0, -200.0, 1.30, 0.90, 0.0, 0.002, 0.0, 0.010, 100.0, 75.0, 5000.0],
    }
}

#[cfg(test)]
#[path = "reverb_preset_tests.rs"]
mod tests;
