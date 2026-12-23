use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::core_test_support::*;
use crate::output::silent::Op;
use crate::types::{FailureKind, PlayRequest, SeekTo};

/// 効果音の系統で、最後まで鳴らない長さの音を鳴らす。
fn effect(rig: &mut Rig) -> SoundId {
    rig.play(PlayRequest::new("a.wav", Bus::Effect), Audio::new(&[1_000]))
}

fn looping() -> Audio {
    Audio {
        loops_to: Some(0),
        ..Audio::new(&[1_000])
    }
}

fn paused(rig: &mut Rig, audio: Audio) -> SoundId {
    let mut request = PlayRequest::new("p.wav", Bus::Effect);
    request.paused = true;
    rig.play(request, audio)
}

fn effects(rig: &mut Rig, count: usize) -> Vec<SoundId> {
    (0..count).map(|_| effect(rig)).collect()
}

fn loopers(rig: &mut Rig, count: usize) -> Vec<SoundId> {
    let request = PlayRequest::new("a.wav", Bus::Effect);
    let one = |_| rig.play(request.clone(), looping());
    (0..count).map(one).collect()
}

fn warnings(logs: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    logs.iter().filter(|log| log.level <= Level::WARN).collect()
}

/// 警告が 1 行だけで、音の番号・ファイル名・文が合う。
#[track_caller]
fn assert_warned(logs: &[CapturedEvent], message: &str, id: SoundId, path: &str) {
    let warnings = warnings(logs);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].level, Level::WARN);
    assert_eq!(warnings[0].message(), message);
    assert_eq!(warnings[0].field("sound"), Some(id.0.to_string().as_str()));
    assert_eq!(warnings[0].field("path"), Some(path));
}

const STOPPED: &str = "[mixer] stopped the oldest effect to stay within the limit";

#[test]
fn the_33rd_effect_stops_the_oldest_one_that_does_not_loop() {
    let mut rig = Rig::new();
    let looper = loopers(&mut rig, 1)[0];
    let (ids, logs) = capture(|| effects(&mut rig, 31));
    assert_eq!(rig.notices(), []);
    assert_eq!(warnings(&logs).len(), 0);

    rig.run_until(at(10));
    let victim = voice(&rig, ids[0]);
    let seen = rig.ops().len();
    let (id, logs) = capture(|| effect(&mut rig));
    assert_eq!(rig.notices(), [ended(ids[0], at(10), EndReason::Stopped)]);
    assert_warned(&logs, STOPPED, ids[0], "a.wav");
    assert_eq!(rig.core.sounds.len(), 32);
    assert!(rig.core.sounds.contains_key(&looper));
    assert!(rig.ops().contains(&Op::Start(voice(&rig, id))));
    let mut acts = trace(&mut rig, seen, 200);
    acts.retain(|&(_, voice, _)| voice == victim);
    let expected = [
        (10, victim, Act::Gain(67)),
        (20, victim, Act::Gain(33)),
        (30, victim, Act::Gain(0)),
        (50, victim, Act::Destroy),
    ];
    assert_eq!(acts, expected);
    assert_eq!(rig.notices(), []);
}

#[test]
fn an_effect_is_refused_when_every_sounding_one_loops() {
    let mut rig = Rig::new();
    loopers(&mut rig, 32);
    rig.run_until(at(10));
    let seen = rig.ops().len();
    let (id, logs) = capture(|| effect(&mut rig));
    let notices = rig.notices();
    assert!(
        matches!(
            &notices[..],
            [Notice::Ended { id: ended, time, reason: EndReason::Failed { kind: FailureKind::Limit, .. } }]
                if *ended == id && *time == at(10)
        ),
        "{notices:?}"
    );
    assert_warned(&logs, "[mixer] could not play the sound", id, "a.wav");
    assert_eq!(rig.core.sounds.len(), 32);
    assert!(!rig.readers.lock().unwrap().running.contains_key(&id));
    let touched = |op: &Op| matches!(op, Op::CreateVoice { .. } | Op::DestroyVoice(_));
    assert!(!rig.ops()[seen..].iter().any(touched));
}

#[test]
fn a_resume_stops_the_oldest_sounding_effect() {
    // 一時停止のまま用意した音と、絞りが終わる前に再開する音。
    for tapering in [false, true] {
        let mut rig = Rig::new();
        let id = if tapering {
            effect(&mut rig)
        } else {
            paused(&mut rig, Audio::new(&[1_000]))
        };
        rig.run_until(at(10));
        if tapering {
            assert_eq!(rig.pause(id), Ok(()));
        }
        let ids = effects(&mut rig, 32);
        assert_eq!(rig.notices(), [], "tapering {tapering}");

        let (answer, logs) = capture(|| rig.resume(id));
        assert_eq!(answer, Ok(()));
        // 自分のほうが番号が小さくても、鳴っていなかった自分は止めない。
        assert_eq!(rig.notices(), [ended(ids[0], at(10), EndReason::Stopped)]);
        assert_warned(&logs, STOPPED, ids[0], "a.wav");
        assert_eq!(rig.core.sounds.len(), 32);
        assert!(!rig.core.sounds[&id].paused);
    }
}

