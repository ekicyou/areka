//! 部品の欄の時計を終える・置き換える・外す所が入れ物の時計の控えに足すことと、入れ物の前の評価の時刻の檻。

use areka_emo_compose::{BindSet, PartKey};
use dola::time::testing::at_ms;

use super::test_support::switch;
use super::tests::{cfg, counting_rng, shown_shell, shown_shell_with_binds};
use super::*;
use crate::origin::{CellView, Replaced};
use crate::parts::film_tests::{ONCE, table as film_table};
use crate::resolve::SurfaceTarget;
use crate::test_support::{empty_states, scope, table_of};

const PART: PartKey = PartKey::Surface(100);

/// スコープ 0 のシェルの入れ物の控えのうち、部品 100 の animation `id` のもの。
fn part(rt: &LoopRuntime, id: u32) -> Vec<Replaced> {
    rt.histories
        .get(&(scope(), Slot::Shell))
        .map_or(Vec::new(), |h| {
            h.0.iter()
                .filter(|r| r.level == Some(PART) && r.animation == id)
                .copied()
                .collect()
        })
}

fn rec(id: u32, prior: Option<CellClock>, at_millis: i64) -> Replaced {
    Replaced {
        level: Some(PART),
        animation: id,
        prior,
        prior_view: CellView::Rest,
        at: at_ms(at_millis),
    }
}

fn play(started_millis: i64) -> Option<CellClock> {
    Some(CellClock::Play {
        started_at: at_ms(started_millis),
        pace: crate::pace::Pace::REST,
    })
}

const SURFACES: &str = "surface101
{
}
surface102
{
}
surface105
{
}
surface106
{
}
surface110
{
}
surface111
{
}
surface120
{
}
surface121
{
}
surface130
{
}
surface131
{
}
";

/// 面 0 と面 1 が部品 100 を置き、100 の animation の行が `anims` の表。
fn table_with(anims: &str) -> AnimationTable {
    table_of(&format!(
        "surface0
{{
element0,overlay,100,0,0
}}
surface1
{{
element0,overlay,100,0,0
}}
surface100
{{
{anims}}}
{SURFACES}"
    ))
}

/// 面 0 を時刻 0 に出したランタイム。
fn runtime_on(anims: &str) -> (LoopRuntime, ScopeStates) {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_with(anims), rng));
    let mut states = empty_states();
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    (rt, states)
}

#[test]
fn part_play_reaching_its_last_frame_leaves_one_record() {
    let (mut rt, mut states) = runtime_on(
        "animation1.interval,runonce
animation1.pattern0,overlay,101,0,0,0
animation1.pattern1,overlay,102,100,0,0
",
    );
    rt.on_tick(at_ms(500), &mut states);
    assert_eq!(part(&rt, 1), vec![rec(1, play(0), 500)]);
}

#[test]
fn part_play_stopped_by_minus_one_leaves_one_record() {
    let (mut rt, mut states) = runtime_on(
        "animation1.interval,runonce
animation1.pattern0,overlay,101,0,0,0
animation1.pattern1,overlay,-1,100,0,0
",
    );
    rt.on_tick(at_ms(500), &mut states);
    assert_eq!(part(&rt, 1), vec![rec(1, play(0), 500)]);
}

/// 抽選の発火は前の時計（無ければ末尾で保っているコマ）を置き換えた記録を残す。
#[test]
fn part_lottery_fire_records_the_replaced_clock() {
    let table = table_with(
        "animation2.interval,random,2
animation2.pattern0,overlay,120,0,0,0
",
    );
    let (rng, _) = counting_rng(&[0, 0]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, _) = shown_shell(0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        part(&rt, 2),
        vec![rec(2, None, 1000), rec(2, play(1000), 1000)]
    );
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(
        part(&rt, 2),
        vec![
            rec(2, Some(CellClock::Holding { frame_index: 0 }), 2000),
            rec(2, play(2000), 2000),
        ]
    );
}

#[test]
fn part_play_dropped_by_bind_leaves_one_record() {
    let table = table_with(
        "animation5.interval,bind+random,2
animation5.pattern0,overlay,105,0,0,0
animation5.pattern1,overlay,106,500,0,0
",
    );
    let (rng, _) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, scope) = shown_shell_with_binds(0, BindSet::from_ids([5]));
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    states.apply_bind(&scope, 5, false);
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(part(&rt, 5), vec![rec(5, play(1000), 1100)]);
}

