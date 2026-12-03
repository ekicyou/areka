//! 後から見えた部品の `runonce`・`periodic` の起点が、部品を見せたコマの始まりの時刻になる檻。
//!
//! どの場面も、部品が見え始めた時刻より遅れた刻みで見えたと分かる。`runonce` の開始の時刻は見せたコマの
//! 始まりの時刻、`periodic,1` の最初の周はその 1 秒後に鳴る（刻みの時刻からではない）。

use areka_emo_compose::BindSet;
use dola::TimePoint;
use dola::time::testing::at_ms;

use super::test_support::switch;
use super::tests::{cfg, counting_rng, part_clock};
use super::*;
use crate::resolve::SurfaceTarget;
use crate::test_support::{part_playing, table_of};

/// 後から見える部品の 3 語（`runonce` が 2・`periodic,1` が 3、どちらも 5 秒の長い再生）。
const WORDS: &str = "animation2.interval,runonce
animation2.pattern0,overlay,101,0,0,0
animation2.pattern1,overlay,102,5000,0,0
animation3.interval,periodic,1
animation3.pattern0,overlay,103,0,0,0
animation3.pattern1,overlay,104,5000,0,0
";

const LEAVES: &str = "surface101
{
}
surface102
{
}
surface103
{
}
surface104
{
}
surface200
{
}
";

/// 一番上の面 0 の animation の行が `top`、部品 100 の行が `part` の表（100 は 110 を element定義で置き、
/// 110 も 3 語を持つ）。
fn runtime(top: &str, part: &str, binds: &[u32]) -> (LoopRuntime, ScopeStates) {
    let table = table_of(&format!(
        "surface0
{{
{top}}}
surface100
{{
element0,overlay,110,0,0
{part}}}
surface110
{{
{WORDS}}}
{LEAVES}"
    ));
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(BindSet::from_ids(
        binds.iter().copied(),
    )));
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    (rt, states)
}

/// 部品 `part` の `runonce` が `start` に鳴り、`periodic` の最初の周が `start` の 1 秒後に鳴ることを、
/// その周の境目を越えた遅れた刻み `late` で確かめる。
fn assert_origin(rt: &mut LoopRuntime, states: &mut ScopeStates, part: u32, start: TimePoint) {
    assert_eq!(
        part_clock(rt, Slot::Shell, part, 2),
        part_playing(start),
        "部品 {part} の runonce は見せたコマの始まりに鳴る"
    );
    assert_eq!(part_clock(rt, Slot::Shell, part, 3), None);
    let lap = start + dola::TimeSpan::from_millis(1000);
    rt.on_tick(lap + dola::TimeSpan::from_millis(50), states);
    assert_eq!(
        part_clock(rt, Slot::Shell, part, 3),
        part_playing(lap),
        "部品 {part} の periodic の周は見せたコマの始まりから数える"
    );
}

/// ③: 一番上の `runonce` のコマが 100 に部品 100 を見せ、250 の刻みで見えたと分かる。親が後から見えた
/// element定義の子 110 も同じ起点になる。
#[test]
fn part_shown_by_a_frame_starts_at_the_frame_start() {
    let (mut rt, mut states) = runtime(
        "animation1.interval,runonce
animation1.pattern0,overlay,200,0,0,0
animation1.pattern1,overlay,100,100,0,0
",
        WORDS,
        &[],
    );
    assert_eq!(part_clock(&rt, Slot::Shell, 100, 2), None);
    rt.on_tick(at_ms(250), &mut states);
    assert_eq!(
        part_clock(&rt, Slot::Shell, 110, 2),
        part_playing(at_ms(100))
    );
    assert_origin(&mut rt, &mut states, 100, at_ms(100));
}

/// 2 本の辺で見えた部品は早い方の起点で構える（番号の小さい 1 が 200 から、4 が 100 から 100 を見せ、
/// 先に数える 1 の辺の起点を後の 4 の辺が早い方へ替える）。
#[test]
fn part_reached_by_two_edges_takes_the_earlier_origin() {
    let (mut rt, mut states) = runtime(
        "animation1.interval,runonce
animation1.pattern0,overlay,200,0,0,0
animation1.pattern1,overlay,100,200,0,0
animation4.interval,runonce
animation4.pattern0,overlay,200,0,0,0
animation4.pattern1,overlay,100,100,0,0
",
        WORDS,
        &[],
    );
    rt.on_tick(at_ms(250), &mut states);
    assert_origin(&mut rt, &mut states, 100, at_ms(100));
}

/// 親が後から見えた ① の子: 子だけが 3 語を持つ場合も、子の起点は親を見せたコマの始まり。
#[test]
fn element_child_of_a_part_shown_later_starts_at_the_parent_frame_start() {
    let (mut rt, mut states) = runtime(
        "animation1.interval,runonce
animation1.pattern0,overlay,200,0,0,0
animation1.pattern1,overlay,100,100,0,0
",
        "",
        &[],
    );
    rt.on_tick(at_ms(250), &mut states);
    assert_origin(&mut rt, &mut states, 110, at_ms(100));
}

