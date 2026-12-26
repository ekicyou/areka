use super::reverb_tests::Step;
use super::reverb_tests::Step::{Mix, Set};
use super::reverb_tests::{BUS, RESET, after, ask, mute, reverb, sounding, steps, trace_steps};
use super::silent_tests::{long, play, request, set_device};
use super::*;
use crate::dsp::reverb_preset::native;
use crate::effects::ReverbPreset::{Cave, Forest, Hangar};
use crate::effects::{Reverb, ReverbPreset};
use crate::engine::core_test_support::*;
use crate::output::silent::{Op, Operation};
use crate::types::Ducking;

fn tail(preset: ReverbPreset) -> i64 {
    native(preset).1
}

/// `BUS` に `reverb` を付けて、100 ミリ秒の音を鳴らし終えた道具。
#[track_caller]
fn ringing(reverb: Option<Reverb>) -> Rig {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb));
    let id = rig.play(request(BUS, false), Audio::new(&[50; 2]));
    rig.run_until(at(100));
    assert_eq!(rig.notices(), [ended(id, at(100), EndReason::Completed)]);
    assert!(!rig.core.ticking);
    rig
}

/// `time` まで出力を止めず、途中で起きもせず、`time` に止める。
#[track_caller]
fn assert_suspends_at(rig: &mut Rig, time: i64) {
    assert_eq!(rig.core.next_deadline(), Some(time));
    rig.jump_to(time - 1);
    assert!(!rig.core.suspended);
    assert_eq!(rig.core.next_deadline(), Some(time));
    rig.jump_to(time);
    assert!(rig.core.suspended);
    assert_eq!(rig.ops().last(), Some(&Op::Suspend));
    assert_eq!(rig.core.next_deadline(), None);
}

fn five_seconds_after(time: i64) -> i64 {
    suspension(time).unwrap()
}

/// 系統とマスターの音量への操作（百分率）。マスターは `None`。
fn gains(rig: &Rig, seen: usize) -> Vec<(Option<Bus>, i32)> {
    let percent = |gain: f32| (gain * 100.0).round() as i32;
    let ops = rig.ops();
    assert_committed(&ops);
    ops[seen..]
        .iter()
        .filter_map(|op| match *op {
            Op::SetBusGain { bus, gain } => Some((Some(bus), percent(gain))),
            Op::SetMasterGain(gain) => Some((None, percent(gain))),
            _ => None,
        })
        .collect()
}

#[test]
fn the_output_runs_until_the_tail_has_passed() {
    let quiet = at(100);
    for (wanted, end) in [
        (reverb(Hangar, 50.0), quiet + tail(Hangar)),
        // 残響が 5 秒より短ければ、今までどおり 5 秒待つ。
        (reverb(Forest, 50.0), five_seconds_after(quiet)),
        (None, five_seconds_after(quiet)),
    ] {
        assert_suspends_at(&mut ringing(wanted), end);
    }
}

#[test]
fn the_latest_tail_of_all_buses_counts() {
    let mut rig = Rig::new();
    rig.send(ask(Bus::Voice, reverb(Hangar, 50.0)));
    rig.send(ask(BUS, reverb(Cave, 50.0)));
    rig.play(request(Bus::Voice, false), Audio::new(&[100]));
    rig.play(request(BUS, false), Audio::new(&[4_000]));
    rig.run_until(at(4_000));
    assert_suspends_at(&mut rig, at(100) + tail(Hangar));
}

#[test]
fn a_late_wake_does_not_lengthen_the_tail() {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb(Hangar, 50.0)));
    rig.play(request(BUS, false), Audio::new(&[100]));
    rig.jump_to(at(3_000));
    assert_suspends_at(&mut rig, at(100) + tail(Hangar));
}

