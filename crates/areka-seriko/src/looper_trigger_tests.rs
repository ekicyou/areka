//! 一番上の面の `runonce`・`periodic` の檻。
//!
//! 面の切り替えはアクターと同じ順（`apply` → `on_surface_shown` → `on_surface_changed` →
//! `refresh`）で踏む。刻みは `on_tick(now_ms)`、出来事の時刻は `refresh` の `at_ms`、乱数は注入列で、
//! どれも決定論。時刻は観測の後にだけ進める。

use dola::time::testing::{at_ms, ms};
use std::collections::BTreeMap;

use areka_emo_compose::BindSet;

use super::test_support::{cell, note_balloon, shell_runtime, started, switch};
use super::tests::{always_fire, cfg, counting_rng, pattern_of, shown_shell};
use super::*;
use crate::resolve::SurfaceTarget;
use crate::state::BindApplyOutcome;
use crate::test_support::count;
use crate::test_support::{capture_logs, empty_states, scope, table_of};

/// 面 0 の一番上: `runonce`（animation 0＝301 → 100ms で 302 → 100ms で `-1`・全部で 200ms）と
/// `periodic,1`（animation 1＝401 → 100ms で 402 → 300ms で `-1`・全部で 400ms）。面 1 は何も持たない。
const TRIGGERS: &str = "surface0\n{\n\
    animation0.interval,runonce\n\
    animation0.pattern0,overlay,301,0,0,0\n\
    animation0.pattern1,overlay,302,100,0,0\n\
    animation0.pattern2,overlay,-1,100,0,0\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,401,0,0,0\n\
    animation1.pattern1,overlay,402,100,0,0\n\
    animation1.pattern2,overlay,-1,300,0,0\n}\n\
    surface1\n{\n}\n\
    surface301\n{\n}\nsurface302\n{\n}\nsurface401\n{\n}\nsurface402\n{\n}\n";

/// 起動後の最初の表示で `runonce` が 1 回だけ鳴る。開始は出来事の時刻そのもので、切り替えの指令が
/// 頭のコマを載せ、遅れた刻みは過ぎた分だけ進み、`-1` で消して終え、その後は鳴らない。境界を何度跨いでも乱数を引かない。
#[test]
fn runonce_plays_once_from_the_event_time_on_first_show() {
    let (rng, probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(TRIGGERS), rng));
    let mut states = empty_states();
    assert!(rt.on_tick(at_ms(1000), &mut states).is_empty());

    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(1030)).expect("Show");
    assert_eq!(
        pattern_of(&cmd).get(0).map(|f| f.surface_id),
        Some(301),
        "切り替えの指令が頭のコマを載せる（次の刻みを待たない）"
    );
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(1030)),
        "開始は出来事の時刻（刻みの境目に丸めない）"
    );

    assert!(
        rt.on_tick(at_ms(1100), &mut states).is_empty(),
        "経過 70＝頭のコマのまま"
    );
    assert_eq!(rt.on_tick(at_ms(1140), &mut states).len(), 1);
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        Some(302),
        "経過 110 で 2 枚目"
    );
    rt.on_tick(at_ms(1230), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), None, "`-1` で消す");
    assert_eq!(started(&rt, Slot::Shell, 0), None, "`-1` で終える");

    let logs = capture_logs(|| {
        let mut now = 1250;
        while now <= 4000 {
            rt.on_tick(at_ms(now), &mut states);
            assert_eq!(
                started(&rt, Slot::Shell, 0),
                None,
                "{now}: 2 回目は鳴らない"
            );
            assert_eq!(cell(&states, Slot::Shell, 0), None, "{now}");
            now += 50;
        }
    });
    assert_eq!(
        count(&logs, "trigger runonce を鳴らした"),
        0,
        "2 回目は鳴らない（鳴らしてすぐ捨てる再生も無い）"
    );
    assert_eq!(probe.lock().unwrap().calls, 0, "3 語は乱数を引かない");
}

