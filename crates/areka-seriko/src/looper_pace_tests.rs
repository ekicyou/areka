//! 一番上の再生が、ウェイトの範囲から選んだ待ちどおりにコマを進めること。

use super::test_support::{cell, started};
use super::tests::{always_fire, cfg, counting_rng};
use super::*;
use crate::origin::CellView;
use crate::pace::Pace;
use crate::table::LoopAnimation;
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

/// 刻み `now` の指令のうち、ずれの命令の値。
fn shifts(cmds: &[DisplayCommand]) -> Vec<(i64, i64)> {
    cmds.iter()
        .filter_map(|c| match c {
            DisplayCommand::MoveShift { x, y, .. } => Some((*x, *y)),
            _ => None,
        })
        .collect()
}

/// 一番上の animation 7 の今の時計から、欄の見え方が `holds` を満たし続けている区間の頭を引く。
fn held_while(
    rt: &LoopRuntime,
    states: &ScopeStates,
    anim: &LoopAnimation,
    now: i64,
    holds: impl Fn(CellView) -> bool,
) -> Option<TimePoint> {
    let key = (scope(), Slot::Shell);
    let play = rt.playback.get(&key).and_then(|pb| pb.get(&anim.id));
    let pattern = states.current_pattern(&scope(), Slot::Shell);
    let clock = super::top_calls::top_clock(std::slice::from_ref(anim), anim.id, play, pattern);
    let none = CellHistory::default();
    crate::origin::held_since(anim, clock, &none, None, at_ms(now), holds)
}

/// 欄が面 `surface` を出し続けている区間の頭（`None` は描くコマのどれか）。
fn held_on(
    rt: &LoopRuntime,
    states: &ScopeStates,
    anim: &LoopAnimation,
    surface: Option<i64>,
    now: i64,
) -> Option<TimePoint> {
    held_while(
        rt,
        states,
        anim,
        now,
        |v| matches!(v, CellView::Frame(d) if surface.is_none_or(|s| anim.frames[d].surface_id == s)),
    )
}

/// 起点の読み手が時刻 `now` に見る欄の見え方。
fn origin_view(
    rt: &LoopRuntime,
    states: &ScopeStates,
    anim: &LoopAnimation,
    now: i64,
) -> Option<CellView> {
    let seen = std::cell::Cell::new(None);
    held_while(rt, states, anim, now, |v| {
        seen.set(seen.get().or(Some(v)));
        false
    });
    seen.get()
}

/// 範囲つきの単発の再生は、`move` を選んだ待ちの累計の時刻に当て、起点も同じ待ちで引く。
#[test]
fn ranged_play_moves_and_origins_follow_the_picked_waits() {
    let table = table_of(
        "surface0\n{\nanimation7.interval,random,2\n\
         animation7.pattern0,overlay,10,0,0,0\n\
         animation7.pattern1,move,0,100-300,3,4\n\
         animation7.pattern2,overlay,11,100-300,0,0\n\
         animation7.pattern3,overlay,12,100-300,0,0\n}\n\
         surface10\n{\n}\nsurface11\n{\n}\nsurface12\n{\n}\n",
    );
    let anim = table.animations(0)[0].clone();
    let pace = Pace::start(&anim, at_ms(1000), &mut seeded_rng(SEED));
    let w1 = pace.wait(0, 1, anim.frames[1].wait).ms();
    let w2 = pace.wait(0, 2, anim.frames[2].wait).ms();
    assert_ne!((w1, w2), (100, 100), "選びが最小のままでは試験にならない");

    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng(SEED);
    let mut rt = LoopRuntime::new(config);
    let mut states = shown_face_0();
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    let early = rt.on_tick(at_ms(1000 + w1 - 1), &mut states);
    assert_eq!(shifts(&early), [], "選んだ待ちの前");
    let moved = rt.on_tick(at_ms(1000 + w1), &mut states);
    assert_eq!(shifts(&moved), [(3, 4)], "選んだ待ちの累計の時刻");
    let now = 1000 + w1 + w2;
    rt.on_tick(at_ms(now), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 7), Some(11));
    assert_eq!(
        held_on(&rt, &states, &anim, Some(11), now),
        Some(at_ms(now))
    );
    assert_eq!(
        held_on(&rt, &states, &anim, Some(11), now + 1),
        Some(at_ms(now))
    );
}

