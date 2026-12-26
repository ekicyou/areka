use std::sync::mpsc::{Receiver, TryRecvError};

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::core_test_support::Act::{Create, Destroy, Gain, Start};
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::{Op, SilentOutput};
use crate::types::{Bus, Fade, FailureKind, PlayRequest, Position, SeekTo};

type Answer = Receiver<Result<(), Error>>;

fn request() -> PlayRequest {
    PlayRequest::new("a.wav", Bus::Bgm)
}

fn paused() -> PlayRequest {
    PlayRequest {
        paused: true,
        ..request()
    }
}

/// 長さの分かる 2 秒の音声（20,000 フレーム）。
fn tune() -> Audio {
    let mut audio = Audio::new(&[50; 40]);
    audio.info.length = Some(20_000);
    audio
}

/// 100〜200 ミリ秒（1,000〜2,000 フレーム）をくり返す音声。
fn looped() -> Audio {
    let mut audio = Audio {
        loops_to: Some(2),
        ..Audio::new(&[50; 4])
    };
    audio.info.length = Some(2_000);
    audio
}

fn slow(audio: Audio) -> Audio {
    Audio {
        seeks_late: true,
        ..audio
    }
}

fn created(rig: &Rig) -> Vec<VoiceId> {
    let ops = rig.ops().into_iter();
    ops.filter_map(|op| match op {
        Op::CreateVoice { voice, .. } => Some(voice),
        _ => None,
    })
    .collect()
}

/// `voice` に入れられたサンプルが、`from` からの通し番号になっている。
#[track_caller]
fn assert_plays_from(rig: &Rig, voice: VoiceId, from: usize) {
    let samples = rig.samples(voice);
    assert!(!samples.is_empty());
    for (index, &sample) in samples.iter().enumerate() {
        assert_eq!(sample, (from + index) as f32);
    }
}

fn warnings(logs: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    logs.iter().filter(|log| log.level <= Level::WARN).collect()
}

fn pending(answer: &Answer) -> bool {
    answer.try_recv() == Err(TryRecvError::Empty)
}

fn delay_ends(rig: &Rig, on: bool) {
    let outputs = rig.outputs.lock().unwrap();
    outputs.attached[0].lock().unwrap().delay_ends = on;
}

#[test]
fn a_playing_sound_tapers_moves_and_rises_again() {
    for to in [
        SeekTo::Frame(6_000),
        SeekTo::Time(600 * MS),
        SeekTo::TimeDelta(500 * MS),
    ] {
        let mut rig = Rig::new();
        let id = rig.play(request(), tune());
        rig.run_until(at(100));
        assert_eq!(rig.position(id), 1_000);
        let seen = rig.ops().len();
        let (acts, logs) = capture(|| {
            assert_eq!(rig.seek(id, to).try_recv(), Ok(Ok(())));
            assert_eq!(rig.position(id), 6_000);
            trace(&mut rig, seen, 240)
        });
        assert_eq!(logs.len(), 0);
        let [old, new] = created(&rig)[..] else {
            panic!("{to:?}")
        };
        let expected = [
            (100, old, Gain(67)),
            (110, old, Gain(33)),
            (120, old, Gain(0)),
            (140, old, Destroy),
            (140, new, Create(0)),
            (140, new, Start),
            (140, new, Gain(33)),
            (150, new, Gain(67)),
            (160, new, Gain(100)),
        ];
        assert_eq!(acts, expected, "{to:?}");
        assert_plays_from(&rig, new, 6_000);
        assert_eq!(rig.position(id), 7_000);

        rig.run_until(at(3_000));
        let completed = ended(id, at(140 + 1_400), EndReason::Completed);
        assert_eq!(rig.notices(), [completed]);
        assert_eq!(rig.core.next_deadline(), suspension(at(1_540)));
    }
}

