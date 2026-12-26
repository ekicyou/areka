use std::sync::mpsc::channel;

use log_capture_kit::capture;

use self::Step::{Mix, Set};
use super::silent_tests::{attached, lines, long, play, request, set_device};
use super::*;
use crate::dsp::reverb_preset::native;
use crate::effects::ReverbPreset::{Cave, Forest, Hangar};
use crate::effects::{Reverb, ReverbPreset};
use crate::engine::core_test_support::*;
use crate::output::silent::{DEVICE_INVALIDATED, Op, Operation};

pub(super) const BUS: Bus = Bus::Effect;

/// 響きへの操作。大きさ（元の音、響き）は百分率の整数に丸める。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    Mix(i32, i32),
    Set(Option<ReverbPreset>),
}

fn step(op: &Op) -> Option<(Bus, Step)> {
    let percent = |gain: f32| (gain * 100.0).round() as i32;
    match *op {
        Op::SetBusReverb { bus, preset } => Some((bus, Set(preset))),
        Op::SetBusMix { bus, dry, wet } => Some((bus, Mix(percent(dry), percent(wet)))),
        _ => None,
    }
}

/// 最後に組み立てた出力の、`seen` 番からの響きへの操作。
#[track_caller]
pub(super) fn steps(rig: &Rig, seen: usize) -> Vec<(Bus, Step)> {
    let ops = rig.ops();
    assert_committed(&ops);
    ops[seen..].iter().filter_map(step).collect()
}

/// 締め切りのたびに起こしながら `until` ミリ秒まで進め、`BUS` の響きへの操作を時刻（ミリ秒）と返す。
/// ほかの系統には、操作が無いことを確かめる。
#[track_caller]
pub(super) fn trace_steps(rig: &mut Rig, mut seen: usize, until: i64) -> Vec<(i64, Step)> {
    let mut traced = Vec::new();
    loop {
        for (bus, step) in steps(rig, seen) {
            assert_eq!(bus, BUS);
            traced.push(((rig.now - T0) / MS, step));
        }
        seen = rig.ops().len();
        if rig.now >= at(until) {
            return traced;
        }
        let next = rig.core.next_deadline().unwrap_or(i64::MAX);
        rig.jump_to(next.clamp(rig.now, at(until)));
    }
}

pub(super) fn reverb(preset: ReverbPreset, mix: f32) -> Option<Reverb> {
    Some(Reverb { preset, mix })
}

pub(super) fn ask(bus: Bus, reverb: Option<Reverb>) -> Msg {
    Msg::Command(Command::SetReverb(bus, reverb))
}

pub(super) fn mute(bus: Bus, muted: bool) -> Msg {
    Msg::Command(Command::SetBusMuted(bus, muted))
}

/// `msg` を渡してから `until` ミリ秒までの、`BUS` の響きへの操作。
#[track_caller]
pub(super) fn after(rig: &mut Rig, msg: Msg, until: i64) -> Vec<(i64, Step)> {
    let seen = rig.ops().len();
    rig.send(msg);
    trace_steps(rig, seen, until)
}

/// `BUS` に `reverb` を付けて、音を 100 ミリ秒まで鳴らした道具。
pub(super) fn sounding(reverb: Option<Reverb>) -> Rig {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb));
    play(&mut rig, BUS);
    rig.run_until(at(100));
    rig
}

fn set_fault(rig: &Rig, fault: Option<Operation>) {
    rig.probe().lock().unwrap().fault = fault;
}

pub(super) const RESET: OutputEvent = OutputEvent::EffectReset { voice: None };

