use std::sync::mpsc::{TryRecvError, channel};

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::ReplySender;
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::Op;
use crate::types::{Fade, FailureKind, PlayRequest, SeekTo};

fn request(bus: Bus) -> PlayRequest {
    PlayRequest::new("a.wav", bus)
}

fn long() -> Audio {
    Audio::new(&[10_000])
}

fn attempts(rig: &Rig) -> usize {
    rig.outputs.lock().unwrap().attempts.len()
}

fn shown(logs: &[CapturedEvent]) -> usize {
    logs.iter().filter(|log| log.level <= Level::INFO).count()
}

fn stopped(id: SoundId, ms: i64) -> Notice {
    ended(id, at(ms), EndReason::Stopped)
}

/// 出力が、voice・系統・マスターの順に壊されている。
#[track_caller]
fn assert_destroyed_in_order(ops: &[Op]) {
    let count = |wanted: fn(&Op) -> bool| ops.iter().filter(|op| wanted(op)).count();
    assert_eq!(
        count(|op| matches!(op, Op::CreateVoice { .. })),
        count(|op| matches!(op, Op::DestroyVoice(_))),
    );
    let last = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient]
        .map(Op::DestroyBus)
        .into_iter()
        .chain([Op::DestroyMaster]);
    assert!(ops.ends_with(&last.collect::<Vec<_>>()), "{ops:?}");
}

/// 片付けが終わり、起きる用も、持ち物も無い。
#[track_caller]
fn assert_closed(rig: &Rig) {
    assert!(rig.core.is_closed());
    assert_eq!(rig.core.next_deadline(), None);
    assert!(rig.core.sounds.is_empty() && rig.core.tapering.is_empty());
    assert!(rig.core.output.is_none() && rig.core.returning.is_none());
    assert!(rig.readers.lock().unwrap().running.is_empty());
    for probe in &rig.outputs.lock().unwrap().attached {
        assert_destroyed_in_order(&probe.lock().unwrap().ops);
    }
}

/// 締め切りのたびに起こしながら進めて、片付けの終わった時刻（ミリ秒）を返す。
#[track_caller]
fn closes_at(rig: &mut Rig) -> i64 {
    while !rig.core.is_closed() {
        let next = rig.core.next_deadline().expect("never closes");
        rig.jump_to(next);
    }
    assert_closed(rig);
    (rig.now - T0) / MS
}

#[test]
fn closing_stops_every_open_sound_once_in_any_state() {
    let mut rig = Rig::new();
    let play = |rig: &mut Rig, change: fn(&mut PlayRequest, &mut Audio)| {
        let (mut request, mut audio) = (request(Bus::Ambient), long());
        change(&mut request, &mut audio);
        rig.play(request, audio)
    };
    let done = play(&mut rig, |_, audio| *audio = Audio::new(&[20]));
    let playing = play(&mut rig, |_, _| {});
    let looping = play(&mut rig, |_, audio| audio.loops_to = Some(0));
    let opening = play(&mut rig, |_, audio| audio.opens_late = true);
    let loading = play(&mut rig, |_, audio| audio.delivered = 0);
    let unstarted = play(&mut rig, |request, _| request.paused = true);
    let paused = play(&mut rig, |_, _| {});
    let pausing = play(&mut rig, |_, _| {});
    let moving = play(&mut rig, |_, _| {});
    let waiting = play(&mut rig, |_, audio| audio.seeks_late = true);
    let fading = play(&mut rig, |_, _| {});
    rig.pause(paused).unwrap();
    rig.run_until(at(100));
    assert_eq!(rig.notices(), [ended(done, at(20), EndReason::Completed)]);
    rig.pause(pausing).unwrap();
    let moved = rig.seek(moving, SeekTo::Frame(500));
    let unanswered = [opening, waiting].map(|id| rig.seek(id, SeekTo::Frame(500)));
    let fade = Fade {
        target: 0.0,
        duration: 50 * MS,
        at: rig.now,
        stop_at_end: true,
    };
    rig.fade(fading, fade).unwrap();
    rig.run_until(at(110));

    rig.close();
    let open = [
        playing, looping, opening, loading, unstarted, paused, pausing, moving, waiting, fading,
    ];
    assert_eq!(rig.notices(), open.map(|id| stopped(id, 110)));
    assert_eq!(moved.try_recv(), Ok(Ok(())));
    for answer in unanswered {
        assert_eq!(answer.try_recv(), Ok(Err(Error::NoSuchSound)));
    }
    // 読み手には、すぐに止める伝言が届く。
    assert!(rig.readers.lock().unwrap().running.is_empty());

    assert!(closes_at(&mut rig) <= 150);
    rig.run_until(at(10_000));
    assert_eq!(rig.notices(), []);
}