#[test]
fn a_mute_in_the_batch_that_ends_the_taper_silences_the_new_voice_from_its_start() {
    for flush_lag in [0, 1] {
        let mut rig = Rig::new();
        rig.flush_lag = flush_lag;
        let id = rig.play(request(), tune());
        rig.run_until(at(100));
        let old = voice(&rig, id);
        assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
        rig.run_until(at(139));
        let seen = rig.ops().len();
        rig.now = at(140);
        rig.send(Msg::Command(Command::SetBusMuted(Bus::Bgm, true)));
        let ops = rig.ops();
        assert_committed(&ops);
        let new = voice(&rig, id);
        let acts = ops[seen..].iter().filter(|op| {
            matches!(
                op,
                Op::DestroyVoice(_) | Op::SetBusGain { .. } | Op::Start(_)
            )
        });
        let gain = Op::SetBusGain {
            bus: Bus::Bgm,
            gain: 0.0,
        };
        let expected = [Op::DestroyVoice(old), gain, Op::Start(new)];
        assert_eq!(acts.cloned().collect::<Vec<_>>(), expected, "{flush_lag}");
    }
}

#[test]
fn a_seek_backwards_from_the_middle_of_a_block_is_exact() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(777));
    let answer = rig.seek(id, SeekTo::TimeDelta(-500 * MS));
    assert_eq!(answer.try_recv(), Ok(Ok(())));
    assert_eq!(rig.position(id), 2_770);
    rig.run_until(at(900));
    assert_plays_from(&rig, voice(&rig, id), 2_770);
}

#[test]
fn a_target_that_cannot_be_played_is_refused_at_once() {
    let fixed = || {
        let mut audio = tune();
        audio.info.seekable = false;
        audio
    };
    let cases = [
        (tune(), SeekTo::Frame(20_000), Error::OutOfRange),
        (tune(), SeekTo::Frame(u64::MAX), Error::OutOfRange),
        (tune(), SeekTo::Time(-1_000), Error::OutOfRange),
        (tune(), SeekTo::Time(2_000 * MS), Error::OutOfRange),
        (tune(), SeekTo::TimeDelta(-101 * MS), Error::OutOfRange),
        (tune(), SeekTo::TimeDelta(1_900 * MS), Error::OutOfRange),
        (tune(), SeekTo::TimeDelta(i64::MIN), Error::OutOfRange),
        (tune(), SeekTo::TimeDelta(i64::MAX), Error::OutOfRange),
        (fixed(), SeekTo::Frame(0), Error::NotSeekable),
    ];
    for is_paused in [false, true] {
        for (audio, to, error) in cases.clone() {
            let mut rig = Rig::new();
            let id = rig.play(request(), slow(audio));
            if is_paused {
                rig.run_until(at(60));
                assert_eq!(rig.pause(id), Ok(()));
            }
            rig.run_until(at(100));
            let ops = rig.ops();
            let (answer, logs) = capture(|| rig.seek(id, to));
            assert_eq!(answer.try_recv(), Ok(Err(error)), "{to:?}");
            assert_eq!(rig.position(id), 1_000);
            assert_eq!(rig.ops(), ops);
            assert!(rig.readers.lock().unwrap().running[&id].asked.is_empty());

            let warnings = warnings(&logs);
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].message(), "[mixer] could not seek");
            assert_eq!(warnings[0].field("sound"), Some("1"));
            assert_eq!(warnings[0].field("path"), Some("a.wav"));
            assert_eq!(warnings[0].field("error"), Some(&*error.to_string()));
        }
    }
}

#[test]
fn the_end_of_a_loop_region_is_out_of_range() {
    // 区間の後ろにも音声が続く。
    let mut audio = looped();
    audio.info.length = Some(9_000);
    let mut rig = Rig::new();
    let id = rig.play(request(), slow(audio));
    let refused = rig.seek(id, SeekTo::Frame(2_000));
    assert_eq!(refused.try_recv(), Ok(Err(Error::OutOfRange)));
    let accepted = rig.seek(id, SeekTo::Frame(1_999));
    assert!(pending(&accepted));
    rig.answer(id);
    assert_eq!(accepted.try_recv(), Ok(Ok(())));
}

#[test]
fn a_seek_of_an_unknown_sound_is_answered() {
    let mut rig = Rig::new();
    let answer = rig.seek(SoundId(9), SeekTo::Frame(0));
    assert_eq!(answer.try_recv(), Ok(Err(Error::NoSuchSound)));
}

