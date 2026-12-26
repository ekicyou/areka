use std::mem::{offset_of, size_of};

use super::{XAUDIO2FX_REVERB_PARAMETERS as Reverb, native};
use crate::effects::ReverbPreset as P;

#[test]
fn reverb_parameters_match_the_sdk_layout() {
    assert_eq!(size_of::<Reverb>(), 57);
    let offsets = [
        offset_of!(Reverb, WetDryMix),
        offset_of!(Reverb, ReflectionsDelay),
        offset_of!(Reverb, ReverbDelay),
        offset_of!(Reverb, RearDelay),
        offset_of!(Reverb, SideDelay),
        offset_of!(Reverb, PositionLeft),
        offset_of!(Reverb, PositionRight),
        offset_of!(Reverb, PositionMatrixLeft),
        offset_of!(Reverb, PositionMatrixRight),
        offset_of!(Reverb, EarlyDiffusion),
        offset_of!(Reverb, LateDiffusion),
        offset_of!(Reverb, LowEQGain),
        offset_of!(Reverb, LowEQCutoff),
        offset_of!(Reverb, HighEQGain),
        offset_of!(Reverb, HighEQCutoff),
        offset_of!(Reverb, RoomFilterFreq),
        offset_of!(Reverb, RoomFilterMain),
        offset_of!(Reverb, RoomFilterHF),
        offset_of!(Reverb, ReflectionsGain),
        offset_of!(Reverb, ReverbGain),
        offset_of!(Reverb, DecayTime),
        offset_of!(Reverb, Density),
        offset_of!(Reverb, RoomSize),
        offset_of!(Reverb, DisableLateField),
    ];
    assert_eq!(
        offsets,
        [
            0, 4, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 25, 29, 33, 37, 41, 45, 49,
            53
        ]
    );
}

pub(crate) const PRESETS: [P; 29] = [
    P::Generic,
    P::PaddedCell,
    P::Room,
    P::Bathroom,
    P::LivingRoom,
    P::StoneRoom,
    P::Auditorium,
    P::ConcertHall,
    P::Cave,
    P::Arena,
    P::Hangar,
    P::CarpetedHallway,
    P::Hallway,
    P::StoneCorridor,
    P::Alley,
    P::Forest,
    P::City,
    P::Mountains,
    P::Quarry,
    P::Plain,
    P::ParkingLot,
    P::SewerPipe,
    P::Underwater,
    P::SmallRoom,
    P::MediumRoom,
    P::LargeRoom,
    P::MediumHall,
    P::LargeHall,
    P::Plate,
];

