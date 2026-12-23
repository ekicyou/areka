use std::sync::mpsc::channel;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::engine::ReplySender;
use crate::engine::core_test_support::Act::{Create, Gain, Start};
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::{DEVICE_INVALIDATED, Op, Operation};
use crate::types::{Ducking, Fade, PlayRequest, SeekTo};

pub(super) fn request(bus: Bus, paused: bool) -> PlayRequest {
    let mut request = PlayRequest::new("a.wav", bus);
    request.paused = paused;
    request
}

/// 40 秒の音声。
pub(super) fn long() -> Audio {
    Audio::new(&[50; 800])
}

pub(super) fn play(rig: &mut Rig, bus: Bus) -> SoundId {
    rig.play(request(bus, false), long())
}

pub(super) fn set_device(rig: &Rig, present: bool) {
    rig.outputs.lock().unwrap().fails = !present;
}

pub(super) fn attempts(rig: &Rig) -> Vec<i64> {
    let outputs = rig.outputs.lock().unwrap();
    outputs.attempts.iter().map(|t| (t - T0) / MS).collect()
}

pub(super) fn attached(rig: &Rig) -> usize {
    rig.outputs.lock().unwrap().attached.len()
}

/// `INFO` 以上の記録の、重さと文と HRESULT。
pub(super) fn lines(logs: &[CapturedEvent]) -> Vec<(Level, String, Option<String>)> {
    logs.iter()
        .filter(|log| log.level <= Level::INFO)
        .map(|log| {
            let hresult = log.field("hresult").map(str::to_owned);
            (log.level, log.message().to_owned(), hresult)
        })
        .collect()
}

pub(super) fn lost(code: i32) -> (Level, String, Option<String>) {
    let message = "[mixer] no audio output is available; continuing without sound";
    let hresult = format!("{:?}", HRESULT(code));
    (Level::WARN, message.into(), Some(hresult))
}

pub(super) fn back() -> (Level, String, Option<String>) {
    let message = "[mixer] the audio output is back";
    (Level::INFO, message.into(), None)
}

/// 今の出力で動いている voice。
pub(super) fn running(rig: &Rig) -> Vec<VoiceId> {
    let mut running = Vec::new();
    for op in rig.ops() {
        match op {
            Op::Start(voice) => running.push(voice),
            Op::Stop(voice) | Op::DestroyVoice(voice) => running.retain(|&other| other != voice),
            _ => {}
        }
    }
    running
}

/// 鳴り始めてから 1 度失い、まだ戻らない道具。音は 130 ミリ秒まで鳴っていた。
pub(super) fn silenced() -> (Rig, SoundId) {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(130));
    set_device(&rig, false);
    rig.lose();
    (rig, id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Lost,
    VoiceError,
    TaperingVoiceError,
    Write,
    Fault(Operation),
    Stall,
}

/// 3,000 ミリ秒に、`way` の道で出力を失わせる。
fn break_output(rig: &mut Rig, way: Way) {
    let voice_error = |voice| OutputEvent::VoiceError {
        voice,
        code: DEVICE_INVALIDATED.0,
    };
    match way {
        Way::Lost => rig.lose(),
        Way::VoiceError => {
            let voice = running(rig)[0];
            rig.emit(0, voice_error(voice));
        }
        Way::TaperingVoiceError => {
            let id = SoundId(2);
            let voice = voice(rig, id);
            assert_eq!(rig.stop(id), Ok(()));
            rig.emit(0, voice_error(voice));
        }
        Way::Write => {
            let code = DEVICE_INVALIDATED.0;
            let operation = "commit the changes";
            rig.emit(0, OutputEvent::Failed { code, operation });
        }
        Way::Fault(operation) => {
            rig.probe().lock().unwrap().fault = Some(operation);
            match operation {
                Operation::Stop => assert_eq!(rig.pause(SoundId(2)), Ok(())),
                _ => drop(play(rig, Bus::Voice)),
            }
        }
        Way::Stall => rig.probe().lock().unwrap().stalled = true,
    }
}