#[test]
fn a_seek_the_reader_refuses_changes_nothing() {
    for error in [Error::NotSeekable, Error::OutOfRange] {
        let audio = Audio {
            refusal: Some(error),
            ..slow(tune())
        };
        let mut rig = Rig::new();
        let id = rig.play(request(), audio);
        rig.run_until(at(100));
        let seen = rig.ops().len();
        let ((), logs) = capture(|| {
            let answer = rig.seek(id, SeekTo::Frame(6_000));
            rig.run_until(at(200));
            assert!(pending(&answer));
            rig.answer(id);
            assert_eq!(answer.try_recv(), Ok(Err(error)));
            assert_eq!(rig.position(id), 2_000);
            assert_eq!(trace(&mut rig, seen, 1_900), []);
        });
        // 読み手が断った分は、読み手が記録する。
        assert_eq!(logs.len(), 0);
        rig.run_until(at(3_000));
        let completed = ended(id, at(2_000), EndReason::Completed);
        assert_eq!(rig.notices(), [completed]);
    }
}

#[test]
fn the_old_blocks_play_on_until_the_reader_answers() {
    let mut rig = Rig::new();
    let id = rig.play(request(), slow(tune()));
    let old = voice(&rig, id);
    rig.run_until(at(100));
    let ((), logs) = capture(|| {
        let answer = rig.seek(id, SeekTo::Frame(15_000));
        rig.run_until(at(400));
        assert!(pending(&answer));
        assert_eq!(rig.position(id), 4_000);
        // 頼んだ後に届いた前の世代のブロックも、答えまでは続きとして鳴る。
        assert_eq!(rig.samples(old).len(), 8_000);

        rig.answer(id);
        assert_eq!(answer.try_recv(), Ok(Ok(())));
        assert_eq!(rig.position(id), 15_000);
        rig.run_until(at(500));
        assert_plays_from(&rig, voice(&rig, id), 15_000);
        assert_eq!(rig.position(id), 15_600);
    });
    assert_eq!(logs.len(), 0);
}

#[test]
fn the_position_is_the_target_until_the_new_blocks_arrive() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 8,
        ..tune()
    };
    let id = rig.play(request(), audio);
    rig.run_until(at(100));
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(at(300));
    assert_eq!(created(&rig).len(), 1);
    assert_eq!(rig.position(id), 6_000);
    rig.deliver(id, 8);
    assert_plays_from(&rig, voice(&rig, id), 6_000);
}

#[test]
fn a_block_of_an_older_generation_is_thrown_away() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(at(100));
    let ops = rig.ops();
    let sent = |rig: &Rig| rig.readers.lock().unwrap().running[&id].sent;
    let before = sent(&rig);
    let block = Arc::clone(&rig.core.sounds[&id].queue[0]);
    rig.send(Msg::Reader(ReaderEvent::Block {
        id,
        generation: 0,
        block,
    }));
    // 捨てた分は、次のブロックを頼む。
    assert_eq!(sent(&rig), before + 1);
    assert_eq!(rig.ops().len(), ops.len() + 1);
    assert_plays_from(&rig, voice(&rig, id), 6_000);
}

#[test]
fn eight_blocks_are_kept_after_every_seek() {
    for is_paused in [false, true] {
        let mut rig = Rig::new();
        let mut request = request();
        request.paused = is_paused;
        let id = rig.play(request, looped());
        for turn in 0..30 {
            rig.run_until(at(turn * 23));
            let to = SeekTo::Frame(turn as u64 * 60);
            assert_eq!(rig.seek(id, to).try_recv(), Ok(Ok(())));
            assert_eq!(rig.core.sounds[&id].queue.len(), 8, "turn {turn}");
        }
        rig.run_until(at(2_000));
        assert_eq!(rig.core.sounds[&id].queue.len(), 8);
        assert!(rig.core.tapering.is_empty());
    }
}