#[test]
fn an_end_that_arrives_late_does_not_shorten_the_tail() {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb(Hangar, 50.0)));
    let ids = [(); 2].map(|_| rig.play(request(BUS, false), Audio::new(&[1_000])));
    let late = voice(&rig, ids[1]);
    rig.run_until(at(100));
    rig.stop(ids[0]).unwrap();
    rig.run_until(at(200));
    let event = OutputEvent::BlockEnded {
        voice: late,
        seq: 0,
        time: at(120),
    };
    rig.emit(0, event);
    assert_suspends_at(&mut rig, at(140) + tail(Hangar));
}

#[test]
fn a_reverb_that_could_not_be_replaced_has_no_tail() {
    let mut rig = sounding(reverb(Hangar, 100.0));
    rig.probe().lock().unwrap().fault = Some(Operation::BusReverb);
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    rig.run_until(at(200));
    rig.stop(SoundId(1)).unwrap();
    rig.run_until(at(300));
    assert_suspends_at(&mut rig, five_seconds_after(at(200)));
}

#[test]
fn a_tail_starts_when_the_tapered_voice_goes_silent() {
    for pause in [false, true] {
        let mut rig = sounding(reverb(Hangar, 50.0));
        let id = SoundId(1);
        if pause {
            rig.pause(id).unwrap();
        } else {
            rig.stop(id).unwrap();
        }
        rig.run_until(at(200));
        assert_suspends_at(&mut rig, at(140) + tail(Hangar));
        if pause {
            // 止まっていた音を捨てても、残響は始まり直さない。
            rig.stop(id).unwrap();
            assert!(rig.core.suspended);
        }
    }
}

#[test]
fn a_reverb_does_not_move_the_end_notice() {
    for wanted in [None, reverb(Hangar, 100.0)] {
        let mut rig = Rig::new();
        rig.send(ask(BUS, wanted));
        let completed = rig.play(request(BUS, false), Audio::new(&[50; 2]));
        let stopped = rig.play(request(BUS, false), long());
        rig.run_until(at(200));
        rig.stop(stopped).unwrap();
        let notices = [
            ended(completed, at(100), EndReason::Completed),
            ended(stopped, at(200), EndReason::Stopped),
        ];
        assert_eq!(rig.notices(), notices);
        rig.run_until(at(15_000));
        assert_eq!(rig.notices(), []);
    }
}

#[test]
fn volumes_move_in_steps_during_a_tail() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    let end = at(100) + tail(Hangar);
    rig.run_until(at(6_000));
    let seen = rig.ops().len();
    rig.send(Msg::Command(Command::SetBusVolume(BUS, 50.0)));
    rig.send(Msg::Command(Command::SetMasterMuted(true)));
    // 残響の無い系統は、その場で書く。
    rig.send(Msg::Command(Command::SetBusVolume(Bus::Voice, 50.0)));
    rig.run_until(at(6_100));
    assert_eq!(
        gains(&rig, seen),
        [
            (Some(BUS), 67),
            (None, 67),
            (Some(Bus::Voice), 50),
            (Some(BUS), 50),
            (None, 33),
            (None, 0),
        ]
    );
    // 動き終えたら、残響の終わりまで起きない。
    assert!(!rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), Some(end));

    let seen = rig.ops().len();
    assert_eq!(
        after(&mut rig, mute(BUS, true), 6_200),
        [(6_100, Mix(0, 67)), (6_110, Mix(0, 33)), (6_120, Mix(0, 0))]
    );
    assert_eq!(gains(&rig, seen), [(Some(BUS), 17), (Some(BUS), 0)]);
    // 聞こえなくても、残響が鳴り終わる時刻は変わらない。
    assert_suspends_at(&mut rig, end);
}

#[test]
fn a_ducked_tail_returns_in_steps_after_the_voice_ends() {
    let mut rig = Rig::new();
    rig.send(ask(Bus::Bgm, reverb(Hangar, 100.0)));
    rig.play(request(Bus::Bgm, false), Audio::new(&[400]));
    rig.play(request(Bus::Voice, false), Audio::new(&[500]));
    rig.run_until(at(499));
    assert!(rig.core.sounds.values().all(|sound| sound.bus != Bus::Bgm));
    assert!(!rig.core.ticking);
    let seen = rig.ops().len();
    rig.run_until(at(1_100));
    // 下げた 40% から 600 ミリ秒で戻る。
    let expected: Vec<_> = (41..=100).map(|gain| (Some(Bus::Bgm), gain)).collect();
    assert_eq!(gains(&rig, seen), expected);
    assert!(!rig.core.ticking);
    assert_suspends_at(&mut rig, at(400) + tail(Hangar));
}