/// ②: 着せ替え 5 の手順が描く 100 を、呼ばれた 5 の再生のコマが置き換え、100 で `-1` に止まると見える。
#[test]
fn bind_target_uncovered_by_a_stopped_play_starts_at_the_stop() {
    let (mut rt, mut states) = runtime(
        "animation5.interval,bind
animation5.pattern0,overlay,100,0,0,0
animation5.pattern1,overlay,200,50,0,0
animation5.pattern2,overlay,-1,50,0,0
animation6.interval,runonce
animation6.pattern0,start,5
",
        WORDS,
        &[5],
    );
    rt.on_tick(at_ms(60), &mut states);
    assert_eq!(
        part_clock(&rt, Slot::Shell, 100, 2),
        None,
        "200 を出している間は 100 が見えない"
    );
    rt.on_tick(at_ms(250), &mut states);
    assert_origin(&mut rt, &mut states, 100, at_ms(100));
}

/// ②': 一番上の `always` の周の頭（経過 0 のコマ＝欄に載らない）の先の 100 は、3000 に周が頭へ戻ると見える。
#[test]
fn always_rest_target_starts_at_the_lap_head() {
    let (mut rt, mut states) = runtime(
        "animation1.interval,always
animation1.pattern0,overlay,100,0,0,0
animation1.pattern1,overlay,200,2000,0,0
animation1.pattern2,overlay,200,1000,0,0
",
        WORDS,
        &[],
    );
    rt.on_tick(at_ms(2500), &mut states);
    assert_eq!(
        part_clock(&rt, Slot::Shell, 100, 2),
        None,
        "200 を出している間は 100 が見えない"
    );
    rt.on_tick(at_ms(3200), &mut states);
    assert_origin(&mut rt, &mut states, 100, at_ms(3000));
}

/// 前の刻み（2500）と合図（3200）の間の 3000 に周が頭へ戻って見えた 100 は、合図の作り直しが最初に
/// 見つけても、起点は合図の時刻でなく 3000（刻みだけの列と同じ）。
#[test]
fn part_first_seen_by_a_cue_rebuild_starts_at_the_lap_head_like_ticks_only() {
    const TOP: &str = "animation1.interval,always
animation1.pattern0,overlay,100,0,0,0
animation1.pattern1,overlay,200,2000,0,0
animation1.pattern2,overlay,200,1000,0,0
";
    for by_cue in [false, true] {
        let (mut rt, mut states) = runtime(TOP, WORDS, &[]);
        rt.on_tick(at_ms(2500), &mut states);
        assert_eq!(part_clock(&rt, Slot::Shell, 100, 2), None);
        if by_cue {
            rt.catch_up(
                &crate::test_support::scope(),
                Slot::Shell,
                at_ms(3200),
                &mut states,
            );
        } else {
            rt.on_tick(at_ms(3200), &mut states);
        }
        assert_origin(&mut rt, &mut states, 100, at_ms(3000));
    }
}

/// 着せ替えの合図と同じ順（`catch_up` → 着せ替えを当てる → `refresh`）で、時刻 `at` に着せ替え 5 を有効にする。
fn bind_on(rt: &mut LoopRuntime, states: &mut ScopeStates, at: TimePoint) {
    let scope = crate::test_support::scope();
    rt.catch_up(&scope, Slot::Shell, at, states);
    states.apply_bind(&scope, 5, true);
    rt.refresh(&scope, Slot::Shell, at, states);
}

/// 着せ替え 5 の手順が 100 を描く（一番上の欄 5 は空）。
const PURE_BIND: &str = "animation5.interval,bind
animation5.pattern0,overlay,100,0,0,0
";

/// ②: 着せ替えの合図の作り直しが最初に見た着せ替えの先は、合図の時刻に始まる（前の刻みの時刻ではない）。
/// 合図を前の刻みの後に遅れて処理しても同じ。
#[test]
fn bind_target_first_seen_by_the_bind_cue_starts_at_the_bind_time() {
    for late in [false, true] {
        let (mut rt, mut states) = runtime(PURE_BIND, WORDS, &[]);
        rt.on_tick(at_ms(1000), &mut states);
        if late {
            rt.on_tick(at_ms(1400), &mut states);
        }
        assert_eq!(part_clock(&rt, Slot::Shell, 100, 2), None);
        bind_on(&mut rt, &mut states, at_ms(1300));
        assert_origin(&mut rt, &mut states, 100, at_ms(1300));
    }
}

/// ②: 合図の作り直しの時は前の再生のコマ（200）が欄に残っていて、着せ替えの先 100 が次の刻みで初めて見えても、
/// 起点は再生が止まった時刻（100）でなく、着せ替えが有効になった時刻（150）。
#[test]
fn bind_target_first_seen_at_a_later_tick_starts_at_the_bind_time() {
    let (mut rt, mut states) = runtime(
        "animation5.interval,bind
animation5.pattern0,overlay,100,0,0,0
animation5.pattern1,overlay,200,50,0,0
animation5.pattern2,overlay,-1,50,0,0
animation6.interval,runonce
animation6.pattern0,start,5
",
        WORDS,
        &[],
    );
    rt.on_tick(at_ms(60), &mut states);
    assert_eq!(part_clock(&rt, Slot::Shell, 100, 2), None);
    bind_on(&mut rt, &mut states, at_ms(150));
    assert_eq!(
        part_clock(&rt, Slot::Shell, 100, 2),
        None,
        "前提: 合図の作り直しでは 200 が残っていて 100 は見えない"
    );
    rt.on_tick(at_ms(250), &mut states);
    assert_origin(&mut rt, &mut states, 100, at_ms(150));
}
