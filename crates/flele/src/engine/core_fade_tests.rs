use super::*;
use crate::engine::core_test_support::*;
use crate::output::silent::Op;
use crate::types::{Bus, Fade, FadeIn, PlayRequest};

const BUSES: [Bus; 4] = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient];

/// 切れ目の無い 2 秒の音声。途中に締め切りを作らない。
fn long() -> Audio {
    Audio::new(&[2_000])
}

fn held(blocks: &[u32]) -> Audio {
    Audio {
        delivered: 0,
        ..Audio::new(blocks)
    }
}

fn play(rig: &mut Rig, bus: Bus) -> SoundId {
    rig.play(PlayRequest::new("a.wav", bus), long())
}

fn fade(target: f32, at: i64, duration: i64) -> Fade {
    Fade {
        target,
        duration,
        at,
        stop_at_end: false,
    }
}

fn fade_out(at: i64, duration: i64) -> Fade {
    Fade {
        stop_at_end: true,
        ..fade(0.0, at, duration)
    }
}

/// 一緒に効いた書き込みの組。書いて効かせていない値と、空の組が無いことも確かめる。
#[track_caller]
fn commits(rig: &Rig) -> Vec<Vec<Op>> {
    let mut commits = vec![Vec::new()];
    for op in rig.ops() {
        match op {
            Op::Commit => {
                assert!(!commits.last().unwrap().is_empty(), "an empty commit");
                commits.push(Vec::new());
            }
            Op::SetVoiceGain { .. } | Op::SetBusGain { .. } | Op::SetMasterGain(_) => {
                commits.last_mut().unwrap().push(op);
            }
            _ => {}
        }
    }
    assert_eq!(commits.pop(), Some(Vec::new()), "not committed");
    commits
}

fn gain(op: &Op) -> f32 {
    match op {
        Op::SetVoiceGain { gain, .. } | Op::SetBusGain { gain, .. } | Op::SetMasterGain(gain) => {
            *gain
        }
        _ => panic!("{op:?}"),
    }
}

#[track_caller]
fn assert_near(actual: &[f32], expected: &[f32]) {
    let near = actual
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(
        near && actual.len() == expected.len(),
        "{actual:?} != {expected:?}"
    );
}

/// 音・系統・マスターのどれか 1 つだけに書いた値の列。
#[track_caller]
fn assert_written(rig: &Rig, to: impl Fn(f32) -> Op, expected: &[f32]) {
    let written = commits(rig).concat();
    let gains: Vec<_> = written.iter().map(gain).collect();
    let same: Vec<_> = gains.iter().map(|&gain| to(gain)).collect();
    assert_eq!(written, same);
    assert_near(&gains, expected);
}

#[test]
fn a_crossfade_moves_both_sounds_in_the_same_commit() {
    let mut rig = Rig::new();
    let old = play(&mut rig, Bus::Bgm);
    let at = T0 + 100 * MS;
    rig.run_until(at);
    assert_eq!(rig.fade(old, fade_out(at, 200 * MS)), Ok(()));
    let mut request = PlayRequest::new("b.wav", Bus::Bgm);
    request.fade_in = Some(FadeIn {
        duration: 200 * MS,
        at,
    });
    let new = rig.play(request, long());
    let voices = [voice(&rig, old), voice(&rig, new)];
    rig.run_until(at + 300 * MS);

    let commits = commits(&rig);
    // 最初の 1 回は、新しい音を作る前に、古い音だけに書いている。
    assert_near(&[gain(&commits[0][0])], &[0.95]);
    for (index, commit) in commits[1..].iter().enumerate() {
        let progress = (index + 2) as f32 / 20.0;
        let [
            Op::SetVoiceGain {
                voice: a,
                gain: down,
            },
            Op::SetVoiceGain { voice: b, gain: up },
        ] = commit[..]
        else {
            panic!("{commit:?}");
        };
        assert_eq!([a, b], voices);
        assert_near(&[down, up], &[1.0 - progress, progress]);
    }
    assert_eq!(commits.len(), 20);
    let stopped = ended(old, at + 200 * MS, EndReason::Stopped);
    assert_eq!(rig.notices(), [stopped]);
}