#[test]
fn sounding_voices_taper_before_the_output_is_destroyed() {
    let mut rig = Rig::new();
    let ids = [Bus::Bgm, Bus::Effect].map(|bus| rig.play(request(bus), long()));
    let voices = ids.map(|id| voice(&rig, id));
    rig.run_until(at(95));
    let seen = rig.ops().len();
    rig.close();
    assert!(!rig.core.is_closed());

    let acts = trace(&mut rig, seen, 200);
    for voice in voices {
        let acts: Vec<_> = acts.iter().filter(|act| act.1 == voice).collect();
        assert_eq!(
            acts,
            [
                &(95, voice, Act::Gain(67)),
                &(100, voice, Act::Gain(33)),
                &(110, voice, Act::Gain(0)),
                &(130, voice, Act::Destroy),
            ]
        );
    }
    assert_closed(&rig);
    assert_eq!(attempts(&rig), 1);
}

#[test]
fn closing_ends_as_soon_as_the_last_voice_has_tapered() {
    let mut rig = Rig::new();
    rig.play(request(Bus::Bgm), long());
    let earlier = rig.play(request(Bus::Voice), long());
    rig.run_until(at(75));
    rig.stop(earlier).unwrap();
    rig.run_until(at(95));
    rig.close();
    assert_eq!(closes_at(&mut rig), 130);
}

#[test]
fn closing_without_an_audible_voice_ends_at_once() {
    let ways: [fn(&mut Rig); 8] = [
        |_| {},
        |rig| {
            rig.play(request(Bus::Bgm), None);
        },
        |rig| rig.prepare_output(),
        |rig| {
            let audio = Audio {
                delivered: 0,
                ..long()
            };
            rig.play(request(Bus::Bgm), audio);
        },
        |rig| {
            let mut request = request(Bus::Bgm);
            request.paused = true;
            rig.play(request, long());
        },
        |rig| {
            let id = rig.play(request(Bus::Bgm), long());
            rig.pause(id).unwrap();
            rig.run_until(at(100));
        },
        // 出力を止めている。
        |rig| {
            let id = rig.play(request(Bus::Bgm), long());
            rig.pause(id).unwrap();
            rig.run_until(at(8_000));
            assert!(rig.core.suspended);
        },
        // 無音で続けている音は、もともと聞こえない。
        |rig| {
            rig.outputs.lock().unwrap().fails = true;
            rig.play(request(Bus::Bgm), long());
            rig.run_until(at(100));
            assert!(rig.core.silent);
        },
    ];
    for (way, prepare) in ways.iter().enumerate() {
        let mut rig = Rig::new();
        prepare(&mut rig);
        assert!(!rig.core.is_closed(), "way {way}");
        let before = attempts(&rig);
        rig.close();
        assert_closed(&rig);
        rig.run_until(rig.now + 10_000 * MS);
        assert_eq!(attempts(&rig), before, "way {way}");
    }
}

#[test]
fn closing_ends_by_the_deadline_when_no_tick_comes() {
    // 止まったまま 1 秒の見張りの間際に閉じても、見張りでは起きない。
    for ms in [100, 990] {
        let mut rig = Rig::new();
        rig.play(request(Bus::Bgm), long());
        rig.probe().lock().unwrap().stalled = true;
        rig.run_until(at(ms));
        rig.close();
        assert_eq!(rig.core.next_deadline(), Some(at(ms + 60)));
        assert_eq!(closes_at(&mut rig), ms + 60);
        assert_eq!(attempts(&rig), 1);
    }
}

#[test]
fn losing_the_output_while_closing_ends_the_closing() {
    let failures: [fn(VoiceId) -> OutputEvent; 3] = [
        |_| OutputEvent::Lost { code: -1 },
        |voice| OutputEvent::VoiceError { voice, code: -1 },
        |_| OutputEvent::Failed {
            code: -1,
            operation: "commit",
        },
    ];
    for failure in failures {
        let mut rig = Rig::new();
        let id = rig.play(request(Bus::Bgm), long());
        let voice = voice(&rig, id);
        // 閉じていなければ、すぐに組み立て直す時刻。
        rig.run_until(at(3_000));
        rig.close();
        rig.run_until(at(3_015));
        assert!(!rig.core.is_closed());
        let ((), logs) = capture(|| rig.emit(0, failure(voice)));
        assert_closed(&rig);
        assert_eq!(attempts(&rig), 1);
        assert_eq!(rig.notices(), [stopped(id, 3_000)]);
        assert_eq!(shown(&logs), 0);
        let told = logs.iter().filter(|log| log.message().contains("closing"));
        assert_eq!(told.count(), 1);
    }
}