#[test]
fn a_paused_sound_only_moves() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(200));
    let old = voice(&rig, id);
    let seen = rig.ops().len();
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    let new = voice(&rig, id);
    let acts = trace(&mut rig, seen, 500);
    assert_eq!(acts, [(200, old, Destroy), (200, new, Create(0))]);
    assert_eq!(rig.position(id), 6_000);
    assert_eq!(rig.core.next_deadline(), suspension(at(100)));

    let seen = rig.ops().len();
    assert_eq!(rig.resume(id), Ok(()));
    let expected = [
        (500, new, Gain(0)),
        (500, new, Start),
        (500, new, Gain(33)),
        (510, new, Gain(67)),
        (520, new, Gain(100)),
    ];
    assert_eq!(trace(&mut rig, seen, 600), expected);
    assert_plays_from(&rig, new, 6_000);
    assert_eq!(rig.position(id), 7_000);
}

#[test]
fn a_sound_never_heard_still_starts_at_its_own_volume_after_a_seek() {
    let mut rig = Rig::new();
    let id = rig.play(paused(), tune());
    rig.run_until(at(100));
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    let seen = rig.ops().len();
    let (acts, logs) = capture(|| {
        assert_eq!(rig.resume(id), Ok(()));
        trace(&mut rig, seen, 200)
    });
    let new = voice(&rig, id);
    assert_eq!(acts, [(100, new, Gain(100)), (100, new, Start)]);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].message(), "[mixer] started a sound");
}

#[test]
fn a_seek_while_loading_changes_the_start() {
    for opens_late in [false, true] {
        let audio = Audio {
            opens_late,
            ..slow(tune())
        };
        let mut rig = Rig::new();
        let mut request = request();
        request.start = Position::Frame(1_000);
        let (id, answer) = {
            // 開く前と、開いてから最初のブロックが届くまで。
            let delivered = if opens_late { usize::MAX } else { 0 };
            let id = rig.play(request, Audio { delivered, ..audio });
            (id, rig.seek(id, SeekTo::TimeDelta(500 * MS)))
        };
        rig.run_until(at(30));
        assert!(pending(&answer));
        if opens_late {
            rig.open(id);
        } else {
            rig.deliver(id, 100);
        }
        // 始まりの位置のブロックは届いているが、鳴らさずに答えを待つ。
        assert_eq!(rig.core.sounds[&id].queue.len(), 8);
        assert_eq!(rig.position(id), 1_000);
        assert_eq!(rig.ops(), []);
        assert!(pending(&answer));

        let (acts, logs) = capture(|| {
            rig.answer(id);
            assert_eq!(answer.try_recv(), Ok(Ok(())));
            trace(&mut rig, 0, 200)
        });
        let new = voice(&rig, id);
        assert_eq!(acts, [(30, new, Create(100)), (30, new, Start)]);
        assert_plays_from(&rig, new, 6_000);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].field("elapsed_ms"), Some("30.0"));
    }
}

#[test]
fn a_refused_seek_while_loading_leaves_the_start() {
    let refusing = Audio {
        refusal: Some(Error::NotSeekable),
        ..slow(tune())
    };
    for (audio, to, error) in [
        (tune(), SeekTo::Frame(20_000), Error::OutOfRange),
        (refusing, SeekTo::Frame(6_000), Error::NotSeekable),
    ] {
        let asks_reader = audio.refusal.is_some();
        let audio = Audio {
            opens_late: true,
            ..audio
        };
        let mut rig = Rig::new();
        let id = rig.play(request(), audio);
        let answer = rig.seek(id, to);
        rig.run_until(at(20));
        assert!(pending(&answer));
        rig.open(id);
        if asks_reader {
            assert!(rig.core.sounds[&id].voice.is_none());
            rig.answer(id);
        }
        assert_eq!(answer.try_recv(), Ok(Err(error)));
        assert_eq!(rig.ops().len(), 10);
        assert_plays_from(&rig, voice(&rig, id), 0);
    }
}