#[test]
fn every_way_of_losing_the_output_keeps_the_sounds_going_in_silence() {
    for way in [
        Way::Lost,
        Way::VoiceError,
        Way::TaperingVoiceError,
        Way::Write,
        Way::Fault(Operation::Create),
        Way::Fault(Operation::Submit),
        Way::Fault(Operation::Start),
        Way::Fault(Operation::Stop),
        Way::Stall,
    ] {
        let mut rig = Rig::new();
        let id = play(&mut rig, Bus::Bgm);
        play(&mut rig, Bus::Ambient);
        rig.run_until(at(3_020));
        rig.notices();
        set_device(&rig, false);
        let (gone, logs) = capture(|| {
            break_output(&mut rig, way);
            let first = attempts(&rig).len();
            while attempts(&rig).len() == first && attempts(&rig).len() < 2 {
                let next = rig.core.next_deadline().unwrap();
                rig.jump_to(next);
                assert!(rig.now < at(10_000), "{way:?} is never found");
            }
            (rig.now - T0) / MS
        });
        let (code, by) = match way {
            // ERROR_TIMEOUT
            Way::Stall => (0x8007_05B4_u32 as i32, 4_020),
            Way::Fault(Operation::Stop) => (DEVICE_INVALIDATED.0, 3_060),
            _ => (DEVICE_INVALIDATED.0, 3_020),
        };
        assert_eq!(lines(&logs), [lost(code)], "{way:?}");
        if way == Way::Write {
            let error = logs.iter().find_map(|log| log.field("error"));
            assert!(error.unwrap().starts_with("failed to commit the changes"));
        }
        assert!(gone <= by, "{way:?}: {gone}");
        // 気付いた時に鳴っていたブロックの頭から続く。
        let from = match way {
            Way::Stall => 30_000,
            _ => gone / 50 * 500,
        };
        assert_eq!(rig.position(id), from as u64, "{way:?}");

        let ((), logs) = capture(|| rig.run_until(at(gone + 5_000)));
        assert_eq!(lines(&logs), [], "{way:?}");
        assert_eq!(rig.position(id), (from + 50_000) as u64, "{way:?}");
        assert_eq!(attempts(&rig), [0, gone, gone + 2_000, gone + 4_000]);

        set_device(&rig, true);
        let ((), logs) = capture(|| rig.run_until(at(gone + 10_000)));
        assert_eq!(lines(&logs), [back()], "{way:?}");
        assert_eq!(rig.position(id), (from + 100_000) as u64, "{way:?}");
        assert_eq!(attempts(&rig).len(), 5, "{way:?}");
        assert!(running(&rig).contains(&voice(&rig, id)), "{way:?}");
        let ended: Vec<_> = rig.notices();
        assert_eq!(
            ended.len(),
            usize::from(way == Way::TaperingVoiceError),
            "{way:?}"
        );
    }
}

#[test]
fn a_missing_device_is_logged_once_and_tried_every_2_seconds() {
    let mut rig = Rig::new();
    set_device(&rig, false);
    let (id, logs) = capture(|| {
        let id = play(&mut rig, Bus::Bgm);
        play(&mut rig, Bus::Voice);
        rig.run_until(at(7_000));
        id
    });
    // ERROR_NOT_FOUND
    assert_eq!(lines(&logs), [lost(0x8007_0490_u32 as i32)]);
    assert_eq!(attempts(&rig), [0, 2_000, 4_000, 6_000]);
    assert_eq!(rig.position(id), 70_000);
    set_device(&rig, true);
    let ((), logs) = capture(|| rig.run_until(at(9_000)));
    assert_eq!(lines(&logs), [back()]);
    let voice = voice(&rig, id);
    assert_eq!(rig.samples(voice)[0], 80_000.0);
}

