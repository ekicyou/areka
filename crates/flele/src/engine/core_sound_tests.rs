use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::ReplySender;
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::Op;
use crate::types::{Fade, PlayRequest};

/// voice 1 つへの操作。大きさは百分率の整数に丸める。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Gain(i32),
    Start,
    Stop,
    Destroy,
}
use Act::{Destroy, Gain, Start, Stop};

fn play(rig: &mut Rig, audio: Audio) -> SoundId {
    rig.play(PlayRequest::new("a.wav", Bus::Bgm), audio)
}

fn long() -> Audio {
    Audio::new(&[2_000])
}

fn held(blocks: &[u32]) -> Audio {
    Audio {
        delivered: 0,
        ..Audio::new(blocks)
    }
}

fn at(ms: i64) -> i64 {
    T0 + ms * MS
}

fn fade_out(ms: i64, duration: i64) -> Fade {
    Fade {
        target: 0.0,
        duration: duration * MS,
        at: at(ms),
        stop_at_end: true,
    }
}

fn voice(rig: &Rig, id: SoundId) -> VoiceId {
    rig.core.sounds[&id].voice.unwrap()
}

fn lines(logs: &[CapturedEvent], level: Level) -> Vec<&CapturedEvent> {
    logs.iter().filter(|log| log.level == level).collect()
}

/// 締め切りのたびに起こしながら `until` ミリ秒まで進め、`voice` が受けた操作を時刻（ミリ秒）と返す。
/// `seen` 番より前の操作は入れない。
#[track_caller]
fn follow(rig: &mut Rig, voice: VoiceId, mut seen: usize, until: i64) -> Vec<(i64, Act)> {
    let mut acts = Vec::new();
    loop {
        let ops = rig.ops();
        assert_committed(&ops);
        for op in &ops[seen..] {
            let act = match *op {
                Op::SetVoiceGain { voice: v, gain } if v == voice => {
                    Gain((gain * 100.0).round() as i32)
                }
                Op::Start(v) if v == voice => Start,
                Op::Stop(v) if v == voice => Stop,
                Op::DestroyVoice(v) if v == voice => Destroy,
                _ => continue,
            };
            acts.push(((rig.now - T0) / MS, act));
        }
        seen = ops.len();
        if rig.now >= at(until) {
            return acts;
        }
        let next = rig.core.next_deadline().unwrap_or(i64::MAX);
        rig.jump_to(next.clamp(rig.now, at(until)));
    }
}

/// 頼んだ区切りの合図が、もう届かない（デバイスが止まった）ことにする。
fn lose_ticks(rig: &mut Rig) {
    rig.core.output.as_mut().unwrap().request_ticks(false);
}

#[test]
fn stopping_reaches_silence_in_three_steps_before_the_voice_is_destroyed() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    rig.run_until(at(5));
    let seen = rig.ops().len();
    assert_eq!(rig.stop(id), Ok(()));

    // 知らせと一覧と読み手は、絞りを待たない。
    assert_eq!(rig.notices(), [ended(id, at(5), EndReason::Stopped)]);
    assert!(rig.core.sounds.is_empty());
    assert!(rig.readers.lock().unwrap().running.is_empty());

    let acts = follow(&mut rig, voice, seen, 500);
    let expected = [(5, Gain(67)), (10, Gain(33)), (20, Gain(0)), (40, Destroy)];
    assert_eq!(acts, expected);
    assert_eq!(rig.core.next_deadline(), None);
    assert_eq!(rig.notices(), []);
}

#[test]
fn a_quiet_sound_is_also_destroyed_after_the_fourth_tick() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Bgm);
    request.volume = 20.0;
    let id = rig.play(request, long());
    let voice = voice(&rig, id);
    let seen = rig.ops().len();
    assert_eq!(rig.stop(id), Ok(()));
    let acts = follow(&mut rig, voice, seen, 500);
    assert_eq!(acts, [(0, Gain(0)), (40, Destroy)]);
}

