//! 部品の再生が、ウェイトの範囲から選んだ待ちどおりにコマを進めること。
//!
//! 一番上 0 が element定義で部品 100 を置く。刻みは `on_tick(now)`、乱数は種を決めた列で、どちらも決定論。

use std::sync::{Arc, Mutex};

use dola::time::testing::at_ms;
use dola::{TimePoint, TimeSpan};

use super::PartAnim;
use crate::looper::LoopRuntime;
use crate::looper::tests::{RngProbe, always_fire, cfg, counting_rng, part_clock};
use crate::pace::Pace;
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::table::{AnimationTable, LoopAnimation};
use crate::test_support::{empty_states, part_frames, scope, table_of};
use crate::timeline::LoopRng;
use crate::{SerikoLoopConfig, seeded_rng};

const SEED: u64 = 0x5EED_0072;

/// 面 0 が部品 100 を置き、100 は `interval` の animation 7 を 1 本持つ（コマは面 10・11・12、待ちは `waits`）。
fn shell(interval: &str, waits: [&str; 3]) -> AnimationTable {
    let [w0, w1, w2] = waits;
    table_of(&format!(
        "surface0\n{{\nelement0,overlay,100,0,0\n}}\n\
         surface100\n{{\nanimation7.interval,{interval}\n\
         animation7.pattern0,overlay,10,{w0},0,0\n\
         animation7.pattern1,overlay,11,{w1},0,0\n\
         animation7.pattern2,overlay,12,{w2},0,0\n}}\n\
         surface10\n{{\n}}\nsurface11\n{{\n}}\nsurface12\n{{\n}}\n"
    ))
}

/// 待ちの乱数を種 `SEED` の列にし、引いた回数を数える。
fn seeded_wait(config: &mut SerikoLoopConfig) -> Arc<Mutex<RngProbe>> {
    let (counted, probe) = counting_rng(&[]);
    let mut counted: LoopRng = counted;
    let mut picked = seeded_rng(SEED);
    config.wait_rng = Box::new(move |bound| {
        counted(bound);
        picked(bound)
    });
    probe
}

fn shown(config: SerikoLoopConfig) -> (LoopRuntime, ScopeStates) {
    let mut states = empty_states();
    states.apply(&scope(), SurfaceTarget::Show(0));
    (LoopRuntime::new(config), states)
}

fn cell(states: &ScopeStates) -> Option<u32> {
    part_frames(states.current_pattern(&scope(), Slot::Shell), 100)
        .into_iter()
        .find(|&(a, _)| a == 7)
        .map(|(_, f)| f)
}

fn millis(span: TimeSpan) -> i64 {
    span.as_ticks() / TimeSpan::from_millis(1).as_ticks()
}

fn anim(table: &AnimationTable) -> LoopAnimation {
    table.part_animations(areka_emo_compose::PartKey::Surface(100))[0].clone()
}

/// 部品 100 の animation 7 の時計の開始の時刻と選び。
fn playing(rt: &LoopRuntime) -> (TimePoint, Pace) {
    match part_clock(rt, Slot::Shell, 100, 7) {
        Some(PartAnim::Playing {
            started_at, pace, ..
        }) => (started_at, pace),
        other => panic!("再生中でない: {other:?}"),
    }
}

/// 抽選と引き金で始まった範囲つきの部品の再生は、始めに 1 回引いた選びの待ちの時刻ちょうどにコマを替える。
#[test]
fn ranged_part_play_switches_frames_at_the_picked_waits() {
    for interval in ["random,2", "runonce"] {
        let table = shell(interval, ["0", "100-300", "100-300"]);
        let anim = anim(&table);
        let mut config = cfg(table, always_fire());
        let probe = seeded_wait(&mut config);
        let (mut rt, mut states) = shown(config);
        let mut now = 0;
        while part_clock(&rt, Slot::Shell, 100, 7).is_none() {
            rt.on_tick(at_ms(now), &mut states);
            now += 500;
            assert!(now <= 5000, "{interval}: 再生が始まらない");
        }
        let (started_at, pace) = playing(&rt);
        assert_eq!(pace, Pace::start(&anim, started_at, &mut seeded_rng(SEED)));
        let w1 = millis(pace.wait(0, 1, anim.frames[1].wait));
        let w2 = millis(pace.wait(0, 2, anim.frames[2].wait));
        assert!((100..=300).contains(&w1) && (100..=300).contains(&w2));
        assert_ne!((w1, w2), (100, 100), "選びが最小のままでは試験にならない");
        let s = millis(crate::timeline::elapsed_since(started_at, TimePoint::ZERO));
        for (t, expect) in [
            (s + w1 - 1, 10),
            (s + w1, 11),
            (s + w1 + w2 - 1, 11),
            (s + w1 + w2, 12),
        ] {
            rt.on_tick(at_ms(t), &mut states);
            assert_eq!(cell(&states), Some(expect), "{interval}: 刻み {t}");
        }
        assert_eq!(probe.lock().unwrap().calls, 1, "{interval}: 始めに 1 回");
    }
}

/// 範囲を持たない部品の表では、再生を始めても待ちの乱数を 1 度も引かない。
#[test]
fn part_play_without_ranges_never_draws_the_wait_rng() {
    for interval in ["random,2", "runonce", "always"] {
        let mut config = cfg(shell(interval, ["0", "100", "100"]), always_fire());
        let probe = seeded_wait(&mut config);
        let (mut rt, mut states) = shown(config);
        let mut shown_11 = false;
        for now in (0..2500).step_by(50) {
            rt.on_tick(at_ms(now), &mut states);
            shown_11 |= cell(&states) == Some(11);
        }
        assert!(shown_11, "{interval}: 再生は 2 枚目のコマまで進んだ");
        assert_eq!(probe.lock().unwrap().calls, 0, "{interval}");
    }
}