#[test]
fn a_ducked_tail_returns_even_when_a_step_is_too_small_to_write() {
    let mut rig = Rig::new();
    let ducking = Ducking {
        release: 1_000 * 3_600_000 * MS,
        ..Ducking::default()
    };
    rig.send(Msg::Command(Command::SetDucking(ducking)));
    rig.send(ask(Bus::Bgm, reverb(Hangar, 100.0)));
    rig.play(request(Bus::Bgm, false), Audio::new(&[400]));
    rig.play(request(Bus::Voice, false), Audio::new(&[500]));
    rig.run_until(at(500));
    let seen = rig.ops().len();
    let end = at(400) + tail(Hangar);
    rig.run_until(end - 1);
    assert!(rig.core.ticking);
    assert!(gains(&rig, seen).len() > 1);
    rig.run_until(end);
    assert!(!rig.core.ticking && rig.core.suspended);
}

#[test]
fn a_volume_still_moving_when_the_tail_ends_is_settled_at_once() {
    let end = at(100) + tail(Hangar);
    for stalled in [false, true] {
        let mut rig = ringing(reverb(Hangar, 100.0));
        rig.run_until(end - 5 * MS);
        rig.probe().lock().unwrap().stalled = stalled;
        let seen = rig.ops().len();
        rig.send(mute(BUS, true));
        assert_eq!(gains(&rig, seen), [(Some(BUS), 67)]);
        assert!(rig.core.ticking && !rig.core.suspended);
        if stalled {
            assert_eq!(rig.core.next_deadline(), Some(end));
        }
        rig.run_until(end + 20 * MS);
        assert_eq!(gains(&rig, seen).last(), Some(&(Some(BUS), 0)));
        assert_eq!(steps(&rig, seen).last(), Some(&(BUS, Mix(0, 0))));
        assert!(!rig.core.ticking && rig.core.suspended);
        assert_eq!(rig.core.next_deadline(), None);
    }
}

#[test]
fn a_reverb_is_faded_before_it_is_changed_or_removed_during_a_tail() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    // 5 秒を過ぎていても、残響が残っている間は同じ。
    rig.run_until(at(6_000));
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 6_039),
        [(6_000, Mix(0, 67)), (6_010, Mix(0, 33)), (6_020, Mix(0, 0))]
    );
    let seen = rig.ops().len();
    // 新しい響きでは何も鳴っていないので、大きさはその場で書き、出力も待たずに止める。
    assert_eq!(
        trace_steps(&mut rig, seen, 6_040),
        [(6_040, Set(Some(Cave))), (6_040, Mix(0, 100))]
    );
    assert!(rig.core.suspended);

    let mut rig = ringing(reverb(Hangar, 100.0));
    assert_eq!(
        after(&mut rig, ask(BUS, None), 200),
        [
            (100, Mix(33, 67)),
            (110, Mix(67, 33)),
            (120, Mix(100, 0)),
            (140, Set(None)),
        ]
    );
    // 外した響きの残響は数えない。
    assert_suspends_at(&mut rig, five_seconds_after(at(100)));
}

#[test]
fn a_switch_during_a_tail_leaves_no_level_halfway_without_the_ticks() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    rig.probe().lock().unwrap().stalled = true;
    rig.send(ask(BUS, reverb(Cave, 40.0)));
    let seen = rig.ops().len();
    rig.send(Msg::Command(Command::SetMasterVolume(0.0)));
    assert_eq!(
        trace_steps(&mut rig, seen, 200),
        [
            (160, Mix(33, 0)),
            (160, Set(Some(Cave))),
            (160, Mix(60, 40)),
        ]
    );
    assert_eq!(gains(&rig, seen), [(None, 67), (None, 0)]);
    assert!(!rig.core.ticking);
}