#[test]
fn a_voice_is_released_after_60_ms_when_no_tick_comes() {
    for pause in [false, true] {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let voice = voice(&rig, id);
        rig.run_until(at(5));
        let seen = rig.ops().len();
        let answer = if pause { rig.pause(id) } else { rig.stop(id) };
        assert_eq!(answer, Ok(()));
        lose_ticks(&mut rig);
        let last = if pause { Stop } else { Destroy };
        let acts = follow(&mut rig, voice, seen, 100);
        assert_eq!(acts, [(5, Gain(67)), (65, last)]);
        assert_eq!(rig.core.next_deadline(), None);

        // 絞り切れずに止めた voice も、再開は 0 から上げる。
        if pause {
            let seen = rig.ops().len();
            assert_eq!(rig.resume(id), Ok(()));
            let expected = [
                (100, Gain(0)),
                (100, Start),
                (100, Gain(33)),
                (110, Gain(67)),
                (120, Gain(100)),
            ];
            assert_eq!(follow(&mut rig, voice, seen, 200), expected);
        }
    }
}

#[test]
fn ticks_that_stop_midway_are_waited_for_60_ms() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    let seen = rig.ops().len();
    assert_eq!(rig.stop(id), Ok(()));
    rig.jump_to(at(10));
    lose_ticks(&mut rig);
    rig.jump_to(at(69));
    assert!(!rig.ops().contains(&Op::DestroyVoice(voice)));
    let acts = follow(&mut rig, voice, seen, 200);
    assert_eq!(acts.last(), Some(&(70, Destroy)));
}

#[test]
fn a_late_wake_up_does_not_shorten_the_taper() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    rig.run_until(at(5));
    let seen = rig.ops().len();
    assert_eq!(rig.stop(id), Ok(()));
    let mut acts = follow(&mut rig, voice, seen, 5);
    let seen = rig.ops().len();
    rig.jump_to(at(200));
    acts.extend(follow(&mut rig, voice, seen, 500));
    let expected = [
        (5, Gain(67)),
        (200, Gain(33)),
        (210, Gain(0)),
        (230, Destroy),
    ];
    assert_eq!(acts, expected);
}

#[test]
fn pausing_tapers_and_resuming_goes_on_from_there() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    rig.run_until(at(5));
    let seen = rig.ops().len();
    assert_eq!(rig.pause(id), Ok(()));
    let acts = follow(&mut rig, voice, seen, 1_000);
    let expected = [(5, Gain(67)), (10, Gain(33)), (20, Gain(0)), (40, Stop)];
    assert_eq!(acts, expected);
    assert_eq!(rig.core.next_deadline(), None);
    let played = |rig: &Rig| rig.core.output.as_ref().unwrap().frames_played(voice);
    assert_eq!(played(&rig), 400);

    let seen = rig.ops().len();
    let (acts, logs) = capture(|| {
        assert_eq!(rig.resume(id), Ok(()));
        follow(&mut rig, voice, seen, 1_100)
    });
    let expected = [
        (1_000, Gain(0)),
        (1_000, Start),
        (1_000, Gain(33)),
        (1_010, Gain(67)),
        (1_020, Gain(100)),
    ];
    assert_eq!(acts, expected);
    // 鳴り始めの記録は、本来の始まりだけ。
    assert_eq!(logs.len(), 0);
    assert_eq!(played(&rig), 1_400);

    rig.run_until(at(3_000));
    let completed = ended(id, at(2_960), EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

#[test]
fn an_inaudible_voice_is_destroyed_at_once() {
    for paused_from_the_start in [false, true] {
        let mut rig = Rig::new();
        let mut request = PlayRequest::new("a.wav", Bus::Bgm);
        request.paused = paused_from_the_start;
        let id = rig.play(request, long());
        let voice = voice(&rig, id);
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(100));
        let seen = rig.ops().len();
        assert_eq!(rig.stop(id), Ok(()));
        assert_eq!(rig.ops()[seen..], [Op::DestroyVoice(voice)]);
        assert_eq!(rig.notices(), [ended(id, at(100), EndReason::Stopped)]);
        assert_eq!(rig.core.next_deadline(), None);
    }
}