// MSVC でビルドした C++ の小さなプログラムで、`xaudio2fx.h` の `ReverbConvertI3DL2ToNative`
// （`sevenDotOneReverb` は FALSE）を 29 のプリセットに掛け、全部の欄を印字した値。並びは `PRESETS`。
#[rustfmt::skip]
const EXPECTED: [[f32; 24]; 29] = [
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -1.0, -26.02, 2.0, 1.49, 100.0, 100.0, 0.0],
    [100.0, 1.0, 2.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 5.0, 6.0, 5000.0, -10.0, -60.0, -12.04, 2.07, 0.17, 100.0, 100.0, 0.0],
    [100.0, 2.0, 3.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -4.54, -16.46, 0.53, 0.4, 100.0, 100.0, 0.0],
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 7.0, 6.0, 5000.0, -10.0, -12.0, -3.7, 10.3, 1.49, 60.0, 100.0, 0.0],
    [100.0, 3.0, 4.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 5.0, 6.0, 5000.0, -10.0, -60.0, -13.76, -11.04, 0.5, 100.0, 100.0, 0.0],
    [100.0, 12.0, 17.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -3.0, -7.11, 0.83, 2.31, 100.0, 100.0, 0.0],
    [100.0, 20.0, 30.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -4.76, -7.89, -2.89, 4.32, 100.0, 100.0, 0.0],
    [100.0, 20.0, 29.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -5.0, -12.3, -0.02, 3.92, 100.0, 100.0, 0.0],
    [100.0, 15.0, 22.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, 0.0, -6.02, -3.02, 3.783, 100.0, 100.0, 0.0],
    [100.0, 20.0, 30.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 7.0, 6.0, 5000.0, -10.0, -6.98, -11.66, 0.16, 7.24, 100.0, 100.0, 0.0],
    [100.0, 20.0, 30.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 6.0, 6.0, 5000.0, -10.0, -10.0, -6.02, 1.98, 10.05, 100.0, 100.0, 0.0],
    [100.0, 2.0, 30.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 5.0, 6.0, 5000.0, -10.0, -40.0, -18.31, -16.3, 0.3, 100.0, 100.0, 0.0],
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -3.0, -12.19, 4.41, 1.49, 100.0, 100.0, 0.0],
    [100.0, 13.0, 20.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -2.37, -12.14, 3.95, 2.7, 100.0, 100.0, 0.0],
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -2.7, -12.04, -0.04, 1.49, 100.0, 100.0, 0.0],
    [100.0, 162.0, 84.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 11.0, 11.0, 8.0, 4.0, 7.0, 6.0, 5000.0, -10.0, -33.0, -25.6, -6.13, 1.49, 100.0, 100.0, 0.0],
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 7.0, 7.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -8.0, -22.73, -22.17, 1.49, 100.0, 100.0, 0.0],
    [100.0, 299.0, 84.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 4.0, 4.0, 8.0, 4.0, 6.0, 6.0, 5000.0, -10.0, -25.0, -27.8, -20.14, 1.49, 100.0, 100.0, 0.0],
    [100.0, 61.0, 25.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -10.0, -100.0, 5.0, 1.49, 100.0, 100.0, 0.0],
    [100.0, 179.0, 84.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 3.0, 3.0, 8.0, 4.0, 7.0, 6.0, 5000.0, -10.0, -20.0, -24.66, -25.14, 1.49, 100.0, 100.0, 0.0],
    [100.0, 8.0, 12.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, 0.0, -13.63, -11.53, 2.475, 100.0, 100.0, 0.0],
    [100.0, 14.0, 21.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 12.0, 12.0, 8.0, 4.0, 5.0, 6.0, 5000.0, -10.0, -10.0, 4.29, 6.48, 2.81, 60.0, 100.0, 0.0],
    [100.0, 7.0, 11.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 5.0, 6.0, 5000.0, -10.0, -40.0, -4.49, 17.0, 1.49, 100.0, 100.0, 0.0],
    [100.0, 5.0, 10.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -6.0, -4.0, 5.0, 1.1, 100.0, 100.0, 0.0],
    [100.0, 10.0, 20.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -6.0, -10.0, -2.0, 1.3, 100.0, 100.0, 0.0],
    [100.0, 20.0, 40.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -6.0, -16.0, -10.0, 1.5, 100.0, 100.0, 0.0],
    [100.0, 15.0, 30.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -6.0, -13.0, -8.0, 1.8, 100.0, 100.0, 0.0],
    [100.0, 30.0, 60.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -6.0, -20.0, -14.0, 1.8, 100.0, 100.0, 0.0],
    [100.0, 2.0, 10.0, 5.0, 5.0, 6.0, 6.0, 27.0, 27.0, 15.0, 15.0, 8.0, 4.0, 8.0, 6.0, 5000.0, -10.0, -2.0, 0.0, 0.0, 1.3, 75.0, 100.0, 0.0],
];

fn fields(p: Reverb) -> [f32; 24] {
    [
        p.WetDryMix,
        p.ReflectionsDelay as f32,
        f32::from(p.ReverbDelay),
        f32::from(p.RearDelay),
        f32::from(p.SideDelay),
        f32::from(p.PositionLeft),
        f32::from(p.PositionRight),
        f32::from(p.PositionMatrixLeft),
        f32::from(p.PositionMatrixRight),
        f32::from(p.EarlyDiffusion),
        f32::from(p.LateDiffusion),
        f32::from(p.LowEQGain),
        f32::from(p.LowEQCutoff),
        f32::from(p.HighEQGain),
        f32::from(p.HighEQCutoff),
        p.RoomFilterFreq,
        p.RoomFilterMain,
        p.RoomFilterHF,
        p.ReflectionsGain,
        p.ReverbGain,
        p.DecayTime,
        p.Density,
        p.RoomSize,
        p.DisableLateField.0 as f32,
    ]
}

#[test]
fn every_preset_converts_like_the_sdk_header() {
    for (preset, expected) in PRESETS.into_iter().zip(EXPECTED) {
        assert_eq!(fields(native(preset).0), expected, "{preset:?}");
    }
}

#[test]
fn the_tail_is_the_decay_time_plus_both_delays() {
    for (preset, row) in PRESETS.into_iter().zip(EXPECTED) {
        let seconds = f64::from(row[20]) + f64::from(row[1] + row[2]) / 1000.0;
        let tail = native(preset).1;
        assert!(
            (tail as f64 - seconds * 10_000_000.0).abs() <= 1.0,
            "{preset:?}: {tail}"
        );
    }
    let longest = PRESETS.into_iter().max_by_key(|&p| native(p).1);
    assert_eq!(longest, Some(P::Hangar));
    assert_eq!(native(P::Hangar).1, 101_000_002);
}
