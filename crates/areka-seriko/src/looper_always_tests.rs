//! 一番上の `always`・出来事の直後の評価・表の差し替えの檻。
//!
//! 面の切り替えはアクターと同じ順（`catch_up` → `apply` → `on_surface_shown` → `on_surface_changed` →
//! `refresh`）で踏む。刻みは `on_tick(now)`、乱数は注入列で、どちらも決定論。面の切り替えの出来事の
//! 時刻は、多くの檻で直前の刻みの時刻。

use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};
use std::collections::BTreeMap;

use areka_emo_compose::{BindSet, Cell, PatternState};

use super::test_support::{cell, film_clock, switch};
use super::tests::{cfg, counting_rng};
use super::*;
use crate::parts::PartAnim;
use crate::parts::film_tests::{ENDLESS, ONCE, table as film_table};
use crate::resolve::SurfaceTarget;
use crate::test_support::{empty_states, film_picture, scope, table_of};

/// 一番上 0 の `always`: 101（待ち 0＝経過 0）→ 100ms で 102 → 100ms で 103（周期 200）。1 は何も持たない。
const TOP_ALWAYS: &str = "surface0\n{\nanimation0.interval,always\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,100,0,0\n\
    animation0.pattern2,overlay,103,100,0,0\n}\n\
    surface1\n{\n}\n\
    surface101\n{\n}\nsurface102\n{\n}\nsurface103\n{\n}\n";

/// 一番上の `always` は抽選を待たず（乱数を引かず、境界の前から）始まり、切り替えで捨てられ、
/// 戻ると戻った出来事の時刻から頭で始め直す。
#[test]
fn top_always_starts_without_lottery_and_restarts_from_head_on_switch() {
    let (rng, probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(TOP_ALWAYS), rng));
    let mut states = empty_states();

    assert!(rt.on_tick(at_ms(0), &mut states).is_empty());
    let cmd =
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0)).expect("切り替えの Show");
    assert!(
        tests::pattern_of(&cmd).is_empty(),
        "最初の指令は経過 0（欄に載らない）"
    );

    assert!(
        rt.on_tick(at_ms(50), &mut states).is_empty(),
        "まだ経過 0 のコマ"
    );
    let cmds = rt.on_tick(at_ms(100), &mut states);
    assert_eq!(cmds.len(), 1, "境界（1000）の前に 2 枚目へ進む");
    assert_eq!(
        tests::pattern_of(&cmds[0]).get(0).map(|f| f.surface_id),
        Some(102)
    );
    assert!(
        rt.on_tick(at_ms(150), &mut states).is_empty(),
        "コマが替わらなければ出さない"
    );

    // 刻みの間に 1 → 0 と戻る: 戻った出来事の時刻（直前の刻み 150）から頭で始め直す。
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(150)).expect("1 へ");
    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(150)).expect("0 へ");
    assert!(tests::pattern_of(&cmd).is_empty());
    assert!(
        rt.on_tick(at_ms(200), &mut states).is_empty(),
        "経過 50＝経過 0 のコマ"
    );
    assert_eq!(cell(&states, Slot::Shell, 0), None);
    assert_eq!(rt.on_tick(at_ms(250), &mut states).len(), 1);
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        Some(102),
        "経過 100 で 2 枚目＝頭から"
    );

    // 境界を何度跨いでも乱数を引かない。
    let mut now = 300;
    while now <= 3000 {
        rt.on_tick(at_ms(now), &mut states);
        now += 50;
    }
    assert_eq!(probe.lock().unwrap().calls, 0, "always は乱数を引かない");
}

/// 一番上 0 の `random` だけ（201 を出して 300ms 後に `-1`）。
const RANDOM_ONLY: &str = "surface0
{
animation1.interval,random,2
    animation1.pattern0,overlay,201,0,0,0
    animation1.pattern1,overlay,-1,300,0,0
}
    surface201
{
}
";

/// [`RANDOM_ONLY`] の面 0 に [`TOP_ALWAYS`] と同じ `always`（animation 0）を足したもの。
const RANDOM_WITH_ALWAYS: &str = "surface0
{
animation0.interval,always
    animation0.pattern0,overlay,101,0,0,0
    animation0.pattern1,overlay,102,100,0,0
    animation0.pattern2,overlay,103,100,0,0
    animation1.interval,random,2
    animation1.pattern0,overlay,201,0,0,0
    animation1.pattern1,overlay,-1,300,0,0
}
    surface101
{
}
surface102
{
}
surface103
{
}
surface201
{
}
";