#[test]
fn the_last_of_several_seeks_wins() {
    let mut rig = Rig::new();
    let id = rig.play(request(), slow(tune()));
    rig.run_until(at(100));
    let seen = rig.ops().len();
    let answers = [6_000, 9_000, 3_000].map(|frame| rig.seek(id, SeekTo::Frame(frame)));
    rig.answer(id);
    assert_eq!(answers[0].try_recv(), Ok(Ok(())));
    assert!(pending(&answers[1]));
    rig.run_until(at(115));
    rig.answer(id);
    assert_eq!(answers[1].try_recv(), Ok(Ok(())));
    // 絞り終えても、答えを待っている間は始めない。
    let mut acts = trace(&mut rig, seen, 200);
    assert_eq!(created(&rig).len(), 1);
    let seen = rig.ops().len();
    rig.answer(id);
    assert_eq!(answers[2].try_recv(), Ok(Ok(())));
    acts.extend(trace(&mut rig, seen, 300));

    let [old, new] = created(&rig)[..] else {
        panic!()
    };
    let destroyed = acts.iter().filter(|act| act.2 == Destroy);
    assert_eq!(destroyed.collect::<Vec<_>>(), [&(140, old, Destroy)]);
    assert_eq!(acts[4], (200, new, Create(0)));
    assert_plays_from(&rig, new, 3_000);
    assert_eq!(rig.position(id), 4_000);
}

#[test]
fn a_seek_refused_during_the_taper_of_another_keeps_the_first_target() {
    let mut rig = Rig::new();
    let id = rig.play(request(), slow(tune()));
    rig.run_until(at(100));
    let first = rig.seek(id, SeekTo::Frame(6_000));
    rig.answer(id);
    let second = rig.seek(id, SeekTo::Frame(9_000));
    let running = |rig: &Rig, error| {
        let mut readers = rig.readers.lock().unwrap();
        readers.running.get_mut(&id).unwrap().refuse(error);
    };
    running(&rig, Error::NotSeekable);
    rig.run_until(at(200));
    rig.answer(id);
    assert_eq!(first.try_recv(), Ok(Ok(())));
    assert_eq!(second.try_recv(), Ok(Err(Error::NotSeekable)));
    assert_plays_from(&rig, voice(&rig, id), 6_000);
}

#[test]
fn a_sound_that_ends_answers_every_waiting_seek() {
    type End = fn(&mut Rig, SoundId);
    let ends: [(End, i64, EndReason); 3] = [
        (
            |rig, id| assert_eq!(rig.stop(id), Ok(())),
            20,
            EndReason::Stopped,
        ),
        (|rig, _| rig.run_until(at(60)), 50, EndReason::Completed),
        (
            |rig, id| {
                let fade = Fade {
                    target: 0.0,
                    duration: 10 * MS,
                    at: at(20),
                    stop_at_end: true,
                };
                assert_eq!(rig.fade(id, fade), Ok(()));
                rig.run_until(at(60));
            },
            30,
            EndReason::Stopped,
        ),
    ];
    for opens_late in [false, true] {
        for (end, time, reason) in ends.clone() {
            // 開く前の音は、最後まで鳴ることがない。
            if opens_late && reason == EndReason::Completed {
                continue;
            }
            let audio = Audio {
                opens_late,
                ..slow(Audio::new(&[50]))
            };
            let mut rig = Rig::new();
            let id = rig.play(request(), audio);
            rig.run_until(at(20));
            let answers = [0, 10].map(|frame| rig.seek(id, SeekTo::Frame(frame)));
            let ((), logs) = capture(|| end(&mut rig, id));
            for answer in answers {
                assert_eq!(answer.try_recv(), Ok(Err(Error::NoSuchSound)));
            }
            let missing = logs
                .iter()
                .filter(|log| log.message() == "[mixer] no such sound");
            assert_eq!(missing.count(), 2);
            rig.run_until(at(500));
            assert_eq!(rig.notices(), [ended(id, at(time), reason)]);
            assert_eq!(rig.core.next_deadline(), suspension(at(time)));
        }
    }
}

