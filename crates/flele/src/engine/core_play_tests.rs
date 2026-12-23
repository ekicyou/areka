use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::core_test_support::*;
use crate::engine::gain::Ramp;
use crate::output::silent::Op;
use crate::output::{VoiceId, VoiceSpec};
use crate::types::{Bus, FadeIn, PlayRequest};

const BUSES: [Bus; 4] = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient];

fn request() -> PlayRequest {
    PlayRequest::new("a.wav", Bus::Voice)
}

fn held(blocks: &[u32]) -> Audio {
    Audio {
        delivered: 0,
        ..Audio::new(blocks)
    }
}

fn created(rig: &Rig) -> Vec<(VoiceId, VoiceSpec)> {
    let ops = rig.ops().into_iter();
    ops.filter_map(|op| match op {
        Op::CreateVoice { voice, spec } => Some((voice, spec)),
        _ => None,
    })
    .collect()
}

fn at_level(logs: &[CapturedEvent], level: Level) -> Vec<&CapturedEvent> {
    logs.iter().filter(|log| log.level == level).collect()
}

#[test]
fn the_first_block_creates_and_starts_the_voice() {
    let mut rig = Rig::new();
    let id = rig.play(request(), held(&[50, 50, 50]));
    assert_eq!(rig.outputs.lock().unwrap().attached.len(), 1);
    assert_eq!(rig.ops(), []);

    rig.run_until(T0 + 30 * MS);
    let ((), logs) = capture(|| rig.deliver(id, 1));
    let voice = created(&rig)[0].0;
    let submit = |seq| Op::Submit {
        voice,
        seq,
        skip_frames: 0,
    };
    let done = |seq| Op::BlockDone { voice, seq };
    assert_eq!(rig.ops()[1..], [submit(0), Op::Start(voice)]);
    let started = at_level(&logs, Level::DEBUG);
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].field("sound"), Some("1"));
    assert_eq!(started[0].field("elapsed_ms"), Some("30.0"));

    rig.deliver(id, 1);
    rig.run_until(T0 + 80 * MS);
    rig.deliver(id, 1);
    assert_eq!(rig.ops()[3..], [submit(1), done(0), submit(2)]);

    rig.run_until(T0 + 180 * MS);
    assert_eq!(rig.ops()[6..], [done(1), done(2), Op::DestroyVoice(voice)]);
    let completed = ended(id, T0 + 180 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

#[test]
fn a_sound_never_holds_more_than_eight_blocks() {
    let mut rig = Rig::new();
    let audio = Audio {
        loops_to: Some(0),
        ..Audio::new(&[50, 50])
    };
    let id = rig.play(request(), audio);
    for ended in 0..40 {
        rig.run_until(T0 + ended * 50 * MS);
        assert_eq!(rig.core.sounds[&id].queue.len(), 8);
        let sent = rig.readers.lock().unwrap().running[&id].sent;
        assert_eq!(sent, ended as usize + 8);
    }
}

#[test]
fn time_spent_opening_the_output_delays_the_sound() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().takes = 600 * MS;
    // 組み立ての間に届いていたブロックは、組み立てを終えた時刻に鳴り始める。
    let (id, logs) = capture(|| rig.play(request(), Audio::new(&[50])));
    let started = at_level(&logs, Level::DEBUG);
    assert_eq!(started[0].field("elapsed_ms"), Some("600.0"));

    rig.run_until(T0 + 700 * MS);
    let completed = ended(id, T0 + 650 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);

    rig.play(request(), Audio::new(&[50]));
    assert_eq!(rig.outputs.lock().unwrap().attached.len(), 1);
}

#[test]
fn the_voice_is_created_with_the_requested_values() {
    let mut rig = Rig::new();
    for bus in BUSES {
        let mut request = PlayRequest::new("a.wav", bus);
        request.volume = 50.0;
        request.rate = 200.0;
        request.balance = 100.0;
        rig.play(request, Audio::new(&[50]));
    }
    let specs: Vec<_> = created(&rig).into_iter().map(|(_, spec)| spec).collect();
    let expected = BUSES.map(|bus| VoiceSpec {
        bus,
        sample_rate: 10_000,
        channels: 1,
        gain: 0.5,
        matrix: vec![0.0, 1.0],
        ratio: 2.0,
    });
    assert_eq!(specs, expected);

    rig.run_until(T0 + 25 * MS);
    let ends: Vec<_> = (1..=4)
        .map(|id| ended(SoundId(id), T0 + 25 * MS, EndReason::Completed))
        .collect();
    assert_eq!(rig.notices(), ends);
}

#[test]
fn a_late_fade_in_starts_at_the_volume_of_that_moment() {
    let mut rig = Rig::new();
    let mut request = request();
    request.volume = 80.0;
    request.fade_in = Some(FadeIn {
        duration: 200 * MS,
        at: T0,
    });
    let id = rig.play(request, held(&[50]));
    rig.run_until(T0 + 90 * MS);
    rig.deliver(id, 1);
    // 初めの値は、次の区切り（10 ミリ秒後）の値。
    assert_eq!(created(&rig)[0].1.gain, 0.4);
}