/// 範囲つきの `always` が周をまたぐ刻みの前後で、コマの切り替え・`move`・起点が同じ周・同じ待ちを見る
/// （錨を進めるのは持ち主だけで、呼び出しと起点は読むたびに持ち主の選びから引く）。
#[test]
fn ranged_always_frames_moves_and_origins_agree_across_laps() {
    let table = table_of(
        "surface0\n{\nanimation7.interval,always\n\
         animation7.pattern0,overlay,10,100-300,0,0\n\
         animation7.pattern1,move,0,100-300,5,0\n\
         animation7.pattern2,overlay,11,100-300,0,0\n\
         animation7.pattern3,move,0,100-300,0,0\n}\n\
         surface10\n{\n}\nsurface11\n{\n}\n",
    );
    let anim = table.animations(0)[0].clone();
    let pace = Pace::start(&anim, at_ms(0), &mut seeded_rng(SEED));
    let wait = |lap, k: usize| pace.wait(lap, k, anim.frames[k].wait).ms();
    assert_ne!(
        pace.lap_total(&anim.frames, 0).ms(),
        400,
        "選びが最小のままでは試験にならない"
    );

    // (刻み, 欄, ずれ, 欄の区間の頭)
    type Step = (i64, Option<u32>, Vec<(i64, i64)>, Option<i64>);
    let mut steps: Vec<Step> = Vec::new();
    let mut shown_11 = None;
    let mut head = 0;
    for lap in 0..4 {
        let t = |k: usize| head + (0..=k).map(|j| wait(lap, j)).sum::<i64>();
        steps.extend([
            (t(0) - 1, shown_11.map(|_| 11), vec![], shown_11),
            (t(0), Some(10), vec![], Some(t(0))),
            (t(1) - 1, Some(10), vec![], Some(t(0))),
            (t(1), Some(10), vec![(5, 0)], Some(t(0))),
            (t(2) - 1, Some(10), vec![], Some(t(0))),
            (t(2), Some(11), vec![], Some(t(2))),
            (t(3) - 1, Some(11), vec![], Some(t(2))),
            (t(3), Some(11), vec![(0, 0)], Some(t(2))),
        ]);
        shown_11 = Some(t(2));
        head = t(3);
    }
    let first_drawn = wait(0, 0);

    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng(SEED);
    let mut rt = LoopRuntime::new(config);
    let mut states = shown_face_0();
    rt.on_tick(at_ms(0), &mut states);
    for (now, expect, moved, origin) in steps {
        let cmds = rt.on_tick(at_ms(now), &mut states);
        assert_eq!(cell(&states, Slot::Shell, 7), expect, "刻み {now} の欄");
        assert_eq!(shifts(&cmds), moved, "刻み {now} のずれ");
        if let (Some(surface), Some(origin)) = (expect, origin) {
            assert_eq!(
                held_on(&rt, &states, &anim, Some(i64::from(surface)), now),
                Some(at_ms(origin)),
                "刻み {now} の起点"
            );
            // 間の周を代表の 1 点で越え、最初の周の最初のコマまでたどる。
            assert_eq!(
                held_on(&rt, &states, &anim, None, now),
                Some(at_ms(first_drawn)),
                "刻み {now} の描くコマの起点"
            );
        }
    }
}

/// 呼ばれるだけの animation 8・9（5 秒続く）の行。
const CALLED: &str = "animation8.interval,never\n\
    animation8.pattern0,overlay,12,0,0,0\n\
    animation8.pattern1,overlay,12,5000,0,0\n\
    animation9.interval,never\n\
    animation9.pattern0,overlay,12,0,0,0\n\
    animation9.pattern1,overlay,12,5000,0,0\n";