#[test]
fn closing_drops_the_output_that_waits_to_be_used() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 1,
        ..Audio::new(&[2_500, 10_000])
    };
    let id = rig.play(request(Bus::Bgm), audio);
    rig.run_until(at(100));
    rig.outputs.lock().unwrap().fails = true;
    rig.lose();
    rig.run_until(at(2_600));
    rig.outputs.lock().unwrap().fails = false;
    while rig.core.returning.is_none() {
        let next = rig.core.next_deadline().unwrap();
        rig.jump_to(next);
    }
    let now = (rig.now - T0) / MS;
    let ((), logs) = capture(|| {
        rig.close();
        // 捨てた出力から遅れて届く合図。
        rig.lose();
    });
    assert_closed(&rig);
    assert_eq!(rig.notices(), [stopped(id, now)]);
    assert_eq!(shown(&logs), 0);
}

#[test]
fn a_loss_right_behind_the_closing_message_is_not_an_error() {
    let mut rig = Rig::new();
    let id = rig.play(request(Bus::Bgm), long());
    rig.run_until(at(100));
    rig.outputs.lock().unwrap().fails = true;
    rig.lose();
    let mut outputs = rig.outputs.lock().unwrap();
    outputs.fails = false;
    outputs.takes = 300 * MS;
    outputs.during.push(Msg::Close(None));
    outputs.during.push(Msg::Output {
        from: rig.core.output_serial,
        event: OutputEvent::Lost { code: -1 },
    });
    drop(outputs);
    let ((), logs) = capture(|| rig.run_until(at(4_000)));
    assert_closed(&rig);
    assert_eq!(shown(&logs), 0);
    let [Notice::Ended { id: closed, .. }] = rig.notices()[..] else {
        panic!("not ended once");
    };
    assert_eq!(closed, id);
}

#[test]
fn a_sound_that_ended_by_the_closing_time_keeps_its_own_end() {
    let mut rig = Rig::new();
    let completed = rig.play(request(Bus::Bgm), Audio::new(&[50]));
    let faded = rig.play(request(Bus::Voice), long());
    let playing = rig.play(request(Bus::Effect), long());
    let fade = Fade {
        target: 0.0,
        duration: 30 * MS,
        at: rig.now,
        stop_at_end: true,
    };
    rig.fade(faded, fade).unwrap();
    // 途中の締め切りに間に合わず、閉じる伝言が先に処理される。
    rig.now = at(50);
    rig.close();
    let expected = [
        stopped(faded, 30),
        ended(completed, at(50), EndReason::Completed),
        stopped(playing, 50),
    ];
    let notices = rig.notices();
    assert_eq!(notices.len(), 3);
    assert!(expected.iter().all(|notice| notices.contains(notice)));
}

#[test]
fn messages_after_closing_do_nothing() {
    for wait in [0, 5_000] {
        let mut rig = Rig::new();
        let id = rig.play(request(Bus::Bgm), long());
        let playing = voice(&rig, id);
        rig.run_until(at(100));
        rig.close();
        rig.run_until(at(100 + wait));
        assert_eq!(rig.core.is_closed(), wait > 0);
        assert_eq!(rig.notices(), [stopped(id, 100)]);
        let expected = rig.core.next_deadline();

        rig.close();
        // 答えずに手放された口は、「閉じている」になる。
        let (reply, answer) = channel();
        let reply = ReplySender(reply);
        rig.send(Msg::Command(Command::Stop { id, reply }));
        assert_eq!(answer.try_recv(), Err(TryRecvError::Disconnected));
        let (reply, answer) = channel();
        let reply = ReplySender(reply);
        rig.send(Msg::Command(Command::Status { reply }));
        assert!(matches!(answer.try_recv(), Err(TryRecvError::Disconnected)));
        rig.play(request(Bus::Bgm), long());
        rig.prepare_output();
        assert!(rig.readers.lock().unwrap().running.is_empty());

        let failed = failed(id, FailureKind::Read);
        rig.send(Msg::Reader(failed));
        rig.send(Msg::Reader(ReaderEvent::SeekDone {
            id,
            generation: 1,
            result: Ok(0),
        }));
        let (seq, time) = (0, rig.now);
        let voice = playing;
        rig.emit(0, OutputEvent::BlockEnded { voice, seq, time });
        assert_eq!(rig.core.next_deadline(), expected);
        assert_eq!(rig.notices(), []);

        closes_at(&mut rig);
        let ((), logs) = capture(|| {
            rig.emit(0, OutputEvent::Tick { time });
            rig.lose();
        });
        assert_eq!(logs.len(), 0);
        assert!(rig.core.failure.is_none());
        assert_closed(&rig);
        assert_eq!(attempts(&rig), 1);
        assert_eq!(rig.notices(), []);
    }
}

