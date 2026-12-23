use std::sync::mpsc::channel;

use super::*;
use crate::engine::ReplySender;
use crate::engine::core_test_support::*;
use crate::output::silent::Op;
use crate::types::{Ducking, Fade, FailureKind, PlayRequest, SeekTo};

fn request(paused: bool) -> PlayRequest {
    let mut request = PlayRequest::new("a.wav", Bus::Bgm);
    request.paused = paused;
    request
}

fn long() -> Audio {
    Audio::new(&[10_000])
}

fn attached(rig: &Rig) -> usize {
    rig.outputs.lock().unwrap().attached.len()
}

/// 出力を止めた・始め直した操作の列。
fn switches(rig: &Rig) -> Vec<Op> {
    let mut ops = rig.ops();
    ops.retain(|op| matches!(op, Op::Suspend | Op::Resume));
    ops
}

#[track_caller]
fn assert_at_rest(rig: &Rig) {
    assert_eq!(switches(rig).last(), Some(&Op::Suspend));
    assert!(!rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), None);
}

/// 組み立てた出力を、鳴らす音が無いまま止めた道具。5,000 ミリ秒に居る。
fn suspended() -> Rig {
    let mut rig = Rig::new();
    rig.prepare_output();
    rig.run_until(at(5_000));
    assert_at_rest(&rig);
    rig
}

#[test]
fn nothing_is_opened_before_the_first_need() {
    for need in 0..3 {
        let mut rig = Rig::new();
        rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 50.0)));
        rig.send(Msg::Command(Command::SetMasterMuted(true)));
        rig.send(Msg::Command(Command::SetDucking(Ducking::default())));
        let (sender, _answer) = channel();
        let reply = ReplySender(sender);
        rig.send(Msg::Command(Command::Status { reply }));
        assert_eq!(rig.stop(SoundId(99)), Err(Error::NoSuchSound));
        rig.play(request(false), None);
        rig.run_until(at(10_000));
        assert_eq!(attached(&rig), 0);
        assert_eq!(rig.core.next_deadline(), None);
        match need {
            0 => rig.prepare_output(),
            _ => drop(rig.play(request(need == 1), long())),
        }
        assert_eq!(attached(&rig), 1);
        assert_eq!(switches(&rig), []);
    }
}

#[test]
fn a_prepared_output_is_suspended_5_seconds_after_it_opened() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().takes = 400 * MS;
    rig.prepare_output();
    assert_eq!(rig.core.next_deadline(), Some(at(5_400)));
    // 2 回目の頼みは、何も変えない。
    rig.run_until(at(3_000));
    rig.prepare_output();
    assert_eq!(rig.core.next_deadline(), Some(at(5_400)));
    rig.jump_to(at(5_400) - 1);
    assert_eq!(switches(&rig), []);
    rig.jump_to(at(5_400));
    assert_eq!(switches(&rig), [Op::Suspend]);
    assert_at_rest(&rig);

    rig.jump_to(at(60_000));
    rig.prepare_output();
    assert_eq!(attached(&rig), 1);
    assert_eq!(switches(&rig), [Op::Suspend]);
    assert_at_rest(&rig);
}

#[test]
fn preparing_while_a_sound_plays_does_nothing() {
    let mut rig = Rig::new();
    rig.play(request(false), long());
    rig.run_until(at(100));
    let (ops, next) = (rig.ops(), rig.core.next_deadline());
    rig.prepare_output();
    assert_eq!(attached(&rig), 1);
    assert_eq!((rig.ops(), rig.core.next_deadline()), (ops, next));
}

#[test]
fn a_paused_sound_is_kept_and_goes_on_after_the_output_restarts() {
    let mut rig = Rig::new();
    let id = rig.play(request(false), Audio::new(&[1_000, 1_000]));
    let voice = voice(&rig, id);
    rig.run_until(at(500));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(5_500) - 1);
    assert_eq!(switches(&rig), []);
    rig.run_until(at(60_000));
    assert_at_rest(&rig);
    assert_eq!(rig.position(id), 5_400);

    let seen = rig.ops().len();
    assert_eq!(rig.resume(id), Ok(()));
    let ops = rig.ops()[seen..].to_vec();
    let start = ops.iter().position(|op| *op == Op::Start(voice));
    let restart = ops.iter().position(|op| *op == Op::Resume);
    assert!(restart.is_some() && restart < start, "{ops:?}");
    assert_eq!(rig.position(id), 5_400);
    rig.run_until(at(70_000));
    let completed = ended(id, at(60_000 + 1_460), EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
    assert_eq!(
        switches(&rig),
        [Op::Suspend, Op::Resume, Op::Suspend],
        "suspended again after the end"
    );
}