#[test]
fn ambient_sounds_change_scenes_together_from_a_future_time() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Ambient);
    let rain = rig.play(request.clone(), long());
    request.volume = 0.0;
    let wind = rig.play(request, long());
    let start = T0 + 55 * MS;
    assert_eq!(rig.fade(rain, fade(0.0, start, 100 * MS)), Ok(()));
    assert_eq!(rig.fade(wind, fade(100.0, start, 100 * MS)), Ok(()));
    rig.run_until(T0 + 300 * MS);

    let commits = commits(&rig);
    assert!(commits.iter().all(|commit| commit.len() == 2));
    let up: Vec<_> = commits.iter().map(|commit| gain(&commit[1])).collect();
    let down: Vec<_> = commits
        .iter()
        .map(|commit| 1.0 - gain(&commit[0]))
        .collect();
    assert_near(&up, &down);
    // 50 ミリ秒の区切りで、次の区切り（60 ミリ秒）の値から書き始める。
    let expected = [
        0.05, 0.15, 0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.85, 0.95, 1.0,
    ];
    assert_near(&up, &expected);
}

#[test]
fn a_fade_is_written_every_quantum_and_reaches_the_target_at_its_end() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(T0 + 3 * MS);
    assert_eq!(rig.fade(id, fade(20.0, rig.now, 400 * MS)), Ok(()));
    let mut writes = vec![(rig.now, commits(&rig).len())];
    while let Some(next) = rig
        .core
        .next_deadline()
        .filter(|&next| next < T0 + 1_000 * MS)
    {
        let before = commits(&rig).len();
        rig.jump_to(next);
        writes.push((next, commits(&rig).len() - before));
    }
    // 命令の時刻に 1 回、その後は区切りごと。400 ミリ秒に書いた値は、遅くとも 410 ミリ秒に効く。
    // それが効いた合図では、もう書かない。
    let mut expected = vec![(T0 + 3 * MS, 1)];
    expected.extend((1..=40).map(|tick| (T0 + tick * 10 * MS, 1)));
    expected.push((T0 + 410 * MS, 0));
    assert_eq!(writes, expected);
    assert_eq!(commits(&rig).concat().last().map(gain), Some(0.2));
}

#[test]
fn a_late_update_continues_from_the_value_of_that_moment() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    assert_eq!(rig.fade(id, fade(0.0, T0, 1_000 * MS)), Ok(()));
    rig.jump_to(T0 + 200 * MS);
    let voice = voice(&rig, id);
    let to = |gain| Op::SetVoiceGain { voice, gain };
    assert_written(&rig, to, &[0.99, 0.79]);
}

#[test]
fn a_late_fade_in_goes_on_from_its_first_value() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Effect);
    request.volume = 80.0;
    request.fade_in = Some(FadeIn {
        duration: 200 * MS,
        at: T0,
    });
    let id = rig.play(request, held(&[2_000]));
    rig.run_until(T0 + 140 * MS);
    rig.deliver(id, 1);
    rig.run_until(T0 + 400 * MS);
    let voice = voice(&rig, id);
    // 初めの値は 0.6。
    let to = |gain| Op::SetVoiceGain { voice, gain };
    assert_written(&rig, to, &[0.64, 0.68, 0.72, 0.76, 0.8]);
}

#[test]
fn a_fade_requested_while_loading_is_used_to_create_the_voice() {
    let mut rig = Rig::new();
    let id = rig.play(PlayRequest::new("a.wav", Bus::Effect), held(&[2_000]));
    assert_eq!(rig.fade(id, fade(0.0, T0, 100 * MS)), Ok(()));
    rig.run_until(T0 + 40 * MS);
    rig.deliver(id, 1);
    let created = rig.ops().into_iter().find_map(|op| match op {
        Op::CreateVoice { spec, .. } => Some(spec.gain),
        _ => None,
    });
    assert_eq!(created, Some(0.5));
    assert_eq!(commits(&rig).len(), 0);
}

