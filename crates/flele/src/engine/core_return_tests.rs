use std::sync::mpsc::channel;

use log_capture_kit::capture;

use super::silent_tests::{
    attached, attempts, back, lines, long, lost, play, request, running, set_device, silenced,
};
use super::*;
use crate::engine::ReplySender;
use crate::engine::core_test_support::*;
use crate::output::silent::{DEVICE_INVALIDATED, Operation};
use crate::types::{Fade, SeekTo};

/// 鳴っている途中の 100 ミリ秒に失い、組み立てに 690 ミリ秒掛かる道具。ループする音と、
/// 2 回目の組み立ての間（5,200 ミリ秒）に鳴り終わる音を、`rate` の速さで鳴らしている。
fn slow_assembly(rate: f32) -> (Rig, SoundId, SoundId) {
    let mut rig = Rig::new();
    let mut request = request(Bus::Bgm, false);
    request.rate = rate;
    let mut audio = Audio::new(&[50; 20]);
    audio.loops_to = Some(0);
    let looping = rig.play(request.clone(), audio);
    let blocks = (104.0 * rate / 100.0) as usize;
    let ending = rig.play(request, Audio::new(&vec![50; blocks]));
    rig.run_until(at(100));
    assert_eq!(rig.notices(), []);
    set_device(&rig, false);
    rig.outputs.lock().unwrap().takes = 690 * MS;
    (rig, looping, ending)
}

/// 時刻 `ms` の、1 秒の長さでループする音の位置。
fn looped_position(ms: i64, rate: f32) -> u64 {
    (ms as f64 * 10.0 * f64::from(rate) / 100.0) as u64 % 10_000
}

#[test]
fn sounds_keep_time_while_the_engine_waits_for_slow_assemblies() {
    for rate in [100.0, 400.0] {
        let (mut rig, looping, ending) = slow_assembly(rate);
        let ((), logs) = capture(|| {
            rig.lose();
            rig.run_until(at(7_020));
        });
        // 読み手より先へ進んだ分を、途切れとして記録しない。
        assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)], "{rate}");
        assert_eq!(attempts(&rig), [0, 2_000, 4_690], "{rate}");
        assert_eq!(rig.position(looping), looped_position(7_020, rate));

        set_device(&rig, true);
        let ((), logs) = capture(|| rig.run_until(at(12_020)));
        assert_eq!(lines(&logs), [back()], "{rate}");
        assert_eq!(attempts(&rig), [0, 2_000, 4_690, 7_380], "{rate}");
        assert_eq!(rig.position(looping), looped_position(12_020, rate));
        assert_eq!(running(&rig), [voice(&rig, looping)], "{rate}");

        let every = (100_000.0 / rate) as i64;
        let mut expected: Vec<_> = (1..=12_000 / every)
            .map(|turn| Notice::Looped {
                id: looping,
                time: at(turn * every),
            })
            .collect();
        let end = expected
            .iter()
            .position(|notice| matches!(notice, Notice::Looped { time, .. } if *time > at(5_200)));
        expected.insert(end.unwrap(), ended(ending, at(5_200), EndReason::Completed));
        assert_eq!(rig.notices(), expected, "{rate}");
    }
}

#[test]
fn the_returned_output_waits_for_the_blocks_the_assembly_held_back() {
    let (mut rig, looping, _) = slow_assembly(100.0);
    rig.lose();
    set_device(&rig, true);
    rig.run_until(at(2_000));
    // 組み立ての間に進んだ先から鳴る。
    assert_eq!(attached(&rig), 2);
    assert!(!rig.core.silent);
    let voice = voice(&rig, looping);
    assert_eq!(rig.samples(voice)[0], looped_position(2_690, 100.0) as f32);
    rig.run_until(at(2_700));
    assert_eq!(rig.position(looping), looped_position(2_700, 100.0));
}

#[test]
fn an_output_that_omits_the_sound_effect_still_brings_the_sound_back() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    rig.run_until(at(130));
    rig.outputs.lock().unwrap().fault = Some(Operation::SoundEffect);
    rig.lose();
    rig.run_until(at(5_000));
    assert_eq!(attached(&rig), 2);
    assert!(!rig.core.silent);
    assert_eq!(running(&rig), [voice(&rig, id)]);
    // 失った時に鳴っていたブロックの頭（100 ミリ秒）から続く。
    assert_eq!(rig.position(id), 49_700);
}

#[test]
fn commands_sent_during_the_assembly_work_on_the_advanced_position() {
    let (sender, _answers) = channel();
    for case in 0..3 {
        let mut rig = Rig::new();
        let id = play(&mut rig, Bus::Bgm);
        rig.run_until(at(100));
        rig.lose();
        let reply = ReplySender(sender.clone());
        let command = match case {
            0 => Command::Pause { id, reply },
            1 => Command::SetRate {
                id,
                rate: 200.0,
                reply,
            },
            _ => Command::Seek {
                id,
                to: SeekTo::Frame(6_000),
                reply,
            },
        };
        let mut outputs = rig.outputs.lock().unwrap();
        outputs.takes = 690 * MS;
        outputs.during.push(Msg::Command(command));
        drop(outputs);
        rig.run_until(at(2_000));
        assert_eq!(rig.now, at(2_690));
        assert!(!rig.core.silent, "{case}");
        rig.run_until(at(2_790));
        let expected = [26_900, 28_900, 7_000][case];
        assert_eq!(rig.position(id), expected, "{case}");
    }
}