/// 面 0 に `always` の animation 7（コマは `patterns`）と [`CALLED`] と `extra` の行を持つ表。
fn calling_face(patterns: &str, extra: &str) -> AnimationTable {
    table_of(&format!(
        "surface0\n{{\nanimation7.interval,always\n{patterns}{CALLED}{extra}}}\n\
         surface10\n{{\n}}\nsurface11\n{{\n}}\nsurface12\n{{\n}}\nsurface13\n{{\n}}\n"
    ))
}

/// 頭が呼び出しで、続く描くコマの待ちが 0 を含む範囲（周の待ちの合計が 0 になりうる）。
const ZERO_LAP: &str = "animation7.pattern0,alternativestart,(8,9)\n\
    animation7.pattern1,overlay,10,0-1,0,0\n\
    animation7.pattern2,overlay,11,0-300,0,0\n";

fn anim_7(table: &AnimationTable) -> LoopAnimation {
    let anim = table.animations(0).iter().find(|a| a.id == 7);
    anim.expect("animation 7").clone()
}

/// 時刻 0 に始めた [`ZERO_LAP`] の選びが「周 0 の待ちの合計が 0・周 1 は頭から面 10 を 2 ミリ秒以上出す」に
/// なる待ちの乱数の種。
fn zero_first_lap_seed(anim: &LoopAnimation) -> u64 {
    let fits = |&seed: &u64| {
        let pace = Pace::start(anim, at_ms(0), &mut seeded_rng(seed));
        let wait = |k: usize| pace.wait(1, k, anim.frames[k].wait).ms();
        pace.lap_total(&anim.frames, 0) == TimeSpan::ZERO && wait(1) == 0 && wait(2) >= 2
    };
    (0..100_000).find(fits).expect("条件に合う種")
}

/// 待ちの乱数の種が `seed` で、選びの乱数を引いた回数（＝`alternativestart` を当てた回数）を数える
/// ランタイム。選びはいつも animation 9。
fn counting_calls(
    table: AnimationTable,
    seed: u64,
) -> (LoopRuntime, ScopeStates, impl Fn() -> usize) {
    let mut config = cfg(table, always_fire());
    config.wait_rng = seeded_rng(seed);
    let (pick_rng, probe) = counting_rng(&[]);
    config.pick_rng = pick_rng;
    let calls = move || probe.lock().unwrap().calls;
    (LoopRuntime::new(config), shown_face_0(), calls)
}

/// 待ちの合計が 0 の周から置き直した刻みで、置き直した周の頭の働きのコマはその刻みの時刻に 1 度だけ当たり、
/// 欄と起点も同じ周の頭を見る。次の刻みは同じコマを当て直さない。
#[test]
fn re_anchored_lap_fires_its_head_call_once_at_the_tick_time() {
    let table = calling_face(ZERO_LAP, "");
    let anim = anim_7(&table);
    let (mut rt, mut states, calls) = counting_calls(table, zero_first_lap_seed(&anim));
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(calls(), 1, "始めの周の頭");
    rt.on_tick(at_ms(50), &mut states);
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(at_ms(50)));
    assert_eq!(
        cell(&states, Slot::Shell, 7),
        Some(10),
        "置き直した周の頭の絵"
    );
    assert_eq!(
        origin_view(&rt, &states, &anim, 50),
        Some(CellView::Frame(1)),
        "起点も同じ周の頭を見る"
    );
    rt.on_tick(at_ms(51), &mut states);
    assert_eq!(calls(), 2, "同じ周の頭を当て直さない");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(at_ms(50)));
}

/// 同じ面の `periodic` が刻みより前の時刻に始まり、働きのコマをその時刻まで先に当てる刻みでも、置き直した
/// 周の頭の働きのコマは刻みの時刻に 1 度だけ当たる。
#[test]
fn re_anchored_lap_head_fires_once_when_a_trigger_starts_earlier_in_the_tick() {
    let periodic = "animation3.interval,periodic,1\n\
        animation3.pattern0,overlay,13,0,0,0\n\
        animation3.pattern1,overlay,13,5000,0,0\n";
    let table = calling_face(ZERO_LAP, periodic);
    let anim = anim_7(&table);
    let (mut rt, mut states, calls) = counting_calls(table, zero_first_lap_seed(&anim));
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(calls(), 1, "始めの周の頭");
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 3), Some(at_ms(1000)));
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(at_ms(1050)));
    rt.on_tick(at_ms(1051), &mut states);
    assert_eq!(calls(), 2, "同じ周の頭を当て直さない");
}