#[test]
fn a_reverb_is_attached_changed_and_removed_within_100_ms_while_a_sound_plays() {
    let mut rig = sounding(None);
    assert_eq!(steps(&rig, 0), []);
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 200),
        [
            (100, Set(Some(Cave))),
            (100, Mix(67, 33)),
            (110, Mix(33, 67)),
            (120, Mix(0, 100)),
        ]
    );
    // 大きさが 0 に着いた区切りが終わってから替える。
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 300),
        [
            (200, Mix(0, 67)),
            (210, Mix(0, 33)),
            (220, Mix(0, 0)),
            (240, Set(Some(Hangar))),
            (240, Mix(0, 33)),
            (250, Mix(0, 67)),
            (260, Mix(0, 100)),
        ]
    );
    // 外すと元の音の大きさが 1 に戻るので、先に 1 へ上げておく。
    assert_eq!(
        after(&mut rig, ask(BUS, None), 400),
        [
            (300, Mix(33, 67)),
            (310, Mix(67, 33)),
            (320, Mix(100, 0)),
            (340, Set(None)),
        ]
    );
    // 移り終えたら、区切りの合図では起きない。
    assert!(!rig.core.ticking);
}

#[test]
fn a_change_of_the_mix_keeps_the_reverb() {
    let mut rig = sounding(reverb(Cave, 30.0));
    assert_eq!(steps(&rig, 0), [(BUS, Set(Some(Cave))), (BUS, Mix(70, 30))]);
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Cave, 90.0)), 200),
        [(100, Mix(37, 63)), (110, Mix(10, 90))]
    );
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Cave, 0.0)), 300),
        [(200, Mix(43, 57)), (210, Mix(77, 23)), (220, Mix(100, 0))]
    );
    assert_eq!(after(&mut rig, ask(BUS, reverb(Cave, 0.0)), 400), []);
}

#[test]
fn the_newest_request_wins_during_a_switch() {
    let ask = |preset| ask(BUS, reverb(preset, 100.0));
    // 替えている途中で戻せば、在る響きのまま続ける。
    let mut rig = sounding(reverb(Cave, 100.0));
    assert_eq!(
        after(&mut rig, ask(Hangar), 115),
        [(100, Mix(0, 67)), (110, Mix(0, 33))]
    );
    assert_eq!(
        after(&mut rig, ask(Cave), 200),
        [(115, Mix(0, 100))],
        "one quantum moves from the level it began with"
    );
    // 1 度やめた絞りの回数は、次の切り替えに数えない。
    let switched = after(&mut rig, ask(Hangar), 300);
    assert_eq!(switched[3], (240, Set(Some(Hangar))));

    // 種類がさらに変わっても、絞りはやり直さない。
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(Hangar));
    rig.run_until(at(130));
    assert_eq!(
        after(&mut rig, ask(Forest), 200),
        [
            (140, Set(Some(Forest))),
            (140, Mix(0, 33)),
            (150, Mix(0, 67)),
            (160, Mix(0, 100)),
        ]
    );
}

#[test]
fn a_removal_and_a_request_during_each_other_never_jump() {
    // 外している途中で同じ種類を頼めば、在る響きのまま続ける。
    let mut rig = sounding(reverb(Cave, 100.0));
    let mut traced = after(&mut rig, ask(BUS, None), 125);
    traced.extend(after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 200));
    assert_eq!(
        traced,
        [
            (100, Mix(33, 67)),
            (110, Mix(67, 33)),
            (120, Mix(100, 0)),
            (125, Mix(33, 67)),
            (130, Mix(0, 100)),
        ]
    );

    // 別の種類なら、絞りの残りで替える。元の音は、まだ下がっている途中でよい。
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(BUS, None));
    rig.run_until(at(130));
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 200),
        [
            (130, Mix(67, 0)),
            (140, Set(Some(Hangar))),
            (140, Mix(33, 33)),
            (150, Mix(0, 67)),
            (160, Mix(0, 100)),
        ]
    );

    // 替えている途中で外すなら、元の音が 1 に着いてから外す。
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.run_until(at(130));
    let seen = rig.ops().len();
    rig.send(ask(BUS, None));
    // 同じ頼みのくり返しでは、絞りをやり直さない。
    rig.run_until(at(150));
    rig.send(ask(BUS, None));
    assert_eq!(steps(&rig, seen).len(), 3);
    assert_eq!(
        trace_steps(&mut rig, seen, 200).pop(),
        Some((170, Set(None)))
    );
    assert_eq!(
        steps(&rig, seen),
        [
            (BUS, Mix(33, 0)),
            (BUS, Mix(67, 0)),
            (BUS, Mix(100, 0)),
            (BUS, Set(None)),
        ]
    );
}