#[test]
fn values_changed_while_loading_are_used_to_create_the_voice() {
    let mut rig = Rig::new();
    let id = rig.play(request(), held(&[50]));
    let sound = rig.core.sounds.get_mut(&id).unwrap();
    sound.volume = Ramp::fixed(25.0);
    sound.rate = 50.0;
    sound.balance = -100.0;
    sound.paused = true;
    rig.deliver(id, 1);

    let (voice, spec) = created(&rig).remove(0);
    assert_eq!((spec.gain, spec.ratio), (0.25, 0.5));
    assert_eq!(spec.matrix, [1.0, 0.0]);
    assert!(!rig.ops().contains(&Op::Start(voice)));
}

#[test]
fn a_sound_requested_paused_is_prepared_and_waits() {
    let mut rig = Rig::new();
    let mut request = request();
    request.paused = true;
    let ((), logs) = capture(|| {
        rig.play(request, Audio::new(&[50, 50]));
        rig.run_until(T0 + 1_000 * MS);
    });
    let voice = created(&rig)[0].0;
    let submit = |seq| Op::Submit {
        voice,
        seq,
        skip_frames: 0,
    };
    assert_eq!(rig.ops()[1..], [submit(0), submit(1)]);
    assert_eq!(rig.notices(), []);
    assert_eq!(logs.len(), 0);
}

#[test]
fn the_same_file_played_twice_is_two_sounds() {
    for bus in BUSES {
        let mut rig = Rig::new();
        let request = PlayRequest::new("a.wav", bus);
        let first = rig.play(request.clone(), Audio::new(&[50, 50, 50]));
        rig.run_until(T0 + 30 * MS);
        let second = rig.play(request, Audio::new(&[20, 20]));
        assert_eq!(created(&rig).len(), 2);

        rig.run_until(T0 + 500 * MS);
        let expected = [
            ended(second, T0 + 70 * MS, EndReason::Completed),
            ended(first, T0 + 150 * MS, EndReason::Completed),
        ];
        assert_eq!(rig.notices(), expected);
    }
}

#[test]
fn a_message_that_arrives_late_first_catches_up_with_the_output() {
    let mut rig = Rig::new();
    let first = rig.play(request(), Audio::new(&[50]));
    rig.now = T0 + 80 * MS;
    let second = rig.play(request(), Audio::new(&[50]));
    assert_eq!(rig.stop(first), Err(Error::NoSuchSound));
    let completed = ended(first, T0 + 50 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);

    rig.run_until(T0 + 500 * MS);
    let completed = ended(second, T0 + 130 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

#[test]
fn every_return_of_a_loop_is_notified_at_its_time() {
    for bus in BUSES {
        for late in [false, true] {
            let mut rig = Rig::new();
            let audio = Audio {
                loops_to: Some(1),
                ..Audio::new(&[50, 50, 30])
            };
            let id = rig.play(PlayRequest::new("a.wav", bus), audio);
            // 遅れても、先に入れてある 8 ブロック（350 ミリ秒）の中なら途切れない。
            if late {
                rig.jump_to(T0 + 300 * MS);
            } else {
                rig.run_until(T0 + 300 * MS);
            }
            let looped = |time| Notice::Looped { id, time };
            let expected = [130, 210, 290].map(|ms| looped(T0 + ms * MS));
            assert_eq!(rig.notices(), expected, "{bus:?} late {late}");

            rig.run_until(T0 + 369 * MS);
            assert_eq!(rig.notices(), []);
            rig.run_until(T0 + 370 * MS);
            assert_eq!(rig.notices(), [looped(T0 + 370 * MS)]);
        }
    }
}

#[test]
fn an_underrun_is_logged_once_per_sound() {
    let mut rig = Rig::new();
    let ((), logs) = capture(|| {
        let id = rig.play(request(), held(&[50, 50, 50]));
        rig.run_until(T0 + 10 * MS);
        for _ in 0..3 {
            rig.deliver(id, 1);
            rig.run_until(rig.now + 80 * MS);
        }
        // 3 つ目は 170 ミリ秒の時点で届いて、50 ミリ秒鳴る。
        let completed = ended(id, T0 + 220 * MS, EndReason::Completed);
        assert_eq!(rig.notices(), [completed]);
    });
    let warnings = at_level(&logs, Level::WARN);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message().starts_with("[mixer] "));
    assert_eq!(warnings[0].field("sound"), Some("1"));
    assert_eq!(warnings[0].field("path"), Some("a.wav"));
}

#[test]
fn a_sound_that_is_supplied_in_time_logs_no_underrun() {
    let mut rig = Rig::new();
    let ((), logs) = capture(|| {
        rig.play(request(), Audio::new(&[50; 20]));
        rig.run_until(T0 + 1_000 * MS);
        assert_eq!(rig.notices().len(), 1);
    });
    assert_eq!(at_level(&logs, Level::DEBUG).len(), 1);
    assert_eq!(at_level(&logs, Level::WARN).len(), 0);
}

#[test]
fn running_out_of_blocks_while_paused_is_not_an_underrun() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 1,
        ..Audio::new(&[50, 50])
    };
    let id = rig.play(request(), audio);
    let ((), logs) = capture(|| {
        rig.core.sounds.get_mut(&id).unwrap().paused = true;
        rig.run_until(T0 + 60 * MS);
    });
    assert_eq!(rig.core.sounds[&id].queue.len(), 0);
    assert_eq!(logs.len(), 0);
}