/// 先の 1 回をつないだ周期と抽選: 面に入った時刻に 1 回ずつ始まり、抽選はその再生中は乱数を引かず、終わって
/// から引く。周期は入った時刻から数えた境目で鳴る。記録は始めた語で残る。
#[test]
fn first_start_then_the_joined_word_on_the_top_surface() {
    let (rng, probe) = counting_rng(&[1, 0]);
    let text = "surface0\n{\n\
        animation0.interval,runonce+random,5\n\
        animation0.pattern0,overlay,301,0,0,0\n\
        animation0.pattern1,overlay,-1,1500,0,0\n\
        animation1.interval,runonce+periodic,2\n\
        animation1.pattern0,overlay,401,0,0,0\n\
        animation1.pattern1,overlay,-1,100,0,0\n}\n\
        surface301\n{\n}\nsurface401\n{\n}\n";
    let mut rt = LoopRuntime::new(cfg(table_of(text), rng));
    let mut states = empty_states();
    let both = |rt: &LoopRuntime| [0, 1].map(|id| started(rt, Slot::Shell, id));
    let logs = capture_logs(|| {
        rt.on_tick(at_ms(100), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(130)).expect("Show");
        assert_eq!(both(&rt), [Some(at_ms(130)); 2], "面に入った時刻");

        rt.on_tick(at_ms(1010), &mut states);
        assert_eq!(both(&rt), [Some(at_ms(130)), None]);
        assert_eq!(probe.lock().unwrap().calls, 0, "再生中は引かない");

        rt.on_tick(at_ms(2010), &mut states);
        assert_eq!(both(&rt), [None, None], "抽選は外れ");
        rt.on_tick(at_ms(2150), &mut states);
        assert_eq!(both(&rt), [None, Some(at_ms(2130))], "周期は入った時刻から");
        rt.on_tick(at_ms(3010), &mut states);
        assert_eq!(both(&rt), [Some(at_ms(3010)), None], "抽選は当たり");
    });
    assert_eq!(probe.lock().unwrap().calls, 2);
    assert_eq!(count(&logs, "trigger runonce を鳴らした"), 2, "{logs:#?}");
    assert_eq!(count(&logs, "trigger periodic を鳴らした"), 1, "{logs:#?}");
}

/// 一番上が先の 1 回をつないだ抽選だけの面（ほかに 3 語は無い）。
const ONLY_FIRST_THEN_RANDOM: &str = "surface0\n{\n\
    animation0.interval,runonce+random,5\n\
    animation0.pattern0,overlay,301,0,0,0\n\
    animation0.pattern1,overlay,-1,300,0,0\n}\n\
    surface301\n{\n}\n";

/// 先の 1 回をつないだ抽選だけの面でも、面に入った時刻に始まる。
#[test]
fn first_start_before_a_lottery_fires_without_any_other_trigger_word() {
    let (mut rt, mut states) = shell_runtime(ONLY_FIRST_THEN_RANDOM);
    rt.on_tick(at_ms(100), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(130)).expect("Show");
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(130)));
}

/// 面の切り替えの評価を通らずに出ている面では、最初の刻みが先の 1 回を始める（抽選は引かない）。
#[test]
fn first_start_before_a_lottery_is_judged_by_a_tick() {
    let (rng, probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table_of(ONLY_FIRST_THEN_RANDOM), rng));
    let (mut states, _) = shown_shell(0);
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(1050)));
    assert_eq!(probe.lock().unwrap().calls, 0);
}

/// 同じ面の再指定と、着せ替えだけの変化では `runonce` は鳴らない。
#[test]
fn runonce_stays_silent_on_same_surface_and_dress_change() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(10)),
        "前提: 最初は鳴る"
    );
    rt.on_tick(at_ms(300), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None, "前提: 鳴り終えた");

    assert!(
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(320)).is_none(),
        "同じ面の再指定は切り替わりでない"
    );
    rt.on_tick(at_ms(330), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None, "再指定では鳴らない");

    // 着せ替えだけ: アクターは面の切り替えの知らせ無しで評価だけを呼ぶ。
    assert!(matches!(
        states.apply_bind(&scope(), 7, true),
        BindApplyOutcome::Changed(_)
    ));
    rt.refresh(&scope(), Slot::Shell, at_ms(340), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None, "着せ替えでは鳴らない");
    rt.on_tick(at_ms(350), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None);
    assert_eq!(cell(&states, Slot::Shell, 0), None);
}

