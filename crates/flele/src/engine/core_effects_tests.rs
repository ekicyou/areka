use log_capture_kit::capture;
use tracing::Level;

use super::silent_tests::{lines, long, set_device, silenced};
use super::*;
use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::Loudness;
use crate::effects::{Effects, Muffle, Placement};
use crate::engine::core_test_support::*;
use crate::engine::{Command, EffectChange, ReplySender};
use crate::output::VoiceSpec;
use crate::output::silent::{DEVICE_INVALIDATED, Op, Operation};
use crate::types::{Error, PlayRequest, SeekTo, SoundId};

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
        ..PlayRequest::new("a.wav", Bus::Effect)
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
                if paused {
                    let matrix = PLACED.to_vec();
                    ops.insert(0, Op::SetVoiceMatrix { voice, matrix });
                } else {
                    // 鳴っている音の行列は、移りの 1 回目。
                    let matrix = matrices(&mut rig, seen, 0).remove(0).1;
                    ops.insert(1, Op::SetVoiceMatrix { voice, matrix });
                }
            }
            assert_eq!(rig.ops()[seen..], ops, "{index}, paused {paused}");
            rig.run_until(rig.now + 50 * MS);
        }

        let seen = rig.ops().len();
        assert_eq!(rig.set_effect(id, EffectChange::Placement(None)), Ok(()));
        expected.distance = 0.0;
        let effects = Op::SetVoiceEffects {
            voice,
            effects: expected,
        };
        assert!(rig.ops()[seen..].contains(&effects), "paused {paused}");
        let until = (rig.now - T0) / MS + 50;
        let written = matrices(&mut rig, seen, until);
        assert_eq!(written.len(), if paused { 1 } else { 3 });
        assert_eq!(written.last().unwrap().1, [1.0, 1.0], "paused {paused}");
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

/// 締め切りのたびに起こしながら `until` ミリ秒まで進め、書かれた行列を時刻（ミリ秒）と返す。
/// `seen` 番より前の操作は入れない。
#[track_caller]
fn matrices(rig: &mut Rig, mut seen: usize, until: i64) -> Vec<(i64, Vec<f32>)> {
    let mut written = Vec::new();
    loop {
        let ops = rig.ops();
        assert_committed(&ops);
        written.extend(ops[seen..].iter().filter_map(|op| match op {
            Op::SetVoiceMatrix { matrix, .. } => Some(((rig.now - T0) / MS, matrix.clone())),
            _ => None,
        }));
        seen = ops.len();
        if rig.now >= at(until) {
            return written;
        }
        let next = rig.core.next_deadline().unwrap_or(i64::MAX);
        rig.jump_to(next.clamp(rig.now, at(until)));
    }
}

/// `written` が、`from` から `to` へ `times` の 3 回で直線に移る行列か。
#[track_caller]
fn assert_blend(written: &[(i64, Vec<f32>)], times: [i64; 3], from: [f32; 2], to: [f32; 2]) {
    let seen: Vec<_> = written.iter().map(|(time, _)| *time).collect();
    assert_eq!(seen, times);
    for (step, (_, matrix)) in (1..).zip(written) {
        for ((value, from), to) in matrix.iter().zip(from).zip(to) {
            let expected = from + (to - from) * step as f32 / 3.0;
            assert!((value - expected).abs() < 1e-6, "{written:?}");
        }
    }
    assert_eq!(written[2].1, to);
}

const CENTER: [f32; 2] = [1.0, 1.0];
/// `PLACEMENT` へ移る 1 回目に書く行列。
const FIRST: [f32; 2] = [0.75, 5.0 / 6.0];
const LEFT: Placement = Placement {
    side: -100.0,
    distance: 1.0,
};

/// 105 ミリ秒まで鳴らした、加工の無い音。
fn sounding() -> (Rig, SoundId) {
    let mut rig = Rig::new();
    let id = rig.play(request(Effects::default()), long());
    rig.run_until(at(105));
    assert!(!rig.core.ticking);
    (rig, id)
}

