use super::*;
use crate::engine::core_test_support::*;
use crate::output::silent::Op;
use crate::types::{Ducking, Fade, PlayRequest, SeekTo};

const RELEASE: i64 = 600;

fn play(rig: &mut Rig, bus: Bus, length: u32) -> SoundId {
    rig.play(PlayRequest::new("a.wav", bus), Audio::new(&[length]))
}

/// BGM を鳴らし始めた道具。
fn with_bgm() -> Rig {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm, 10_000);
    rig
}

/// 0 ミリ秒からの BGM と、100 ミリ秒から `length` ミリ秒のボイス。
fn with_voice(length: u32) -> (Rig, SoundId) {
    let mut rig = with_bgm();
    rig.run_until(at(100));
    let voice = play(&mut rig, Bus::Voice, length);
    (rig, voice)
}

fn send(rig: &mut Rig, command: Command) {
    rig.send(Msg::Command(command));
}

/// 系統に書いた大きさの列（百分率）。
fn written(rig: &Rig, of: Bus) -> Vec<f32> {
    let ops = rig.ops();
    assert_committed(&ops);
    ops.iter()
        .filter_map(|op| match op {
            Op::SetBusGain { bus, gain } if *bus == of => Some(gain * 100.0),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn assert_last(rig: &Rig, expected: f32) {
    let last = written(rig, Bus::Bgm).last().copied().unwrap_or(100.0);
    assert!((last - expected).abs() < 1e-3, "{last} != {expected}");
}

/// `ms` ミリ秒に効いている BGM の系統の大きさを確かめる。書いた値は、次の区切りで効く。
#[track_caller]
fn assert_bgm(rig: &mut Rig, expected: &[(i64, f32)]) {
    for &(ms, expected) in expected {
        rig.run_until(at(ms - 10));
        assert_last(rig, expected);
    }
}

#[test]
fn bgm_is_lowered_while_a_voice_plays_and_returns_after_it() {
    let (mut rig, _) = with_voice(1_000);
    assert_bgm(&mut rig, &[(110, 97.0), (200, 70.0), (300, 40.0)]);
    rig.run_until(at(400));
    assert!(!rig.core.ticking, "ticks go on while the level holds");
    let steps = written(&rig, Bus::Bgm);
    assert_eq!(steps.len(), 20, "one step in each quantum");
    assert_bgm(&mut rig, &[(1_100, 40.0), (1_110, 41.0), (1_400, 70.0)]);
    assert_bgm(&mut rig, &[(1_690, 99.0), (1_700, 100.0)]);
    rig.run_until(at(1_800));
    assert!(!rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), Some(at(10_000)));
}

#[test]
fn overlapping_voices_keep_bgm_lowered_until_the_last_one_ends() {
    let (mut rig, _) = with_voice(500);
    rig.run_until(at(400));
    let steps = written(&rig, Bus::Bgm).len();
    play(&mut rig, Bus::Voice, 500);
    rig.run_until(at(890));
    assert_eq!(written(&rig, Bus::Bgm).len(), steps);
    assert_bgm(&mut rig, &[(1_200, 70.0), (1_500, 100.0)]);
}

#[test]
fn a_voice_during_the_return_lowers_from_there_in_the_full_time() {
    let (mut rig, _) = with_voice(500);
    assert_bgm(&mut rig, &[(900, 70.0)]);
    rig.run_until(at(900));
    play(&mut rig, Bus::Voice, 500);
    assert_bgm(&mut rig, &[(1_000, 55.0), (1_100, 40.0), (1_390, 40.0)]);
}

#[test]
fn a_voice_that_ends_while_bgm_is_going_down_returns_from_there() {
    let (mut rig, _) = with_voice(100);
    assert_bgm(&mut rig, &[(200, 70.0), (500, 85.0), (800, 100.0)]);
}

#[test]
fn the_return_counts_from_the_end_even_when_the_wake_up_is_late() {
    for how in 0..3 {
        let (mut rig, voice) = with_voice(if how == 0 { 500 } else { 5_000 });
        rig.run_until(at(400));
        match how {
            0 => {}
            1 => {
                let fade = Fade {
                    target: 0.0,
                    duration: 200 * MS,
                    at: at(400),
                    stop_at_end: true,
                };
                assert_eq!(rig.fade(voice, fade), Ok(()));
            }
            _ => {
                rig.run_until(at(600));
                assert_eq!(rig.stop(voice), Ok(()));
            }
        }
        rig.jump_to(at(890));
        assert_last(&rig, 70.0);
        assert_bgm(&mut rig, &[(1_200, 100.0)]);
    }
}

#[test]
fn a_voice_ended_and_replaced_in_one_late_wake_up_lowers_from_the_returned_level() {
    let (mut rig, _) = with_voice(500);
    rig.run_until(at(500));
    rig.now = at(900);
    play(&mut rig, Bus::Voice, 500);
    assert_bgm(&mut rig, &[(1_000, 55.0), (1_100, 40.0)]);
}

#[test]
fn a_paused_voice_is_not_heard() {
    let (mut rig, voice) = with_voice(5_000);
    rig.run_until(at(500));
    assert_eq!(rig.pause(voice), Ok(()));
    assert_bgm(&mut rig, &[(510, 41.0), (800, 70.0)]);
    rig.run_until(at(800));
    assert_eq!(rig.resume(voice), Ok(()));
    assert_bgm(&mut rig, &[(900, 55.0), (1_000, 40.0)]);
}

#[test]
fn a_voice_lowers_bgm_only_when_it_starts_to_sound() {
    let mut rig = with_bgm();
    let mut paused = PlayRequest::new("a.wav", Bus::Voice);
    paused.paused = true;
    let prepared = rig.play(paused, Audio::new(&[1_000]));
    let mut audio = Audio::new(&[1_000]);
    audio.delivered = 0;
    let loading = rig.play(PlayRequest::new("a.wav", Bus::Voice), audio);
    rig.run_until(at(300));
    assert_eq!(written(&rig, Bus::Bgm), []);
    rig.deliver(loading, 1);
    assert_bgm(&mut rig, &[(400, 70.0), (500, 40.0)]);
    // 終わった後は、用意しただけの音が残っていても戻る。
    assert_bgm(&mut rig, &[(1_300 + RELEASE, 100.0)]);
    rig.run_until(at(2_000));
    assert_eq!(rig.resume(prepared), Ok(()));
    assert_bgm(&mut rig, &[(2_100, 70.0)]);
}

#[test]
fn a_seek_inside_a_voice_leaves_bgm_lowered() {
    let mut rig = with_bgm();
    let mut audio = Audio::new(&[500, 500]);
    audio.seeks_late = true;
    let voice = rig.play(PlayRequest::new("a.wav", Bus::Voice), audio);
    rig.run_until(at(300));
    let steps = written(&rig, Bus::Bgm).len();
    let _answer = rig.seek(voice, SeekTo::Time(100 * MS));
    rig.run_until(at(350));
    rig.answer(voice);
    assert_eq!(rig.core.sounds[&voice].voice, None);
    rig.run_until(at(600));
    assert_eq!(written(&rig, Bus::Bgm).len(), steps);
}

#[test]
fn a_silenced_voice_bus_is_not_heard() {
    let muted = |on| Command::SetBusMuted(Bus::Voice, on);
    let volume = |value| Command::SetBusVolume(Bus::Voice, value);
    for (off, on) in [(muted(true), muted(false)), (volume(0.0), volume(1.0))] {
        let (mut rig, _) = with_voice(5_000);
        rig.run_until(at(500));
        send(&mut rig, off);
        assert_bgm(&mut rig, &[(800, 70.0), (1_100, 100.0)]);
        rig.run_until(at(1_200));
        play(&mut rig, Bus::Voice, 5_000);
        assert_bgm(&mut rig, &[(1_500, 100.0)]);
        rig.run_until(at(1_500));
        send(&mut rig, on);
        assert_bgm(&mut rig, &[(1_600, 70.0), (1_700, 40.0)]);
    }
}

#[test]
fn other_volumes_do_not_decide_whether_a_voice_is_heard() {
    let mut rig = with_bgm();
    send(&mut rig, Command::SetMasterMuted(true));
    send(&mut rig, Command::SetBusMuted(Bus::Effect, true));
    let mut request = PlayRequest::new("a.wav", Bus::Voice);
    request.volume = 0.0;
    rig.play(request, Audio::new(&[1_000]));
    assert_bgm(&mut rig, &[(100, 70.0), (200, 40.0)]);
}

#[test]
fn new_settings_are_used_from_the_next_change() {
    let (mut rig, _) = with_voice(500);
    rig.run_until(at(200));
    let ducking = Ducking {
        depth: 20.0,
        attack: 400 * MS,
        release: 300 * MS,
    };
    send(&mut rig, Command::SetDucking(ducking));
    assert_bgm(&mut rig, &[(250, 55.0), (300, 40.0), (600, 40.0)]);
    assert_bgm(&mut rig, &[(750, 70.0), (900, 100.0)]);
    rig.run_until(at(1_000));
    play(&mut rig, Bus::Voice, 1_000);
    assert_bgm(&mut rig, &[(1_200, 60.0), (1_400, 20.0)]);
}

#[test]
fn the_depth_can_be_full_volume_or_silence() {
    for depth in [100.0, 0.0] {
        let mut rig = with_bgm();
        let ducking = Ducking {
            depth,
            ..Ducking::default()
        };
        send(&mut rig, Command::SetDucking(ducking));
        play(&mut rig, Bus::Voice, 500);
        assert_eq!(rig.core.ticking, depth == 0.0);
        assert_bgm(&mut rig, &[(100, 50.0 + depth / 2.0), (200, depth)]);
        assert_bgm(&mut rig, &[(500, depth), (1_100, 100.0)]);
        assert_eq!(written(&rig, Bus::Bgm).is_empty(), depth == 100.0);
    }
}

#[test]
fn the_ratio_multiplies_the_volumes_the_caller_chose() {
    let mut rig = Rig::new();
    let bgm = play(&mut rig, Bus::Bgm, 10_000);
    send(&mut rig, Command::SetBusVolume(Bus::Bgm, 50.0));
    rig.run_until(at(100));
    let fade = Fade {
        target: 0.0,
        duration: 400 * MS,
        at: at(100),
        stop_at_end: false,
    };
    assert_eq!(rig.fade(bgm, fade), Ok(()));
    play(&mut rig, Bus::Voice, 1_000);
    let sound = |rig: &Rig| {
        let mut ops = rig.ops().into_iter().rev();
        ops.find_map(|op| match op {
            Op::SetVoiceGain { gain, .. } => Some((gain * 100.0).round()),
            _ => None,
        })
    };
    assert_bgm(&mut rig, &[(200, 35.0)]);
    assert_eq!(sound(&rig), Some(75.0));
    assert_bgm(&mut rig, &[(300, 20.0)]);
    assert_eq!(sound(&rig), Some(50.0));
    // 下げている間に変えた音量にも掛かる。
    rig.run_until(at(400));
    send(&mut rig, Command::SetBusVolume(Bus::Bgm, 80.0));
    assert_bgm(&mut rig, &[(500, 32.0)]);
    send(&mut rig, Command::SetBusMuted(Bus::Bgm, true));
    assert_bgm(&mut rig, &[(600, 0.0)]);
    send(&mut rig, Command::SetBusMuted(Bus::Bgm, false));
    assert_bgm(&mut rig, &[(700, 32.0), (1_700, 80.0)]);
    let status = rig.core.buses[Bus::Bgm as usize].status;
    assert_eq!((status.volume, status.muted), (80.0, false));
}

#[test]
fn only_the_bgm_bus_is_lowered() {
    let mut rig = with_bgm();
    play(&mut rig, Bus::Effect, 3_000);
    play(&mut rig, Bus::Ambient, 3_000);
    rig.run_until(at(500));
    assert_eq!(written(&rig, Bus::Bgm), []);
    play(&mut rig, Bus::Voice, 500);
    rig.run_until(at(2_000));
    let gains = rig.ops().into_iter().filter(|op| {
        matches!(
            op,
            Op::SetVoiceGain { .. } | Op::SetBusGain { .. } | Op::SetMasterGain(_)
        )
    });
    let bgm = written(&rig, Bus::Bgm);
    assert_eq!(gains.count(), bgm.len());
    assert!(bgm.contains(&40.0));
}

#[test]
fn bgm_that_starts_later_starts_at_the_lowered_level_without_wake_ups_before() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Voice, 1_000);
    assert_eq!(rig.core.next_deadline(), Some(at(1_000)));
    rig.jump_to(at(100));
    // 伝言を処理した時刻より後に書いても、合図は要らない。
    rig.core.flush(at(103));
    assert_eq!(rig.core.next_deadline(), Some(at(1_000)));

    let seen = rig.ops().len();
    play(&mut rig, Bus::Bgm, 5_000);
    let ops = &rig.ops()[seen..];
    let start = ops.iter().position(|op| matches!(op, Op::Start(_)));
    let before = &ops[..start.unwrap()];
    let gain = before.iter().find_map(|op| match op {
        Op::SetBusGain { gain, .. } => Some((gain * 100.0).round()),
        _ => None,
    });
    assert_eq!(gain, Some(67.0));
    assert_bgm(&mut rig, &[(150, 55.0), (200, 40.0), (1_300, 70.0)]);
}

#[test]
fn bgm_resumed_after_the_return_is_at_full_level() {
    let mut rig = Rig::new();
    let bgm = play(&mut rig, Bus::Bgm, 5_000);
    play(&mut rig, Bus::Voice, 500);
    rig.run_until(at(300));
    assert_eq!(rig.pause(bgm), Ok(()));
    rig.run_until(at(2_000));
    assert_eq!(rig.resume(bgm), Ok(()));
    assert_last(&rig, 100.0);
}

#[test]
fn a_move_too_slow_to_change_one_step_still_goes_on() {
    let mut rig = with_bgm();
    let hour = 3_600_000 * MS;
    let ducking = Ducking {
        attack: 1_000 * hour,
        ..Ducking::default()
    };
    send(&mut rig, Command::SetDucking(ducking));
    play(&mut rig, Bus::Voice, 8_000);
    assert_eq!(written(&rig, Bus::Bgm), []);
    rig.run_until(at(7_000));
    // 1 回だけなら、最後に起こしたときに跳んでいる。
    assert!(written(&rig, Bus::Bgm).len() > 1);
}