/// 別の面から戻ったとき・非表示から戻ったときは、戻った出来事の時刻でもう 1 回鳴る。3 語の無い面と
/// 非表示の間は引き金の状態を持たない。
#[test]
fn runonce_replays_on_return_and_after_hidden() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(10)));
    rt.on_tick(at_ms(300), &mut states);

    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(400)).expect("1 へ");
    rt.on_tick(at_ms(420), &mut states);
    assert!(rt.armed.is_empty(), "3 語の無い面では構えない");
    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(450)).expect("0 へ");
    assert_eq!(pattern_of(&cmd).get(0).map(|f| f.surface_id), Some(301));
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(450)),
        "戻ったら鳴る"
    );
    rt.on_tick(at_ms(700), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None);

    switch(&mut rt, &mut states, SurfaceTarget::Hide, at_ms(800)).expect("Hide");
    rt.on_tick(at_ms(820), &mut states);
    assert!(rt.armed.is_empty(), "非表示の間は構えない");
    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(900)).expect("0 へ");
    assert_eq!(pattern_of(&cmd).get(0).map(|f| f.surface_id), Some(301));
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(900)),
        "非表示から戻ったら鳴る"
    );
}

/// `periodic` は切り替わった瞬間には鳴らず、出来事の時刻を起点に数値秒ちょうどの境目で鳴る。開始は
/// 境目そのもので、遅れた刻みは過ぎた分だけ進んだコマを同じ刻みで出す。
#[test]
fn periodic_fires_at_exact_laps_from_the_event_time() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    let cmd = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    assert!(
        pattern_of(&cmd).get(1).is_none(),
        "切り替わった瞬間には鳴らない"
    );
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), None, "起点 30 から 970ms");

    rt.on_tick(at_ms(1150), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(1030)),
        "開始は起点＋1000 そのもの（刻みの時刻ではない）"
    );
    assert_eq!(
        cell(&states, Slot::Shell, 1),
        Some(402),
        "遅れた 120ms の分だけ進んだコマ"
    );
    rt.on_tick(at_ms(1500), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), None, "1 回流して終える");
    assert_eq!(cell(&states, Slot::Shell, 1), None);

    rt.on_tick(at_ms(2040), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(2030)),
        "2 周目の境目"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), Some(401));
}

/// 面を離れたら定期の再生は止まり、戻った出来事の時刻が新しい起点になる。
#[test]
fn periodic_stops_on_leaving_and_restarts_from_the_return_time() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(500)).expect("1 へ");
    assert!(
        rt.on_tick(at_ms(1100), &mut states).is_empty(),
        "離れた面の境目（1030）では鳴らない"
    );
    assert!(rt.playback.values().all(|plays| plays.is_empty()));

    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(1200)).expect("0 へ");
    rt.on_tick(at_ms(2100), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "前の起点 30 の境目（2030）では鳴らない"
    );
    rt.on_tick(at_ms(2210), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(2200)),
        "戻った時刻 1200 が新しい起点"
    );
}

/// 面 0 の一番上: `periodic,1` で、周期より長い再生（401 → 1500ms で 402＝末尾に残る）。
const LONG_PERIODIC: &str = "surface0\n{\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,401,0,0,0\n\
    animation1.pattern1,overlay,402,1500,0,0\n}\n\
    surface401\n{\n}\nsurface402\n{\n}\n";

/// 境目が来たときに同じ animation がまだ再生中なら、その回は始めず（コマを乱さず）、飛ばした回が
/// 後から鳴ることも無い。次の境目で鳴る。
#[test]
fn periodic_skips_a_lap_while_still_playing() {
    let (mut rt, mut states) = shell_runtime(LONG_PERIODIC);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    rt.on_tick(at_ms(1040), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(1030)));

    rt.on_tick(at_ms(2040), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(1030)),
        "再生中の境目（2030）では始め直さない"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), Some(401), "コマを乱さない");

    rt.on_tick(at_ms(2540), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 1), Some(402), "末尾のコマ");
    assert_eq!(started(&rt, Slot::Shell, 1), None, "末尾で終える");
    rt.on_tick(at_ms(2600), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "飛ばした回は後から鳴らない"
    );

    rt.on_tick(at_ms(3040), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(3030)),
        "次の境目で鳴る"
    );
}

/// 面 0 の一番上: `periodic,1` で、長さが周期ちょうどの再生（401 → 400ms で 402 → 600ms で `-1`・
/// 全部で 1000ms）。
const EXACT_PERIODIC_STOP: &str = "surface0\n{\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,401,0,0,0\n\
    animation1.pattern1,overlay,402,400,0,0\n\
    animation1.pattern2,overlay,-1,600,0,0\n}\n\
    surface401\n{\n}\nsurface402\n{\n}\n";