#[test]
fn a_read_failure_during_a_seek_ends_the_sound_once() {
    let mut rig = Rig::new();
    let id = rig.play(request(), slow(tune()));
    rig.run_until(at(100));
    let moved = rig.seek(id, SeekTo::Frame(6_000));
    rig.answer(id);
    let waiting = rig.seek(id, SeekTo::Frame(9_000));
    let old = created(&rig)[0];
    rig.send(Msg::Reader(failed(id, FailureKind::Read)));
    assert_eq!(moved.try_recv(), Ok(Ok(())));
    assert_eq!(waiting.try_recv(), Ok(Err(Error::NoSuchSound)));
    let seen = rig.ops().len();
    let expected = [
        (110, old, Gain(33)),
        (120, old, Gain(0)),
        (140, old, Destroy),
    ];
    assert_eq!(trace(&mut rig, seen, 500), expected);
    let failed = ended_by_reader(id, at(100), FailureKind::Read);
    assert_eq!(rig.notices(), [failed]);
}

#[test]
fn the_old_voice_that_plays_out_while_it_is_tapered_ends_nothing() {
    let mut rig = Rig::new();
    let id = rig.play(request(), Audio::new(&[50, 70]));
    rig.run_until(at(110));
    assert_eq!(rig.seek(id, SeekTo::Frame(500)).try_recv(), Ok(Ok(())));
    rig.run_until(at(500));
    let completed = ended(id, at(150 + 70), EndReason::Completed);
    assert_eq!(rig.notices(), [completed]);
}

#[test]
fn other_operations_during_the_taper_apply_to_the_new_voice() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(at(110));
    assert_eq!(rig.set_rate(id, 200.0), Ok(()));
    assert_eq!(rig.set_balance(id, 100.0), Ok(()));
    assert_eq!(rig.set_volume(id, 50.0), Ok(()));
    rig.run_until(at(200));
    let ops = rig.ops();
    let spec = ops
        .iter()
        .rev()
        .find_map(|op| match op {
            Op::CreateVoice { spec, .. } => Some(spec),
            _ => None,
        })
        .unwrap();
    assert_eq!((spec.ratio, &spec.matrix[..]), (2.0, &[0.0, 1.0][..]));
    let mut gains = ops.iter().filter_map(|op| match op {
        Op::SetVoiceGain { voice: v, gain } if *v == voice(&rig, id) => Some(*gain),
        _ => None,
    });
    assert_eq!(gains.next_back(), Some(0.5));
    assert_eq!(rig.position(id), 6_000 + 60 * 20);
}

#[test]
fn a_fade_goes_on_by_time_through_a_seek() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    let fade = Fade {
        target: 0.0,
        duration: 400 * MS,
        at: at(0),
        stop_at_end: true,
    };
    assert_eq!(rig.fade(id, fade), Ok(()));
    rig.run_until(at(100));
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    let seen = rig.ops().len();
    let acts = trace(&mut rig, seen, 200);
    let new = voice(&rig, id);
    // 次の区切り（210 ミリ秒）の値。
    assert_eq!(acts.last(), Some(&(200, new, Gain(48))));
    rig.run_until(at(500));
    assert_eq!(rig.notices(), [ended(id, at(400), EndReason::Stopped)]);
}