#[test]
fn a_lost_device_is_replaced_at_once_when_another_is_present() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(3_020));
    let ((), logs) = capture(|| rig.lose());
    assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)]);
    assert_eq!(attempts(&rig), [0, 3_020]);
    assert_eq!(rig.position(id), 30_000);
    assert_eq!(running(&rig), [voice(&rig, id)]);
    // 戻ったと記録するのは、新しい出力が進んでから。
    let ((), logs) = capture(|| rig.run_until(at(3_030)));
    assert_eq!(lines(&logs), [back()]);
}

#[test]
fn the_assembly_time_passes_for_the_sounds_too() {
    let (mut rig, id) = silenced();
    let short = rig.play(request(Bus::Voice, false), Audio::new(&[2_000]));
    let fade = Fade {
        target: 0.0,
        duration: 100 * MS,
        at: at(2_100),
        stop_at_end: true,
    };
    let faded = play(&mut rig, Bus::Ambient);
    assert_eq!(rig.fade(faded, fade), Ok(()));
    set_device(&rig, true);
    rig.outputs.lock().unwrap().takes = 300 * MS;
    let tried = attempts(&rig).last().unwrap() + 2_000;
    rig.run_until(at(tried));
    assert_eq!(attached(&rig), 2);
    // 失ったときは 100 ミリ秒の所へ戻っている。
    let now = tried + 300;
    assert_eq!(rig.position(id), ((now - 30) * 10) as u64);
    let expected = [
        ended(short, at(2_130), EndReason::Completed),
        ended(faded, at(2_200), EndReason::Stopped),
    ];
    assert_eq!(rig.notices(), expected);
}

#[test]
fn sounds_rise_from_silence_on_the_returned_output() {
    let (mut rig, id) = silenced();
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 10.0)));
    rig.send(Msg::Command(Command::SetMasterVolume(20.0)));
    set_device(&rig, true);
    rig.run_until(at(1_999));
    assert_eq!(attached(&rig), 1);
    while attached(&rig) == 1 {
        let next = rig.core.next_deadline().unwrap();
        rig.jump_to(next);
    }
    let from = (rig.now - T0) / MS;
    let new = voice(&rig, id);
    let acts = trace(&mut rig, 0, from + 100);
    let expected = [
        (from, new, Create(0)),
        (from, new, Start),
        (from, new, Gain(33)),
        (from + 10, new, Gain(67)),
        (from + 20, new, Gain(100)),
    ];
    assert_eq!(acts, expected);
    let ops = rig.ops();
    let level = |op: &Op| matches!(op, Op::SetBusGain { .. } | Op::SetMasterGain(_));
    let levels: Vec<_> = ops.iter().filter(|op| level(op)).cloned().collect();
    let bus = Op::SetBusGain {
        bus: Bus::Bgm,
        gain: 0.1,
    };
    // 段を踏まず、voice を始める前に、今の値を 1 回だけ書く。
    assert_eq!(levels, [bus, Op::SetMasterGain(0.2)]);
    let start = ops.iter().position(|op| *op == Op::Start(new));
    assert!(ops.iter().rposition(level) < start);
    assert!(!rig.core.ticking);
}

#[test]
fn what_an_old_output_was_waiting_for_does_not_reach_the_new_one() {
    let (mut rig, id) = silenced();
    let slow = Fade {
        target: 0.0,
        duration: 100_000 * MS,
        at: at(130),
        stop_at_end: false,
    };
    assert_eq!(rig.fade(id, slow), Ok(()));
    set_device(&rig, true);
    rig.outputs.lock().unwrap().takes = 300 * MS;
    rig.run_until(at(1_999));
    // 前の出力に書いて、効かせる前に替わる値。
    let (sender, _answer) = channel();
    let reply = ReplySender(sender);
    rig.now = at(2_000);
    let rate = 100.0;
    let rate = Msg::Command(Command::SetRate { id, rate, reply });
    rig.core.handle(rate, rig.now);
    rig.prepare_output();
    assert_eq!(attached(&rig), 2);
    let new = voice(&rig, id);
    let gains = |rig: &Rig| {
        let ops = rig.ops().into_iter();
        ops.filter(|op| matches!(op, Op::SetVoiceGain { voice, .. } if *voice == new))
            .count()
    };
    assert_eq!(gains(&rig), 1);
    // 組み立ての間に無音の側で受けた合図を、新しい出力の区切りと数えない。
    rig.prepare_output();
    assert_eq!(gains(&rig), 1);

    assert_committed(&rig.ops());
}