/// [`EXACT_PERIODIC_STOP`] と同じ長さで、`-1` の代わりに末尾のコマ（403）が残る再生。
const EXACT_PERIODIC_RESIDUAL: &str = "surface0\n{\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,401,0,0,0\n\
    animation1.pattern1,overlay,402,400,0,0\n\
    animation1.pattern2,overlay,403,600,0,0\n}\n\
    surface401\n{\n}\nsurface402\n{\n}\nsurface403\n{\n}\n";

/// 長さが周期ちょうどの再生は、終わりと次の境目が同じ時刻になる。境目の時刻にはもう再生中でないので
/// 毎周鳴る（1 周おきにならない）。終えたのにまだ片付けていなかった前の再生は、終わりの記録を 1 件
/// 残して入れ替わり、絵は新しい再生の経過のコマになる。
#[test]
fn periodic_as_long_as_its_period_fires_at_every_lap() {
    for (text, end) in [
        (EXACT_PERIODIC_STOP, "seriko: loop 停止"),
        (EXACT_PERIODIC_RESIDUAL, "seriko: loop 末尾残留"),
    ] {
        let (mut rt, mut states) = shell_runtime(text);
        let logs = capture_logs(|| {
            rt.on_tick(at_ms(0), &mut states);
            switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30));
            // （刻みの時刻, 開始の時刻, 欄の絵）: 境目を過ぎた刻み・周の途中の刻み・境目ちょうどの刻み
            // （3030）・前の再生の終わり＝境目をまたいだ遅い刻み（4500）。
            for (now, start, shown) in [
                (1040, 1030, 401),
                (1500, 1030, 402),
                (2040, 2030, 401),
                (2500, 2030, 402),
                (3030, 3030, 401),
                (4500, 4030, 402),
            ] {
                rt.on_tick(at_ms(now), &mut states);
                assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(start)), "{now}");
                assert_eq!(cell(&states, Slot::Shell, 1), Some(shown), "{now}");
            }
        });
        assert_eq!(
            count(&logs, "seriko: trigger periodic を鳴らした"),
            4,
            "{logs:?}"
        );
        assert_eq!(
            count(&logs, end),
            3,
            "入れ替わった再生 1 本につき終わりの記録 1 件: {logs:?}"
        );
    }
}

/// 境目の時刻にまだ再生中だった周は、その境目を見る刻みが再生の終わりより後に来ても飛ばす
/// （「再生中か」は刻みの時刻でなく境目の時刻で測る）。
#[test]
fn periodic_skips_a_lap_playing_at_the_boundary_even_when_seen_by_a_late_tick() {
    let (mut rt, mut states) = shell_runtime(LONG_PERIODIC);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    rt.on_tick(at_ms(1040), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(1030)));

    // 再生は 2530 で終わる。境目 2030 を見る刻みは、その後の 2600。
    rt.on_tick(at_ms(2600), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "境目 2030 では再生中だった＝始めない"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), Some(402), "末尾のコマが残る");
    rt.on_tick(at_ms(2700), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "飛ばした周は後から鳴らない"
    );

    rt.on_tick(at_ms(3040), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(3030)),
        "次の境目で鳴る"
    );
}

/// 前の再生の終わりと次の境目の両方をまたいだ刻み（終わり < 境目 < 刻み）は、境目で 1 回だけ鳴らす。
/// 前の再生の終わりの記録は 1 件。
#[test]
fn periodic_fires_at_the_boundary_when_a_late_tick_spans_the_previous_end() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    let logs = capture_logs(|| {
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30));
        rt.on_tick(at_ms(1040), &mut states);
        assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(1030)));

        // 再生は 1430 で終わり、次の境目は 2030。その間に刻みは来ない。
        rt.on_tick(at_ms(2100), &mut states);
        assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(2030)), "境目から");
        assert_eq!(cell(&states, Slot::Shell, 1), Some(401), "経過 70");
        rt.on_tick(at_ms(2140), &mut states);
        assert_eq!(cell(&states, Slot::Shell, 1), Some(402), "経過 110");
    });
    let periodic: Vec<String> = logs
        .into_iter()
        .filter(|l| l.contains("animation_id=1"))
        .collect();
    assert_eq!(
        count(&periodic, "seriko: trigger periodic を鳴らした"),
        2,
        "{periodic:?}"
    );
    assert_eq!(count(&periodic, "seriko: loop 停止"), 1, "{periodic:?}");
}