#[test]
fn only_the_mix_moves_when_the_tail_keeps_its_reverb() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Hangar, 50.0)), 200),
        [(100, Mix(33, 67)), (110, Mix(50, 50))]
    );
    assert_suspends_at(&mut rig, at(100) + tail(Hangar));
}

#[test]
fn a_reverb_is_changed_at_once_after_its_tail_has_passed() {
    let mut rig = ringing(reverb(Forest, 100.0));
    rig.run_until(at(100) + tail(Forest));
    let seen = rig.ops().len();
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    let expected = [Mix(0, 0), Set(Some(Hangar)), Mix(0, 100)];
    assert_eq!(steps(&rig, seen), expected.map(|step| (BUS, step)));
    // 前に鳴った音は、新しい響きには残っていない。
    assert_suspends_at(&mut rig, five_seconds_after(at(100)));
}

#[test]
fn a_reverb_attached_after_the_sound_has_no_tail() {
    let mut rig = ringing(None);
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    let expected = [Set(Some(Hangar)), Mix(0, 100)];
    assert_eq!(steps(&rig, 0), expected.map(|step| (BUS, step)));
    assert_suspends_at(&mut rig, five_seconds_after(at(100)));
}

#[test]
fn a_reset_of_the_master_during_a_tail_fades_the_old_reverb() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    let seen = rig.ops().len();
    rig.emit(0, RESET);
    assert_eq!(steps(&rig, seen), [(BUS, Mix(0, 67))]);
    rig.run_until(at(200));
    let last = steps(&rig, seen).split_off(3);
    assert_eq!(last, [(BUS, Set(Some(Hangar))), (BUS, Mix(0, 100))]);
    assert_suspends_at(&mut rig, five_seconds_after(at(100)));
}

#[test]
fn the_clock_driven_output_counts_no_tail() {
    let mut rig = Rig::new();
    set_device(&rig, false);
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.play(request(BUS, false), Audio::new(&[100]));
    rig.run_until(at(100));
    assert!(rig.core.silent);
    assert_eq!(rig.core.next_deadline(), None);
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    rig.send(mute(BUS, true));
    assert!(!rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), None);
    assert!(rig.core.reverbs[BUS as usize].fading.is_none());
}

#[test]
fn a_tail_ends_with_the_output_that_was_lost() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    rig.lose();
    assert!(rig.core.silent);
    assert_eq!(rig.core.next_deadline(), None);
    rig.run_until(at(3_000));
    // 組み立て直した出力では、これから鳴る音の残響だけを数える。
    rig.play(request(Bus::Voice, false), Audio::new(&[100]));
    assert!(!rig.core.silent);
    rig.run_until(at(3_100));
    assert_suspends_at(&mut rig, five_seconds_after(at(3_100)));
}

/// 閉じて、片付けが終わるまでの、`BUS` の響きへの操作と、終わった時刻（ミリ秒）。
#[track_caller]
fn close(rig: &mut Rig) -> (Vec<Step>, i64) {
    let probe = rig.probe();
    let seen = probe.lock().unwrap().ops.len();
    rig.close();
    while !rig.core.is_closed() {
        let next = rig.core.next_deadline().expect("never closes");
        rig.jump_to(next);
    }
    assert_eq!(rig.core.next_deadline(), None);
    let ops = probe.lock().unwrap().ops.clone();
    assert_eq!(ops.last(), Some(&Op::DestroyMaster));
    let steps = steps(rig, seen).into_iter().filter(|(bus, _)| *bus == BUS);
    (steps.map(|(_, step)| step).collect(), (rig.now - T0) / MS)
}