#[test]
fn a_switch_ends_without_the_ticks() {
    for (to, set, end) in [
        (reverb(Hangar, 100.0), Some(Hangar), (0, 0)),
        (None, None, (100, 0)),
    ] {
        let mut rig = sounding(reverb(Cave, 100.0));
        rig.probe().lock().unwrap().stalled = true;
        let traced = after(&mut rig, ask(BUS, to), 159);
        assert_eq!(traced.len(), 1, "{traced:?}");
        assert_eq!(rig.core.next_deadline(), Some(at(160)));
        let seen = rig.ops().len();
        let traced = trace_steps(&mut rig, seen, 200);
        // 残りの段は踏めないので、1 回で着かせてから替える。
        assert_eq!(traced[..2], [(160, Mix(end.0, end.1)), (160, Set(set))]);
    }
}

#[test]
fn a_mute_silences_the_reverb_together_with_the_bus() {
    let mut rig = sounding(reverb(Cave, 100.0));
    assert_eq!(
        after(&mut rig, mute(BUS, true), 200),
        [(100, Mix(0, 67)), (110, Mix(0, 33)), (120, Mix(0, 0))]
    );
    // ミュートの間も替えられ、解くまで聞こえない。
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 300),
        [(240, Set(Some(Hangar)))]
    );
    assert_eq!(
        after(&mut rig, mute(BUS, false), 400),
        [(300, Mix(0, 33)), (310, Mix(0, 67)), (320, Mix(0, 100))]
    );
}

#[test]
fn a_mute_is_one_commit_even_when_another_bus_switches() {
    let mut rig = Rig::new();
    for bus in [Bus::Ambient, BUS] {
        rig.send(ask(bus, reverb(Cave, 100.0)));
        play(&mut rig, bus);
    }
    for (muted, switched) in [(Bus::Ambient, BUS), (BUS, Bus::Ambient)] {
        rig.run_until(rig.now + 100 * MS);
        rig.send(ask(switched, reverb(Hangar, 100.0)));
        rig.run_until(rig.now + 35 * MS);
        let seen = rig.ops().len();
        rig.core.handle(mute(muted, true), rig.now);
        rig.run_until(rig.now + 5 * MS);
        let ops = rig.ops();
        let set = Op::SetBusReverb {
            bus: switched,
            preset: Some(Hangar),
        };
        assert!(ops[seen..].contains(&set));
        let groups: Vec<_> = ops[seen..].split(|op| *op == Op::Commit).collect();
        let lowers = |ops: &[Op]| {
            let gain = |op: &Op| matches!(op, Op::SetBusGain { bus, .. } if *bus == muted);
            let mix = |op: &Op| matches!(op, Op::SetBusMix { bus, .. } if *bus == muted);
            (ops.iter().any(gain), ops.iter().any(mix))
        };
        let lowered: Vec<_> = groups.into_iter().map(lowers).collect();
        assert!(lowered.contains(&(true, true)), "{lowered:?}");
        assert!(!lowered.contains(&(false, true)), "{lowered:?}");
        rig.send(ask(switched, reverb(Cave, 100.0)));
        rig.send(mute(muted, false));
    }
}