/// 1 回の刻みで境目を 2 つまたいでも、始めるのは 1 回だけ（開始は最新の境目）で、またいだ数を
/// 積み上げない。
#[test]
fn periodic_fires_once_when_a_tick_spans_two_laps() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");

    rt.on_tick(at_ms(2100), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(2030)),
        "境目 1030・2030 をまたいだ刻みは最新の境目から"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), Some(401), "経過 70");
    rt.on_tick(at_ms(2500), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), None, "1 回流して終える");
    rt.on_tick(at_ms(2600), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "またいだ数を積み上げない"
    );
    rt.on_tick(at_ms(3040), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(3030)));
}

/// 表の差し替えで引き金の状態を捨て、依頼の時刻で構え直す（間を空けた最初の刻みの時刻ではない）。
#[test]
fn table_replacement_drops_trigger_state_and_rearms_at_the_request_time() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
    rt.on_tick(at_ms(300), &mut states);
    assert!(rt.armed.contains_key(&(scope(), Slot::Shell)), "前提");

    rt.stop_slot_kind(Slot::Shell, &states);
    assert!(rt.armed.is_empty(), "差し替えで捨てる");
    states.rebase_shell(crate::DefaultBinds::uniform(BindSet::default()));
    rt.replace_shell_table(table_of(TRIGGERS));
    rt.refresh_replaced(&scope(), Slot::Shell, at_ms(320), &mut states);

    rt.on_tick(at_ms(350), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(320)),
        "依頼の時刻で構え直す"
    );
    rt.on_tick(at_ms(1360), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(1320)),
        "構え直した時刻が起点"
    );
}

/// 面 0 の一番上に `always`（animation 0）と `random`（animation 1）だけ（3 語なし）。
const NO_TRIGGER_WORDS: &str = "surface0\n{\n\
    animation0.interval,always\n\
    animation0.pattern0,overlay,101,0,0,0\n\
    animation0.pattern1,overlay,102,100,0,0\n\
    animation1.interval,random,2\n\
    animation1.pattern0,overlay,201,0,0,0\n\
    animation1.pattern1,overlay,-1,300,0,0\n}\n\
    surface101\n{\n}\nsurface102\n{\n}\nsurface201\n{\n}\n";

/// 3 語の無い表では、`random` が再生中でも `always` が回っていても、引き金の状態も記録も生まれない。
#[test]
fn tables_without_trigger_words_keep_no_trigger_state() {
    let mut rt = LoopRuntime::new(cfg(table_of(NO_TRIGGER_WORDS), always_fire()));
    let mut states = empty_states();

    let logs = capture_logs(|| {
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
        let mut now = 50;
        while now <= 3000 {
            rt.on_tick(at_ms(now), &mut states);
            assert!(rt.armed.is_empty(), "{now}: 引き金の状態は空のまま");
            now += 50;
        }
    });
    assert!(
        count(&logs, "seriko: loop 抽選発火") >= 1,
        "陽性対照: random は再生している: {logs:?}"
    );
    assert_eq!(count(&logs, "seriko: trigger"), 0, "{logs:?}");
}

/// 面 0 の一番上に `random`（animation 1）だけ。
const RANDOM_ONLY: &str = "surface0\n{\n\
    animation1.interval,random,2\n\
    animation1.pattern0,overlay,201,0,0,0\n\
    animation1.pattern1,overlay,-1,300,0,0\n}\n\
    surface201\n{\n}\n";

/// [`RANDOM_ONLY`] の面 0 に `runonce`（animation 0）と `periodic,1`（animation 2）を足したもの。
const RANDOM_WITH_TRIGGERS: &str = "surface0\n{\n\
    animation0.interval,runonce\n\
    animation0.pattern0,overlay,301,0,0,0\n\
    animation0.pattern1,overlay,-1,200,0,0\n\
    animation1.interval,random,2\n\
    animation1.pattern0,overlay,201,0,0,0\n\
    animation1.pattern1,overlay,-1,300,0,0\n\
    animation2.interval,periodic,1\n\
    animation2.pattern0,overlay,401,0,0,0\n\
    animation2.pattern1,overlay,-1,400,0,0\n}\n\
    surface201\n{\n}\nsurface301\n{\n}\nsurface401\n{\n}\n";