#[test]
fn a_fade_out_stops_the_sound_at_the_end_of_the_fade() {
    #[derive(Clone, Copy, Debug)]
    enum State {
        Playing,
        Paused,
        Loading,
    }
    for state in [State::Playing, State::Paused, State::Loading] {
        // 命令の時刻と長さ（20 ミリ秒に命令する）と、終わりの時刻。
        for (at, duration, end) in [
            (20, 85, 105),
            (60, 45, 105),
            (10, 30, 40),
            (-500, 100, -400),
            (15, 0, 15),
            (15, -7, 15),
        ] {
            for late in [false, true] {
                let mut rig = Rig::new();
                let mut request = PlayRequest::new("a.wav", Bus::Bgm);
                request.paused = matches!(state, State::Paused);
                let audio = match state {
                    State::Loading => held(&[2_000]),
                    _ => long(),
                };
                let id = rig.play(request, audio);
                rig.run_until(T0 + 20 * MS);
                assert_eq!(rig.fade(id, fade_out(T0 + at * MS, duration * MS)), Ok(()));
                if late {
                    rig.jump_to(T0 + 900 * MS);
                } else {
                    rig.run_until((T0 + end * MS).max(rig.now));
                }
                let stopped = ended(id, T0 + end * MS, EndReason::Stopped);
                let quiet = match state {
                    State::Paused => T0,
                    _ => rig.now,
                };
                let case = format!("{state:?} at {at} for {duration} late {late}");
                assert_eq!(rig.notices(), [stopped], "{case}");
                assert_eq!(rig.core.sounds.len(), 0, "{case}");
                rig.run_until(rig.now + 50 * MS);
                assert_eq!(rig.core.next_deadline(), suspension(quiet), "{case}");
                rig.run_until(T0 + 3_000 * MS);
                assert_eq!(rig.notices(), [], "{case}");
            }
        }
    }
}

#[test]
fn the_earlier_of_the_fade_end_and_the_last_sample_ends_the_sound() {
    for (fade_end, time, reason) in [
        (110, 110, EndReason::Stopped),
        (120, 120, EndReason::Completed),
        (130, 120, EndReason::Completed),
    ] {
        for late in [false, true] {
            let mut rig = Rig::new();
            let request = PlayRequest::new("a.wav", Bus::Bgm);
            let id = rig.play(request, Audio::new(&[50, 50, 20]));
            assert_eq!(rig.fade(id, fade_out(T0, fade_end * MS)), Ok(()));
            if late {
                rig.jump_to(T0 + 700 * MS);
            } else {
                rig.run_until(T0 + 700 * MS);
            }
            let expected = ended(id, T0 + time * MS, reason.clone());
            assert_eq!(rig.notices(), [expected], "{fade_end} late {late}");
        }
    }
}

