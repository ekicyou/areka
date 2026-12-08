//! 一番上の再生が、ウェイトの範囲から選んだ待ちどおりにコマを進めること。

use super::test_support::cell;
use super::tests::{always_fire, cfg, counting_rng};
use super::*;
use crate::pace::Pace;
use crate::test_support::{empty_states, scope, table_of};
use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};

const SEED: u64 = 0x5EED_0007;

/// 面 0 に `interval` の animation 7 を 1 本持つ表（コマは面 10・11・12、待ちは `waits`）。
fn face(interval: &str, waits: [&str; 3]) -> AnimationTable {
    let [w0, w1, w2] = waits;
    table_of(&format!(
        "surface0\n{{\nanimation7.interval,{interval}\n\
         animation7.pattern0,overlay,10,{w0},0,0\n\
         animation7.pattern1,overlay,11,{w1},0,0\n\
         animation7.pattern2,overlay,12,{w2},0,0\n}}\n\
         surface10\n{{\n}}\nsurface11\n{{\n}}\nsurface12\n{{\n}}\n"
    ))
}

trait Millis {
    fn ms(self) -> i64;
}

impl Millis for TimeSpan {
    fn ms(self) -> i64 {
        self.as_ticks() / ms(1).as_ticks()
    }
}

fn shown_face_0() -> ScopeStates {
    let mut states = empty_states();
    states.apply(&scope(), crate::resolve::SurfaceTarget::Show(0));
    states
}

/// 抽選で始まった範囲つきの再生は、始めの時刻に引いた選びの待ちの時刻ちょうどにコマを替える。
#[test]
fn ranged_lottery_play_switches_frames_at_the_picked_waits() {
    let table = face("random,2", ["0", "100-300", "100-300"]);
    let anim = table.animations(0)[0].clone();
    let pace = Pace::start(&anim, at_ms(1000), &mut seeded_rng(SEED));
    let w1 = pace.wait(0, 1, anim.frames[1].wait).ms();
    let w2 = pace.wait(0, 2, anim.frames[2].wait).ms();
    assert!((100..=300).contains(&w1) && (100..=300).contains(&w2));
    assert_ne!((w1, w2), (100, 100), "選びが最小のままでは試験にならない");

    let mut config = cfg(table, always_fire());
    let (wait_rng, probe) = counting_rng(&[]);
    config.wait_rng = Box::new({
        let mut picked = seeded_rng(SEED);
        let mut counted = wait_rng;
        move |bound| {
            counted(bound);
            picked(bound)
        }
    });
    let mut rt = LoopRuntime::new(config);
    let mut states = shown_face_0();
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 7), Some(10), "頭のコマ");
    for (now, expect) in [
        (1000 + w1 - 1, 10),
        (1000 + w1, 11),
        (1000 + w1 + w2 - 1, 11),
        (1000 + w1 + w2, 12),
    ] {
        rt.on_tick(at_ms(now), &mut states);
        assert_eq!(cell(&states, Slot::Shell, 7), Some(expect), "刻み {now}");
    }
    assert_eq!(
        probe.lock().unwrap().calls,
        1,
        "待ちの乱数は再生の始めに 1 回"
    );
}

/// 範囲を持たない表では、抽選で再生を始めても待ちの乱数を 1 度も引かない。
#[test]
fn play_without_ranges_never_draws_the_wait_rng() {
    let table = face("random,2", ["0", "100", "100"]);
    let mut config = cfg(table, always_fire());
    let (wait_rng, probe) = counting_rng(&[]);
    config.wait_rng = wait_rng;
    let mut rt = LoopRuntime::new(config);
    let mut states = shown_face_0();
    for now in (0..2500).step_by(50) {
        rt.on_tick(at_ms(now), &mut states);
    }
    assert_eq!(cell(&states, Slot::Shell, 7), Some(12), "再生は進んだ");
    assert_eq!(probe.lock().unwrap().calls, 0);
}

/// 範囲つきの `always` は周ごとに選び直した待ちでコマを替える（刻みごとに錨を進める）。
#[test]
fn ranged_always_picks_again_on_each_lap() {
    let table = face("always", ["100-300", "100-300", "100-300"]);
    let anim = table.animations(0)[0].clone();
    let pace = Pace::start(&anim, at_ms(0), &mut seeded_rng(SEED));
    let wait = |lap, k: usize| pace.wait(lap, k, anim.frames[k].wait).ms();
    let first = pace.lap_total(&anim.frames, 0).ms();
    let (w00, w01, w10) = (wait(0, 0), wait(0, 1), wait(1, 0));
    assert_ne!(w00, w10, "周で選び直さなければ試験にならない");

    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng(SEED);
    let mut rt = LoopRuntime::new(config);
    let mut states = shown_face_0();
    rt.on_tick(at_ms(0), &mut states);
    for (now, expect) in [
        (w00 - 1, None),
        (w00, Some(10)),
        (w00 + w01, Some(11)),
        (first - 1, Some(11)),
        (first, Some(12)),
        (first + w10 - 1, Some(12)),
        (first + w10, Some(10)),
    ] {
        rt.on_tick(at_ms(now), &mut states);
        assert_eq!(cell(&states, Slot::Shell, 7), expect, "刻み {now}");
    }
}