/// `random` だけの表と、同じ面に `runonce`・`periodic` を足した表で、同じ乱数の列を与えると `random` の
/// 発火の時刻と乱数を引いた回数が同じで、足した 2 本もそれぞれの決まりで鳴る。
#[test]
fn trigger_words_beside_random_do_not_interfere() {
    let draws = [1, 0, 1, 1, 0, 0, 1, 0];
    let run = |text: &str| {
        let (rng, probe) = counting_rng(&draws);
        let mut rt = LoopRuntime::new(cfg(table_of(text), rng));
        let mut states = empty_states();
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
        let runonce = started(&rt, Slot::Shell, 0);
        let (mut random, mut periodic) = (Vec::new(), Vec::new());
        let mut now = 0;
        while now <= 9000 {
            rt.on_tick(at_ms(now), &mut states);
            let seen = cell(&states, Slot::Shell, 1);
            if random.last().map(|(_, c)| *c) != Some(seen) {
                random.push((now, seen));
            }
            if let Some(at) = started(&rt, Slot::Shell, 2)
                && periodic.last() != Some(&at)
            {
                periodic.push(at);
            }
            now += 50;
        }
        let calls = probe.lock().unwrap().calls;
        (random, calls, runonce, periodic)
    };

    let (plain, plain_calls, _, _) = run(RANDOM_ONLY);
    let (mixed, mixed_calls, runonce, periodic) = run(RANDOM_WITH_TRIGGERS);
    assert!(
        plain.iter().any(|(_, c)| *c == Some(201)),
        "前提: random が発火している: {plain:?}"
    );
    assert_eq!(mixed, plain, "random の発火の時刻が変わらない");
    assert_eq!(mixed_calls, plain_calls, "引いた乱数の数が同じ");
    assert_eq!(runonce, Some(at_ms(0)), "runonce は切り替えで鳴る");
    assert_eq!(
        periodic,
        (1..=9).map(|lap| at_ms(lap * 1000)).collect::<Vec<_>>(),
        "periodic は 1 秒ごとに鳴る"
    );
}

/// 面 0 の一番上には何も無く、別の面 5 に `talk,3` が在る表。
const TALK_ELSEWHERE: &str = "surface0\n{\n}\n\
    surface5\n{\n\
    animation0.interval,talk,3\n\
    animation0.pattern0,overlay,501,0,0,0\n\
    animation0.pattern1,overlay,-1,100,0,0\n}\n\
    surface501\n{\n}\n";

/// 表に `talk` が在れば、一番上に 3 語の無い面でも構える（文字の数えの置き場）。その面では再生も
/// 表示の指令も生まれない。
#[test]
fn talk_elsewhere_in_the_table_arms_and_plays_nothing() {
    let (mut rt, mut states) = shell_runtime(TALK_ELSEWHERE);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
    assert!(
        rt.armed.contains_key(&(scope(), Slot::Shell)),
        "表に talk が在るので構える"
    );
    let mut now = 50;
    while now <= 3000 {
        assert!(rt.on_tick(at_ms(now), &mut states).is_empty(), "{now}");
        assert!(rt.playback.is_empty(), "{now}");
        now += 50;
    }
}

/// バルーンの窓が閉じている間は非表示（`periodic` は止まる）。開き直しで `runonce` は鳴らず、
/// `periodic` は開いた出来事の時刻が新しい起点になる。
#[test]
fn balloon_window_reopen_keeps_runonce_silent_and_restarts_periodic() {
    let (rng, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(TRIGGERS))]),
        rng,
        pick_rng: crate::seeded_rng(0),
        wait_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();
    let note = |states: &mut ScopeStates, open: bool| note_balloon(states, open, 0);

    note(&mut states, true);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 0),
        Some(at_ms(1000)),
        "前提: 開いている面で runonce が鳴る"
    );
    rt.on_tick(at_ms(1300), &mut states);
    assert_eq!(started(&rt, Slot::Balloon, 0), None);

    // 閉じる（出来事 1500）: 起点 1000 の境目 2000・3000 では鳴らない。
    note(&mut states, false);
    rt.refresh(&scope(), Slot::Balloon, at_ms(1500), &mut states);
    rt.on_tick(at_ms(2100), &mut states);
    rt.on_tick(at_ms(3100), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 1),
        None,
        "閉じている間は鳴らない"
    );

    // 開き直す（出来事 3200）。
    note(&mut states, true);
    rt.refresh(&scope(), Slot::Balloon, at_ms(3200), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 0),
        None,
        "開き直しで runonce は鳴らない"
    );
    rt.on_tick(at_ms(4100), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 1),
        None,
        "前の起点 1000 の境目（4000）では鳴らない"
    );
    rt.on_tick(at_ms(4250), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 1),
        Some(at_ms(4200)),
        "開いた時刻 3200 が新しい起点"
    );
    assert_eq!(started(&rt, Slot::Balloon, 0), None);
}

