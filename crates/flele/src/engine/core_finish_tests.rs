use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::Op;
use crate::stream::Block;
use crate::types::{Bus, FailureKind, PlayRequest};

fn request(path: &str) -> PlayRequest {
    PlayRequest::new(path, Bus::Bgm)
}

fn failing(blocks: &[u32], kind: FailureKind) -> Audio {
    Audio {
        failure: Some(kind),
        ..Audio::new(blocks)
    }
}

fn warnings(logs: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    logs.iter().filter(|log| log.level <= Level::WARN).collect()
}

fn voices(rig: &Rig) -> Vec<VoiceId> {
    let ops = rig.ops().into_iter();
    ops.filter_map(|op| match op {
        Op::CreateVoice { voice, .. } => Some(voice),
        _ => None,
    })
    .collect()
}

/// 終わった音の持ち物が、voice も読み手も残っていない。
#[track_caller]
fn assert_released(rig: &Rig, voice: VoiceId) {
    assert!(rig.core.sounds.is_empty());
    assert!(rig.readers.lock().unwrap().running.is_empty());
    assert!(rig.ops().contains(&Op::DestroyVoice(voice)));
}

#[test]
fn a_sound_completes_when_its_last_block_ends() {
    for late in [false, true] {
        let mut rig = Rig::new();
        let id = rig.play(request("a.wav"), Audio::new(&[50, 50, 20]));
        rig.run_until(T0 + 119 * MS);
        assert_eq!(rig.notices(), []);

        if late {
            rig.jump_to(T0 + 700 * MS);
        } else {
            rig.run_until(T0 + 120 * MS);
        }
        let completed = ended(id, T0 + 120 * MS, EndReason::Completed);
        assert_eq!(rig.notices(), [completed], "late {late}");
        assert_released(&rig, voices(&rig)[0]);

        rig.run_until(T0 + 2_000 * MS);
        assert_eq!(rig.notices(), []);
    }
}

#[test]
fn empty_audio_completes_without_a_voice() {
    let mut rig = Rig::new();
    let id = rig.play(request("a.wav"), Audio::new(&[0]));
    assert_eq!(rig.notices(), [ended(id, T0, EndReason::Completed)]);
    assert_eq!(rig.ops(), []);
    assert!(rig.core.sounds.is_empty());
}

#[test]
fn a_file_that_cannot_be_opened_fails_and_leaves_the_others_playing() {
    for kind in [
        FailureKind::Open,
        FailureKind::Unsupported,
        FailureKind::OutOfRange,
    ] {
        let mut rig = Rig::new();
        let other = rig.play(request("a.wav"), Audio::new(&[50]));
        rig.run_until(T0 + 10 * MS);
        let (id, logs) = capture(|| rig.play(request("b.wav"), failing(&[], kind)));
        assert_eq!(rig.notices(), [ended_by_reader(id, rig.now, kind)]);
        // 読み手の失敗の記録は、読み手のスレッドが出す。
        assert_eq!(warnings(&logs).len(), 0);

        rig.run_until(T0 + 50 * MS);
        let completed = ended(other, T0 + 50 * MS, EndReason::Completed);
        assert_eq!(rig.notices(), [completed]);
    }
}

#[test]
fn a_read_failure_midway_ends_the_sound_when_it_is_noticed() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 2,
        ..failing(&[50, 50], FailureKind::Read)
    };
    let id = rig.play(request("a.wav"), audio);
    rig.run_until(T0 + 30 * MS);
    assert_eq!(rig.notices(), []);

    rig.deliver(id, 1);
    let failed = ended_by_reader(id, T0 + 30 * MS, FailureKind::Read);
    assert_eq!(rig.notices(), [failed]);

    rig.run_until(T0 + 500 * MS);
    assert_eq!(rig.notices(), []);
    assert_released(&rig, voices(&rig)[0]);
}

#[test]
fn a_reader_that_cannot_be_spawned_fails_the_sound_once() {
    let mut rig = Rig::new();
    let (id, logs) = capture(|| rig.play(request("a.wav"), None));

    let notices = rig.notices();
    let [
        Notice::Ended {
            id: ended,
            time: T0,
            reason: EndReason::Failed { kind, message },
        },
    ] = &notices[..]
    else {
        panic!("{notices:?}");
    };
    assert_eq!((*ended, *kind), (id, FailureKind::Open));
    assert!(message.contains("no more threads"), "{message}");

    let warnings = warnings(&logs);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message().starts_with("[mixer] "));
    assert_eq!(warnings[0].field("sound"), Some("1"));
    assert_eq!(warnings[0].field("path"), Some("a.wav"));
    assert_eq!(warnings[0].field("error"), Some(message.as_str()));

    assert!(rig.core.sounds.is_empty());
    // 鳴らす音が無いので、出力も開かない。
    assert!(rig.outputs.lock().unwrap().attached.is_empty());
}