/// 範囲つきの部品の `always` は周ごとに選び直した待ちでコマを替える（刻みごとに錨を進める）。
#[test]
fn ranged_part_always_picks_again_on_each_lap() {
    let table = shell("always", ["100-300", "100-300", "100-300"]);
    let anim = anim(&table);
    let pace = Pace::start(&anim, at_ms(0), &mut seeded_rng(SEED));
    let wait = |lap, k: usize| millis(pace.wait(lap, k, anim.frames[k].wait));
    let first = millis(pace.lap_total(&anim.frames, 0));
    let (w00, w01, w10) = (wait(0, 0), wait(0, 1), wait(1, 0));
    assert_ne!(w00, w10, "周で選び直さなければ試験にならない");

    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng(SEED);
    let (mut rt, mut states) = shown(config);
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
        assert_eq!(cell(&states), expect, "刻み {now}");
    }
}

/// 部品 100 の `always` の animation 7 が、頭の `alternativestart,(8,9)` と、待ちが 0 を含む範囲の描くコマ
/// （面 10・11）を持つランタイム。待ちの乱数の種は、時刻 0 に始めた選びが「周 0 の待ちの合計が 0・周 1 は
/// 頭から面 10 を 2 ミリ秒以上出す」になるもの。返す関数は選びの乱数を引いた回数（＝`alternativestart` を
/// 当てた回数・選びはいつも animation 9）。
fn zero_first_lap_part() -> (LoopRuntime, ScopeStates, impl Fn() -> usize) {
    let table = table_of(
        "surface0\n{\nelement0,overlay,100,0,0\n}\n\
         surface100\n{\nanimation7.interval,always\n\
         animation7.pattern0,alternativestart,(8,9)\n\
         animation7.pattern1,overlay,10,0-1,0,0\n\
         animation7.pattern2,overlay,11,0-300,0,0\n\
         animation8.interval,never\n\
         animation8.pattern0,overlay,12,0,0,0\n\
         animation8.pattern1,overlay,12,5000,0,0\n\
         animation9.interval,never\n\
         animation9.pattern0,overlay,12,0,0,0\n\
         animation9.pattern1,overlay,12,5000,0,0\n}\n\
         surface10\n{\n}\nsurface11\n{\n}\nsurface12\n{\n}\n",
    );
    let anim = anim(&table);
    assert_eq!(anim.id, 7);
    let fits = |&seed: &u64| {
        let pace = Pace::start(&anim, at_ms(0), &mut seeded_rng(seed));
        let wait = |k: usize| millis(pace.wait(1, k, anim.frames[k].wait));
        pace.lap_total(&anim.frames, 0) == TimeSpan::ZERO && wait(1) == 0 && wait(2) >= 2
    };
    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng((0..100_000).find(fits).expect("条件に合う種"));
    let (pick_rng, picks) = counting_rng(&[]);
    config.pick_rng = pick_rng;
    let (rt, states) = shown(config);
    (rt, states, move || picks.lock().unwrap().calls)
}

/// 部品 100 の animation 9 が呼ばれて始まった時刻。
fn called_at(rt: &LoopRuntime) -> Option<TimePoint> {
    match part_clock(rt, Slot::Shell, 100, 9) {
        Some(PartAnim::Playing { started_at, .. }) => Some(started_at),
        _ => None,
    }
}

/// 部品の範囲つきの `always` も、待ちの合計が 0 の周から置き直した刻みで、置き直した周の頭の働きのコマを
/// その刻みの時刻に 1 度だけ当て、欄も同じ周の頭を見る。次の刻みは同じコマを当て直さない。
#[test]
fn re_anchored_part_lap_fires_its_head_call_once_at_the_tick_time() {
    let (mut rt, mut states, calls) = zero_first_lap_part();
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(calls(), 1, "始めの周の頭");
    rt.on_tick(at_ms(50), &mut states);
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(called_at(&rt), Some(at_ms(50)));
    assert_eq!(cell(&states), Some(10), "置き直した周の頭の絵");
    rt.on_tick(at_ms(51), &mut states);
    assert_eq!(calls(), 2, "同じ周の頭を当て直さない");
    assert_eq!(called_at(&rt), Some(at_ms(50)));
}

/// 作り直しも部品の錨を読む前に進める: 刻みと同じ時刻では周を置き直さず、刻みより後の出来事の時刻では
/// その時刻から置き直して、置き直した周の頭の働きのコマを 1 度だけ当てる。
#[test]
fn part_refresh_advances_the_anchor_before_reading_it() {
    let (mut rt, mut states, calls) = zero_first_lap_part();
    rt.on_tick(at_ms(0), &mut states);
    let before = playing(&rt);
    rt.refresh(&scope(), Slot::Shell, at_ms(0), &mut states);
    assert_eq!(playing(&rt), before, "同じ時刻では周を置き直さない");
    assert_eq!(calls(), 1);
    rt.refresh(&scope(), Slot::Shell, at_ms(50), &mut states);
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(called_at(&rt), Some(at_ms(50)));
    assert_eq!(cell(&states), Some(10), "置き直した周の頭の絵");
    rt.on_tick(at_ms(50), &mut states);
    assert_eq!(calls(), 2, "同じ時刻の刻みは当て直さない");
}