#[test]
fn a_sound_prepared_paused_starts_at_its_own_volume() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Bgm);
    request.paused = true;
    let id = rig.play(request, long());
    let voice = voice(&rig, id);
    rig.run_until(at(500));
    assert_eq!(rig.set_volume(id, 80.0), Ok(()));
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 50.0)));

    let seen = rig.ops().len();
    let (acts, logs) = capture(|| {
        assert_eq!(rig.resume(id), Ok(()));
        // 鳴り始めた後は、本来の始まりではない。
        rig.run_until(at(600));
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(700));
        assert_eq!(rig.resume(id), Ok(()));
        rig.ops()[seen..].to_vec()
    });
    let gain = |gain| Op::SetVoiceGain { voice, gain };
    assert_eq!(acts[..3], [gain(0.8), Op::Commit, Op::Start(voice)]);
    assert!(acts.contains(&gain(0.0)));

    let started = lines(&logs, Level::DEBUG);
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].message(), "[mixer] started a sound");
    assert_eq!(started[0].field("path"), Some("a.wav"));
    assert_eq!(started[0].field("elapsed_ms"), Some("0.0"));
}

#[test]
fn levels_set_while_everything_is_paused_are_in_effect_before_the_resume() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(100));
    let seen = rig.ops().len();
    // 命令と再開が、書く前の 1 回にまとまって届いた形。
    let quiet = Command::SetBusVolume(Bus::Bgm, 10.0);
    rig.core.handle(Msg::Command(quiet), at(100));
    assert_eq!(rig.resume(id), Ok(()));
    let ops = &rig.ops()[seen..];
    let level = Op::SetBusGain {
        bus: Bus::Bgm,
        gain: 0.1,
    };
    assert_eq!(ops[0], level);
    assert_eq!(ops[2], Op::Commit);
    assert_committed(ops);
}

/// 一時停止・再開・停止を、途切れなく続けて頼む。
#[test]
fn operations_that_overlap_a_taper_never_jump() {
    #[derive(Clone, Copy)]
    enum Do {
        Pause,
        Resume,
        End,
    }
    type Case<'a> = (&'a [(i64, Do)], &'a [(i64, Act)]);
    let cases: [Case; 6] = [
        (
            &[(5, Do::Pause), (15, Do::Resume)],
            &[(5, Gain(67)), (10, Gain(33)), (15, Gain(100))],
        ),
        (
            &[(5, Do::Pause), (25, Do::Resume)],
            &[
                (5, Gain(67)),
                (10, Gain(33)),
                (20, Gain(0)),
                (25, Gain(67)),
                (30, Gain(100)),
            ],
        ),
        // 2 つ目の一時停止は、絞りを始めからやり直さない。
        (
            &[(5, Do::Pause), (15, Do::Pause)],
            &[(5, Gain(67)), (10, Gain(33)), (20, Gain(0)), (40, Stop)],
        ),
        (
            &[(5, Do::Pause), (15, Do::End)],
            &[(5, Gain(67)), (10, Gain(33)), (20, Gain(0)), (40, Destroy)],
        ),
        (
            &[(0, Do::Pause), (100, Do::Resume), (105, Do::Pause)],
            &[
                (0, Gain(67)),
                (10, Gain(33)),
                (20, Gain(0)),
                (40, Stop),
                (100, Gain(0)),
                (100, Start),
                (100, Gain(33)),
                (105, Gain(0)),
                (140, Stop),
            ],
        ),
        (
            &[(5, Do::Resume), (15, Do::Pause), (15, Do::Resume)],
            &[(15, Gain(67)), (15, Gain(100))],
        ),
    ];
    for (index, (commands, expected)) in cases.into_iter().enumerate() {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let voice = voice(&rig, id);
        let mut seen = rig.ops().len();
        let mut acts = Vec::new();
        for &(ms, command) in commands {
            acts.extend(follow(&mut rig, voice, seen, ms));
            seen = rig.ops().len();
            let answer = match command {
                Do::Pause => rig.pause(id),
                Do::Resume => rig.resume(id),
                Do::End => rig.stop(id),
            };
            assert_eq!(answer, Ok(()));
        }
        acts.extend(follow(&mut rig, voice, seen, 300));
        assert_eq!(acts, expected, "case {index}");
        assert!(!rig.core.ticking, "case {index}");
    }
}