#[test]
fn without_a_sound_a_switch_is_done_at_once_and_wakes_nothing() {
    let mut rig = Rig::new();
    // 出力が無ければ、覚えておくだけにする。
    rig.send(ask(BUS, reverb(Forest, 100.0)));
    assert_eq!(attached(&rig), 0);
    assert_eq!(rig.core.next_deadline(), None);
    rig.prepare_output();
    let forest = [(BUS, Set(Some(Forest))), (BUS, Mix(0, 100))];
    assert_eq!(steps(&rig, 0), forest);
    for suspended in [false, true] {
        if suspended {
            rig.run_until(at(6_000));
        }
        assert_eq!(rig.core.suspended, suspended);
        let deadline = rig.core.next_deadline();
        for (wanted, expected) in [
            (
                reverb(Cave, 40.0),
                vec![Mix(0, 0), Set(Some(Cave)), Mix(60, 40)],
            ),
            (reverb(Cave, 70.0), vec![Mix(30, 70)]),
            (None, vec![Mix(100, 0), Set(None)]),
            (reverb(Forest, 100.0), vec![Set(Some(Forest)), Mix(0, 100)]),
        ] {
            let seen = rig.ops().len();
            rig.send(ask(BUS, wanted));
            assert_eq!(
                steps(&rig, seen),
                Vec::from_iter(expected.into_iter().map(|step| (BUS, step)))
            );
            assert!(!rig.ops()[seen..].contains(&Op::Resume));
            assert_eq!(rig.core.next_deadline(), deadline);
        }
    }
}

#[test]
fn a_sound_that_starts_with_the_request_does_not_hear_the_switch() {
    let mut rig = sounding(reverb(Cave, 100.0));
    let id = SoundId(1);
    assert_eq!(rig.pause(id), Ok(()));
    // 前の音の残響が鳴り終わっている。
    rig.run_until(at(4_500));
    let seen = rig.ops().len();
    rig.core.handle(ask(BUS, reverb(Hangar, 100.0)), rig.now);
    assert_eq!(rig.resume(id), Ok(()));
    let loading = Audio {
        delivered: 0,
        ..long()
    };
    let other = rig.play(request(Bus::Ambient, false), loading);
    rig.core
        .handle(ask(Bus::Ambient, reverb(Forest, 50.0)), rig.now);
    rig.deliver(other, 1);
    rig.run_until(at(4_600));
    let ops = rig.ops();
    assert_committed(&ops);
    let ops = ops[seen..].iter().filter_map(|op| match op {
        Op::Start(_) => Some(None),
        op => step(op).map(Some),
    });
    assert_eq!(
        Vec::from_iter(ops),
        [
            Some((BUS, Mix(0, 0))),
            Some((BUS, Set(Some(Hangar)))),
            Some((BUS, Mix(0, 100))),
            None,
            Some((Bus::Ambient, Set(Some(Forest)))),
            Some((Bus::Ambient, Mix(50, 50))),
            None,
        ]
    );
}

#[test]
fn a_switch_goes_on_in_the_tail_when_the_last_sound_ends() {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    rig.play(request(BUS, false), Audio::new(&[50; 2]));
    rig.run_until(at(85));
    assert_eq!(
        after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 300),
        [
            (85, Mix(0, 67)),
            (90, Mix(0, 33)),
            (100, Mix(0, 0)),
            (120, Set(Some(Hangar))),
            (120, Mix(0, 100)),
        ]
    );
    // 次の切り替えは、途中だった絞りを引き継がない。
    play(&mut rig, BUS);
    let switched = after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 400);
    assert_eq!(switched[3], (340, Set(Some(Cave))));
}