#[test]
fn the_65th_open_sound_is_refused_once() {
    let mut rig = Rig::new();
    let buses = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient];
    let mut ids = Vec::new();
    for index in 0..64 {
        let mut request = PlayRequest::new("a.wav", buses[index % 4]);
        // 一時停止の音と読み込み中の音も、開いている音に数える。
        request.paused = index % 3 == 0;
        let delivered = if index % 5 == 0 { 0 } else { usize::MAX };
        let audio = Audio {
            delivered,
            ..Audio::new(&[50])
        };
        ids.push(rig.play(request, audio));
    }
    assert_eq!(rig.notices(), []);

    rig.jump_to(T0 + 10 * MS);
    let (id, logs) = capture(|| rig.play(request("b.wav"), Audio::new(&[50])));
    let notices = rig.notices();
    assert!(
        matches!(
            &notices[..],
            [Notice::Ended { id: ended, time, reason: EndReason::Failed { kind: FailureKind::Limit, .. } }]
                if *ended == id && *time == T0 + 10 * MS
        ),
        "{notices:?}"
    );
    let warnings = warnings(&logs);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].field("path"), Some("b.wav"));
    assert_eq!(rig.core.sounds.len(), 64);

    assert_eq!(rig.stop(ids[0]), Ok(()));
    rig.notices();
    rig.play(request("b.wav"), Audio::new(&[50]));
    assert_eq!(rig.notices(), []);
    assert_eq!(rig.core.sounds.len(), 64);
}

#[test]
fn events_that_arrive_after_the_end_change_nothing() {
    let mut rig = Rig::new();
    let loading = Audio {
        delivered: 0,
        ..Audio::new(&[50])
    };
    let ids = [
        rig.play(request("a.wav"), loading),
        rig.play(request("a.wav"), Audio::new(&[50, 50])),
    ];
    let voice = voices(&rig)[0];
    rig.run_until(T0 + 20 * MS);
    for id in ids {
        assert_eq!(rig.stop(id), Ok(()));
        let stopped = ended(id, T0 + 20 * MS, EndReason::Stopped);
        assert_eq!(rig.notices(), [stopped]);
    }
    rig.run_until(T0 + 100 * MS);
    let ops = rig.ops();

    for id in ids {
        rig.send(Msg::Reader(ReaderEvent::Opened {
            id,
            info: info(),
            looping: None,
            start: 0,
        }));
        rig.send(Msg::Reader(ReaderEvent::Block {
            id,
            generation: 0,
            block: Arc::new(Block {
                seq: 2,
                frames: 1,
                start_frame: 0,
                last: true,
                wraps: false,
                pcm: Box::new([0.0]),
            }),
        }));
        rig.send(Msg::Reader(failed(id, FailureKind::Read)));
        assert_eq!(rig.stop(id), Err(Error::NoSuchSound));
    }
    for seq in 0..2 {
        rig.send(Msg::Output(OutputEvent::BlockEnded {
            voice,
            seq,
            time: rig.now,
        }));
    }
    rig.send(Msg::Output(OutputEvent::VoiceError { voice, code: -1 }));
    assert_eq!(rig.notices(), []);
    assert_eq!(rig.ops(), ops);
}

#[test]
fn a_command_for_an_unknown_sound_is_answered_and_changes_nothing() {
    let mut rig = Rig::new();
    let id = rig.play(request("a.wav"), Audio::new(&[50]));
    let (answer, logs) = capture(|| rig.stop(SoundId(99)));
    assert_eq!(answer, Err(Error::NoSuchSound));
    let lines: Vec<_> = logs
        .iter()
        .map(|log| (log.level, log.field("sound")))
        .collect();
    assert_eq!(lines, [(Level::DEBUG, Some("99"))]);

    rig.run_until(T0 + 50 * MS);
    let completed = ended(id, T0 + 50 * MS, EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

/// 出力の失敗で終わった知らせと、その記録 1 行が在り、voice が残っていない。
#[track_caller]
fn assert_ended_by_output(rig: &mut Rig, id: SoundId, logs: &[CapturedEvent], hresult: i32) {
    let notices = rig.notices();
    assert!(
        matches!(
            &notices[..],
            [Notice::Ended { id: ended, time, reason: EndReason::Failed { .. } }]
                if *ended == id && *time == rig.now
        ),
        "{notices:?}"
    );
    let warnings = warnings(logs);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].field("path"), Some("a.wav"));
    let expected = format!("{:?}", HRESULT(hresult));
    assert_eq!(warnings[0].field("hresult"), Some(expected.as_str()));
    assert_released(rig, voices(rig)[0]);
}

#[test]
fn a_failed_output_operation_ends_the_sound_once() {
    let mut rig = Rig::new();
    // 最後でない空のブロックは、読み手が作らず、出力が断る。
    let (id, logs) = capture(|| rig.play(request("a.wav"), Audio::new(&[50, 0, 50])));
    assert_ended_by_output(&mut rig, id, &logs, 0x8007_0057_u32 as i32);
}

#[test]
fn an_output_error_event_ends_the_sound_once() {
    for lost in [false, true] {
        let mut rig = Rig::new();
        let id = rig.play(request("a.wav"), Audio::new(&[50]));
        let voice = voices(&rig)[0];
        rig.run_until(T0 + 10 * MS);
        let code = 0x8896_0004_u32 as i32;
        let event = if lost {
            OutputEvent::Lost { code }
        } else {
            OutputEvent::VoiceError { voice, code }
        };
        let ((), logs) = capture(|| rig.send(Msg::Output(event)));
        assert_ended_by_output(&mut rig, id, &logs, code);
    }
}

#[test]
fn sounds_keep_time_when_the_output_cannot_be_opened() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().fails = true;
    let (ids, logs) = capture(|| {
        [
            rig.play(request("a.wav"), Audio::new(&[50])),
            rig.play(request("a.wav"), Audio::new(&[50, 20])),
        ]
    });
    assert_eq!(warnings(&logs).len(), 1);
    rig.run_until(T0 + 100 * MS);
    let expected = [
        ended(ids[0], T0 + 50 * MS, EndReason::Completed),
        ended(ids[1], T0 + 70 * MS, EndReason::Completed),
    ];
    assert_eq!(rig.notices(), expected);
}