#[test]
fn a_sound_that_plays_out_while_it_is_being_paused_completes() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Audio::new(&[20]));
    let voice = voice(&rig, id);
    rig.run_until(at(5));
    let seen = rig.ops().len();
    assert_eq!(rig.pause(id), Ok(()));
    let acts = follow(&mut rig, voice, seen, 200);
    assert_eq!(acts, [(5, Gain(67)), (10, Gain(33)), (20, Destroy)]);
    assert_eq!(rig.notices(), [ended(id, at(20), EndReason::Completed)]);
    assert_eq!(rig.resume(id), Err(Error::NoSuchSound));
}

#[test]
fn blocks_that_end_after_the_stop_are_returned_without_a_notice() {
    let mut rig = Rig::new();
    let audio = Audio {
        loops_to: Some(0),
        ..Audio::new(&[10])
    };
    for audio in [audio, Audio::new(&[10, 10])] {
        let id = play(&mut rig, audio);
        let voice = voice(&rig, id);
        let from = rig.now;
        rig.run_until(from + 5 * MS);
        assert_eq!(rig.stop(id), Ok(()));
        rig.run_until(from + 500 * MS);
        let stopped = ended(id, from + 5 * MS, EndReason::Stopped);
        assert_eq!(rig.notices(), [stopped]);
        for seq in 0..2 {
            assert!(rig.ops().contains(&Op::BlockDone { voice, seq }));
        }
    }
}

#[test]
fn stopping_one_of_two_sounds_leaves_the_other_on_time() {
    let mut rig = Rig::new();
    let stopped = play(&mut rig, Audio::new(&[50, 50, 50]));
    let kept = play(&mut rig, Audio::new(&[50, 50, 50]));
    let voice = voice(&rig, kept);
    let seen = rig.ops().len();
    rig.run_until(at(30));
    assert_eq!(rig.stop(stopped), Ok(()));
    let acts = follow(&mut rig, voice, seen, 500);
    assert_eq!(acts, [(150, Destroy)]);
    let expected = [
        ended(stopped, at(30), EndReason::Stopped),
        ended(kept, at(150), EndReason::Completed),
    ];
    assert_eq!(rig.notices(), expected);
}

#[test]
fn a_bus_moves_in_steps_while_its_last_voice_is_tapering() {
    for pause in [false, true] {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let answer = if pause { rig.pause(id) } else { rig.stop(id) };
        assert_eq!(answer, Ok(()));
        rig.send(Msg::Command(Command::SetBusMuted(Bus::Bgm, true)));
        rig.run_until(at(200));
        let gains: Vec<_> = rig
            .ops()
            .into_iter()
            .filter_map(|op| match op {
                Op::SetBusGain { gain, .. } => Some((gain * 100.0).round()),
                _ => None,
            })
            .collect();
        assert_eq!(gains, [67.0, 33.0, 0.0]);
    }
}

#[test]
fn the_true_start_and_end_and_the_loop_seam_are_not_tapered() {
    let mut rig = Rig::new();
    let once = play(&mut rig, Audio::new(&[50, 50]));
    let audio = Audio {
        loops_to: Some(0),
        ..Audio::new(&[50, 50])
    };
    play(&mut rig, audio);
    let voice = voice(&rig, once);
    let acts = follow(&mut rig, voice, 0, 350);
    assert_eq!(acts, [(0, Start), (100, Destroy)]);
    let mut ops = rig.ops().into_iter();
    assert!(!ops.any(|op| matches!(op, Op::SetVoiceGain { .. })));
}