#[test]
fn an_end_still_waiting_in_the_inbox_wins_over_a_later_fade_end() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    assert_eq!(rig.fade(id, fade_out(T0, 60 * MS)), Ok(()));
    let voice = voice(&rig, id);
    let now = T0 + 80 * MS;
    let from = rig.core.output_serial;
    let tick = OutputEvent::Tick { time: now };
    let end = OutputEvent::BlockEnded {
        voice,
        seq: 0,
        time: T0 + 50 * MS,
    };
    rig.core.handle(Msg::Output { from, event: tick }, now);
    rig.core.handle(Msg::Output { from, event: end }, now);
    let completed = ended(id, T0 + 50 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

#[test]
fn sounds_stopped_by_a_late_wake_up_are_notified_in_order_of_time() {
    let mut rig = Rig::new();
    let first = play(&mut rig, Bus::Bgm);
    let second = play(&mut rig, Bus::Bgm);
    assert_eq!(rig.fade(first, fade_out(T0, 80 * MS)), Ok(()));
    assert_eq!(rig.fade(second, fade_out(T0, 40 * MS)), Ok(()));
    rig.jump_to(T0 + 500 * MS);
    let expected = [
        ended(second, T0 + 40 * MS, EndReason::Stopped),
        ended(first, T0 + 80 * MS, EndReason::Stopped),
    ];
    assert_eq!(rig.notices(), expected);
}

#[test]
fn a_new_fade_replaces_the_stop_of_the_previous_one() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    assert_eq!(rig.fade(id, fade_out(T0, 100 * MS)), Ok(()));
    rig.run_until(T0 + 50 * MS);
    assert_eq!(rig.fade(id, fade(100.0, rig.now, 100 * MS)), Ok(()));
    rig.run_until(T0 + 1_000 * MS);
    assert_eq!(rig.notices(), []);
    assert_eq!(gain(commits(&rig).concat().last().unwrap()), 1.0);

    assert_eq!(rig.fade(id, fade_out(rig.now, 100 * MS)), Ok(()));
    assert_eq!(rig.fade(id, fade_out(rig.now, 300 * MS)), Ok(()));
    rig.run_until(T0 + 1_900 * MS);
    let stopped = ended(id, T0 + 1_300 * MS, EndReason::Stopped);
    assert_eq!(rig.notices(), [stopped]);
}

#[test]
fn a_fade_for_an_unknown_sound_is_answered() {
    let mut rig = Rig::new();
    let answer = rig.fade(SoundId(9), fade_out(T0, 0));
    assert_eq!(answer, Err(Error::NoSuchSound));
}

#[test]
fn bus_and_master_volumes_move_a_playing_sound_in_steps() {
    for bus in BUSES {
        let mut rig = Rig::new();
        // ボイスを鳴らしても、BGM の系統が動かないようにする。
        rig.core.duck.settings.depth = 100.0;
        play(&mut rig, bus);
        rig.run_until(T0 + 5 * MS);
        rig.send(Msg::Command(Command::SetBusVolume(bus, 20.0)));
        rig.run_until(T0 + 100 * MS);
        let to = |gain| Op::SetBusGain { bus, gain };
        assert_written(&rig, to, &[0.66667, 0.33333, 0.2]);
    }
    let mut rig = Rig::new();
    play(&mut rig, Bus::Effect);
    rig.send(Msg::Command(Command::SetMasterVolume(80.0)));
    rig.run_until(T0 + 100 * MS);
    rig.send(Msg::Command(Command::SetMasterMuted(true)));
    rig.run_until(T0 + 200 * MS);
    let expected = [0.8, 0.46667, 0.13333, 0.0];
    assert_written(&rig, Op::SetMasterGain, &expected);
}

#[test]
fn unmuting_uses_the_volume_set_while_muted() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    for (command, expected) in [
        (Command::SetBusMuted(Bus::Bgm, true), 0.0),
        (Command::SetBusVolume(Bus::Bgm, 30.0), 0.0),
        (Command::SetBusMuted(Bus::Bgm, false), 0.3),
    ] {
        rig.send(Msg::Command(command));
        rig.run_until(rig.now + 50 * MS);
        assert_eq!(gain(commits(&rig).concat().last().unwrap()), expected);
    }
}

/// 系統とマスターの、`Start` より前に効いている大きさ。
#[track_caller]
fn assert_levels_before_the_last_start(rig: &Rig, expected: &[Op]) {
    let ops = rig.ops();
    let start = ops.iter().rposition(|op| matches!(op, Op::Start(_)));
    let (before, after) = ops.split_at(start.unwrap());
    assert_eq!(
        before.iter().rfind(|op| **op == Op::Commit),
        Some(&Op::Commit)
    );
    for op in expected {
        assert!(before.contains(op), "{op:?} is not in {before:?}");
    }
    assert!(!after.contains(&Op::Commit), "{after:?}");
}