#[track_caller]
fn place(rig: &mut Rig, id: SoundId, placement: Option<Placement>) {
    assert_eq!(
        rig.set_effect(id, EffectChange::Placement(placement)),
        Ok(())
    );
}

#[test]
fn a_placement_moves_in_three_quanta_and_the_ticks_stop() {
    let (mut rig, id) = sounding();
    let seen = rig.ops().len();
    // 正面の距離 1 は、定位なしと同じ行列になる。
    let front = Placement {
        side: 0.0,
        distance: 1.0,
    };
    place(&mut rig, id, Some(front));
    assert!(!rig.core.ticking);
    place(&mut rig, id, Some(PLACEMENT));
    // 同じ区切りの中で何度書いても、移りは進まない。
    rig.run_until(at(107));
    assert_eq!(rig.set_rate(id, 100.0), Ok(()));
    assert_eq!(matrices(&mut rig, seen, 107).len(), 1);
    let seen = rig.ops().len();
    rig.run_until(at(115));
    assert_eq!(rig.set_rate(id, 100.0), Ok(()));
    assert_eq!(matrices(&mut rig, seen, 115).len(), 1);
    assert!(rig.core.ticking);
    rig.run_until(at(131));
    assert!(!rig.core.ticking);

    // 同じ定位は、何も動かさない。
    let seen = rig.ops().len();
    place(&mut rig, id, Some(PLACEMENT));
    assert!(!rig.core.ticking);
    assert_eq!(matrices(&mut rig, seen, 205), []);

    let seen = rig.ops().len();
    place(&mut rig, id, None);
    let written = matrices(&mut rig, seen, 300);
    assert_blend(&written, [205, 210, 220], PLACED, CENTER);
    assert!(!rig.core.ticking);

    let seen = rig.ops().len();
    place(&mut rig, id, Some(PLACEMENT));
    let written = matrices(&mut rig, seen, 400);
    assert_blend(&written, [300, 310, 320], CENTER, PLACED);
}

#[test]
fn a_new_placement_starts_again_from_the_written_matrix() {
    let (mut rig, id) = sounding();
    place(&mut rig, id, Some(PLACEMENT));
    rig.run_until(at(107));
    let seen = rig.ops().len();
    place(&mut rig, id, Some(LEFT));
    let written = matrices(&mut rig, seen, 200);
    assert_blend(&written, [110, 120, 130], FIRST, [1.0, 0.0]);
    assert!(!rig.core.ticking);
}

#[test]
fn the_same_placement_does_not_restart_a_move() {
    let (mut rig, id) = sounding();
    let seen = rig.ops().len();
    place(&mut rig, id, Some(PLACEMENT));
    let mut written = matrices(&mut rig, seen, 112);
    let seen = rig.ops().len();
    place(&mut rig, id, Some(PLACEMENT));
    written.extend(matrices(&mut rig, seen, 200));
    assert_blend(&written, [105, 110, 120], CENTER, PLACED);
}

#[test]
fn a_balance_change_moves_only_the_destination() {
    let (mut rig, id) = sounding();
    place(&mut rig, id, Some(PLACEMENT));
    rig.run_until(at(107));
    let seen = rig.ops().len();
    assert_eq!(rig.set_balance(id, 50.0), Ok(()));
    let written = matrices(&mut rig, seen, 115);
    let [(110, second)] = &written[..] else {
        panic!("{written:?}")
    };
    assert!((second[0] - 0.4375).abs() < 1e-6, "{second:?}");
    assert!((second[1] - 2.0 / 3.0).abs() < 1e-6, "{second:?}");
    let seen = rig.ops().len();
    let written = matrices(&mut rig, seen, 125);
    assert_eq!(written, [(120, vec![0.125, 0.5])]);

    // 着いた後は、すぐに書く。
    let seen = rig.ops().len();
    assert_eq!(rig.set_balance(id, 0.0), Ok(()));
    let written = matrices(&mut rig, seen, 200);
    assert_eq!(written, [(125, PLACED.to_vec())]);
    assert!(!rig.core.ticking);

    // 次の移りは、バランスで書いた行列から始まる。
    let seen = rig.ops().len();
    place(&mut rig, id, None);
    let written = matrices(&mut rig, seen, 300);
    assert_blend(&written, [200, 210, 220], PLACED, CENTER);
}