/// `random` だけの表と、同じ面に `always` を足した表で、同じ乱数の列を与えると `random` の発火の
/// 時刻（欄の移り変わり）と乱数を引いた回数が同じ。
#[test]
fn adding_always_keeps_random_fire_times() {
    let draws = [1, 0, 1, 1, 0, 0, 1, 0];

    let run = |text: &str| {
        let (rng, probe) = counting_rng(&draws);
        let mut rt = LoopRuntime::new(cfg(table_of(text), rng));
        let mut states = empty_states();
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
        let mut seen = Vec::new();
        let mut now = 0;
        while now <= 9000 {
            rt.on_tick(at_ms(now), &mut states);
            let cell = states
                .current_pattern(&scope(), Slot::Shell)
                .get(1)
                .map(|f| f.surface_id);
            if seen.last().map(|(_, c)| *c) != Some(cell) {
                seen.push((now, cell));
            }
            now += 50;
        }
        let calls = probe.lock().unwrap().calls;
        (seen, calls)
    };

    let (plain, plain_calls) = run(RANDOM_ONLY);
    let (mixed, mixed_calls) = run(RANDOM_WITH_ALWAYS);
    assert!(
        plain.iter().any(|(_, c)| *c == Some(201)),
        "前提: random が発火している: {plain:?}"
    );
    assert_eq!(mixed, plain, "random の発火の時刻が変わらない");
    assert_eq!(mixed_calls, plain_calls, "引いた乱数の数が同じ");
}

/// 回数つきの子を置く 3 から、置かない 2 へ、刻みの間に 3 へ戻ると、2 で見えなくなった時計は
/// 捨てられ、3 に戻った出来事の時刻から頭で始め直す。
#[test]
fn finite_film_restarts_from_head_after_away_and_back_within_one_tick() {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(film_table(), rng));
    let mut states = empty_states();

    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(3), at_ms(0));
    let once = |rt: &LoopRuntime| film_clock(rt, Slot::Shell, ONCE);
    assert_eq!(
        once(&rt),
        Some(PartAnim::Playing {
            started_at: at_ms(0),
            acts_through: None,
            pace: crate::pace::Pace::REST,
        }),
        "見えた出来事の時刻（直前の刻み 0）で生まれる"
    );
    rt.on_tick(at_ms(150), &mut states);
    assert_eq!(
        film_picture(states.current_pattern(&scope(), Slot::Shell), ONCE),
        Some(21)
    );

    switch(&mut rt, &mut states, SurfaceTarget::Show(2), at_ms(150));
    assert_eq!(once(&rt), None, "見えなくなった回数つきの時計は捨てる");
    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(3), at_ms(150)).expect("3 へ");
    assert_eq!(film_picture(tests::pattern_of(&cmd), ONCE), None, "経過 0");
    assert_eq!(
        once(&rt),
        Some(PartAnim::Playing {
            started_at: at_ms(150),
            acts_through: None,
            pace: crate::pace::Pace::REST,
        })
    );

    rt.on_tick(at_ms(200), &mut states);
    assert_eq!(
        film_picture(states.current_pattern(&scope(), Slot::Shell), ONCE),
        None,
        "経過 50＝頭のコマ（続きなら合計 1 回を終えて 21）"
    );
}

/// 一番上が隠れた（`\s[-1]`）ら、シェルの面の回数つきの時計を捨てる。終わりなしは残す。
#[test]
fn hiding_top_drops_finite_shell_clocks_only() {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(film_table(), rng));
    let mut states = empty_states();

    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(0));
    rt.on_tick(at_ms(50), &mut states);
    let clock = |rt: &LoopRuntime, film| film_clock(rt, Slot::Shell, film);
    assert!(clock(&rt, ONCE).is_some() && clock(&rt, ENDLESS).is_some());

    switch(&mut rt, &mut states, SurfaceTarget::Hide, at_ms(50)).expect("Hide");
    assert_eq!(clock(&rt, ONCE), None, "回数つきは捨てる");
    assert_eq!(
        clock(&rt, ENDLESS),
        Some(PartAnim::Playing {
            started_at: at_ms(0),
            acts_through: None,
            pace: crate::pace::Pace::REST,
        }),
        "終わりなしは残す"
    );
}