/// 見え始めの時刻にもう再生中だった `runonce` は、その回を見送って印を付ける。再生が終わって表から
/// 外れた後に、過ぎた見え始めの時刻で鳴り直して働きのコマ（`start,2`）を 2 度当てることは無い
/// （窓が閉じている間に抽選の `start,0` が 0 を 1000 に始め、窓は 1050 に開く）。
#[test]
fn runonce_playing_when_it_becomes_visible_is_skipped_for_good() {
    const PLAYING: &str = "surface0\n{\n\
        animation0.interval,runonce\n\
        animation0.pattern0,overlay,301,100,0,0\n\
        animation0.pattern1,start,2\n\
        animation0.pattern2,overlay,-1,400,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,401,0,0,0\n\
        animation1.pattern1,start,0\n\
        animation2.interval,never\n\
        animation2.pattern0,overlay,111,0,0,0\n\
        animation2.pattern1,overlay,112,5000,0,0\n}\n";
    let (rng, _probe) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(PLAYING))]),
        rng,
        pick_rng: crate::seeded_rng(0),
        wait_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();
    states.apply_balloon(&scope(), SurfaceTarget::Show(0));
    let note = |states: &mut ScopeStates, open: bool| note_balloon(states, open, 0);
    note(&mut states, false);
    let logs = capture_logs(|| {
        rt.on_tick(at_ms(0), &mut states);
        rt.on_tick(at_ms(1000), &mut states); // 抽選の 1 が鳴り、start,0 が 0 を 1000 に始める。
        assert_eq!(started(&rt, Slot::Balloon, 0), Some(at_ms(1000)), "前提");
        note(&mut states, true);
        for now in [1050, 1200, 1600, 1700] {
            rt.on_tick(at_ms(now), &mut states); // 0 の start,2 は 1100・0 は 1500 に終わる。
        }
    });
    assert_eq!(
        started(&rt, Slot::Balloon, 2),
        Some(at_ms(1100)),
        "start,2 は 1 度だけ"
    );
    assert_eq!(started(&rt, Slot::Balloon, 0), None, "鳴り直さない");
    assert_eq!(count(&logs, "trigger runonce を鳴らした"), 0, "{logs:?}");
}

/// 記録: 面に入ったら `debug!` を 1 件、`runonce`・`periodic` の開始は `info!`。始めない経路（境目の前・
/// 面を離れた・3 語の無い面）は何も記録しない。
#[test]
fn entering_and_starts_are_logged_and_discards_are_silent() {
    let (mut rt, mut states) = shell_runtime(TRIGGERS);
    let logs = capture_logs(|| {
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30));
        for now in [500, 1040, 1500, 2040, 2500] {
            rt.on_tick(at_ms(now), &mut states);
        }
        switch(&mut rt, &mut states, SurfaceTarget::Show(1), at_ms(2600));
        rt.on_tick(at_ms(2700), &mut states);
        rt.on_tick(at_ms(3100), &mut states);
    });

    let line = |needle: &str| {
        let found: Vec<&String> = logs.iter().filter(|l| l.contains(needle)).collect();
        assert_eq!(found.len(), 1, "{needle}: {logs:?}");
        found[0].clone()
    };
    let entered = line("seriko: trigger 面に入った");
    assert!(
        entered.contains("level=DEBUG") && entered.contains("surface_id=0"),
        "{entered}"
    );
    let runonce = line("seriko: trigger runonce を鳴らした");
    assert!(
        runonce.contains("level=INFO") && runonce.contains("animation_id=0"),
        "{runonce}"
    );
    assert_eq!(
        count(&logs, "seriko: trigger periodic を鳴らした"),
        2,
        "{logs:?}"
    );
    assert!(
        logs.iter()
            .filter(|l| l.contains("seriko: trigger periodic を鳴らした"))
            .all(|l| l.contains("level=INFO") && l.contains("animation_id=1")),
        "{logs:?}"
    );
    assert_eq!(
        count(&logs, "seriko: trigger"),
        4,
        "始めない経路は記録しない: {logs:?}"
    );
    assert_eq!(count(&logs, "level=WARN"), 0, "{logs:?}");
}

