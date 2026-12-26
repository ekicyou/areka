use log_capture_kit::capture;
use tracing::Level;

use super::silent_tests::{lines, long, set_device, silenced};
use super::*;
use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::{Effects, Muffle, Placement};
use crate::engine::EffectChange;
use crate::engine::core_test_support::*;
use crate::output::VoiceSpec;
use crate::output::silent::Op;
use crate::types::{PlayRequest, SeekTo};

const PLACEMENT: Placement = Placement {
    side: 50.0,
    distance: 2.0,
};
const PHONE: Muffle = Muffle::BandPass {
    low: 300.0,
    high: 3_400.0,
};
/// `PLACEMENT` のモノラルの音を、2 チャンネルへ割り振る行列。
const PLACED: [f32; 2] = [0.25, 0.5];

fn effects() -> Effects {
    Effects {
        placement: Some(PLACEMENT),
        equalizer: vec![1.0, 2.0, 3.0, 4.0, 5.0],
        preamp: -6.0,
        muffle: Some(PHONE),
        metered: true,
    }
}

/// `effects` の音の voice が受ける値。
fn applied() -> VoiceEffects {
    VoiceEffects {
        equalizer: vec![1.0, 2.0, 3.0, 4.0, 5.0],
        preamp: -6.0,
        muffle: Some(PHONE),
        distance: 2.0,
        metered: true,
    }
}

/// `effects` の欄を 1 つずつ変える命令。
fn changes() -> [EffectChange; 5] {
    let effects = effects();
    [
        EffectChange::Placement(effects.placement),
        EffectChange::Equalizer(effects.equalizer),
        EffectChange::Preamp(effects.preamp),
        EffectChange::Muffle(effects.muffle),
        EffectChange::Metered(effects.metered),
    ]
}

fn change_all(rig: &mut Rig, id: SoundId) {
    for change in changes() {
        assert_eq!(rig.set_effect(id, change), Ok(()));
    }
}

fn request(effects: Effects) -> PlayRequest {
    PlayRequest {
        effects,
        ..PlayRequest::new("a.wav", Bus::Voice)
    }
}

/// 今の出力に作った voice の値（古い順）。
fn specs(rig: &Rig) -> Vec<VoiceSpec> {
    let ops = rig.ops().into_iter();
    ops.filter_map(|op| match op {
        Op::CreateVoice { spec, .. } => Some(spec),
        _ => None,
    })
    .collect()
}

#[track_caller]
fn assert_applied(spec: &VoiceSpec) {
    assert_eq!(spec.effects, applied());
    assert_eq!(spec.matrix, PLACED);
}

/// 作った後の voice に、加工か行列を書いた回数。
fn writes(rig: &Rig) -> usize {
    let ops = rig.ops().into_iter();
    ops.filter(|op| matches!(op, Op::SetVoiceEffects { .. } | Op::SetVoiceMatrix { .. }))
        .count()
}

#[test]
fn the_requested_effects_are_in_the_voice_of_that_sound_only() {
    let mut rig = Rig::new();
    rig.play(request(effects()), long());
    // 同じファイルでも、頼まれていない加工は掛けない。
    rig.play(request(Effects::default()), long());
    let [first, next] = &specs(&rig)[..] else {
        panic!("not two voices")
    };
    assert_applied(first);
    assert_eq!(next.effects, VoiceEffects::default());
    assert_eq!(next.matrix, [1.0, 1.0]);
    assert_eq!(writes(&rig), 0);
}

#[test]
fn every_bus_places_its_sounds_alike() {
    let mut rig = Rig::new();
    for bus in [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient] {
        let request = PlayRequest {
            effects: effects(),
            ..PlayRequest::new("a.wav", bus)
        };
        rig.play(request, long());
    }
    let specs = specs(&rig);
    assert_eq!(specs.len(), 4);
    specs.iter().for_each(assert_applied);
}

#[test]
fn a_change_writes_the_new_values_once_and_together() {
    for paused in [false, true] {
        let mut rig = Rig::new();
        let id = rig.play(
            PlayRequest {
                paused,
                ..request(Effects::default())
            },
            long(),
        );
        let voice = voice(&rig, id);
        let mut expected = VoiceEffects::default();
        for (index, change) in changes().into_iter().enumerate() {
            let seen = rig.ops().len();
            assert_eq!(rig.set_effect(id, change), Ok(()));
            let applied = applied();
            match index {
                0 => expected.distance = applied.distance,
                1 => expected.equalizer = applied.equalizer,
                2 => expected.preamp = applied.preamp,
                3 => expected.muffle = applied.muffle,
                _ => expected.metered = applied.metered,
            }
            let mut ops = vec![
                Op::SetVoiceEffects {
                    voice,
                    effects: expected.clone(),
                },
                Op::Commit,
            ];
            if index == 0 {
                let matrix = PLACED.to_vec();
                ops.insert(0, Op::SetVoiceMatrix { voice, matrix });
            }
            assert_eq!(rig.ops()[seen..], ops, "{index}, paused {paused}");
        }

        let seen = rig.ops().len();
        assert_eq!(rig.set_effect(id, EffectChange::Placement(None)), Ok(()));
        expected.distance = 0.0;
        let ops = [
            Op::SetVoiceMatrix {
                voice,
                matrix: vec![1.0, 1.0],
            },
            Op::SetVoiceEffects {
                voice,
                effects: expected,
            },
            Op::Commit,
        ];
        assert_eq!(rig.ops()[seen..], ops, "paused {paused}");
    }
}