/// 窓が閉じて捨てる回数つきの `always` は、閉じた評価の時刻で 1 件残す。
#[test]
fn closing_the_window_records_the_dropped_finite_always() {
    let table = film_table();
    let (mut rng, _) = counting_rng(&[]);
    let mut clocks = PartClocks::default();
    let mut history = CellHistory::default();
    for (now, open) in [(0, true), (100, false)] {
        history.clear();
        clocks.advance(
            &scope(),
            Slot::Balloon,
            3,
            &SlotGates {
                binds: &BindSet::default(),
                hover: None,
            },
            &table,
            at_ms(now),
            false,
            open,
            None,
            &mut rng,
            (&mut crate::seeded_rng(0), &mut crate::seeded_rng(0)),
            &crate::test_support::NO_TOP,
            &mut history,
            &mut PatternState::default(),
        );
    }
    assert_eq!(
        history.0,
        vec![Replaced {
            level: Some(PartKey::Film(ONCE)),
            animation: 0,
            prior: Some(CellClock::Always {
                started_at: at_ms(0),
                pace: crate::pace::Pace::REST,
            }),
            prior_view: CellView::Rest,
            at: at_ms(100),
        }]
    );
}

/// 引き金が終えた再生を入れ替えると、終えた再生と、末尾で保っていたコマの 2 件を残す。
#[test]
fn part_trigger_replacing_a_finished_play_records_both_clocks() {
    let (mut rt, mut states) = runtime_on(
        "animation3.interval,periodic,1
animation3.pattern0,overlay,130,0,0,0
animation3.pattern1,overlay,131,500,0,0
",
    );
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(part(&rt, 3), vec![rec(3, None, 1000)]);
    rt.on_tick(at_ms(1100), &mut states);
    rt.on_tick(at_ms(2500), &mut states);
    assert_eq!(
        part(&rt, 3),
        vec![
            rec(3, play(1000), 2000),
            rec(3, Some(CellClock::Holding { frame_index: 1 }), 2000),
            rec(3, play(2000), 2500),
        ]
    );
}

/// 呼び出しの始めと止めは、それぞれの予定の時刻で 1 件ずつ残す。
#[test]
fn part_call_start_and_stop_each_leave_one_record() {
    let (mut rt, mut states) = runtime_on(
        "animation1.interval,never
animation1.pattern0,overlay,110,0,0,0
animation1.pattern1,overlay,111,1000,0,0
animation2.interval,runonce
animation2.pattern0,overlay,120,100,0,0
animation2.pattern1,start,1
animation2.pattern2,overlay,121,200,0,0
animation2.pattern3,stop,1
",
    );
    rt.on_tick(at_ms(200), &mut states);
    assert_eq!(part(&rt, 1), vec![rec(1, None, 100)]);
    rt.on_tick(at_ms(400), &mut states);
    assert_eq!(part(&rt, 1), vec![rec(1, play(100), 300)]);
}

/// 前の評価の時刻は、刻みと面に入った作り直しでだけ進み、一番上の再生を進めない作り直しでは残る。
#[test]
fn evaluated_at_moves_on_ticks_and_entering_rebuilds_only() {
    let (mut rt, mut states) = runtime_on(
        "animation1.interval,random,2
animation1.pattern0,overlay,110,0,0,0
",
    );
    let evaluated = |rt: &LoopRuntime| rt.parts.evaluated_at(&scope(), Slot::Shell);
    assert_eq!(evaluated(&rt), Some(at_ms(0)), "面に入った作り直し");
    rt.on_tick(at_ms(500), &mut states);
    assert_eq!(evaluated(&rt), Some(at_ms(500)), "刻み");
    rt.refresh(&scope(), Slot::Shell, at_ms(600), &mut states);
    assert_eq!(evaluated(&rt), Some(at_ms(500)), "着せ替えの後の作り直し");
    rt.catch_up(&scope(), Slot::Shell, at_ms(700), &mut states);
    assert_eq!(evaluated(&rt), Some(at_ms(500)), "合図の後の作り直し");
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(800));
    assert_eq!(evaluated(&rt), Some(at_ms(800)), "別の面に入った作り直し");
}