#[test]
fn settings_changed_in_silence_and_the_new_format_reach_the_returned_output() {
    let (mut rig, id) = silenced();
    assert_eq!(rig.set_rate(id, 50.0), Ok(()));
    assert_eq!(rig.set_balance(id, 100.0), Ok(()));
    set_device(&rig, true);
    rig.outputs.lock().unwrap().channels = Some(1);
    rig.run_until(at(3_000));
    let ops = rig.ops();
    let Op::CreateVoice { spec, .. } = &ops[0] else {
        panic!("{ops:?}")
    };
    assert_eq!((spec.ratio, &spec.matrix[..]), (0.5, &[0.5][..]));
    let seen = rig.ops().len();
    assert_eq!(rig.set_balance(id, 0.0), Ok(()));
    let matrix = Op::SetVoiceMatrix {
        voice: voice(&rig, id),
        matrix: vec![1.0],
    };
    assert_eq!(rig.ops()[seen], matrix);
}

#[test]
fn paused_sounds_stay_at_their_place_and_ask_for_no_device() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    let prepared = rig.play(request(Bus::Voice, true), long());
    rig.run_until(at(110));
    assert_eq!(rig.pause(id), Ok(()));
    rig.run_until(at(120));
    set_device(&rig, false);
    // 絞りの途中で失う。
    rig.lose();
    assert_eq!(rig.core.next_deadline(), None);
    rig.run_until(at(60_000));
    assert_eq!(attempts(&rig), [0]);
    assert_eq!((rig.position(id), rig.position(prepared)), (1_000, 0));

    // 鳴らす音ができたら、鳴らす前に試す。
    set_device(&rig, true);
    rig.outputs.lock().unwrap().takes = 400 * MS;
    assert_eq!(rig.resume(prepared), Ok(()));
    assert_eq!(attempts(&rig), [0, 60_000]);
    assert_eq!((rig.position(id), rig.position(prepared)), (1_000, 0));
    let new = voice(&rig, prepared);
    let acts = trace(&mut rig, 0, 60_500);
    let voiced: Vec<_> = acts.into_iter().filter(|act| act.1 == new).collect();
    // 本来の始まりには、上がりが入らない。
    let whole = |act: &(i64, VoiceId, Act)| act.2 == Start || act.2 == Gain(100);
    assert!(voiced[1..].iter().all(whole), "{voiced:?}");
    assert_eq!(running(&rig), [new]);
    assert_eq!(rig.position(id), 1_000);
}

#[test]
fn events_of_an_old_output_are_discarded() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(3_020));
    let old = voice(&rig, id);
    let late = [
        OutputEvent::BlockEnded {
            voice: old,
            seq: 60,
            time: at(3_020),
        },
        OutputEvent::Tick { time: at(3_020) },
        OutputEvent::VoiceError {
            voice: old,
            code: -1,
        },
        OutputEvent::Lost { code: -1 },
    ];
    rig.lose();
    assert_eq!(attached(&rig), 2);
    let (ops, position) = (rig.ops(), rig.position(id));
    for event in late {
        let ((), logs) = capture(|| rig.emit(0, event));
        assert_eq!(lines(&logs), [], "{event:?}");
        assert_eq!(rig.ops(), ops, "{event:?}");
        assert_eq!(rig.position(id), position);
    }
    // 無音の間に届いても同じ。
    set_device(&rig, false);
    rig.lose();
    let position = rig.position(id);
    for event in late {
        let ((), logs) = capture(|| rig.emit(1, event));
        assert_eq!(lines(&logs), [], "{event:?}");
    }
    assert_eq!(rig.position(id), position);
    assert_eq!(rig.notices(), []);
}