#[test]
fn a_fade_goes_on_while_the_sound_is_paused() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    let fade = Fade {
        stop_at_end: false,
        ..fade_out(0, 1_000)
    };
    assert_eq!(rig.fade(id, fade), Ok(()));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(490));
    let seen = rig.ops().len();
    assert_eq!(rig.resume(id), Ok(()));
    let acts = follow(&mut rig, voice, seen, 520);
    let expected = [
        (490, Gain(0)),
        (490, Start),
        (490, Gain(33)),
        (500, Gain(49)),
        (510, Gain(48)),
        (520, Gain(47)),
    ];
    assert_eq!(acts, expected);
}

#[test]
fn a_fade_out_ends_a_paused_sound_on_time() {
    // 絞っている間に終わるフェードと、止まった後に終わるフェード。
    for (end, destroyed) in [(20, 40), (300, 300)] {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let voice = voice(&rig, id);
        assert_eq!(rig.fade(id, fade_out(0, end)), Ok(()));
        assert_eq!(rig.pause(id), Ok(()));
        let acts = follow(&mut rig, voice, 0, 500);
        assert_eq!(acts.last(), Some(&(destroyed, Destroy)));
        assert_eq!(rig.notices(), [ended(id, at(end), EndReason::Stopped)]);
        assert_eq!(rig.core.next_deadline(), None);
    }
}

#[test]
fn a_fade_that_stops_above_silence_is_tapered_from_there() {
    for (target, expected) in [
        (60.0, &[(100, Gain(27)), (110, Gain(0)), (140, Destroy)][..]),
        (0.0, &[(140, Destroy)][..]),
    ] {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let voice = voice(&rig, id);
        let fade = Fade {
            target,
            ..fade_out(0, 100)
        };
        assert_eq!(rig.fade(id, fade), Ok(()));
        rig.run_until(at(99));
        let seen = rig.ops().len();
        assert_eq!(follow(&mut rig, voice, seen, 500), expected);
        assert_eq!(rig.notices(), [ended(id, at(100), EndReason::Stopped)]);
        assert_eq!(rig.core.next_deadline(), None);
    }
}

#[test]
fn a_direct_volume_moves_in_three_steps_and_drops_the_fade() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    let seen = rig.ops().len();
    assert_eq!(rig.set_volume(id, 0.0), Ok(()));
    let expected = [(0, Gain(67)), (10, Gain(33)), (20, Gain(0))];
    assert_eq!(follow(&mut rig, voice, seen, 100), expected);
    assert_eq!(rig.set_volume(id, 100.0), Ok(()));
    rig.run_until(at(200));

    assert_eq!(rig.fade(id, fade_out(200, 200)), Ok(()));
    rig.run_until(at(300));
    let seen = rig.ops().len();
    assert_eq!(rig.set_volume(id, 70.0), Ok(()));
    assert_eq!(follow(&mut rig, voice, seen, 1_000), [(300, Gain(70))]);
    assert_eq!(rig.notices(), []);
}

#[test]
fn a_volume_set_while_paused_is_reached_after_the_resume() {
    let mut rig = Rig::new();
    let id = play(&mut rig, long());
    let voice = voice(&rig, id);
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(100));
    let seen = rig.ops().len();
    assert_eq!(rig.set_volume(id, 50.0), Ok(()));
    assert_eq!(rig.ops().len(), seen);
    assert_eq!(rig.resume(id), Ok(()));
    let expected = [
        (100, Gain(0)),
        (100, Start),
        (100, Gain(33)),
        (110, Gain(50)),
    ];
    assert_eq!(follow(&mut rig, voice, seen, 200), expected);
}