#[test]
fn a_new_sound_restarts_the_output_when_it_is_requested() {
    let mut rig = suspended();
    let mut audio = long();
    audio.opens_late = true;
    let paused = rig.play(request(true), long());
    assert_at_rest(&rig);
    let id = rig.play(request(false), audio.clone());
    assert_eq!(switches(&rig), [Op::Suspend, Op::Resume]);
    // 読み込みの間は、止めない。
    rig.run_until(at(20_000));
    assert_eq!(switches(&rig), [Op::Suspend, Op::Resume]);
    rig.open(id);
    let voice = voice(&rig, id);
    assert!(rig.ops().contains(&Op::Start(voice)));
    assert!(rig.core.sounds[&paused].voice.is_some());

    // 読み込み中の音の再開でも、始め直す。
    let mut rig = suspended();
    let id = rig.play(request(true), audio);
    assert_at_rest(&rig);
    assert_eq!(rig.resume(id), Ok(()));
    assert_eq!(switches(&rig), [Op::Suspend, Op::Resume]);
}

#[test]
fn a_sound_in_time_keeps_the_output_running() {
    let mut rig = Rig::new();
    rig.prepare_output();
    // 5 秒を過ぎてから起きても、同じときに届いた鳴らす命令を先に見る。
    rig.now = at(5_100);
    let id = rig.play(request(false), long());
    assert_eq!(switches(&rig), []);
    rig.run_until(at(6_000));
    assert_eq!(rig.stop(id), Ok(()));
    rig.run_until(at(11_000) - 1);
    assert_eq!(switches(&rig), []);
    rig.run_until(at(11_000));
    assert_at_rest(&rig);
}

#[test]
fn the_count_goes_on_unless_something_is_to_sound() {
    let mut rig = Rig::new();
    rig.prepare_output();
    rig.run_until(at(4_000));
    let id = rig.play(request(true), long());
    rig.send(Msg::Command(Command::SetMasterVolume(10.0)));
    assert_eq!(rig.set_rate(id, 200.0), Ok(()));
    assert_eq!(rig.seek(id, SeekTo::Frame(50)).try_recv(), Ok(Ok(())));
    assert_eq!(rig.core.next_deadline(), Some(at(5_000)));
}

#[test]
fn a_sound_that_ends_at_once_also_restarts_the_count() {
    let mut rig = suspended();
    rig.run_until(at(8_000));
    let id = rig.play(request(false), Audio::new(&[0]));
    assert_eq!(rig.notices(), [ended(id, at(8_000), EndReason::Completed)]);
    assert_eq!(switches(&rig), [Op::Suspend, Op::Resume]);
    assert_eq!(rig.core.next_deadline(), Some(at(13_000)));
}

#[test]
fn levels_changed_while_suspended_are_in_force_at_the_first_sample() {
    let mut rig = Rig::new();
    let ducking = Ducking {
        depth: 0.0,
        attack: 0,
        release: 20_000 * MS,
    };
    rig.send(Msg::Command(Command::SetDucking(ducking)));
    let bgm = rig.play(request(true), long());
    rig.play(PlayRequest::new("v.wav", Bus::Voice), Audio::new(&[1_000]));
    rig.run_until(at(7_000));
    assert_at_rest(&rig);
    rig.send(Msg::Command(Command::SetMasterVolume(30.0)));
    assert_at_rest(&rig);
    rig.jump_to(at(10_990));
    assert_at_rest(&rig);

    assert_eq!(rig.resume(bgm), Ok(()));
    let ops = rig.ops();
    assert_committed(&ops);
    let start = Op::Start(voice(&rig, bgm));
    let start = ops.iter().position(|op| *op == start).unwrap();
    let last = |of: fn(&Op) -> Option<f32>| ops[..start].iter().rev().find_map(of).unwrap();
    let master = last(|op| match op {
        Op::SetMasterGain(gain) => Some(*gain),
        _ => None,
    });
    let bus = last(|op| match op {
        Op::SetBusGain {
            bus: Bus::Bgm,
            gain,
        } => Some(*gain),
        _ => None,
    });
    assert_eq!(master, 0.3);
    assert!((bus - 0.5).abs() < 1e-5, "{bus}");
}