#[test]
fn a_paused_sound_ends_at_the_destination() {
    // 絞りの間に移り終える定位と、間に合わない定位。
    for (placed, expected) in [(107, vec![107, 110, 120]), (138, vec![138, 140])] {
        let (mut rig, id) = sounding();
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(placed));
        let seen = rig.ops().len();
        place(&mut rig, id, Some(PLACEMENT));
        let written = matrices(&mut rig, seen, 200);
        let times: Vec<_> = written.iter().map(|(time, _)| *time).collect();
        assert_eq!(times, expected);
        assert_eq!(written.last().unwrap().1, PLACED);
        assert!(!rig.core.ticking);

        let seen = rig.ops().len();
        place(&mut rig, id, Some(LEFT));
        assert_eq!(rig.resume(id), Ok(()));
        let written = matrices(&mut rig, seen, 300);
        assert_eq!(written, [(200, vec![1.0, 0.0])]);
        assert!(!rig.core.ticking);
    }
}

#[test]
fn a_seek_during_a_move_starts_the_new_voice_at_the_destination() {
    let (mut rig, id) = sounding();
    place(&mut rig, id, Some(PLACEMENT));
    let seen = rig.ops().len();
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    assert_eq!(matrices(&mut rig, seen, 300), []);
    let specs = specs(&rig);
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[1].matrix, PLACED);
    assert!(!rig.core.ticking);

    let seen = rig.ops().len();
    place(&mut rig, id, None);
    let written = matrices(&mut rig, seen, 400);
    assert_blend(&written, [300, 310, 320], PLACED, CENTER);
}

#[test]
fn a_rebuild_during_a_move_starts_at_the_destination() {
    let (mut rig, id) = sounding();
    place(&mut rig, id, Some(PLACEMENT));
    set_device(&rig, false);
    rig.lose();
    assert!(rig.core.silent);
    // 新しい voice の大きさが 0 から上がり終わるまで待つ。
    rig.run_until(at(150));
    assert!(!rig.core.ticking);

    // 時計で進む出力の上でも、移りは終わる。
    place(&mut rig, id, Some(LEFT));
    assert!(rig.core.ticking);
    rig.run_until(at(200));
    assert!(rig.core.silent && !rig.core.ticking);

    // 据える直前に始めた移りも、新しい voice へ持ち越さない。
    set_device(&rig, true);
    rig.run_until(at(1_994));
    place(&mut rig, id, Some(PLACEMENT));
    assert!(rig.core.silent && rig.core.ticking);
    rig.run_until(at(2_001));
    assert!(!rig.core.silent);
    assert_eq!(specs(&rig)[0].matrix, PLACED);
    assert_eq!(matrices(&mut rig, 0, 2_300), []);
    assert!(!rig.core.ticking);
}

fn loudness(rig: &mut Rig, id: SoundId) -> Result<Option<Loudness>, Error> {
    let (sender, answer) = std::sync::mpsc::channel();
    let reply = ReplySender(sender);
    rig.send(Msg::Command(Command::Loudness { id, reply }));
    answer.try_recv().unwrap()
}

/// 時刻 `time` に鳴っていないと分かっている答え。
fn silence(time: i64) -> Result<Option<Loudness>, Error> {
    Ok(Some(Loudness { value: 0.0, time }))
}

const MEASURED: Loudness = Loudness {
    value: 42.0,
    time: T0,
};

fn metered() -> PlayRequest {
    request(Effects {
        metered: true,
        ..Effects::default()
    })
}

/// 最初のブロックだけを渡す読み手。シークすると、次を渡すまで voice が無い。
fn one_block() -> Audio {
    Audio {
        delivered: 1,
        ..long()
    }
}

/// 出力が、音の voice の測った音量を返すようにする。
fn measure(rig: &Rig, id: SoundId) {
    let voice = voice(rig, id);
    rig.probe().lock().unwrap().loudness.insert(voice, MEASURED);
}