#[test]
fn a_switch_that_the_last_tail_outran_leaves_nothing_to_the_next_one() {
    let mut rig = Rig::new();
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    let waiting = rig.play(request(BUS, true), long());
    rig.play(request(BUS, false), Audio::new(&[100]));
    let end = at(100) + native(Cave).1;
    rig.run_until(end - 35 * MS);
    let seen = rig.ops().len();
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.run_until(end - 1);
    let faded = [Mix(0, 67), Mix(0, 33), Mix(0, 0)];
    assert_eq!(steps(&rig, seen), faded.map(|step| (BUS, step)));

    // 残響が鳴り終わるのと同じ区切りで、頼みを戻し、別の音を鳴らし、もう 1 度頼む。
    let seen = rig.ops().len();
    rig.now = end;
    rig.core.on_deadline(rig.now);
    let (sender, answer) = channel();
    let reply = crate::engine::ReplySender(sender);
    for msg in [
        ask(BUS, reverb(Cave, 100.0)),
        Msg::Command(Command::Resume { id: waiting, reply }),
        ask(BUS, reverb(Hangar, 100.0)),
    ] {
        rig.core.inbox.send(msg).unwrap();
    }
    rig.jump_to(end);
    assert_eq!(answer.try_recv().unwrap(), Ok(()));
    let ops = rig.ops();
    let batch = ops[seen..].iter().filter_map(|op| match op {
        Op::Start(_) => Some(None),
        op => step(op).map(|(_, step)| Some(step)),
    });
    assert_eq!(
        Vec::from_iter(batch),
        [Some(Mix(0, 100)), None, Some(Mix(0, 67))]
    );
    let seen = rig.ops().len();
    rig.run_until(end + 100 * MS);
    let switched = [
        Mix(0, 33),
        Mix(0, 0),
        Set(Some(Hangar)),
        Mix(0, 33),
        Mix(0, 67),
        Mix(0, 100),
    ];
    assert_eq!(steps(&rig, seen), switched.map(|step| (BUS, step)));
}

fn told(act: impl FnOnce()) -> usize {
    let ((), logs) = capture(act);
    let lines = lines(&logs);
    let hresult = Some(format!("{DEVICE_INVALIDATED:?}"));
    for line in &lines {
        assert!(line.1.contains("could not apply an audio effect"));
        assert_eq!(line.2, hresult);
    }
    lines.len()
}

#[test]
fn a_reverb_that_cannot_be_attached_leaves_the_sound_as_it_was() {
    let mut rig = Rig::new();
    let id = rig.play(request(BUS, false), Audio::new(&[50; 10]));
    rig.run_until(at(100));
    set_fault(&rig, Some(Operation::BusReverb));
    let logs = told(|| {
        // 元の音は 1 のままなので、何も書かない。
        let traced = after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 200);
        assert_eq!(traced, []);
        assert_eq!(after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 250), []);
    });
    assert_eq!(logs, 1);

    // 同じ種類のままでは試し直さず、種類が変われば試し直す。
    set_fault(&rig, None);
    assert_eq!(after(&mut rig, ask(BUS, reverb(Hangar, 60.0)), 300), []);
    let traced = after(&mut rig, ask(BUS, reverb(Cave, 30.0)), 400);
    assert_eq!(traced, [(300, Set(Some(Cave))), (300, Mix(70, 30))]);
    rig.run_until(at(600));
    assert_eq!(rig.notices(), [ended(id, at(500), EndReason::Completed)]);
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 1);
}

#[test]
fn a_reverb_that_cannot_be_replaced_gives_way_to_the_plain_sound() {
    let mut rig = sounding(reverb(Cave, 100.0));
    set_fault(&rig, Some(Operation::BusReverb));
    let logs = told(|| {
        assert_eq!(
            after(&mut rig, ask(BUS, reverb(Hangar, 100.0)), 200),
            [
                (100, Mix(0, 67)),
                (110, Mix(0, 33)),
                (120, Mix(0, 0)),
                (140, Mix(33, 0)),
                (150, Mix(67, 0)),
                (160, Mix(100, 0)),
            ]
        );
    });
    assert_eq!(logs, 1);
    set_fault(&rig, None);
    // 前の種類も、もう使えるとは見なさずに作り直す。
    let traced = after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 300);
    assert_eq!(traced[3], (240, Set(Some(Cave))));
    assert_eq!(traced.last(), Some(&(260, Mix(0, 100))));
}