#[test]
fn a_second_report_of_the_same_loss_does_nothing() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(3_020));
    let events = Arc::clone(&rig.outputs.lock().unwrap().events[0]);
    let voice = voice(&rig, id);
    events(OutputEvent::Lost { code: -1 });
    events(OutputEvent::VoiceError { voice, code: -2 });
    let ((), logs) = capture(|| {
        rig.lose();
        rig.run_until(at(3_030));
    });
    assert_eq!(lines(&logs), [lost(-1), back()]);
    assert_eq!(attached(&rig), 2);
}

#[test]
fn a_loss_that_meets_the_end_ends_the_sound_once() {
    let end = |voice| OutputEvent::BlockEnded {
        voice,
        seq: 1,
        time: at(100),
    };
    for (end_first, lost_first) in [(true, false), (false, true), (false, false)] {
        let mut rig = Rig::new();
        let id = rig.play(request(Bus::Bgm, false), Audio::new(&[50, 50]));
        let voice = voice(&rig, id);
        rig.run_until(at(90));
        rig.now = at(100);
        rig.probe().lock().unwrap().stalled = true;
        set_device(&rig, false);
        let events = Arc::clone(&rig.outputs.lock().unwrap().events[0]);
        let lost = OutputEvent::Lost { code: -1 };
        if end_first {
            events(end(voice));
        }
        if lost_first {
            events(lost);
            events(end(voice));
        }
        rig.emit(0, lost);
        rig.emit(0, end(voice));
        rig.run_until(at(1_000));
        // 終わりが先に届いていなければ、最後のブロックを無音で鳴らし直す。
        let time = if end_first || lost_first { 100 } else { 150 };
        assert_eq!(rig.notices(), [ended(id, at(time), EndReason::Completed)]);
        assert!(rig.core.sounds.is_empty());
    }
}

#[test]
fn seeks_survive_a_loss() {
    // 前の voice の絞りを待つ間に失う。
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(100));
    set_device(&rig, false);
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(at(110));
    rig.lose();
    rig.run_until(at(210));
    assert_eq!(rig.position(id), 7_000);

    // 読み手の答えを待つ間に失っても、それまで鳴り続ける。
    let mut rig = Rig::new();
    let mut audio = long();
    audio.seeks_late = true;
    let id = rig.play(request(Bus::Bgm, false), audio);
    rig.run_until(at(100));
    set_device(&rig, false);
    let answer = rig.seek(id, SeekTo::Frame(6_000));
    rig.lose();
    rig.run_until(at(200));
    assert_eq!(rig.position(id), 2_000);
    rig.answer(id);
    assert_eq!(answer.try_recv(), Ok(Ok(())));
    assert_eq!(rig.position(id), 6_000);
    set_device(&rig, true);
    rig.run_until(at(3_000));
    let voice = voice(&rig, id);
    assert_eq!(running(&rig), [voice]);
    assert_eq!(attached(&rig), 2);
}

#[test]
fn a_seek_right_after_a_failed_voice_lands_exactly() {
    let (mut rig, id) = silenced();
    let mut outputs = rig.outputs.lock().unwrap();
    outputs.fails = false;
    outputs.fault = Some(Operation::Create);
    drop(outputs);
    let mut position = rig.position(id);
    let mut last = rig.now;
    // 組み立てられても鳴らせない出力では、位置は戻らず、時間どおりに進み続ける。
    let ((), logs) = capture(|| {
        while attached(&rig) < 4 {
            let next = rig.core.next_deadline().unwrap();
            rig.jump_to(next);
            position += ((rig.now - last) / MS * 10) as u64;
            last = rig.now;
            assert_eq!(rig.position(id), position);
        }
    });
    assert_eq!(lines(&logs), []);
    assert_eq!(attempts(&rig), [0, 2_000, 4_000, 6_000]);
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(rig.now + 140 * MS);
    assert_eq!(rig.position(id), 7_000);
}