#[test]
fn a_sound_starts_at_levels_set_while_nothing_played() {
    let expected = [
        Op::SetBusGain {
            bus: Bus::Effect,
            gain: 0.25,
        },
        Op::SetMasterGain(0.0),
    ];
    for output_exists in [false, true] {
        let mut rig = Rig::new();
        if output_exists {
            rig.play(PlayRequest::new("a.wav", Bus::Effect), Audio::new(&[50]));
            rig.run_until(T0 + 500 * MS);
        }
        let now = rig.now;
        // 命令と鳴らし始めが、書く前の 1 回にまとまって届いた形。
        let level = Command::SetBusVolume(Bus::Effect, 25.0);
        rig.core.handle(Msg::Command(level), now);
        rig.core
            .handle(Msg::Command(Command::SetMasterMuted(true)), now);
        play(&mut rig, Bus::Effect);
        rig.run_until(now + 100 * MS);
        assert_levels_before_the_last_start(&rig, &expected);
        assert_eq!(commits(&rig).concat(), expected);
    }
}

#[test]
fn a_bus_without_a_playing_sound_does_not_wait_for_steps() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.send(Msg::Command(Command::SetBusMuted(Bus::Voice, true)));
    let idle = Op::SetBusGain {
        bus: Bus::Voice,
        gain: 0.0,
    };
    assert_eq!(commits(&rig), [vec![idle]]);
    assert_eq!(rig.core.next_deadline(), watch(T0));

    rig.run_until(T0 + 50 * MS);
    let now = rig.now;
    let bus = Command::SetBusVolume(Bus::Effect, 50.0);
    rig.core.handle(Msg::Command(bus), now);
    assert_eq!(rig.fade(id, fade(0.0, now, 100 * MS)), Ok(()));
    assert_eq!(commits(&rig)[1].len(), 2);
}

#[test]
fn a_muted_sound_keeps_fading_and_ends_on_time() {
    for mute in [
        Command::SetBusMuted(Bus::Bgm, true),
        Command::SetMasterMuted(true),
    ] {
        let mut rig = Rig::new();
        let ending = PlayRequest::new("a.wav", Bus::Bgm);
        let ending = rig.play(ending, Audio::new(&[50, 50, 50]));
        let fading = play(&mut rig, Bus::Bgm);
        let voice = voice(&rig, fading);
        rig.send(Msg::Command(mute));
        assert_eq!(rig.fade(fading, fade_out(T0, 200 * MS)), Ok(()));
        rig.run_until(T0 + 100 * MS);
        let output = rig.core.output.as_ref().unwrap();
        assert_eq!(output.frames_played(voice), 1_000);
        let written = commits(&rig).concat();
        let last = written
            .iter()
            .rfind(|op| matches!(op, Op::SetVoiceGain { .. }));
        assert_near(&[gain(last.unwrap())], &[0.45]);

        rig.run_until(T0 + 500 * MS);
        let expected = [
            ended(ending, T0 + 150 * MS, EndReason::Completed),
            ended(fading, T0 + 200 * MS, EndReason::Stopped),
        ];
        assert_eq!(rig.notices(), expected);
    }
}

#[test]
fn updates_within_one_quantum_share_one_step() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    rig.run_until(T0 + 12 * MS);
    rig.send(Msg::Command(Command::SetBusMuted(Bus::Bgm, true)));
    for ms in [12, 13, 19] {
        rig.jump_to(T0 + ms * MS);
    }
    let to = |gain| Op::SetBusGain {
        bus: Bus::Bgm,
        gain,
    };
    assert_written(&rig, to, &[0.66667]);
    // 区切りの合図が来れば、前に書いてから 10 ミリ秒たっていなくても次へ動く。
    rig.jump_to(T0 + 20 * MS);
    assert_written(&rig, to, &[0.66667, 0.33333]);
}