#[test]
fn a_reverb_that_cannot_be_removed_stays_silent() {
    let mut rig = sounding(reverb(Cave, 100.0));
    set_fault(&rig, Some(Operation::BusReverb));
    let logs = told(|| {
        let traced = after(&mut rig, ask(BUS, None), 200);
        assert_eq!(traced.last(), Some(&(120, Mix(100, 0))));
    });
    assert_eq!(logs, 1);
    set_fault(&rig, None);
    assert_eq!(after(&mut rig, ask(BUS, None), 300), []);
    // 残っている響きは使わず、新しい物に替える。
    let traced = after(&mut rig, ask(BUS, reverb(Cave, 100.0)), 400);
    assert_eq!(
        traced,
        [
            (300, Mix(67, 0)),
            (310, Mix(33, 0)),
            (320, Mix(0, 0)),
            (340, Set(Some(Cave))),
            (340, Mix(0, 33)),
            (350, Mix(0, 67)),
            (360, Mix(0, 100)),
        ]
    );
}

/// 今の出力の、最初の voice を始めるまでの、響きへの操作。
fn steps_before_the_first_start(rig: &Rig) -> Vec<(Bus, Step)> {
    let ops = rig.ops();
    assert_committed(&ops);
    let start = ops.iter().position(|op| matches!(op, Op::Start(_)));
    ops[..start.unwrap()].iter().filter_map(step).collect()
}

#[test]
fn a_new_output_gets_the_reverbs_before_the_first_voice() {
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(Bus::Bgm, reverb(Forest, 50.0)));
    // 替えている途中で失っても、新しい出力では、いちばん新しい頼みから始まる。
    rig.run_until(at(3_000));
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.run_until(at(3_015));
    rig.lose();
    let both = |preset| {
        [
            (Bus::Bgm, Set(Some(Forest))),
            (Bus::Bgm, Mix(50, 50)),
            (BUS, Set(Some(preset))),
            (BUS, Mix(0, 100)),
        ]
    };
    assert_eq!(attached(&rig), 2);
    assert_eq!(steps_before_the_first_start(&rig), both(Hangar));
    rig.run_until(at(3_100));
    assert_eq!(steps(&rig, 0), both(Hangar));

    // 失っている間の頼みは、断られも記録されもせず、戻った出力に効く。
    rig.run_until(at(6_000));
    set_device(&rig, false);
    rig.lose();
    assert!(rig.core.silent);
    let logs = told(|| {
        for wanted in [None, reverb(Cave, 100.0), reverb(Forest, 10.0)] {
            rig.send(ask(BUS, wanted));
            rig.run_until(rig.now + 100 * MS);
            assert!(!rig.core.ticking);
        }
        rig.send(ask(BUS, reverb(Cave, 100.0)));
    });
    assert_eq!(logs, 0);
    set_device(&rig, true);
    rig.run_until(at(9_000));
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 3);
    assert_eq!(steps_before_the_first_start(&rig), both(Cave));
    assert_eq!(steps(&rig, 0), both(Cave));
}

#[test]
fn a_new_output_tries_the_failed_reverbs_again() {
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().fault = Some(Operation::BusReverb);
    let logs = told(|| {
        rig.send(ask(BUS, reverb(Cave, 100.0)));
        rig.send(ask(Bus::Voice, reverb(Cave, 100.0)));
        play(&mut rig, BUS);
        rig.run_until(at(3_000));
    });
    assert_eq!(logs, 1);
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 1);
    assert_eq!(steps(&rig, 0), []);

    let logs = capture(|| rig.lose()).1;
    assert_eq!(lines(&logs).len(), 1, "only the loss");
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 2);
    rig.run_until(at(6_000));
    rig.outputs.lock().unwrap().fault = None;
    rig.lose();
    assert_eq!(
        steps_before_the_first_start(&rig),
        [
            (Bus::Voice, Set(Some(Cave))),
            (Bus::Voice, Mix(0, 100)),
            (BUS, Set(Some(Cave))),
            (BUS, Mix(0, 100)),
        ]
    );
}