#[test]
fn closing_fades_only_the_reverb() {
    let wanted = reverb(Hangar, 80.0);
    let faded = vec![Mix(20, 47), Mix(20, 13), Mix(20, 0)];
    // 残響だけが鳴っている。
    let mut rig = ringing(wanted);
    rig.run_until(at(7_000));
    assert_eq!(close(&mut rig), (faded.clone(), 7_040));
    // 音もまだ鳴っている。
    let mut rig = sounding(wanted);
    assert_eq!(close(&mut rig), (faded, 140));
}

#[test]
fn closing_ends_without_the_ticks() {
    for mut rig in [
        ringing(reverb(Hangar, 80.0)),
        sounding(reverb(Hangar, 80.0)),
    ] {
        rig.probe().lock().unwrap().stalled = true;
        assert_eq!(close(&mut rig), (vec![Mix(20, 47), Mix(20, 0)], 160));
    }
}

#[test]
fn closing_during_a_switch_keeps_the_dry_level_and_does_not_switch() {
    for preset in [None, reverb(Cave, 0.0)] {
        for mut rig in [
            ringing(reverb(Hangar, 100.0)),
            sounding(reverb(Hangar, 100.0)),
        ] {
            rig.send(ask(BUS, preset));
            rig.run_until(at(105));
            let (steps, end) = close(&mut rig);
            let dry = 33;
            assert_eq!(steps, [Mix(dry, 33), Mix(dry, 0)]);
            assert!(end <= 145, "{end}");
        }
    }
}

#[test]
fn closing_attaches_no_reverb_to_a_quiet_bus() {
    let mut rig = sounding(None);
    let seen = rig.ops().len();
    let request = ask(Bus::Ambient, reverb(Cave, 100.0));
    rig.core.handle(request, rig.now);
    assert_eq!(close(&mut rig), (vec![], 140));
    assert_eq!(steps(&rig, seen), []);
}

#[test]
fn closing_during_a_stalled_switch_waits_for_one_deadline() {
    let mut rig = sounding(reverb(Hangar, 100.0));
    rig.probe().lock().unwrap().stalled = true;
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    rig.run_until(at(130));
    // 響きの絞りは 160 で諦めるが、音の絞りは閉じた時刻から数える。
    let (steps, end) = close(&mut rig);
    assert_eq!((steps, end), (vec![Mix(0, 0)], 190));
}

#[test]
fn closing_waits_for_nothing_when_no_tail_is_heard() {
    let muted = {
        let mut rig = ringing(reverb(Hangar, 100.0));
        rig.send(mute(BUS, true));
        rig.run_until(at(200));
        rig
    };
    let dry = ringing(reverb(Hangar, 0.0));
    let passed = {
        let mut rig = ringing(reverb(Forest, 100.0));
        rig.run_until(at(100) + tail(Forest));
        rig
    };
    let suspended = {
        let mut rig = ringing(reverb(Hangar, 100.0));
        rig.run_until(at(20_000));
        assert!(rig.core.suspended);
        rig
    };
    let silent = {
        let mut rig = Rig::new();
        set_device(&rig, false);
        rig.send(ask(BUS, reverb(Hangar, 100.0)));
        play(&mut rig, BUS);
        rig.run_until(at(100));
        rig
    };
    let mut unused = Rig::new();
    unused.send(ask(BUS, reverb(Hangar, 100.0)));
    unused.prepare_output();
    for mut rig in [muted, dry, passed, suspended, unused] {
        let now = (rig.now - T0) / MS;
        assert_eq!(close(&mut rig), (vec![], now));
    }
    let mut rig = silent;
    rig.close();
    assert!(rig.core.is_closed());
}

#[test]
fn losing_the_output_ends_the_fade_of_a_closing_tail() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    rig.close();
    assert!(!rig.core.is_closed());
    rig.lose();
    assert!(rig.core.is_closed());
}

#[test]
fn a_new_sound_during_a_tail_keeps_the_reverb() {
    let mut rig = ringing(reverb(Hangar, 100.0));
    rig.run_until(at(6_000));
    let seen = rig.ops().len();
    play(&mut rig, BUS);
    rig.run_until(at(6_100));
    assert_eq!(steps(&rig, seen), []);
    assert_eq!(gains(&rig, seen), []);
}