#[test]
fn a_change_right_after_the_last_step_still_shares_its_quantum() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    rig.run_until(T0 + 12 * MS);
    let to = |gain| Op::SetBusGain {
        bus: Bus::Bgm,
        gain,
    };
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 70.0)));
    rig.run_until(T0 + 14 * MS);
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 40.0)));
    rig.run_until(T0 + 15 * MS);
    assert_written(&rig, to, &[0.7, 0.66667]);
    rig.run_until(T0 + 50 * MS);
    assert_written(&rig, to, &[0.7, 0.66667, 0.4]);
}

#[test]
fn a_reversal_after_the_target_is_reached_moves_from_the_level_being_heard() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    for (ms, volume) in [(12, 50.0), (58, 80.0), (62, 20.0)] {
        rig.run_until(T0 + ms * MS);
        rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, volume)));
    }
    rig.run_until(T0 + 200 * MS);
    let to = |gain| Op::SetBusGain {
        bus: Bus::Bgm,
        gain,
    };
    // 80% は 60 ミリ秒の区切りで効いているので、20% へはそこから 2 回で動く。
    assert_written(&rig, to, &[0.66667, 0.5, 0.8, 0.46667, 0.2]);
}

#[test]
fn the_engine_wakes_only_while_something_moves() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    assert_eq!(rig.core.next_deadline(), watch(rig.now));

    let start = T0 + 505 * MS;
    assert_eq!(rig.fade(id, fade(50.0, start, 100 * MS)), Ok(()));
    assert_eq!(rig.core.next_deadline(), Some(start - 10 * MS));
    rig.run_until(start - 10 * MS);
    assert_eq!(rig.core.next_deadline(), Some(T0 + 500 * MS));
    rig.run_until(T0 + 590 * MS);
    assert_eq!(rig.core.next_deadline(), Some(T0 + 600 * MS));
    // 最後に書いた値が効く区切りまでは、合図が要る。
    rig.run_until(T0 + 600 * MS);
    assert_eq!(rig.core.next_deadline(), Some(T0 + 610 * MS));
    rig.run_until(T0 + 610 * MS);
    assert_eq!(rig.core.next_deadline(), watch(rig.now));

    // 長さの無いフェードも、上限で遅れている間は合図が要る。
    assert_eq!(rig.fade(id, fade(0.0, rig.now, 0)), Ok(()));
    assert_eq!(rig.core.next_deadline(), Some(T0 + 620 * MS));
    rig.run_until(T0 + 620 * MS);
    assert_eq!(rig.core.next_deadline(), Some(T0 + 630 * MS));
    rig.run_until(T0 + 630 * MS);
    assert_eq!(rig.core.next_deadline(), watch(rig.now));

    for command in [
        Command::SetBusMuted(Bus::Bgm, true),
        Command::SetMasterMuted(true),
    ] {
        let now = rig.now + 90 * MS;
        rig.run_until(now);
        rig.send(Msg::Command(command));
        assert_eq!(rig.core.next_deadline(), Some(now + 10 * MS));
        rig.run_until(now + 20 * MS);
        assert_eq!(rig.core.next_deadline(), Some(now + 30 * MS));
        rig.run_until(now + 30 * MS);
        assert_eq!(rig.core.next_deadline(), watch(rig.now));
    }
}

#[test]
fn a_paused_sound_needs_no_wake_up_for_its_fade() {
    let mut rig = Rig::new();
    let mut request = PlayRequest::new("a.wav", Bus::Bgm);
    request.paused = true;
    let id = rig.play(request, long());
    for at in [T0, T0 + 500 * MS] {
        assert_eq!(rig.fade(id, fade(0.0, at, 100 * MS)), Ok(()));
        assert_eq!(rig.core.next_deadline(), suspension(T0));
    }
    assert_eq!(rig.fade(id, fade_out(T0, 100 * MS)), Ok(()));
    assert_eq!(rig.core.next_deadline(), Some(T0 + 100 * MS));
    assert_eq!(commits(&rig).len(), 0);
}