#[test]
fn a_reverb_is_not_tried_on_an_output_that_is_already_lost() {
    let mut rig = Rig::new();
    let loading = Audio {
        delivered: 0,
        ..long()
    };
    let id = rig.play(request(BUS, false), loading);
    set_fault(&rig, Some(Operation::BusReverb));
    rig.core.handle(ask(BUS, reverb(Cave, 100.0)), rig.now);
    let code = DEVICE_INVALIDATED.0;
    let lost = Msg::Output {
        from: 0,
        event: OutputEvent::Lost { code },
    };
    rig.core.handle(lost, rig.now);
    let logs = capture(|| rig.deliver(id, 1)).1;
    assert_eq!(lines(&logs).len(), 1, "only the loss");
}

#[test]
fn a_reset_of_the_master_renews_every_reverb() {
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(Bus::Voice, reverb(Forest, 50.0)));
    let seen = rig.ops().len();
    let voice = Some(voice(&rig, SoundId(1)));
    rig.emit(0, OutputEvent::EffectReset { voice });
    assert_eq!(steps(&rig, seen), []);

    // 鳴っていない系統はその場で、鳴っている系統は絞ってから、同じ種類の新しい物に替える。
    rig.emit(0, RESET);
    let idle = [Mix(50, 0), Set(Some(Forest)), Mix(50, 50)].map(|step| (Bus::Voice, step));
    assert_eq!(steps(&rig, seen)[..3], idle);
    assert_eq!(steps(&rig, seen)[3..], [(BUS, Mix(0, 67))]);
    let seen = rig.ops().len();
    assert_eq!(
        trace_steps(&mut rig, seen, 200),
        [
            (110, Mix(0, 33)),
            (120, Mix(0, 0)),
            (140, Set(Some(Cave))),
            (140, Mix(0, 33)),
            (150, Mix(0, 67)),
            (160, Mix(0, 100)),
        ]
    );
}

#[test]
fn a_reset_of_the_master_during_a_switch_does_not_restart_it() {
    let mut rig = sounding(reverb(Cave, 100.0));
    let seen = rig.ops().len();
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.run_until(at(125));
    rig.emit(0, RESET);
    // 壊れた響きには、もう戻らない。
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    rig.run_until(at(200));
    let sets = steps(&rig, seen)
        .into_iter()
        .filter(|(_, step)| matches!(step, Set(_)));
    assert_eq!(Vec::from_iter(sets), [(BUS, Set(Some(Cave)))]);
    let seen = rig.ops().len();
    // 外している途中で壊れても、道は外す。
    rig.send(ask(BUS, None));
    rig.run_until(at(215));
    assert!(!steps(&rig, seen).contains(&(BUS, Set(None))));
    let seen = rig.ops().len();
    rig.emit(0, RESET);
    assert_eq!(
        trace_steps(&mut rig, seen, 300).last(),
        Some(&(240, Set(None)))
    );
}

#[test]
fn closing_during_a_switch_ends_with_the_voices() {
    let mut rig = sounding(reverb(Cave, 100.0));
    rig.send(ask(BUS, reverb(Hangar, 100.0)));
    rig.run_until(at(115));
    let probe = rig.probe();
    rig.close();
    rig.run_until(at(200));
    assert!(rig.core.is_closed());
    assert_eq!(rig.core.next_deadline(), None);
    assert_eq!(probe.lock().unwrap().ops.last(), Some(&Op::DestroyMaster));
}

#[test]
fn reading_the_state_returns_the_request_even_when_it_failed() {
    let mut rig = sounding(None);
    set_fault(&rig, Some(Operation::BusReverb));
    rig.send(ask(BUS, reverb(Cave, 100.0)));
    let (sender, answer) = channel();
    let reply = crate::engine::ReplySender(sender);
    rig.send(Msg::Command(Command::Status { reply }));
    let snapshot = answer.try_recv().unwrap().unwrap();
    assert_eq!(snapshot.reverbs, [None, None, reverb(Cave, 100.0), None]);
}