#[test]
fn pause_resume_and_stop_overlap_a_seek() {
    // 絞っている間の一時停止は、新しい voice を始めない。
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    let _ = rig.seek(id, SeekTo::Frame(6_000));
    rig.run_until(at(115));
    let seen = rig.ops().len();
    assert_eq!(rig.pause(id), Ok(()));
    let acts = trace(&mut rig, seen, 300);
    let [old, new] = created(&rig)[..] else {
        panic!()
    };
    let expected = [
        (120, old, Gain(0)),
        (140, old, Destroy),
        (140, new, Create(0)),
    ];
    assert_eq!(acts, expected);
    assert_eq!(rig.position(id), 6_000);

    // 一時停止の絞りの途中のシークは、絞りを始めからやり直さない。
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(400));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(415));
    let seen = rig.ops().len();
    let _ = rig.seek(id, SeekTo::Frame(2_000));
    let acts = trace(&mut rig, seen, 500);
    let newest = voice(&rig, id);
    let expected = [
        (420, new, Gain(0)),
        (440, new, Destroy),
        (440, newest, Create(0)),
    ];
    assert_eq!(acts, expected);
    assert_eq!(rig.position(id), 2_000);

    // 再開が絞りに間に合えば、そのまま始まる。
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(600));
    let _ = rig.seek(id, SeekTo::Frame(3_000));
    assert_eq!(rig.pause(id), Ok(()));
    assert_eq!(rig.resume(id), Ok(()));
    rig.run_until(at(700));
    assert_eq!(rig.position(id), 3_600);

    // 絞っている間に止めたら、新しい voice は作らない。
    let _ = rig.seek(id, SeekTo::Frame(1_000));
    let count = created(&rig).len();
    assert_eq!(rig.stop(id), Ok(()));
    rig.run_until(at(900));
    assert_eq!(created(&rig).len(), count);
    assert!(rig.core.tapering.is_empty());
    assert_eq!(rig.notices(), [ended(id, at(700), EndReason::Stopped)]);
}

#[test]
fn a_seek_goes_on_when_no_tick_comes() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    let _ = rig.seek(id, SeekTo::Frame(6_000));
    rig.core.output.as_mut().unwrap().request_ticks(false);
    rig.run_until(at(159));
    assert_eq!(created(&rig).len(), 1);
    rig.run_until(at(160));
    assert_plays_from(&rig, voice(&rig, id), 6_000);
}

#[test]
fn a_loop_goes_on_after_a_seek() {
    // 区間の前・区間の中。
    for (frame, first) in [(500, 150), (1_500, 50)] {
        let mut rig = Rig::new();
        let id = rig.play(request(), looped());
        rig.run_until(at(30));
        assert_eq!(rig.seek(id, SeekTo::Frame(frame)).try_recv(), Ok(Ok(())));
        rig.run_until(at(400));
        // 新しい voice は 70 ミリ秒に始まる。
        let expected: Vec<_> = (70 + first..=400)
            .step_by(100)
            .map(|ms| Notice::Looped { id, time: at(ms) })
            .collect();
        assert_eq!(rig.notices(), expected);
    }
}

#[test]
fn the_position_stays_inside_the_region_when_the_end_events_are_late() {
    let mut rig = Rig::new();
    let id = rig.play(request(), looped());
    delay_ends(&rig, true);
    for ms in 0..350 {
        rig.run_until(at(ms));
        let frame = ms as u64 * 10;
        let expected = if frame < 2_000 {
            frame
        } else {
            1_000 + (frame - 2_000) % 1_000
        };
        assert_eq!(rig.position(id), expected, "{ms}");
    }
}

#[test]
fn the_position_of_a_sound_that_ran_out_is_where_it_goes_on() {
    for late in [false, true] {
        let mut rig = Rig::new();
        let audio = Audio {
            delivered: 3,
            ..looped()
        };
        let id = rig.play(request(), audio);
        delay_ends(&rig, late);
        rig.run_until(at(170));
        assert_eq!(rig.position(id), 1_500);
        rig.deliver(id, 1);
        rig.run_until(at(300));
        // 区間の終わりの次は、区間の始まり。
        assert_eq!(rig.position(id), 1_000, "late {late}");
    }
}

#[test]
fn the_position_holds_while_paused_and_before_the_first_block() {
    let mut rig = Rig::new();
    let mut request = request();
    request.start = Position::Frame(700);
    let audio = Audio {
        delivered: 0,
        ..tune()
    };
    let id = rig.play(request, audio);
    assert_eq!(rig.position(id), 700);
    rig.deliver(id, 10);
    rig.run_until(at(60));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(500));
    assert_eq!(rig.position(id), 700 + 600 + 400);
}

/// 出力を、今の時刻から始まる新しい物に替える。`readable` なら、前の出力から位置を読む。
fn replace_output(rig: &mut Rig, readable: bool) {
    let output = SilentOutput::new(rig.now);
    let mut outputs = rig.outputs.lock().unwrap();
    outputs.attached.push(Arc::clone(&output.probe));
    drop(outputs);
    rig.core.silent = readable;
    rig.core.reapply_all(Box::new(output), false);
}