/// 表の差し替えは、その面の種類の時計だけを捨てる（バルーンの表ならバルーンの面・シェルの表なら
/// シェルの面）。
#[test]
fn table_replacement_drops_clocks_of_that_face_kind_only() {
    let (mut rng, _probe) = counting_rng(&[]);
    let (loop_rng, _p) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: film_table(),
        balloon_tables: BTreeMap::from([(scope(), film_table())]),
        rng: loop_rng,
        pick_rng: crate::seeded_rng(0),
        wait_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();

    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(0));
    // バルーンの面の部品の時計（ここでは入れ物を直に満たす）。
    rt.parts.advance(
        &scope(),
        Slot::Balloon,
        1,
        &SlotGates {
            binds: &BindSet::default(),
            hover: None,
        },
        &film_table(),
        at_ms(0),
        false,
        true,
        None,
        &mut rng,
        (&mut crate::seeded_rng(0), &mut crate::seeded_rng(0)),
        &crate::test_support::NO_TOP,
        &mut crate::origin::CellHistory::default(),
        &mut PatternState::default(),
    );
    let clock = |rt: &LoopRuntime, slot| film_clock(rt, slot, ENDLESS);
    assert!(clock(&rt, Slot::Shell).is_some() && clock(&rt, Slot::Balloon).is_some());

    rt.stop_slot_kind(Slot::Balloon, &states);
    rt.replace_balloon_tables(BTreeMap::from([(scope(), film_table())]));
    assert_eq!(
        clock(&rt, Slot::Balloon),
        None,
        "バルーンの面の時計を捨てる"
    );
    assert!(clock(&rt, Slot::Shell).is_some(), "シェルの面の時計は残す");

    rt.stop_slot_kind(Slot::Shell, &states);
    rt.replace_shell_table(film_table());
    assert_eq!(clock(&rt, Slot::Shell), None, "シェルの面の時計を捨てる");
}

/// 出来事の時刻は刻みの単調性の番人に入れない: 刻み（480）より後の出来事の時刻（500）で時計を
/// 作っても、次の刻み 480 は捨てられず、経過は 0 で止まる。
#[test]
fn event_time_is_not_fed_into_tick_guard() {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(TOP_ALWAYS), rng));
    let mut states = empty_states();

    rt.on_tick(at_ms(400), &mut states);
    states.apply(&scope(), SurfaceTarget::Show(0));
    rt.on_surface_changed(
        &scope(),
        Slot::Shell,
        0,
        StopCause::SurfaceChanged,
        at_ms(500),
    );
    rt.refresh(&scope(), Slot::Shell, at_ms(500), &mut states);
    assert_eq!(
        rt.last_seen,
        Some(at_ms(400)),
        "出来事の時刻は番人に入れない"
    );

    assert!(rt.on_tick(at_ms(480), &mut states).is_empty());
    assert_eq!(rt.last_seen, Some(at_ms(480)), "刻み 480 は捨てられない");
    assert_eq!(cell(&states, Slot::Shell, 0), None, "経過は 0 で止まる");
    assert_eq!(rt.on_tick(at_ms(600), &mut states).len(), 1);
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        Some(102),
        "出来事の時刻 500 から 100ms"
    );
}

/// 一番上の `always` の再生は、表を差し替えた後は依頼の時刻で生まれる。
#[test]
fn top_always_is_born_at_the_request_time_after_a_table_replacement() {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(TOP_ALWAYS), rng));
    let mut states = empty_states();

    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(1000));
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        None,
        "出来事の時刻 1000 で生まれる（経過 0）"
    );
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), Some(102), "1000 から 100ms");

    // 表の差し替え: 再生を捨て、依頼の時刻 1120 で生まれ直す。
    rt.stop_slot_kind(Slot::Shell, &states);
    assert!(rt.playback.is_empty(), "差し替えで再生を捨てる");
    states.rebase_shell(crate::DefaultBinds::uniform(BindSet::default()));
    rt.replace_shell_table(table_of(TOP_ALWAYS));
    rt.refresh_replaced(&scope(), Slot::Shell, at_ms(1120), &mut states);
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        None,
        "依頼の時刻 1120 で生まれる（経過 0）"
    );
    rt.on_tick(at_ms(1220), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), Some(102), "1120 から 100ms");
}