fn seek_to_no_voice(rig: &mut Rig, id: SoundId) {
    drop(rig.seek(id, SeekTo::Frame(0)));
    assert_eq!(rig.core.sounds[&id].voice, None);
}

#[test]
fn a_measured_sound_answers_what_the_output_returns() {
    let mut rig = Rig::new();
    let id = rig.play(metered(), long());
    // 出力にまだ値が無い。
    assert_eq!(loudness(&mut rig, id), Ok(None));
    measure(&rig, id);
    rig.run_until(at(50));
    assert_eq!(loudness(&mut rig, id), Ok(Some(MEASURED)));
}

#[test]
fn the_loudness_of_an_unknown_or_ended_sound_is_an_error() {
    let mut rig = Rig::new();
    let ended = rig.play(metered(), long());
    assert_eq!(rig.stop(ended), Ok(()));
    for id in [ended, SoundId(99)] {
        assert_eq!(loudness(&mut rig, id), Err(Error::NoSuchSound));
    }
}

#[test]
fn a_sound_that_was_not_asked_to_be_measured_is_unknown() {
    let mut rig = Rig::new();
    let id = rig.play(request(Effects::default()), long());
    measure(&rig, id);
    assert_eq!(loudness(&mut rig, id), Ok(None));
    assert_eq!(rig.pause(id), Ok(()));
    assert_eq!(loudness(&mut rig, id), Ok(None));
    // 後から頼めば答える。
    assert_eq!(rig.set_effect(id, EffectChange::Metered(true)), Ok(()));
    assert_eq!(loudness(&mut rig, id), silence(rig.now));
}

#[test]
fn a_paused_sound_answers_zero_at_the_current_time() {
    let mut rig = Rig::new();
    let id = rig.play(metered(), long());
    measure(&rig, id);
    rig.run_until(at(50));
    assert_eq!(rig.pause(id), Ok(()));
    // voice をまだ絞っている。
    assert!(rig.core.sounds[&id].playing().is_some());
    assert_eq!(loudness(&mut rig, id), silence(at(50)));
    // 出力を止めた後も、デバイスは在る。
    rig.run_until(at(6_000));
    assert!(rig.core.suspended);
    assert_eq!(loudness(&mut rig, id), silence(at(6_000)));
}

#[test]
fn a_seek_without_a_voice_answers_zero_at_the_current_time() {
    for paused in [false, true] {
        let mut rig = Rig::new();
        let id = rig.play(metered(), one_block());
        if paused {
            assert_eq!(rig.pause(id), Ok(()));
        }
        rig.run_until(at(50));
        // マスターの加工だけを省いた出力でも、音の加工は在る。
        rig.emit(
            0,
            OutputEvent::EffectOmitted {
                effect: EffectKind::Master,
                code: DEVICE_INVALIDATED.0,
                kept: false,
            },
        );
        seek_to_no_voice(&mut rig, id);
        assert_eq!(loudness(&mut rig, id), silence(at(50)));
    }
}

#[test]
fn a_loading_sound_is_unknown() {
    for paused in [false, true] {
        let mut rig = Rig::new();
        let audio = Audio {
            delivered: 0,
            ..long()
        };
        let id = rig.play(
            PlayRequest {
                paused,
                ..metered()
            },
            audio,
        );
        assert_eq!(loudness(&mut rig, id), Ok(None));
    }
}

#[test]
fn without_a_device_the_loudness_is_unknown() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().fails = true;
    let id = rig.play(metered(), one_block());
    assert!(rig.core.silent);
    assert_eq!(rig.pause(id), Ok(()));
    // デバイスが在れば 0 になる所でも、分からない。
    seek_to_no_voice(&mut rig, id);
    assert_eq!(loudness(&mut rig, id), Ok(None));
}

#[test]
fn a_lost_device_is_unknown_before_the_output_is_replaced() {
    let mut rig = Rig::new();
    let id = rig.play(metered(), long());
    measure(&rig, id);
    let lost = Msg::Output {
        from: rig.core.output_serial,
        event: OutputEvent::Lost {
            code: DEVICE_INVALIDATED.0,
        },
    };
    rig.core.handle(lost, rig.now);
    // 同じ処理の区切りの中で、次の命令が来る。
    assert!(!rig.core.silent);
    assert_eq!(rig.core.loudness(id), Ok(None));
}