#[test]
fn a_rebuilt_voice_enters_the_middle_of_the_block_it_was_playing() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(130));
    assert_eq!(rig.set_rate(id, 50.0), Ok(()));
    assert_eq!(rig.set_balance(id, 100.0), Ok(()));
    replace_output(&mut rig, true);

    let new = voice(&rig, id);
    let ops = rig.ops();
    let Op::CreateVoice { spec, .. } = &ops[0] else {
        panic!("{ops:?}")
    };
    assert_eq!((spec.gain, spec.ratio), (0.0, 0.5));
    assert_eq!(spec.matrix, [0.0, 1.0]);
    let submit = |seq, skip_frames| Op::Submit {
        voice: new,
        seq,
        skip_frames,
    };
    assert_eq!(ops[1..3], [submit(2, 300), submit(3, 0)]);
    assert_eq!(ops.last(), Some(&Op::Start(new)));
    assert_plays_from(&rig, new, 1_300);
    assert_eq!(rig.position(id), 1_300);

    // 途中から入れたブロックの残り 20 ミリ秒は、半分の速さで 40 ミリ秒。
    rig.run_until(at(230));
    assert_eq!(rig.position(id), 1_800);
    assert_eq!(rig.core.sounds[&id].queue.len(), 8);

    // 進み具合を読めないときは、鳴らしていたブロックの頭から続ける。
    replace_output(&mut rig, false);
    assert_eq!(rig.position(id), 1_500);

    // 途中から入れたブロックを、入れた所より前へは戻さない。
    rig.run_until(at(330));
    replace_output(&mut rig, true);
    replace_output(&mut rig, false);
    assert_eq!(rig.position(id), 2_000);
}

#[test]
fn a_seek_after_a_rebuild_lands_exactly() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(130));
    replace_output(&mut rig, true);
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    assert_eq!(rig.position(id), 6_000);
    rig.run_until(at(200));
    assert_plays_from(&rig, voice(&rig, id), 6_000);
}

#[test]
fn a_sound_that_ran_out_goes_on_after_a_rebuild() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 1,
        ..tune()
    };
    let id = rig.play(request(), audio);
    rig.run_until(at(100));
    replace_output(&mut rig, true);
    assert_eq!(rig.position(id), 500);
    rig.deliver(id, 3);
    assert_plays_from(&rig, voice(&rig, id), 500);
    rig.run_until(at(130));
    assert_eq!(rig.position(id), 800);
}

#[test]
fn blocks_heard_before_a_rebuild_are_not_played_again() {
    let mut rig = Rig::new();
    let id = rig.play(request(), looped());
    delay_ends(&rig, true);
    rig.run_until(at(220));
    replace_output(&mut rig, true);
    // 届いていない終わりの合図の分の知らせも、ここで出る。
    let returned = Notice::Looped { id, time: at(220) };
    assert_eq!(rig.notices(), [returned]);
    assert_eq!(rig.position(id), 1_200);
    rig.run_until(at(300));
    assert_eq!(rig.notices(), [Notice::Looped { id, time: at(300) }]);
    assert_eq!(rig.core.sounds[&id].queue.len(), 8);

    let mut rig = Rig::new();
    let id = rig.play(request(), Audio::new(&[50]));
    delay_ends(&rig, true);
    rig.run_until(at(70));
    assert_eq!(rig.position(id), 500);
    replace_output(&mut rig, true);
    assert_eq!(rig.notices(), [ended(id, at(70), EndReason::Completed)]);
    assert_eq!(rig.ops(), []);
}

#[test]
fn a_paused_sound_is_rebuilt_without_starting() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(115));
    replace_output(&mut rig, true);
    let new = voice(&rig, id);
    rig.run_until(at(300));
    // 前の voice の絞りも引き継がない。
    assert!(!rig.ops().contains(&Op::Start(new)));
    assert!(!rig.ops().contains(&Op::Stop(new)));
    assert_eq!(rig.position(id), 1_150);
}