#[test]
fn a_seek_answered_after_a_failed_return_lands_exactly() {
    for refused in [false, true] {
        let mut rig = Rig::new();
        let mut audio = long();
        audio.seeks_late = true;
        let id = rig.play(request(Bus::Bgm, false), audio);
        rig.run_until(at(120));
        set_device(&rig, false);
        rig.lose();
        rig.run_until(at(1_980));
        let _answer = rig.seek(id, SeekTo::Frame(6_000));
        let mut outputs = rig.outputs.lock().unwrap();
        (outputs.fails, outputs.fault) = (false, Some(Operation::Create));
        drop(outputs);
        rig.run_until(at(2_000));
        let position = rig.position(id);
        assert_eq!((attached(&rig), position), (2, 19_800));
        if refused {
            let mut readers = rig.readers.lock().unwrap();
            let reader = readers.running.get_mut(&id).unwrap();
            reader.refuse(Error::NotSeekable);
        }
        rig.answer(id);
        let from = if refused { position } else { 6_000 };
        assert_eq!(rig.position(id), from);
        rig.run_until(at(2_100));
        assert_eq!(rig.position(id), from + 1_000);
    }
}

#[test]
fn an_operation_refused_in_silence_is_logged_and_not_taken_for_a_loss() {
    let (mut rig, _) = silenced();
    let error = OutputError::new(DEVICE_INVALIDATED, "refused");
    let ((), logs) = capture(|| {
        rig.core.output_failed(error);
        rig.run_until(at(1_000));
    });
    let levels: Vec<_> = lines(&logs).into_iter().map(|line| line.0).collect();
    assert_eq!(levels, [Level::ERROR]);
}

#[test]
fn an_output_that_fails_as_soon_as_it_is_assembled_is_tried_every_2_seconds() {
    for fault in [Operation::Create, Operation::Submit, Operation::Start] {
        let mut rig = Rig::new();
        rig.outputs.lock().unwrap().fault = Some(fault);
        let (ids, logs) = capture(|| {
            let ids = [Bus::Bgm, Bus::Voice].map(|bus| play(&mut rig, bus));
            rig.run_until(at(7_000));
            ids
        });
        assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)], "{fault:?}");
        assert_eq!(attempts(&rig), [0, 2_000, 4_000, 6_000], "{fault:?}");
        assert_eq!(ids.map(|id| rig.position(id)), [70_000; 2]);
        rig.outputs.lock().unwrap().fault = None;
        let ((), logs) = capture(|| rig.run_until(at(8_020)));
        assert_eq!(lines(&logs), [back()], "{fault:?}");
        assert_eq!(running(&rig), ids.map(|id| voice(&rig, id)));
    }
}

#[test]
fn a_failed_restart_opens_the_device_again_before_the_sound_starts() {
    for resume in [false, true] {
        let mut rig = Rig::new();
        let prepared = rig.play(request(Bus::Bgm, true), long());
        rig.run_until(at(6_000));
        rig.probe().lock().unwrap().fault = Some(Operation::Resume);
        rig.outputs.lock().unwrap().takes = 400 * MS;
        let (id, logs) = capture(|| {
            if resume {
                assert_eq!(rig.resume(prepared), Ok(()));
                prepared
            } else {
                play(&mut rig, Bus::Voice)
            }
        });
        assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)]);
        let voice = voice(&rig, id);
        assert_eq!(running(&rig), [voice]);
        assert_eq!(rig.position(id), 0);
        assert_eq!(rig.samples(voice)[0], 0.0);
        let ((), logs) = capture(|| rig.run_until(at(6_500)));
        assert_eq!(lines(&logs), [back()]);
        assert_eq!(rig.position(id), 1_000);
        assert_eq!(rig.notices(), []);
        // 始め直しに失敗した後も、鳴らす音が無くなれば、また止まる。
        assert_eq!(rig.stop(id), Ok(()));
        rig.run_until(at(12_000));
        assert_eq!(rig.ops().last(), Some(&Op::Suspend));
    }
}

