use std::mem::{offset_of, size_of};

use super::XAUDIO2FX_REVERB_PARAMETERS as Reverb;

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