#[test]
fn rate_and_balance_are_committed_together() {
    for paused in [false, true] {
        let mut rig = Rig::new();
        let mut request = PlayRequest::new("a.wav", Bus::Bgm);
        request.paused = paused;
        let id = rig.play(request, long());
        let voice = voice(&rig, id);
        rig.run_until(at(100));
        let seen = rig.ops().len();
        // 同じ回に届いた 2 つの命令。
        let (reply, _answer) = std::sync::mpsc::channel();
        let command = Command::SetRate {
            id,
            rate: 200.0,
            reply: ReplySender(reply),
        };
        rig.core.handle(Msg::Command(command), at(100));
        assert_eq!(rig.set_balance(id, 100.0), Ok(()));
        let expected = [
            Op::SetVoiceRatio { voice, ratio: 2.0 },
            Op::SetVoiceMatrix {
                voice,
                matrix: vec![0.0, 1.0],
            },
            Op::Commit,
        ];
        assert_eq!(rig.ops()[seen..], expected, "paused {paused}");
        let seen = rig.ops().len();
        assert_eq!(rig.set_balance(id, -50.0), Ok(()));
        let matrix = vec![1.0, 0.5];
        let expected = [Op::SetVoiceMatrix { voice, matrix }, Op::Commit];
        assert_eq!(rig.ops()[seen..], expected, "paused {paused}");

        assert_eq!(rig.resume(id), Ok(()));
        rig.run_until(at(2_000));
        let end = if paused { 1_100 } else { 1_050 };
        assert_eq!(rig.notices(), [ended(id, at(end), EndReason::Completed)]);
    }
}

#[test]
fn a_sound_resumed_while_loading_starts_when_it_is_ready() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Bgm);
    request.paused = true;
    let id = rig.play(request, held(&[50]));
    rig.run_until(at(20));
    assert_eq!(rig.resume(id), Ok(()));
    assert_eq!(rig.ops(), []);
    rig.run_until(at(30));
    let ((), logs) = capture(|| rig.deliver(id, 1));
    assert_eq!(
        lines(&logs, Level::DEBUG)[0].field("elapsed_ms"),
        Some("10.0")
    );
    rig.run_until(at(200));
    assert_eq!(rig.notices(), [ended(id, at(80), EndReason::Completed)]);
}

#[test]
fn a_sound_resumed_without_a_block_is_logged_once_and_goes_on_later() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 1,
        ..Audio::new(&[20, 50])
    };
    let id = play(&mut rig, audio);
    let ((), logs) = capture(|| {
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(100));
    });
    assert_eq!(logs.len(), 0);
    let ((), logs) = capture(|| {
        for _ in 0..2 {
            assert_eq!(rig.resume(id), Ok(()));
            rig.run_until(rig.now + 100 * MS);
            assert_eq!(rig.pause(id), Ok(()));
            rig.run_until(rig.now + 100 * MS);
        }
        assert_eq!(rig.resume(id), Ok(()));
        rig.deliver(id, 1);
        rig.run_until(at(1_000));
    });
    let warnings = lines(&logs, Level::WARN);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].field("path"), Some("a.wav"));
    assert_eq!(rig.notices(), [ended(id, at(550), EndReason::Completed)]);
}

#[test]
fn every_command_for_an_unknown_sound_is_answered() {
    let mut rig = Rig::new();
    let id = SoundId(9);
    let (answers, logs) = capture(|| {
        [
            rig.pause(id),
            rig.resume(id),
            rig.set_volume(id, 1.0),
            rig.set_rate(id, 1.0),
            rig.set_balance(id, 1.0),
        ]
    });
    assert_eq!(answers, [Err(Error::NoSuchSound); 5]);
    assert_eq!(lines(&logs, Level::DEBUG).len(), 5);
}

#[test]
fn an_output_that_refuses_to_start_or_stop_ends_the_sound_once() {
    for resume in [false, true] {
        let mut rig = Rig::new();
        let id = play(&mut rig, long());
        let voice = voice(&rig, id);
        if resume {
            assert_eq!(rig.pause(id), Ok(()));
            rig.run_until(at(100));
        }
        rig.core.output.as_mut().unwrap().destroy_voice(voice);
        let (answer, logs) = capture(|| {
            let answer = if resume {
                rig.resume(id)
            } else {
                rig.pause(id)
            };
            rig.run_until(at(200));
            answer
        });
        assert_eq!(answer, Ok(()));
        let time = if resume { at(100) } else { at(40) };
        let notices = rig.notices();
        assert!(
            matches!(
                &notices[..],
                [Notice::Ended { id: ended, time: t, reason: EndReason::Failed { .. } }]
                    if *ended == id && *t == time
            ),
            "{notices:?}"
        );
        assert_eq!(lines(&logs, Level::WARN).len(), 1);
    }
}
