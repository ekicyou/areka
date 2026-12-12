//! 一番上の欄の時計を終える・置き換える・外す所が、入れ物の時計の控えに足すことの檻。

use areka_emo_compose::BindSet;
use areka_parsers::shell::Interval;
use dola::time::testing::at_ms;

use super::test_support::{shell_runtime, switch};
use super::tests::{cfg, counting_rng, shown_shell, shown_shell_with_binds, table_single};
use super::*;
use crate::origin::{CellView, Replaced};
use crate::resolve::SurfaceTarget;
use crate::test_support::{scope, table_of};

/// スコープ 0 のシェルの入れ物の控えのうち、一番上の animation `id` のもの。
fn top(rt: &LoopRuntime, id: u32) -> Vec<Replaced> {
    rt.histories
        .get(&(scope(), Slot::Shell))
        .map_or(Vec::new(), |h| {
            h.0.iter()
                .filter(|r| r.level.is_none() && r.animation == id)
                .copied()
                .collect()
        })
}

fn rec(id: u32, prior: Option<CellClock>, at_millis: i64) -> Replaced {
    Replaced {
        level: None,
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

const SURFACES: &str = "surface100
{
}
surface101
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
surface140
{
}
surface141
{
}
surface150
{
}
";

fn runtime_on(face: &str) -> (LoopRuntime, ScopeStates) {
    let (mut rt, mut states) = shell_runtime(&format!("{face}{SURFACES}"));
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    (rt, states)
}

#[test]
fn top_play_reaching_its_last_frame_leaves_one_record() {
    let (mut rt, mut states) = runtime_on(
        "surface0
{
animation1.interval,runonce
animation1.pattern0,overlay,100,0,0,0
animation1.pattern1,overlay,101,100,0,0
}
",
    );
    rt.on_tick(at_ms(500), &mut states);
    assert_eq!(top(&rt, 1), vec![rec(1, play(0), 500)]);
}

#[test]
fn top_play_stopped_by_minus_one_leaves_one_record() {
    let (mut rt, mut states) = runtime_on(
        "surface0
{
animation1.interval,runonce
animation1.pattern0,overlay,100,0,0,0
animation1.pattern1,overlay,-1,100,0,0
}
",
    );
    rt.on_tick(at_ms(500), &mut states);
    assert_eq!(top(&rt, 1), vec![rec(1, play(0), 500)]);
}

/// 抽選の発火は前の時計（無ければ末尾で保っているコマ）を置き換えた記録を残す。
#[test]
fn top_lottery_fire_records_the_replaced_clock() {
    let table = table_of(&format!(
        "surface0
{{
animation2.interval,random,2
animation2.pattern0,overlay,120,0,0,0
}}
{SURFACES}"
    ));
    let (rng, _) = counting_rng(&[0, 0]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, _) = shown_shell(0);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        top(&rt, 2),
        vec![rec(2, None, 1000), rec(2, play(1000), 1000)]
    );
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(
        top(&rt, 2),
        vec![
            rec(2, Some(CellClock::Holding { frame_index: 0 }), 2000),
            rec(2, play(2000), 2000),
        ]
    );
}

#[test]
fn top_play_dropped_by_bind_leaves_one_record() {
    let table = table_single(
        10,
        7,
        Interval::BindRandom { k: 4 },
        &[(1412, 0), (1411, 150), (1410, 22)],
    );
    let (rng, _) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, scope) = shown_shell_with_binds(10, BindSet::from_ids([7]));
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    states.apply_bind(&scope, 7, false);
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(top(&rt, 7), vec![rec(7, play(1000), 1100)]);
}

/// 着せ替えから外れて止めた `bind+always` の控えは、ほかの `always` と同じ種類の時計で残る。
#[test]
fn top_always_dropped_by_bind_leaves_one_record() {
    let table = table_of(
        "surface0
{
animation5.interval,bind+always
animation5.pattern0,overlay,100,0
animation5.pattern1,overlay,101,500
}
surface100
{
}
surface101
{
}
",
    );
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, scope) = shown_shell_with_binds(0, BindSet::from_ids([5]));
    rt.on_tick(at_ms(100), &mut states);
    states.apply_bind(&scope, 5, false);
    rt.on_tick(at_ms(200), &mut states);
    let prior = CellClock::Always {
        started_at: at_ms(100),
        pace: crate::pace::Pace::REST,
    };
    assert_eq!(top(&rt, 5), vec![rec(5, Some(prior), 200)]);
}

#[test]
fn top_play_not_in_table_leaves_one_record() {
    let table = table_of(&format!(
        "surface0
{{
animation1.interval,never
animation1.pattern0,overlay,100,0,0,0
}}
{SURFACES}"
    ));
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, scope) = shown_shell(0);
    rt.on_tick(at_ms(0), &mut states);
    rt.playback.entry((scope, Slot::Shell)).or_default().insert(
        99,
        Playback {
            started_at: at_ms(0),
            acts_through: None,
            pace: crate::pace::Pace::REST,
        },
    );
    rt.on_tick(at_ms(100), &mut states);
    assert_eq!(top(&rt, 99), vec![rec(99, play(0), 100)]);
}