#[test]
fn a_sound_resumed_without_a_block_in_silence_is_not_logged_and_catches_up() {
    let (mut rig, _) = silenced();
    let dry = Audio {
        delivered: 1,
        ..long()
    };
    let id = rig.play(request(Bus::Voice, true), dry);
    rig.run_until(at(200));
    let ((), logs) = capture(|| {
        assert_eq!(rig.resume(id), Ok(()));
        rig.run_until(at(300));
        assert_eq!(rig.pause(id), Ok(()));
        rig.run_until(at(400));
        assert_eq!(rig.position(id), 500);
        assert_eq!(rig.resume(id), Ok(()));
        rig.run_until(at(500));
        rig.deliver(id, 100);
    });
    assert_eq!(lines(&logs), []);
    // 止めていた 340 ミリ秒から 400 ミリ秒までの分は、進まない。
    assert_eq!(rig.position(id), 2_400);
}

#[test]
fn a_fade_that_ends_during_a_failed_assembly_stops_the_sound_on_time() {
    let (mut rig, id) = silenced();
    assert_eq!(rig.stop(id), Ok(()));
    let fade = Fade {
        target: 0.0,
        duration: 100 * MS,
        at: at(2_200),
        stop_at_end: true,
    };
    // 組み立ての間に、読み手からは何も届かない。
    let faded = rig.play(request(Bus::Ambient, false), Audio::new(&[10_000]));
    assert_eq!(rig.fade(faded, fade), Ok(()));
    rig.notices();
    rig.outputs.lock().unwrap().takes = 690 * MS;
    rig.run_until(at(2_000));
    assert_eq!(rig.now, at(2_690));
    assert_eq!(rig.notices(), [ended(faded, at(2_300), EndReason::Stopped)]);
    rig.run_until(at(2_800));
    assert!(rig.core.tapering.is_empty());
}

#[test]
fn a_reader_that_sends_nothing_holds_the_return_for_half_a_second_at_most() {
    for stopped in [false, true] {
        let mut rig = Rig::new();
        let id = play(&mut rig, Bus::Bgm);
        let dry = Audio {
            delivered: 2,
            ..long()
        };
        let stuck = rig.play(request(Bus::Ambient, false), dry);
        rig.run_until(at(130));
        set_device(&rig, false);
        rig.lose();
        set_device(&rig, true);
        let ((), logs) = capture(|| {
            rig.run_until(at(2_000));
            assert_eq!(attached(&rig), 2);
            if stopped {
                // 待たせている音が無くなれば、すぐに据える。
                assert!(rig.core.silent);
                assert_eq!(rig.stop(stuck), Ok(()));
            } else {
                while rig.core.silent {
                    let next = rig.core.next_deadline().unwrap();
                    rig.jump_to(next);
                }
                assert_eq!(rig.now, at(2_500));
            }
            assert!(!rig.core.silent);
            rig.run_until(at(3_000));
        });
        assert_eq!(lines(&logs), [back()], "{stopped}");
        assert_eq!(attached(&rig), 2);
        assert_eq!(rig.position(id), 29_700);
        assert!(running(&rig).contains(&voice(&rig, id)));
    }
}

#[test]
fn an_output_that_cannot_play_when_it_is_put_in_place_late_is_tried_2_seconds_later() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    let dry = Audio {
        delivered: 2,
        ..long()
    };
    rig.play(request(Bus::Ambient, false), dry);
    rig.run_until(at(130));
    rig.outputs.lock().unwrap().fault = Some(Operation::Create);
    rig.lose();
    rig.run_until(at(2_000));
    assert_eq!(attached(&rig), 2);
    rig.jump_to(at(4_500));
    assert!(rig.core.silent && rig.core.returning.is_none());
    rig.run_until(at(6_500) - 1);
    assert_eq!(attempts(&rig), [0, 2_000]);
    rig.run_until(at(6_500));
    assert_eq!(attempts(&rig), [0, 2_000, 6_500]);
}

#[test]
fn an_output_lost_before_it_is_used_is_tried_again() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    let dry = Audio {
        delivered: 2,
        ..long()
    };
    rig.play(request(Bus::Ambient, false), dry);
    rig.run_until(at(130));
    set_device(&rig, false);
    rig.lose();
    set_device(&rig, true);
    let ((), logs) = capture(|| {
        rig.run_until(at(2_200));
        assert_eq!(attached(&rig), 2);
        rig.lose();
        rig.run_until(at(4_000) - 1);
    });
    assert_eq!(lines(&logs), []);
    assert!(rig.core.silent);
    assert_eq!(attempts(&rig), [0, 2_000]);
    assert_eq!(rig.position(id), 39_699);
    // 捨てた出力から遅れて届く合図を、次の出力の物と取り違えない。
    let ((), logs) = capture(|| {
        rig.run_until(at(4_200));
        rig.emit(1, OutputEvent::Lost { code: -1 });
        rig.run_until(at(5_000));
    });
    assert_eq!(lines(&logs), [back()]);
    assert_eq!(attempts(&rig), [0, 2_000, 4_000]);
    assert!(!rig.core.silent);
    assert_eq!(rig.position(id), 49_700);
}

