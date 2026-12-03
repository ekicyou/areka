//! 部品の `periodic` が鳴った後の頭の働きのコマと、部品の抽選の再生が境界の前に終わる列のテスト。
//!
//! 面 0 が部品 100 を置く（または一番上の `runonce` が途中から見せる）。刻みは `on_tick(now)`、乱数は
//! 呼ばれた回数を数える注入列で、どちらも決定論。

use crate::looper::LoopRuntime;
use crate::looper::tests::{cfg, counting_rng, part_clock};
use crate::parts::PartAnim;
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::test_support::{empty_states, part_frames, scope, table_of};
use crate::timeline::LoopRng;
use dola::time::testing::at_ms;

const SURFACES: &str = "surface1\n{\n}\nsurface101\n{\n}\nsurface102\n{\n}\n\
    surface110\n{\n}\nsurface111\n{\n}\n";

/// `top` を面 0 の本文、`part` を部品 100 の animation の行として、面 0 を出したランタイムを返す。
fn shown(top: &str, part: &str, lottery: LoopRng) -> (LoopRuntime, ScopeStates) {
    let text = format!("surface0\n{{\n{top}}}\nsurface100\n{{\n{part}}}\n{SURFACES}");
    let mut states = empty_states();
    states.apply(&scope(), SurfaceTarget::Show(0));
    (LoopRuntime::new(cfg(table_of(&text), lottery)), states)
}

fn part_cell(states: &ScopeStates, id: u32) -> Option<u32> {
    part_frames(states.current_pattern(&scope(), Slot::Shell), 100)
        .into_iter()
        .find_map(|(a, f)| (a == id).then_some(f))
}

fn started(rt: &LoopRuntime, id: u32) -> Option<dola::TimePoint> {
    match part_clock(rt, Slot::Shell, 100, id) {
        Some(PartAnim::Playing { started_at, .. }) => Some(started_at),
        _ => None,
    }
}

const HEAD_START: &str = "animation0.interval,periodic,1\n\
    animation0.pattern0,start,1\n\
    animation0.pattern1,overlay,101,100,0,0\n\
    animation1.interval,never\n\
    animation1.pattern0,overlay,110,0,0,0\n\
    animation1.pattern1,overlay,111,500,0,0\n";

#[test]
fn head_start_of_a_part_periodic_applies_in_the_firing_tick_for_an_armed_part() {
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown("element0,overlay,100,0,0\n", HEAD_START, lottery);
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(part_cell(&states, 1), None);

    rt.on_tick(at_ms(1150), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110));
    assert_eq!(started(&rt, 1), Some(at_ms(1000)), "鳴った時刻に呼ぶ");
}

#[test]
fn head_start_of_a_part_periodic_applies_in_the_firing_tick_for_a_newly_seen_part() {
    const TOP: &str = "animation0.interval,runonce\n\
        animation0.pattern0,overlay,1,0,0,0\n\
        animation0.pattern1,overlay,100,300,0,0\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (mut rt, mut states) = shown(TOP, HEAD_START, lottery);
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(part_clock(&rt, Slot::Shell, 100, 0), None, "まだ見えない");

    rt.on_tick(at_ms(1500), &mut states);
    assert_eq!(part_cell(&states, 1), Some(110));
    assert_eq!(
        started(&rt, 1),
        Some(at_ms(1300)),
        "見えた 300 から 1 周後に鳴り、その時刻に呼ぶ"
    );
}

/// 部品の `random,1` の再生（先頭コマ 0ms・`-1` が `end_ms`）が 1000ms の境界で始まった後、
/// 最初の刻み（0ms）と 1000ms の刻みを済ませた状態を返す。
fn after_first_fire(
    end_ms: u32,
) -> (
    LoopRuntime,
    ScopeStates,
    std::sync::Arc<std::sync::Mutex<crate::looper::tests::RngProbe>>,
) {
    let part = format!(
        "animation0.interval,random,1\n\
         animation0.pattern0,overlay,101,0,0,0\n\
         animation0.pattern1,overlay,-1,{end_ms},0,0\n"
    );
    let (lottery, probe) = counting_rng(&[0, 0]);
    let (mut rt, mut states) = shown("element0,overlay,100,0,0\n", &part, lottery);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 1);
    (rt, states, probe)
}

#[test]
fn part_lottery_ended_before_boundary_without_tick_in_between_draws_at_crossing_tick() {
    let (mut rt, mut states, probe) = after_first_fire(50);
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 2, "終わった再生はくじに入る");
}

#[test]
fn part_lottery_still_playing_at_crossing_tick_does_not_draw() {
    let (mut rt, mut states, probe) = after_first_fire(1050);
    rt.on_tick(at_ms(2040), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 1);
}