#[test]
fn a_sound_whose_effect_was_omitted_is_unknown() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().fault = Some(Operation::SoundEffect);
    let id = rig.play(metered(), one_block());
    rig.run_until(at(50));
    assert_eq!(loudness(&mut rig, id), Ok(None));
    assert_eq!(rig.pause(id), Ok(()));
    assert_eq!(loudness(&mut rig, id), Ok(None));
    seek_to_no_voice(&mut rig, id);
    assert_eq!(loudness(&mut rig, id), Ok(None));

    // 出力を組み立て直したら、もう 1 度試すので、前の出力の省略は持ち越さない。
    rig.outputs.lock().unwrap().fault = None;
    rig.lose();
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(3_000));
    assert!(!rig.core.silent);
    seek_to_no_voice(&mut rig, id);
    assert_eq!(loudness(&mut rig, id), silence(at(3_000)));
}

fn set_limiter(rig: &mut Rig, on: bool) {
    rig.send(Msg::Command(Command::SetLimiter(on)));
}

fn limiter(rig: &Rig) -> bool {
    rig.core.snapshot().limiter
}

#[test]
fn the_limiter_is_switched_at_once_even_when_nothing_plays() {
    let mut rig = Rig::new();
    assert!(!limiter(&rig));
    rig.prepare_output();
    // 出力は切った状態で始まるので、書かなくてよい。
    assert_eq!(rig.ops(), []);
    for paused_output in [false, true] {
        if paused_output {
            rig.run_until(at(6_000));
            assert!(rig.core.suspended);
        }
        for on in [true, false] {
            let seen = rig.ops().len();
            set_limiter(&mut rig, on);
            assert_eq!(rig.ops()[seen..], [Op::SetLimiter(on), Op::Commit]);
            assert_eq!(limiter(&rig), on);
        }
    }
    rig.play(request(Effects::default()), long());
    let seen = rig.ops().len();
    set_limiter(&mut rig, true);
    assert_eq!(rig.ops()[seen..], [Op::SetLimiter(true), Op::Commit]);
}

/// 今の出力の、最初の voice を始めるまでに効いたリミッターの切り替え。
fn switches_before_the_first_start(rig: &Rig) -> Vec<Op> {
    let ops = rig.ops();
    assert_committed(&ops);
    let start = ops.iter().position(|op| matches!(op, Op::Start(_)));
    let before = ops[..start.unwrap()].iter();
    let switches = before.filter(|op| matches!(op, Op::SetLimiter(_)));
    switches.cloned().collect()
}

#[test]
fn an_output_starts_with_the_limiter_as_it_was_last_set() {
    let mut rig = Rig::new();
    set_limiter(&mut rig, true);
    assert!(limiter(&rig));
    rig.play(request(Effects::default()), long());
    assert_eq!(
        switches_before_the_first_start(&rig),
        [Op::SetLimiter(true)]
    );

    // 失っている間に変えた値も、次の出力に効く。
    for (index, on) in [true, false, true].into_iter().enumerate() {
        rig.run_until(rig.now + 3_000 * MS);
        set_device(&rig, false);
        rig.lose();
        assert!(rig.core.silent);
        set_limiter(&mut rig, on);
        assert_eq!(limiter(&rig), on);
        set_device(&rig, true);
        rig.run_until(rig.now + 3_000 * MS);
        assert!(!rig.core.silent);
        assert_eq!(rig.outputs.lock().unwrap().attached.len(), index + 2);
        let expected: &[Op] = if on { &[Op::SetLimiter(true)] } else { &[] };
        assert_eq!(switches_before_the_first_start(&rig), expected);
        assert_eq!(limiter(&rig), on);
    }
}

#[test]
fn an_output_prepared_without_a_sound_also_gets_the_limiter() {
    let mut rig = Rig::new();
    set_limiter(&mut rig, true);
    rig.prepare_output();
    assert_eq!(rig.ops(), [Op::SetLimiter(true), Op::Commit]);
}