/// 引き金が終えた再生を入れ替えると、終えた再生と、末尾で保っていたコマの 2 件を残す。
#[test]
fn top_trigger_replacing_a_finished_play_records_both_clocks() {
    let (mut rt, mut states) = runtime_on(
        "surface0
{
animation3.interval,periodic,1
animation3.pattern0,overlay,130,0,0,0
animation3.pattern1,overlay,131,500,0,0
}
",
    );
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(top(&rt, 3), vec![rec(3, None, 1000)]);
    rt.on_tick(at_ms(1100), &mut states);
    rt.on_tick(at_ms(2500), &mut states);
    assert_eq!(
        top(&rt, 3),
        vec![
            rec(3, play(1000), 2000),
            rec(3, Some(CellClock::Holding { frame_index: 1 }), 2000),
            rec(3, play(2000), 2500),
        ]
    );
}

/// 呼び出しの始めと止めは、それぞれの予定の時刻で 1 件ずつ残す。
#[test]
fn top_call_start_and_stop_each_leave_one_record() {
    let (mut rt, mut states) = runtime_on(
        "surface0
{
animation1.interval,never
animation1.pattern0,overlay,110,0,0,0
animation1.pattern1,overlay,111,1000,0,0
animation2.interval,runonce
animation2.pattern0,overlay,120,100,0,0
animation2.pattern1,start,1
animation2.pattern2,overlay,121,200,0,0
animation2.pattern3,stop,1
}
",
    );
    rt.on_tick(at_ms(200), &mut states);
    assert_eq!(top(&rt, 1), vec![rec(1, None, 100)]);
    rt.on_tick(at_ms(400), &mut states);
    assert_eq!(top(&rt, 1), vec![rec(1, play(100), 300)]);
}

#[test]
fn top_always_start_leaves_one_record() {
    let table = table_of(&format!(
        "surface0
{{
animation4.interval,always
animation4.pattern0,overlay,140,0,0,0
animation4.pattern1,overlay,141,100,0,0
}}
{SURFACES}"
    ));
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, _) = shown_shell(0);
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(top(&rt, 4), vec![rec(4, None, 0)]);
}

/// 合図の後の作り直しで、鳴らした再生の頭が待ちの前なら欄を外した記録も残す。
/// この記録は後ろへたどっても何も変えない: 外した再生は外した時刻に始まり、覆う区間が空だから。
#[test]
fn refresh_head_removal_leaves_a_record() {
    let (rt, _states) = runtime_on(
        "surface0
{
animation5.interval,runonce
animation5.pattern0,overlay,150,100,0,0
}
",
    );
    assert_eq!(top(&rt, 5), vec![rec(5, None, 0), rec(5, play(0), 0)]);
}

#[test]
fn refresh_start_always_leaves_one_record() {
    let (mut rt, mut states) = shell_runtime(&format!(
        "surface0
{{
animation4.interval,always
animation4.pattern0,overlay,140,0,0,0
animation4.pattern1,overlay,141,100,0,0
}}
{SURFACES}"
    ));
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(300));
    assert_eq!(top(&rt, 4), vec![rec(4, None, 300)]);
}

/// 出来事の時刻より前に予定された呼び出しは、その予定の時刻で残す。
#[test]
fn refresh_call_before_the_event_leaves_one_record() {
    let (mut rt, mut states) = runtime_on(
        "surface0
{
animation1.interval,never
animation1.pattern0,overlay,110,0,0,0
animation1.pattern1,overlay,111,1000,0,0
animation2.interval,runonce
animation2.pattern0,overlay,120,100,0,0
animation2.pattern1,start,1
}
",
    );
    rt.refresh(&scope(), Slot::Shell, at_ms(200), &mut states);
    assert_eq!(top(&rt, 1), vec![rec(1, None, 100)]);
}

/// 直前の刻みより前の出来事でも、出来事の時刻と刻みの間に予定された呼び出しをその時刻で残す。
#[test]
fn refresh_call_between_the_event_and_the_last_tick_leaves_one_record() {
    let (mut rt, mut states) = shell_runtime(&format!(
        "surface0
{{
}}
surface1
{{
animation1.interval,never
animation1.pattern0,overlay,110,0,0,0
animation1.pattern1,overlay,111,1000,0,0
animation2.interval,runonce
animation2.pattern0,overlay,120,100,0,0
animation2.pattern1,start,1
}}
{SURFACES}"
    ));
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    rt.on_tick(at_ms(300), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(50));
    assert_eq!(top(&rt, 1), vec![rec(1, None, 150)]);
}