/// 刻みの直後の同じ時刻の作り直しは、待ちの合計が 0 の周でも周を進めず、頭の働きのコマを当て直さない。
#[test]
fn refresh_at_the_tick_time_keeps_the_lap_and_does_not_fire_again() {
    let table = calling_face(ZERO_LAP, "");
    let anim = anim_7(&table);
    let (mut rt, mut states, calls) = counting_calls(table, zero_first_lap_seed(&anim));
    let pace = |rt: &LoopRuntime| rt.playback[&(scope(), Slot::Shell)][&7].pace;
    rt.on_tick(at_ms(0), &mut states);
    let before = pace(&rt);
    rt.refresh(&scope(), Slot::Shell, at_ms(0), &mut states);
    assert_eq!(pace(&rt), before, "同じ時刻では周を置き直さない");
    assert_eq!(calls(), 1);
}

/// 刻みより後の出来事の時刻の作り直しは、待ちの合計が 0 の周をその時刻から置き直し、置き直した周の頭の
/// 働きのコマをその時刻に 1 度だけ当てる。同じ時刻の次の刻みは当て直さない。
#[test]
fn refresh_after_the_tick_re_anchors_and_fires_the_head_call_once() {
    let table = calling_face(ZERO_LAP, "");
    let anim = anim_7(&table);
    let (mut rt, mut states, calls) = counting_calls(table, zero_first_lap_seed(&anim));
    rt.on_tick(at_ms(0), &mut states);
    rt.refresh(&scope(), Slot::Shell, at_ms(50), &mut states);
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(at_ms(50)));
    assert_eq!(
        cell(&states, Slot::Shell, 7),
        Some(10),
        "置き直した周の頭の絵"
    );
    rt.on_tick(at_ms(50), &mut states);
    assert_eq!(calls(), 2, "同じ時刻の刻みは当て直さない");
}

/// 錨が進める周の上限より遅れて置き直した刻みでも、置き直した周の頭の働きのコマはその刻みの時刻に
/// 1 度だけ当たる（置き直した周より前の当て残しは当てない）。
#[test]
fn lap_re_anchored_past_the_catch_up_cap_fires_its_head_call_once() {
    let patterns = "animation7.pattern0,alternativestart,(8,9)\n\
        animation7.pattern1,overlay,10,1-2,0,0\n";
    let (mut rt, mut states, calls) = counting_calls(calling_face(patterns, ""), SEED);
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(calls(), 1, "始めの周の頭");
    let late = 2 * crate::pace::PACE_CATCH_UP_LAPS as i64 + 1000;
    rt.on_tick(at_ms(late), &mut states);
    assert_eq!(calls(), 2, "置き直した周の頭");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(at_ms(late)));
}

/// 周の頭の 100 ナノ秒前の刻みの次に周の頭ちょうどの刻みが来ても、前の周の終わりの働きのコマ（予定は次の
/// 周の頭の時刻）が当たる。
#[test]
fn end_call_of_a_lap_fires_when_the_previous_tick_was_just_before_the_lap_head() {
    let patterns = "animation7.pattern0,overlay,10,100-300,0,0\n\
        animation7.pattern1,alternativestart,(8,9)\n";
    let table = calling_face(patterns, "");
    let anim = anim_7(&table);
    let pace = Pace::start(&anim, at_ms(0), &mut seeded_rng(SEED));
    let head = at_ms(0) + pace.lap_total(&anim.frames, 0);
    let (mut rt, mut states, calls) = counting_calls(table, SEED);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(TimePoint::from_ticks(head.as_ticks() - 1), &mut states);
    assert_eq!(calls(), 0, "周の終わりの前");
    rt.on_tick(head, &mut states);
    assert_eq!(calls(), 1, "周の終わり");
    assert_eq!(started(&rt, Slot::Shell, 9), Some(head));
}