/// 境界の抽選の時点で `always` の再生がまだ無くても（境界を跨ぐ刻みの直前に表を差し替えた）、
/// `always` は乱数を引かない: `random` だけの表と、引いた乱数の数と `random` の発火の時刻が同じ。
#[test]
fn always_draws_no_rng_even_when_unborn_at_the_boundary() {
    let draws = [1, 0, 1, 0, 0, 1, 0, 1];
    let run = |text: &str| {
        let (rng, probe) = counting_rng(&draws);
        let mut rt = LoopRuntime::new(cfg(table_of(text), rng));
        let mut states = empty_states();
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
        let mut seen = Vec::new();
        let mut now = 50;
        while now <= 9000 {
            if now % 1000 == 0 {
                // 境界を跨ぐ刻みの直前に差し替える＝抽選の時点で `always` の再生が無い。
                rt.stop_slot_kind(Slot::Shell, &states);
                states.rebase_shell(crate::DefaultBinds::uniform(BindSet::default()));
                rt.replace_shell_table(table_of(text));
            }
            rt.on_tick(at_ms(now), &mut states);
            let cell = states
                .current_pattern(&scope(), Slot::Shell)
                .get(1)
                .map(|f| f.surface_id);
            if seen.last().map(|(_, c)| *c) != Some(cell) {
                seen.push((now, cell));
            }
            now += 50;
        }
        let calls = probe.lock().unwrap().calls;
        (seen, calls)
    };

    let (plain, plain_calls) = run(RANDOM_ONLY);
    let (mixed, mixed_calls) = run(RANDOM_WITH_ALWAYS);
    assert!(
        plain.iter().any(|(_, c)| *c == Some(201)),
        "前提: random が発火している: {plain:?}"
    );
    assert_eq!(plain_calls, 9, "前提: 境界 1000..9000 で 1 回ずつ引く");
    assert_eq!(mixed_calls, plain_calls, "always は乱数を引かない");
    assert_eq!(mixed, plain, "random の発火の時刻が変わらない");
}

/// 一番上の `always` の途中の `-1` は「消えている」になり、再生は捨てずに周の頭へ戻って繰り返す。
/// 101（待ち 0＝経過 0）→ 100ms で `-1` → 100ms で 103（周期 200・103 は
/// 0 ミリ秒しか出ない）。
#[test]
fn top_always_blanks_on_negative_frame_and_keeps_looping() {
    let table = table_of(
        "surface0
{
animation0.interval,always
         animation0.pattern0,overlay,101,0,0,0
         animation0.pattern1,overlay,-1,100,0,0
         animation0.pattern2,overlay,103,100,0,0
}
         surface101
{
}
surface103
{
}
",
    );
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let mut states = empty_states();
    let cell =
        |states: &ScopeStates| match states.current_pattern(&scope(), Slot::Shell).cell(None, 0) {
            Cell::Rest => "rest",
            Cell::Blank => "blank",
            other => panic!("一番上の欄に {other:?}"),
        };
    let playing = |rt: &LoopRuntime| {
        rt.playback
            .get(&(scope(), Slot::Shell))
            .is_some_and(|pb| pb.contains_key(&0))
    };

    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    for (now, expect) in [
        (50, "rest"),
        (100, "blank"),
        (150, "blank"),
        (200, "rest"),
        (250, "rest"),
        (300, "blank"),
        (400, "rest"),
    ] {
        rt.on_tick(at_ms(now), &mut states);
        assert_eq!(cell(&states), expect, "{now}");
        assert!(playing(&rt), "{now}: 末尾でも負の番号でも再生は捨てない");
        assert_eq!(
            rt.playback[&(scope(), Slot::Shell)][&0].started_at,
            at_ms(0),
            "{now}: 始め直さない"
        );
    }
}

/// 待ちの最小の合計が 0 で最大の合計が 0 より長い `always` は、周 0 の最初の待ちを過ぎると何度刻んでも
/// 経過 0 の絵（最後のコマ）のまま欄に載らず、周の長さは 0 にならない（選んだ待ちが 0 の周でも止まらない）。
#[test]
fn ranged_always_with_zero_minimum_lap_holds_its_last_frame() {
    let text = "surface0\n{\nanimation0.interval,always\n\
        animation0.pattern0,overlay,10,0-50,0,0\n\
        animation0.pattern1,overlay,11,0,0,0\n}\n\
        surface10\n{\n}\nsurface11\n{\n}\n";
    let table = table_of(text);
    let anim = &table.animations(0)[0];
    let LoopTrigger::Always { lap, laps } = anim.trigger else {
        panic!("always で採る: {:?}", anim.trigger);
    };
    let period = anim.lap_period(lap);
    assert!(period > TimeSpan::ZERO, "周の長さ {period:?}");
    for e in [0, 1, 49, 50, 51, 1000] {
        assert_eq!(
            crate::test_support::at_rest::always_visible(&anim.frames, period, laps, ms(e)),
            Some(crate::timeline::AlwaysView::Frame(1)),
            "経過 {e}"
        );
    }

    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0)).expect("切り替えの Show");
    // 周 0 は選んだ最初の待ち（0〜50）の間、何も出さないことがある。
    rt.on_tick(at_ms(50), &mut states);
    for now in [50, 100, 1000, 1016] {
        assert!(rt.on_tick(at_ms(now), &mut states).is_empty(), "刻み {now}");
        assert_eq!(cell(&states, Slot::Shell, 0), None, "刻み {now}");
    }
}