#[test]
fn playing_and_ending_1000_times_leaves_nothing_behind() {
    const WAYS: usize = 8;
    let mut rig = Rig::new();
    let mut audio = Audio::new(&[500]);
    audio.loops_to = Some(0);
    let bgm = rig.play(request(Bus::Bgm), audio);
    let (mut played, mut ends) = (0, 0);
    for round in 0..1_000 {
        let way = round % WAYS;
        let base = voice(&rig, bgm);
        let mut play = |rig: &mut Rig, audio: Option<Audio>| {
            played += 1;
            rig.play(request(Bus::Effect), audio)
        };
        match way {
            0 => {
                let id = play(&mut rig, Some(long()));
                rig.run_until(rig.now + 10 * MS);
                rig.stop(id).unwrap();
            }
            1 => drop(play(&mut rig, Some(Audio::new(&[20])))),
            2 => {
                let mut audio = Audio::new(&[]);
                audio.failure = Some(FailureKind::Open);
                play(&mut rig, Some(audio));
            }
            3 => drop(play(&mut rig, None)),
            4 => {
                let ids: Vec<_> = (0..33).map(|_| play(&mut rig, Some(long()))).collect();
                assert_eq!(rig.stop(ids[0]), Err(Error::NoSuchSound));
                for &id in &ids[1..] {
                    rig.stop(id).unwrap();
                }
            }
            5 => {
                let id = play(&mut rig, Some(long()));
                rig.run_until(rig.now + 10 * MS);
                let _answer = rig.seek(id, SeekTo::Frame(500));
                assert_eq!(rig.core.tapering.len(), 1);
                rig.stop(id).unwrap();
            }
            6 => {
                let id = play(&mut rig, Some(long()));
                rig.pause(id).unwrap();
                rig.run_until(rig.now + 50 * MS);
                rig.stop(id).unwrap();
            }
            _ => {
                let id = play(&mut rig, Some(long()));
                rig.run_until(rig.now + 10 * MS);
                rig.lose();
                rig.stop(id).unwrap();
                rig.run_until(rig.now + 2_000 * MS);
            }
        }
        rig.run_until(rig.now + 50 * MS);

        let ended = |notice: &&Notice| matches!(notice, Notice::Ended { .. });
        ends += rig.notices().iter().filter(ended).count();
        assert_eq!(ends, played, "round {round}");
        assert_eq!(rig.core.sounds.keys().collect::<Vec<_>>(), [&bgm]);
        assert!(rig.core.sounds[&bgm].queue.len() <= 8);
        assert!(rig.core.tapering.is_empty() && !rig.core.silent);
        assert_eq!(rig.readers.lock().unwrap().running.len(), 1);
        // ほかの音の終わりは、鳴り続ける音に触らない。
        assert!(way == 7 || voice(&rig, bgm) == base, "round {round}");
        if way == 7 {
            continue;
        }
        let probe = rig.probe();
        let probe = probe.lock().unwrap();
        let mut left = Vec::new();
        for op in &probe.ops {
            match op {
                Op::CreateVoice { voice, .. } => left.push(*voice),
                Op::DestroyVoice(voice) => left.retain(|kept| kept != voice),
                Op::Stop(voice) => assert_ne!(*voice, base),
                _ => {}
            }
        }
        assert_eq!(left, [base], "round {round}");
    }
    let outputs = rig.outputs.lock().unwrap();
    let (current, old) = outputs.attached.split_last().unwrap();
    assert!(old.len() > 100 && !current.lock().unwrap().ops.contains(&Op::DestroyMaster));
    for probe in old {
        assert_destroyed_in_order(&probe.lock().unwrap().ops);
    }
}