#[test]
fn a_balance_change_keeps_the_placement() {
    let mut rig = Rig::new();
    let id = rig.play(request(effects()), long());
    let seen = rig.ops().len();
    assert_eq!(rig.set_balance(id, 50.0), Ok(()));
    let written = Op::SetVoiceMatrix {
        voice: voice(&rig, id),
        matrix: vec![0.125, 0.5],
    };
    assert_eq!(rig.ops()[seen], written);
}

#[test]
fn pausing_resuming_and_looping_leave_the_effects_as_they_are() {
    let mut rig = Rig::new();
    let audio = Audio {
        loops_to: Some(0),
        ..Audio::new(&[50; 2])
    };
    let id = rig.play(request(effects()), audio);
    rig.run_until(at(250));
    assert_eq!(rig.notices().len(), 2);
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(400));
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(800));
    assert!(!rig.notices().is_empty());
    let specs = specs(&rig);
    assert_eq!(specs.len(), 1);
    assert_applied(&specs[0]);
    assert_eq!(writes(&rig), 0);
}

#[test]
fn a_seek_makes_a_voice_with_the_same_effects() {
    for changed in [false, true] {
        let mut rig = Rig::new();
        let first = if changed {
            Effects::default()
        } else {
            effects()
        };
        let id = rig.play(request(first), long());
        rig.run_until(at(100));
        assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
        if changed {
            // 前の voice は絞っている途中で、次の voice はまだ無い。
            change_all(&mut rig, id);
            assert_eq!(writes(&rig), 0);
        }
        rig.run_until(at(200));
        let specs = specs(&rig);
        assert_eq!(specs.len(), 2);
        assert_applied(&specs[1]);
        assert_eq!(writes(&rig), 0);
    }
}

#[test]
fn effects_changed_while_loading_are_used_to_create_the_voice() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 0,
        ..long()
    };
    let id = rig.play(request(Effects::default()), audio);
    change_all(&mut rig, id);
    assert_eq!(rig.ops(), []);
    rig.deliver(id, 1);
    assert_applied(&specs(&rig)[0]);
}

#[test]
fn a_rebuilt_output_gets_the_same_effects_for_its_own_channels() {
    for changed in [false, true] {
        for (channels, matrix) in [
            (1, vec![0.5]),
            (2, PLACED.to_vec()),
            (6, vec![0.25, 0.5, 0.0, 0.0, 0.0, 0.0]),
        ] {
            let mut rig;
            if changed {
                let id;
                (rig, id) = silenced();
                change_all(&mut rig, id);
                let missing = rig.set_effect(SoundId(9), EffectChange::Preamp(1.0));
                assert_eq!(missing, Err(Error::NoSuchSound));
            } else {
                rig = Rig::new();
                rig.play(request(effects()), long());
                rig.run_until(at(130));
                set_device(&rig, false);
                rig.lose();
            }
            assert!(rig.core.silent);
            set_device(&rig, true);
            rig.outputs.lock().unwrap().channels = Some(channels);
            rig.run_until(at(3_000));
            assert!(!rig.core.silent);
            let specs = specs(&rig);
            assert_eq!(specs.len(), 1);
            assert_eq!(specs[0].effects, applied(), "{channels}, {changed}");
            assert_eq!(specs[0].matrix, matrix, "{channels}, {changed}");
        }
    }
}

#[test]
fn a_change_for_an_unknown_or_ended_sound_is_answered_and_logged() {
    let mut rig = Rig::new();
    let ended = rig.play(request(Effects::default()), long());
    assert_eq!(rig.stop(ended), Ok(()));
    for id in [ended, SoundId(9)] {
        for change in changes() {
            let (result, logs) = capture(|| rig.set_effect(id, change));
            assert_eq!(result, Err(Error::NoSuchSound));
            assert_eq!(lines(&logs), []);
            let missing = logs.iter().filter(|log| log.level == Level::DEBUG);
            assert_eq!(missing.count(), 1);
        }
    }
    assert_eq!(writes(&rig), 0);
}