#[test]
fn a_resume_is_refused_when_every_sounding_effect_loops() {
    for started in [false, true] {
        let mut rig = Rig::new();
        let id = if started {
            let id = effect(&mut rig);
            rig.run_until(at(5));
            assert_eq!(rig.pause(id), Ok(()));
            id
        } else {
            paused(&mut rig, Audio::new(&[1_000]))
        };
        rig.run_until(at(100));
        loopers(&mut rig, 32);
        let position = rig.position(id);
        let seen = rig.ops().len();

        let (answer, logs) = capture(|| rig.resume(id));
        assert_eq!(answer, Err(Error::Limit), "started {started}");
        let path = if started { "a.wav" } else { "p.wav" };
        assert_warned(&logs, "[mixer] could not resume the sound", id, path);
        assert_eq!(warnings(&logs)[0].field("error"), Some("too many sounds"));
        assert_eq!(rig.notices(), []);
        assert!(rig.core.sounds[&id].paused);
        assert_eq!(rig.position(id), position);
        assert_eq!(rig.ops()[seen..], []);
        // 鳴っている音が減れば、再開できる。
        let last = *rig.core.sounds.keys().next_back().unwrap();
        assert_eq!(rig.stop(last), Ok(()));
        assert_eq!(rig.resume(id), Ok(()));
    }
}

#[test]
fn sounds_that_are_not_sounding_effects_are_not_counted() {
    let mut rig = Rig::new();
    effects(&mut rig, 31);
    paused(&mut rig, Audio::new(&[1_000]));
    let loading = Audio {
        delivered: 0,
        ..Audio::new(&[1_000])
    };
    let waiting = effect_with(&mut rig, loading);
    for bus in [Bus::Bgm, Bus::Voice, Bus::Ambient] {
        rig.play(PlayRequest::new("a.wav", bus), Audio::new(&[1_000]));
    }
    let ((), logs) = capture(|| {
        effect(&mut rig);
    });
    assert_eq!(rig.notices(), []);
    assert_eq!(warnings(&logs).len(), 0);

    // 上限でも、ほかの系統の音と、鳴らずに終わる空の音声は、何も止めない。
    let music = rig.play(PlayRequest::new("a.wav", Bus::Bgm), Audio::new(&[1_000]));
    let empty = effect_with(&mut rig, Audio::new(&[0]));
    assert_eq!(rig.notices(), [ended(empty, T0, EndReason::Completed)]);
    assert!(rig.core.sounds.contains_key(&music));

    // 読み込み中の音は、鳴り始めるときに数える。
    let oldest = *rig.core.sounds.keys().next().unwrap();
    rig.run_until(at(20));
    rig.deliver(waiting, 1);
    assert_eq!(rig.notices(), [ended(oldest, at(20), EndReason::Stopped)]);
}

fn effect_with(rig: &mut Rig, audio: Audio) -> SoundId {
    rig.play(PlayRequest::new("a.wav", Bus::Effect), audio)
}

#[test]
fn an_effect_resumed_while_loading_is_counted_when_its_audio_arrives() {
    let mut rig = Rig::new();
    let loading = Audio {
        delivered: 0,
        ..Audio::new(&[1_000])
    };
    let id = paused(&mut rig, loading);
    let ids = effects(&mut rig, 32);
    assert_eq!(rig.resume(id), Ok(()));
    assert_eq!(rig.notices(), []);

    rig.run_until(at(20));
    rig.deliver(id, 1);
    assert_eq!(rig.notices(), [ended(ids[0], at(20), EndReason::Stopped)]);
}

#[test]
fn a_seek_does_not_apply_the_limit_again() {
    let mut rig = Rig::new();
    let ids = effects(&mut rig, 32);
    rig.run_until(at(10));
    let ((), logs) = capture(|| {
        let answer = rig.seek(ids[5], SeekTo::Time(500 * MS));
        rig.run_until(at(200));
        assert_eq!(answer.try_recv(), Ok(Ok(())));
    });
    assert_eq!(rig.notices(), []);
    assert_eq!(warnings(&logs).len(), 0);
    assert!(rig.core.sounds[&ids[5]].voice.is_some());
}

#[test]
fn an_effect_moving_by_a_seek_still_counts() {
    let mut rig = Rig::new();
    let ids = effects(&mut rig, 32);
    rig.run_until(at(10));
    drop(rig.seek(ids[0], SeekTo::Time(500 * MS)));
    assert!(rig.core.sounds[&ids[0]].voice.is_none());

    effect(&mut rig);
    assert_eq!(rig.notices(), [ended(ids[0], at(10), EndReason::Stopped)]);
    rig.run_until(at(200));
    assert_eq!(rig.notices(), []);
    assert_eq!(rig.core.sounds.len(), 32);
}

#[test]
fn a_resume_counts_an_effect_that_a_seek_left_without_a_voice() {
    let mut rig = Rig::new();
    // 読み手はブロックを 1 つ渡して止まるので、シークの先は、次を渡すまで voice が無い。
    let audio = Audio {
        delivered: 1,
        ..Audio::new(&[1_000])
    };
    let id = effect_with(&mut rig, audio);
    rig.run_until(at(5));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(100));
    let ids = effects(&mut rig, 32);
    let answer = rig.seek(id, SeekTo::Time(500 * MS));
    assert_eq!(answer.try_recv(), Ok(Ok(())));
    assert!(rig.core.sounds[&id].voice.is_none());

    assert_eq!(rig.resume(id), Ok(()));
    assert_eq!(rig.notices(), [ended(ids[0], at(100), EndReason::Stopped)]);
}

#[test]
fn audio_that_arrives_for_a_paused_effect_stops_nothing() {
    let mut rig = Rig::new();
    let loading = Audio {
        delivered: 0,
        ..Audio::new(&[1_000])
    };
    let id = paused(&mut rig, loading);
    effects(&mut rig, 32);
    rig.deliver(id, 1);
    assert_eq!(rig.notices(), []);
    assert!(rig.core.sounds[&id].voice.is_some());
}