/// 窓が列に無い序数を尋ねても（決まりの破れ）、どのビルドでも止まらず刻みの時刻で代え、序数と時刻の
/// 欄を持つ `warn!` を 1 行残す。
#[test]
fn glyph_missing_from_feed_falls_back_to_tick_time_with_one_warn() {
    let mut feed = TalkFeed::default();
    feed.push_chunk(at_ms(1000), ms(100), 1);
    let mut at = None;
    let logs = capture_logs(|| at = Some(glyph_wall(Some(&feed), 5, at_ms(1234))));

    assert_eq!(at, Some(at_ms(1234)));
    let warned = crate::test_support::warns(&logs);
    assert_eq!(warned.len(), 1, "{logs:?}");
    assert!(
        warned[0].contains("seriko: trigger talk の区切りの文字が文字の列に無い")
            && warned[0].contains("glyph=5")
            && warned[0].contains(&format!("now={}", at_ms(1234))),
        "{logs:?}"
    );
}

/// 合図の更新（着せ替えなど・2010）も、その時刻までの `periodic` を判定してから呼び出しを当てる:
/// 境目 2000 に始まった 1 は、別の再生の 2005 の `stop,1` で止まる。
#[test]
fn refresh_judges_periodic_before_applying_calls_up_to_the_event_time() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,runonce\n\
        animation0.pattern0,overlay,301,1005,0,0\n\
        animation0.pattern1,stop,1\n\
        animation1.interval,periodic,1\n\
        animation1.pattern0,overlay,401,0,0,0\n\
        animation1.pattern1,overlay,402,500,0,0\n}\n\
        surface301\n{\n}\nsurface401\n{\n}\nsurface402\n{\n}\n";
    let (mut rt, mut states) = shell_runtime(TEXT);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(1000)).expect("Show");
    rt.on_tick(at_ms(1500), &mut states);
    let logs = capture_logs(|| {
        rt.refresh(&scope(), Slot::Shell, at_ms(2010), &mut states);
        rt.on_tick(at_ms(2100), &mut states);
    });
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        None,
        "2000 に始まり 2005 に止まる"
    );
    assert_eq!(count(&logs, "trigger periodic を鳴らした"), 1, "{logs:?}");
}

/// 合図の更新（2010）で境目 2000 に鳴り直した `periodic` が先頭の待ちの前（経過 10）なら、前の周が
/// 残した最後のコマを刻みと同じく外す（古い絵を 1 刻み残さない）。
#[test]
fn refresh_clears_the_leftover_frame_when_the_refired_head_is_pending() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,301,50,0,0\n\
        animation0.pattern1,overlay,302,50,0,0\n}\n\
        surface301\n{\n}\nsurface302\n{\n}\n";
    let (mut rt, mut states) = shell_runtime(TEXT);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0)).expect("Show");
    rt.on_tick(at_ms(1150), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), Some(302), "前の周の残り");
    assert_eq!(started(&rt, Slot::Shell, 0), None);

    rt.refresh(&scope(), Slot::Shell, at_ms(2010), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(2000)),
        "境目 2000 で鳴り直す"
    );
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        None,
        "先頭の待ちの前は欄が空"
    );
}

/// 合図の更新（200）で、呼び出しが始め直した頭がもう止まっている（60 に `start,1` で始め直され、経過
/// 140 で `-1` を過ぎた）なら、前の再生が残したコマを刻みと同じく外す（`start` は欄に触らない）。
#[test]
fn refresh_clears_the_leftover_frame_when_the_called_head_is_stopped() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,runonce\n\
        animation0.pattern0,start,1\n\
        animation0.pattern1,overlay,100,50,0,0\n\
        animation0.pattern2,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,111,0,0,0\n\
        animation1.pattern1,overlay,-1,100,0,0\n}\n\
        surface100\n{\n}\nsurface111\n{\n}\n";
    let (mut rt, mut states) = shell_runtime(TEXT);
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(10)).expect("Show");
    rt.on_tick(at_ms(30), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 1), Some(111), "前の再生の残り");

    rt.refresh(&scope(), Slot::Shell, at_ms(200), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(60)),
        "60 に始め直す"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), None, "止まった頭は欄が空");
}