#[test]
fn a_fade_that_stops_a_paused_sound_ends_it_while_suspended() {
    let mut rig = Rig::new();
    let id = rig.play(request(true), long());
    let fade = Fade {
        target: 0.0,
        duration: 1_000 * MS,
        at: at(8_000),
        stop_at_end: true,
    };
    assert_eq!(rig.fade(id, fade), Ok(()));
    rig.run_until(at(6_000));
    assert_eq!(switches(&rig), [Op::Suspend]);
    assert_eq!(rig.core.next_deadline(), Some(at(9_000)));
    rig.run_until(at(9_000));
    assert_eq!(rig.notices(), [ended(id, at(9_000), EndReason::Stopped)]);
    assert_eq!(switches(&rig), [Op::Suspend]);
    assert_at_rest(&rig);
}

#[test]
fn a_paused_sound_can_seek_while_suspended() {
    let mut rig = Rig::new();
    let id = rig.play(request(true), long());
    rig.run_until(at(6_000));
    assert_eq!(rig.seek(id, SeekTo::Frame(3_000)).try_recv(), Ok(Ok(())));
    assert_at_rest(&rig);
    assert_eq!(rig.position(id), 3_000);
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(7_000));
    assert_eq!(rig.position(id), 13_000);
}

#[test]
fn a_late_wake_up_does_not_cut_a_voice_that_is_still_tapering() {
    let mut rig = Rig::new();
    let id = rig.play(request(false), long());
    let voice = voice(&rig, id);
    rig.run_until(at(100));
    assert_eq!(rig.stop(id), Ok(()));
    rig.jump_to(at(5_200));
    assert_eq!(switches(&rig), []);
    let next = rig.core.next_deadline();
    assert!(next > Some(rig.now), "{next:?}");
    rig.run_until(at(5_300));
    assert_eq!(
        rig.ops()[rig.ops().len() - 2..],
        [Op::DestroyVoice(voice), Op::Suspend]
    );
    assert_at_rest(&rig);
}

#[test]
fn a_fade_that_ended_long_ago_does_not_shorten_the_count() {
    let mut rig = Rig::new();
    rig.run_until(at(20_000));
    let id = rig.play(request(false), long());
    let fade = Fade {
        target: 0.0,
        duration: 1_000 * MS,
        at: at(10_000),
        stop_at_end: true,
    };
    assert_eq!(rig.fade(id, fade), Ok(()));
    rig.run_until(at(24_999));
    assert_eq!(rig.notices(), [ended(id, at(11_000), EndReason::Stopped)]);
    assert_eq!(switches(&rig), []);
}

#[test]
fn a_failed_restart_starts_no_voice() {
    for resume in [false, true] {
        let mut rig = suspended();
        let prepared = rig.play(request(true), long());
        let probe = Arc::clone(&rig.outputs.lock().unwrap().attached[0]);
        probe.lock().unwrap().resume_fails = true;
        let id = if resume {
            assert_eq!(rig.resume(prepared), Ok(()));
            prepared
        } else {
            rig.play(request(false), long())
        };
        let notices = rig.notices();
        assert!(
            matches!(
                notices[..],
                [Notice::Ended { id: ended, reason: EndReason::Failed { kind: FailureKind::Read, .. }, .. }]
                    if ended == id
            ),
            "{notices:?}"
        );
        assert!(!rig.ops().iter().any(|op| matches!(op, Op::Start(_))));
        assert_at_rest(&rig);

        probe.lock().unwrap().resume_fails = false;
        rig.play(request(false), long());
        assert_eq!(switches(&rig), [Op::Suspend, Op::Resume]);
    }
}