#[test]
fn a_suspended_output_that_is_lost_waits_for_a_sound() {
    let mut rig = Rig::new();
    rig.prepare_output();
    rig.run_until(at(6_000));
    let ((), logs) = capture(|| rig.lose());
    assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)]);
    assert_eq!(rig.core.next_deadline(), None);
    rig.run_until(at(20_000));
    assert_eq!(attempts(&rig), [0]);
    let (id, logs) = capture(|| {
        let id = play(&mut rig, Bus::Bgm);
        assert_eq!(attempts(&rig), [0, 20_000]);
        rig.run_until(at(20_020));
        id
    });
    assert_eq!(lines(&logs), [back()]);
    assert_eq!(rig.stop(id), Ok(()));
    // 戻った出力も、鳴らす音が無ければ止める。
    rig.run_until(at(30_000));
    assert_eq!(rig.ops().last(), Some(&Op::Suspend));
    assert_eq!(rig.core.next_deadline(), None);
}

#[test]
fn nothing_wakes_the_engine_in_silence_without_a_sound() {
    let (mut rig, id) = silenced();
    let tried = attempts(&rig).len();
    assert_eq!(rig.stop(id), Ok(()));
    rig.run_until(at(300));
    assert_eq!(rig.core.next_deadline(), None);
    // 前の試しから 2 秒たつまでは、すぐには試さない。
    play(&mut rig, Bus::Bgm);
    assert_eq!(attempts(&rig).len(), tried);
}

#[test]
fn stopping_and_fading_sounds_end_once_across_a_loss() {
    let mut rig = Rig::new();
    let stopped = play(&mut rig, Bus::Bgm);
    let faded = play(&mut rig, Bus::Bgm);
    let fade = Fade {
        target: 0.0,
        duration: 200 * MS,
        at: at(0),
        stop_at_end: true,
    };
    assert_eq!(rig.fade(faded, fade), Ok(()));
    rig.run_until(at(100));
    set_device(&rig, false);
    assert_eq!(rig.stop(stopped), Ok(()));
    rig.lose();
    assert!(rig.core.tapering.is_empty());
    rig.run_until(at(3_000));
    let expected = [
        ended(stopped, at(100), EndReason::Stopped),
        ended(faded, at(200), EndReason::Stopped),
    ];
    assert_eq!(rig.notices(), expected);
    assert_eq!(rig.core.next_deadline(), None);
}

#[test]
fn the_effect_limit_holds_when_the_33rd_fails_to_start() {
    let mut rig = Rig::new();
    let ids: Vec<_> = (0..32).map(|_| play(&mut rig, Bus::Effect)).collect();
    rig.run_until(at(100));
    set_device(&rig, false);
    rig.probe().lock().unwrap().fault = Some(Operation::Start);
    // 2 つを、間に音量を書かずに続けて鳴らす。
    let late = Audio {
        delivered: 0,
        ..long()
    };
    let new = [0; 2].map(|_| rig.play(request(Bus::Effect, false), late.clone()));
    rig.deliver_together(&new, 8);
    let expected = [ids[0], ids[1]].map(|id| ended(id, at(100), EndReason::Stopped));
    assert_eq!(rig.notices(), expected);
    let sounding = rig.core.sounds.values().filter(|sound| sound.started);
    assert_eq!(sounding.count(), 32);
}

#[test]
fn ducking_goes_on_through_silence_and_back() {
    let mut rig = Rig::new();
    let ducking = Ducking {
        depth: 0.0,
        attack: 4_000 * MS,
        release: 0,
    };
    rig.send(Msg::Command(Command::SetDucking(ducking)));
    play(&mut rig, Bus::Bgm);
    play(&mut rig, Bus::Voice);
    rig.run_until(at(100));
    set_device(&rig, false);
    rig.lose();
    set_device(&rig, true);
    rig.run_until(at(1_990));
    assert_eq!(attached(&rig), 1);
    rig.run_until(at(2_000));
    assert_eq!(attached(&rig), 2);
    let ops = rig.ops();
    let gain = ops.iter().find_map(|op| match op {
        Op::SetBusGain {
            bus: Bus::Bgm,
            gain,
        } => Some(*gain),
        _ => None,
    });
    assert!((gain.unwrap() - 0.4975).abs() < 1e-5, "{gain:?}");
}