#[test]
fn a_returned_output_that_never_moves_is_found_and_logged_once() {
    for immediate in [true, false] {
        let mut rig = Rig::new();
        let id = play(&mut rig, Bus::Bgm);
        rig.run_until(at(3_020));
        rig.outputs.lock().unwrap().stalled = true;
        set_device(&rig, immediate);
        let ((), logs) = capture(|| {
            rig.lose();
            rig.run_until(at(4_000));
            set_device(&rig, true);
            rig.run_until(at(12_000));
        });
        assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)], "{immediate}");
        // 動かないことに 1 秒で気付き、前の試しから 2 秒おきに試す。
        let tries = [0, 3_020, 5_020, 7_020, 9_020, 11_020];
        assert_eq!(attempts(&rig), tries, "{immediate}");
        assert!(!rig.core.silent, "{immediate}");
        rig.run_until(at(12_020));
        assert!(rig.core.silent, "{immediate}");

        rig.outputs.lock().unwrap().stalled = false;
        let ((), logs) = capture(|| rig.run_until(at(14_000)));
        assert_eq!(lines(&logs), [back()], "{immediate}");
        assert_eq!(attempts(&rig).len(), 7, "{immediate}");
        assert_eq!(running(&rig), [voice(&rig, id)], "{immediate}");
    }
}

#[test]
fn a_sound_that_starts_on_a_stalled_output_does_not_hide_the_stall() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Bgm);
    rig.run_until(at(3_000));
    rig.probe().lock().unwrap().stalled = true;
    let ((), logs) = capture(|| {
        rig.run_until(at(3_900));
        play(&mut rig, Bus::Effect);
        rig.run_until(at(4_000) - 1);
    });
    assert_eq!(lines(&logs), []);
    assert_eq!(attached(&rig), 1);
    rig.run_until(at(4_000));
    assert_eq!(attached(&rig), 2);
}

#[test]
fn the_watch_starts_again_when_none_of_the_watched_voices_is_left() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Bgm);
    let loading = Audio {
        delivered: 0,
        ..long()
    };
    let next = rig.play(request(Bus::Effect, false), loading);
    rig.run_until(at(3_000));
    rig.probe().lock().unwrap().stalled = true;
    rig.run_until(at(3_900));
    // 見ていた voice が無くなるのと、次の voice が始まるのを、同じ区切りで見る。
    let (sender, _answer) = channel();
    let reply = ReplySender(sender);
    rig.core
        .handle(Msg::Command(Command::Stop { id, reply }), rig.now);
    rig.deliver(next, 8);
    rig.run_until(at(4_900) - 1);
    assert_eq!(attached(&rig), 1);
    rig.run_until(at(4_900));
    assert_eq!(attached(&rig), 2);
}

/// 失った後、デバイスは戻っているが、鳴らす音が無いので、まだ組み立てていない道具。
fn waiting_for_a_sound() -> Rig {
    let (mut rig, id) = silenced();
    assert_eq!(rig.stop(id), Ok(()));
    set_device(&rig, true);
    rig.run_until(at(2_200));
    assert_eq!(attached(&rig), 1);
    rig
}

#[test]
fn sounds_that_end_within_a_block_prove_that_the_output_is_back() {
    let mut rig = waiting_for_a_sound();
    let short = |rig: &mut Rig| rig.play(request(Bus::Effect, false), Audio::new(&[30]));
    let ((), logs) = capture(|| {
        for _ in 0..5 {
            short(&mut rig);
            rig.run_until(rig.now + 40 * MS);
        }
    });
    assert_eq!(lines(&logs), [back()]);
    assert_eq!(attached(&rig), 2);
    assert_eq!(rig.notices().len(), 6);
    let ((), logs) = capture(|| {
        short(&mut rig);
        rig.lose();
    });
    assert_eq!(lines(&logs), [lost(DEVICE_INVALIDATED.0)]);
}

#[test]
fn a_block_that_ends_while_its_voice_tapers_proves_that_the_output_is_back() {
    let mut rig = waiting_for_a_sound();
    let id = play(&mut rig, Bus::Effect);
    // 見張りが 2 度目に見る前に止める。
    rig.now += 45 * MS;
    let ((), logs) = capture(|| {
        assert_eq!(rig.stop(id), Ok(()));
        assert_eq!(rig.core.tapering.len(), 1);
        rig.run_until(rig.now + 10 * MS);
    });
    assert_eq!(lines(&logs), [back()]);
}