#[test]
fn a_voice_first_heard_in_silence_ducks_the_bgm() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    rig.run_until(at(100));
    set_device(&rig, false);
    rig.probe().lock().unwrap().fault = Some(Operation::Create);
    play(&mut rig, Bus::Voice);
    let ratio = rig.core.duck.ratio;
    assert_eq!((ratio.to, ratio.start), (40.0, at(100)));
}

#[test]
fn the_watch_ignores_everything_that_is_not_to_move() {
    // 一時停止・途切れ・読み込み中の音しか無ければ、起きもしない。
    let mut rig = Rig::new();
    let dry = Audio {
        delivered: 1,
        ..long()
    };
    let loading = Audio {
        delivered: 0,
        ..long()
    };
    let id = rig.play(request(Bus::Bgm, false), dry);
    rig.play(request(Bus::Bgm, false), loading);
    let paused = play(&mut rig, Bus::Voice);
    rig.run_until(at(100));
    assert_eq!(rig.pause(paused), Ok(()));
    let ((), logs) = capture(|| {
        rig.run_until(at(900));
        assert_eq!(rig.core.next_deadline(), None);
        rig.run_until(at(10_000));
        // 鳴り始めたばかりの voice は、そこから 1 秒待つ。
        rig.probe().lock().unwrap().stalled = true;
        rig.deliver(id, 1);
        rig.run_until(at(11_000) - 1);
    });
    assert_eq!(lines(&logs), []);
    assert_eq!(attached(&rig), 1);
    rig.run_until(at(11_000));
    assert_eq!(attached(&rig), 2);
}

#[test]
fn the_watch_forgives_a_late_wake_up_and_a_restart() {
    let mut rig = Rig::new();
    let id = rig.play(request(Bus::Bgm, false), Audio::new(&[40_000]));
    let ((), logs) = capture(|| {
        rig.jump_to(at(9_000));
        assert_eq!(rig.core.next_deadline(), Some(at(10_000)));
        rig.run_until(at(9_500));
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(20_000));
        assert_eq!(rig.ops().last(), Some(&Op::Suspend));
        assert_eq!(rig.resume(id), Ok(()));
        rig.run_until(at(23_000));
    });
    assert_eq!(lines(&logs), []);
    assert_eq!(attached(&rig), 1);
}

#[test]
fn one_moving_voice_is_enough_for_the_watch() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    for _ in 0..6 {
        let id = play(&mut rig, Bus::Voice);
        rig.run_until(rig.now + 700 * MS);
        assert_eq!(rig.stop(id), Ok(()));
    }
    // 1 秒に 1 フレームも進まない音が、ほかに鳴っていてもよい。
    let mut crawling = long();
    crawling.info.sample_rate = 1;
    let mut slow = request(Bus::Ambient, false);
    slow.rate = 50.0;
    let slow = rig.play(slow, crawling.clone());
    rig.run_until(rig.now + 3_000 * MS);
    assert_eq!(attached(&rig), 1);
    // 時計で進む出力は、進まなくても疑わない。
    let (mut quiet, id) = silenced();
    assert_eq!(quiet.stop(id), Ok(()));
    let mut request = request(Bus::Ambient, false);
    request.rate = 50.0;
    quiet.play(request, crawling);
    let ((), logs) = capture(|| quiet.run_until(at(1_900)));
    assert_eq!(lines(&logs), []);
    assert_eq!(rig.stop(slow), Ok(()));
    // どれも進まなければ、失っている。
    rig.probe().lock().unwrap().stalled = true;
    rig.run_until(rig.now + 1_100 * MS);
    assert_eq!(attached(&rig), 2);
}

#[test]
fn an_output_that_stops_ticking_without_a_sound_is_still_suspended() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(100));
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Bgm, 80.0)));
    rig.probe().lock().unwrap().stalled = true;
    assert_eq!(rig.stop(id), Ok(()));
    rig.run_until(at(200));
    assert!(!rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), suspension(at(100)));
}
