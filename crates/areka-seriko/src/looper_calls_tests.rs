//! 一番上とバルーンの面の刻みと合図で働きのコマを当てる結合のテスト。

use dola::time::testing::at_ms;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use areka_emo_compose::BindSet;

use super::test_support::{cell, note_balloon, started, switch};
use super::tests::counting_rng;
use super::*;
use crate::resolve::SurfaceTarget;
use crate::test_support::count;
use crate::test_support::{capture_logs, empty_states, scope, table_of};

/// 絵の面（中身は空）。
const SURFACES: &str = "surface100\n{\n}\nsurface101\n{\n}\nsurface110\n{\n}\n\
    surface111\n{\n}\nsurface120\n{\n}\nsurface130\n{\n}\n";

/// 「．さくら」の形: 抽選で動く animation2 が `alternativestart,(0,1)` で 0 か 1 を呼ぶ
/// （呼ぶ前に 200 ms の描くコマ・相手は呼ばれるだけで 1200 ms 続く）。
const SAKURA: &str = "surface0\n{\n\
    animation0.interval,never\n\
    animation0.pattern0,overlay,100,0,0,0\n\
    animation0.pattern1,overlay,101,200,0,0\n\
    animation0.pattern2,overlay,100,1000,0,0\n\
    animation1.interval,never\n\
    animation1.pattern0,overlay,110,0,0,0\n\
    animation1.pattern1,overlay,111,200,0,0\n\
    animation1.pattern2,overlay,110,1000,0,0\n\
    animation2.interval,random,2\n\
    animation2.pattern0,overlay,120,200,0,0\n\
    animation2.pattern1,alternativestart,(0,1)\n}\n";

/// 選びの乱数: 渡された並びの長さを覚え、いつも `pick` を返す。
fn pick_rng(pick: u32) -> (LoopRng, Arc<Mutex<Vec<u32>>>) {
    let bounds = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&bounds);
    let rng: LoopRng = Box::new(move |bound| {
        seen.lock().unwrap().push(bound);
        pick
    });
    (rng, bounds)
}

fn config(text: &str, rng: LoopRng, pick_rng: LoopRng) -> SerikoLoopConfig {
    SerikoLoopConfig {
        shell_table: table_of(&format!("{text}{SURFACES}")),
        balloon_tables: BTreeMap::new(),
        rng,
        pick_rng,
        wait_rng: seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    }
}

/// シェルの面 0 を出した状態のランタイム。
fn shell_shown(text: &str, rng: LoopRng, pick_rng: LoopRng) -> (LoopRuntime, ScopeStates) {
    let mut states = empty_states();
    states.apply(&scope(), SurfaceTarget::Show(0));
    (LoopRuntime::new(config(text, rng, pick_rng)), states)
}

/// `alternativestart` は並びの全部から等しく 1 つを選び、選んだ相手を呼び出しの予定の時刻に頭から
/// 始める。遅れた刻みでも開始は予定の時刻で、相手の今のコマは同じ刻みの `Show` に載る。呼んだ側は
/// 働きのコマが今のコマでも前の描くコマを残す。
#[test]
fn alternativestart_starts_the_pick_from_head_at_call_time_in_the_same_show() {
    for (pick, target, other) in [(0, 0, 1), (1, 1, 0)] {
        let (lottery, probe) = counting_rng(&[0]);
        let (picker, bounds) = pick_rng(pick);
        let (mut rt, mut states) = shell_shown(SAKURA, lottery, picker);
        assert!(rt.on_tick(at_ms(0), &mut states).is_empty());
        rt.on_tick(at_ms(1000), &mut states); // animation2 が 1000 に始まる。呼び出しは 1200。
        assert_eq!(started(&rt, Slot::Shell, target), None);

        let cmds = rt.on_tick(at_ms(1500), &mut states); // 遅れた刻み
        assert_eq!(
            *bounds.lock().unwrap(),
            vec![2],
            "並び (0,1) の全部から選ぶ"
        );
        assert_eq!(started(&rt, Slot::Shell, target), Some(at_ms(1200)));
        assert_eq!(started(&rt, Slot::Shell, other), None);
        // 経過 300 ≥ 200 で相手の 2 枚目が同じ刻みに載る。
        assert_eq!(cell(&states, Slot::Shell, target), Some(101 + 10 * target));
        assert_eq!(
            cell(&states, Slot::Shell, 2),
            Some(120),
            "呼んだ側は前の絵を残す"
        );
        assert_eq!(cmds.len(), 1, "同じ刻みの Show 1 件");
        assert_eq!(probe.lock().unwrap().calls, 1, "選びは抽選の乱数を引かない");
    }
}

/// `never` を足しても、同じ種なら抽選の結果は変わらない。
#[test]
fn adding_a_never_animation_keeps_the_lottery() {
    const PLAIN: &str = "surface0\n{\n\
        animation2.interval,random,2\n\
        animation2.pattern0,overlay,120,0,0,0\n\
        animation2.pattern1,overlay,111,100,0,0\n";
    const NEVER: &str = "animation5.interval,never\n\
        animation5.pattern0,overlay,130,0,0,0\n";
    let trace = |text: String| {
        let (mut rt, mut states) = shell_shown(&text, seeded_rng(7), seeded_rng(9));
        (0..=20_000)
            .step_by(250)
            .map(|t| {
                rt.on_tick(at_ms(t), &mut states);
                started(&rt, Slot::Shell, 2)
            })
            .collect::<Vec<_>>()
    };
    let plain = trace(format!("{PLAIN}}}\n"));
    assert!(plain.iter().any(Option::is_some), "抽選で 1 度は始まる");
    assert_eq!(trace(format!("{PLAIN}{NEVER}}}\n")), plain);
}

/// `stop` の見え方は `-1` と同じ（相手の欄と再生が外れる・呼んだ側は残る）。
#[test]
fn stop_looks_the_same_as_minus_one() {
    const STOP: &str = "surface0\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,101,5000,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,300,0,0\n\
        animation1.pattern1,stop,0\n}\n";
    const MINUS_ONE: &str = "surface0\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,-1,300,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,300,0,0\n}\n";
    let run = |text: &str| {
        let (lottery, _probe) = counting_rng(&[0, 0]);
        let (mut rt, mut states) = shell_shown(text, lottery, seeded_rng(0));
        [0, 1000, 1200, 1300, 1400]
            .map(|t| {
                let cmds = rt.on_tick(at_ms(t), &mut states);
                (
                    cmds,
                    states.current_pattern(&scope(), Slot::Shell).clone(),
                    started(&rt, Slot::Shell, 0),
                )
            })
            .to_vec()
    };
    let stop = run(STOP);
    assert_eq!(stop[3].2, None, "1300 で止まる");
    assert_eq!(stop, run(MINUS_ONE));
}

/// 止めた `always` は、面を出すまで始め直さない。面を出したら印が消え、次の評価で始まる。
#[test]
fn stopped_always_stays_stopped_until_the_surface_is_shown() {
    const STOP_ALWAYS: &str = "surface0\n{\n\
        animation0.interval,always\n\
        animation0.pattern0,overlay,100,100,0,0\n\
        animation0.pattern1,overlay,101,100,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,120,100,0,0\n\
        animation1.pattern1,stop,0\n}\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shell_shown(STOP_ALWAYS, lottery, seeded_rng(0));
    rt.on_tick(at_ms(0), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(0)));
    rt.on_tick(at_ms(1000), &mut states); // animation1 が始まる。止めは 1100。
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None);
    assert_eq!(cell(&states, Slot::Shell, 0), None);
    for t in [1200, 2500, 3000] {
        rt.on_tick(at_ms(t), &mut states);
        assert_eq!(started(&rt, Slot::Shell, 0), None, "{t} でも止まったまま");
    }
    assert!(rt.on_surface_shown(&scope(), Slot::Shell), "印を消した");
    assert!(
        !rt.on_surface_shown(&scope(), Slot::Shell),
        "消す印はもう無い"
    );
    rt.on_tick(at_ms(3050), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(3050)));
}

/// 合図の時刻の更新でも頭のコマを置く前に当てる。`always` の周の頭が働きのコマなら、前の周の最後の
/// 描くコマを残す（1 周目は欄を外す）。
#[test]
fn refresh_applies_calls_at_the_event_time_and_always_lap_head_keeps_last_draw() {
    const CALLER: &str = "surface0\n{\n\
        animation0.interval,always\n\
        animation0.pattern0,start,1\n\
        animation0.pattern1,overlay,120,100,0,0\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(CALLER, lottery, seeded_rng(0)));
    let mut states = empty_states();
    let shown = switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(40)).expect("Show");
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(40)));
    let DisplayCommand::Show { pattern, .. } = shown else {
        panic!("Show を期待: {shown:?}");
    };
    assert_eq!(pattern.get(1).map(|f| f.surface_id), Some(110));
    assert_eq!(pattern.get(0), None, "1 周目の頭の働きのコマは絵を重ねない");

    rt.on_tick(at_ms(150), &mut states); // 2 周目の頭（140）の start がもう 1 度当たる。
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(140)));
    assert_eq!(
        cell(&states, Slot::Shell, 0),
        Some(120),
        "前の周の描くコマを残す"
    );
}

/// 引き金の相（`periodic` が刻みの中で鳴った後）でも、鳴った時刻の頭の働きのコマを同じ刻みで当てる。
#[test]
fn periodic_start_applies_its_head_call_in_the_same_tick() {
    const PERIODIC: &str = "surface0
{
        animation0.interval,periodic,1
        animation0.pattern0,start,1
        animation0.pattern1,overlay,120,100,0,0
        animation1.interval,never
        animation1.pattern0,overlay,110,0,0,0
        animation1.pattern1,overlay,111,500,0,0
}
";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(PERIODIC, lottery, seeded_rng(0)));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    assert_eq!(started(&rt, Slot::Shell, 1), None, "切り替えでは鳴らない");

    rt.on_tick(at_ms(1150), &mut states); // periodic は 1030 に鳴り、100 ms で終わる。
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(1030)),
        "鳴った時刻に呼ぶ"
    );
    assert_eq!(cell(&states, Slot::Shell, 1), Some(110));
}

/// バルーンの面でも同じに動く。
#[test]
fn balloon_surface_applies_calls_the_same_way() {
    let (lottery, _probe) = counting_rng(&[0]);
    let (picker, _bounds) = pick_rng(1);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(&format!("{SAKURA}{SURFACES}")))]),
        rng: lottery,
        pick_rng: picker,
        wait_rng: seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();
    states.apply_balloon(&scope(), SurfaceTarget::Show(0));
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    rt.on_tick(at_ms(1500), &mut states);
    assert_eq!(started(&rt, Slot::Balloon, 1), Some(at_ms(1200)));
    assert_eq!(cell(&states, Slot::Balloon, 1), Some(111));
    assert_eq!(cell(&states, Slot::Balloon, 2), Some(120));
}

/// 抽選で動く animation0 が 100 の絵の後に `move` を 4 度当て、最後に `-1` で止まる。
/// 1000 に始まれば: 1100 (3,5)・1200 絵 101 と (7,5)・1300 同じ (7,5)・1400 (0,9999)・1500 `-1`。
const MOVES: &str = "surface0\n{\n\
    animation0.interval,random,2\n\
    animation0.pattern0,overlay,100,0,0,0\n\
    animation0.pattern1,move,0,100,3,5\n\
    animation0.pattern2,overlay,101,100,0,0\n\
    animation0.pattern3,move,0,0,7,5\n\
    animation0.pattern4,move,0,100,7,5\n\
    animation0.pattern5,move,0,100,0,9999\n\
    animation0.pattern6,overlay,-1,100,0,0\n}\n";

/// 指令の並びのうち、ずれの命令の値（ずれの命令が `Show` の後に並ぶことも確かめる）。
fn shifts_of(cmds: &[DisplayCommand]) -> Vec<(i64, i64)> {
    if let Some(i) = cmds
        .iter()
        .position(|c| matches!(c, DisplayCommand::MoveShift { .. }))
    {
        assert!(
            cmds[i..]
                .iter()
                .all(|c| matches!(c, DisplayCommand::MoveShift { .. })),
            "ずれの命令は Show の後: {cmds:?}"
        );
    }
    cmds.iter()
        .filter_map(|c| match c {
            DisplayCommand::MoveShift { scope: s, x, y } => {
                assert_eq!(*s, scope());
                Some((*x, *y))
            }
            _ => None,
        })
        .collect()
}

/// ずれは値が変わった刻みにだけ、同じ刻みの `Show` の後に出る（同じ値は繰り返さない）。終わり・`-1`
/// では戻さず、面を出したときに (0, 0) を 1 度だけ出す。
#[test]
fn move_shift_is_emitted_when_it_changes_and_reset_only_when_the_surface_is_shown() {
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shell_shown(MOVES, lottery, seeded_rng(0));
    rt.on_tick(at_ms(0), &mut states);
    // (刻みの時刻, Show の数, ずれ)
    type Step = (i64, usize, &'static [(i64, i64)]);
    let expect: [Step; 6] = [
        (1000, 1, &[]),
        (1100, 0, &[(3, 5)]),
        (1200, 1, &[(7, 5)]),
        (1300, 0, &[]),
        (1400, 0, &[(0, 9999)]),
        (1500, 1, &[]),
    ];
    for (t, shows, want) in expect {
        let cmds = rt.on_tick(at_ms(t), &mut states);
        assert_eq!(shifts_of(&cmds), want, "{t}: {cmds:?}");
        assert_eq!(cmds.len() - want.len(), shows, "{t} の Show: {cmds:?}");
    }
    assert!(
        rt.on_tick(at_ms(1600), &mut states).is_empty(),
        "止まっても戻さない"
    );
    assert!(rt.take_shifts().is_empty());

    assert!(!rt.on_surface_shown(&scope(), Slot::Shell));
    assert_eq!(
        rt.take_shifts(),
        vec![DisplayCommand::MoveShift {
            scope: scope(),
            x: 0,
            y: 0
        }],
        "面を出したら (0, 0)"
    );
    rt.on_surface_shown(&scope(), Slot::Shell);
    assert!(rt.take_shifts().is_empty(), "0 のときは出さない");
}

/// バルーンの面のずれはバルーン用の命令で出る。
#[test]
fn balloon_surface_emits_the_balloon_shift() {
    let (lottery, _probe) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(&format!("{MOVES}{SURFACES}")))]),
        rng: lottery,
        pick_rng: seeded_rng(0),
        wait_rng: seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();
    states.apply_balloon(&scope(), SurfaceTarget::Show(0));
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(
        rt.on_tick(at_ms(1100), &mut states),
        vec![DisplayCommand::MoveShiftBalloon {
            scope: scope(),
            x: 3,
            y: 5
        }]
    );
    rt.on_surface_shown(&scope(), Slot::Balloon);
    assert_eq!(
        rt.take_shifts(),
        vec![DisplayCommand::MoveShiftBalloon {
            scope: scope(),
            x: 0,
            y: 0
        }]
    );
}

/// 合図の時刻の更新で鳴った `runonce` の `move` も、その時刻のずれとして積まれる。
#[test]
fn runonce_move_applied_at_the_event_time_is_queued() {
    const RUNONCE: &str = "surface0\n{\n\
        animation0.interval,runonce\n\
        animation0.pattern0,move,0,0,2,4\n\
        animation0.pattern1,overlay,100,100,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(RUNONCE, lottery, seeded_rng(0)));
    let mut states = empty_states();
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(40));
    assert_eq!(
        rt.take_shifts(),
        vec![DisplayCommand::MoveShift {
            scope: scope(),
            x: 2,
            y: 4
        }]
    );
    rt.on_tick(at_ms(200), &mut states);
    assert!(rt.take_shifts().is_empty(), "同じコマを 2 度当てない");
}

/// オフラインの書き出しの結果にずれは写らない（ずれは `PatternState` の外）。
#[test]
fn settled_surface_carries_no_shift() {
    let settle = |text: &str| {
        let table = table_of(&format!(
            "{}{SURFACES}",
            text.replace("random,2", "runonce")
        ));
        crate::settle_surface(&table, 0, &BindSet::default(), 0)
    };
    // 最後の `-1` を外し、最後に描くコマ（101）が欄に残る形で比べる。
    let kept = MOVES.replace("animation0.pattern6,overlay,-1,100,0,0\n", "");
    assert_ne!(kept, MOVES, "`-1` のコマを外せた");
    let zeroed = kept
        .replace(",3,5", ",0,0")
        .replace(",7,5", ",0,0")
        .replace(",0,9999", ",0,0");
    let moved = settle(&kept);
    assert_eq!(moved, settle(&zeroed));
    assert_eq!(
        moved.get(0).map(|f| (f.surface_id, f.x, f.y)),
        Some((101, 0, 0)),
        "最後に描くコマが、ずれの入らない位置で欄に残る"
    );
}

/// `-1` のコマのすぐ後に待ち 0 の働きのコマがあっても、経過 50 で止まり欄が外れる（面 4294967295 を
/// 欄に置かない・ukadoc pattern の項）。
#[test]
fn minus_one_then_zero_wait_insert_stops_and_clears_the_cell() {
    let text = "surface0\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,-1,50,0,0\n\
        animation0.pattern2,insert,0,0,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (picker, _) = pick_rng(0);
    let (mut rt, mut states) = shell_shown(text, lottery, picker);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), Some(100));
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(cell(&states, Slot::Shell, 0), None, "-1 で欄が外れる");
    assert_eq!(started(&rt, Slot::Shell, 0), None, "再生は止まる");
}

/// `-1` と `-2` のすぐ後に待ち 0 の働きのコマがあっても、warn の番号は止めた描くコマの番号:
/// `-1` は warn しない、`-2` は 1 回だけ `surface_id=-2` で warn する。続くのが待ち 0 の描くコマでも
/// 同じ。
#[test]
fn negative_then_zero_wait_action_frame_warns_with_the_drawn_number() {
    for tail in ["insert,0,0,0,0", "overlay,110,0,0,0"] {
        let text = "surface0\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,-1,50,0,0\n\
        animation0.pattern2,insert,0,0,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,101,0,0,0\n\
        animation1.pattern1,overlay,-2,50,0,0\n\
        animation1.pattern2,insert,0,0,0,0\n}\n"
            .replace("insert,0,0,0,0", tail);
        let (lottery, _probe) = counting_rng(&[0, 0]);
        let (picker, _) = pick_rng(0);
        let (mut rt, mut states) = shell_shown(&text, lottery, picker);
        let lines = crate::test_support::capture_logs(|| {
            rt.on_tick(at_ms(0), &mut states);
            rt.on_tick(at_ms(1000), &mut states);
            rt.on_tick(at_ms(1050), &mut states);
        });
        let warned: Vec<_> = lines
            .iter()
            .filter(|l| l.contains("以外の負 surface"))
            .collect();
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].contains("animation_id=1"), "{warned:?}");
        assert!(warned[0].contains("surface_id=-2"), "{warned:?}");
    }
}

/// 再生が末尾に着く刻みに抽選が当たっても、その刻みまでの古い再生の働きのコマを先に当てる:
/// 抽選はその後に引くので、末尾に着いた 0 は同じ刻みで抽選に戻り、当たれば同じ時刻に始め直す
/// （`periodic` と同じ順）。
#[test]
fn last_action_frame_on_the_ending_tick_is_not_lost_to_the_lottery() {
    let text = "surface0\n{\n\
        animation0.interval,random,2\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,101,1000,0,0\n\
        animation0.pattern2,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n}\n";
    let (lottery, probe) = counting_rng(&[0, 0]);
    let (picker, _) = pick_rng(0);
    let (mut rt, mut states) = shell_shown(text, lottery, picker);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states); // animation0 が 1000 に始まる。start,1 は 2000。
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(2000)));
    assert_eq!(
        probe.lock().unwrap().calls,
        2,
        "2000 は末尾に着いた後に引く"
    );
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(2000)),
        "同じ時刻に始め直す"
    );
}

/// `periodic` の次の回の時刻と、前の回の終わりの働きのコマが重なっても、前の回のコマを先に当ててから
/// 同じ時刻に始め直す（回を飛ばさない・部品と同じ順）。
#[test]
fn last_action_frame_on_the_periodic_restart_tick_is_not_lost() {
    const PERIODIC: &str = "surface0\n{\n\
        animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,120,0,0,0\n\
        animation0.pattern1,overlay,130,1000,0,0\n\
        animation0.pattern2,start,1\n\
        animation1.interval,never\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,500,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(PERIODIC, lottery, seeded_rng(0)));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    rt.on_tick(at_ms(1100), &mut states); // periodic は 1030 に鳴る。start,1 は 2030。
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(1030)));
    rt.on_tick(at_ms(2030), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 1),
        Some(at_ms(2030)),
        "前の回の start,1"
    );
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(2030)),
        "回を飛ばさない"
    );
}

/// 先に当てる段の呼び出しが、引き金の始める animation をちょうど開始の時刻に始めたときは、その再生を
/// 入れ替えず、頭の働きのコマを 1 度だけ当てる（選びの乱数も 1 度だけ）。
#[test]
fn call_starting_the_trigger_animation_at_its_start_time_fires_its_head_once() {
    const SELF_CALL: &str = "surface0\n{\n\
        animation0.interval,periodic,1\n\
        animation0.pattern0,alternativestart,(5,6)\n\
        animation0.pattern1,overlay,120,1000,0,0\n\
        animation0.pattern2,start,0\n\
        animation5.interval,never\n\
        animation5.pattern0,overlay,110,0,0,0\n\
        animation6.interval,never\n\
        animation6.pattern0,overlay,111,0,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let (picker, bounds) = pick_rng(0);
    let mut rt = LoopRuntime::new(config(SELF_CALL, lottery, picker));
    let mut states = empty_states();
    let logs = capture_logs(|| {
        rt.on_tick(at_ms(0), &mut states);
        switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
        rt.on_tick(at_ms(1100), &mut states); // 1030 に鳴り、頭の選びを 1 度引く。
        assert_eq!(bounds.lock().unwrap().len(), 1);
        rt.on_tick(at_ms(2030), &mut states); // 前の回の start,0 と次の回が 2030 で重なる。
    });
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(2030)));
    assert_eq!(
        bounds.lock().unwrap().len(),
        2,
        "2030 の頭の選びは 1 度だけ"
    );
    // 呼び出しが始めた再生を「再生中」と見て見送らず、2030 の回も鳴らした記録を残す。
    assert_eq!(
        count(&logs, "seriko: trigger periodic を鳴らした"),
        2,
        "{logs:?}"
    );
}

/// 遅れた刻みで 2 つの `periodic` の開始の時刻が番号と逆の順に並び、その間に別の再生の `stop,1` が
/// 来るときも、時刻の順に当てる（1 は 2030 に始まり 2500 に止まる・0 は 3030 に始まる）。
#[test]
fn trigger_starts_and_calls_in_a_late_tick_run_in_time_order() {
    const LATE: &str = "surface0\n{\n\
        animation0.interval,periodic,3\n\
        animation0.pattern0,overlay,120,0,0,0\n\
        animation0.pattern1,overlay,130,5000,0,0\n\
        animation1.interval,periodic,2\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,5000,0,0\n\
        animation2.interval,runonce\n\
        animation2.pattern0,overlay,100,2470,0,0\n\
        animation2.pattern1,stop,1\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(LATE, lottery, seeded_rng(0)));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    assert_eq!(started(&rt, Slot::Shell, 2), Some(at_ms(30)));
    rt.on_tick(at_ms(3100), &mut states); // 1 は 2030・stop,1 は 2500・0 は 3030。
    assert_eq!(started(&rt, Slot::Shell, 1), None, "2500 に止まる");
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(3030)));
}

/// 引き金の「再生中か」は、開始の時刻までの働きのコマを当てた後で測る（2000 に止められた 0 は
/// 2030 に再生中でないので鳴る）。
#[test]
fn periodic_stopped_by_a_call_before_its_boundary_restarts_at_the_boundary() {
    const STOPPED: &str = "surface0\n{\n\
        animation0.interval,periodic,1\n\
        animation0.pattern0,overlay,120,0,0,0\n\
        animation0.pattern1,overlay,130,1500,0,0\n\
        animation2.interval,runonce\n\
        animation2.pattern0,overlay,100,1970,0,0\n\
        animation2.pattern1,stop,0\n}\n";
    let (lottery, _probe) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(config(STOPPED, lottery, seeded_rng(0)));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    rt.on_tick(at_ms(1100), &mut states); // 0 は 1030 に鳴る（2530 まで続く見込み）。
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(1030)));
    rt.on_tick(at_ms(2100), &mut states); // stop,0 は 2000・次の周は 2030。
    assert_eq!(started(&rt, Slot::Shell, 0), Some(at_ms(2030)));
}

/// 窓が開いた刻みに生まれた一番上の `always` に、それより前の時刻の呼び出しは当たらない（閉じている
/// 間に抽選の 1 が 1000 に始まり、`stop,0` は 1030・窓は 1050 に開く。0 は 1050 に生まれて動き続け、
/// 止めた印も付かない）。
#[test]
fn earlier_stop_does_not_hit_an_always_born_when_the_window_opens() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,always\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,101,100,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,110,30,0,0\n\
        animation1.pattern1,stop,0\n\
        animation1.pattern2,overlay,111,5000,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(&format!("{TEXT}{SURFACES}")))]),
        rng: lottery,
        pick_rng: seeded_rng(0),
        wait_rng: seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    });
    let mut states = empty_states();
    states.apply_balloon(&scope(), SurfaceTarget::Show(0));
    let note = |states: &mut ScopeStates, open: bool| note_balloon(states, open, 0);
    note(&mut states, false);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(started(&rt, Slot::Balloon, 1), Some(at_ms(1000)), "前提");
    assert_eq!(
        started(&rt, Slot::Balloon, 0),
        None,
        "前提: 閉じている間は生まれない"
    );
    note(&mut states, true);
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 0),
        Some(at_ms(1050)),
        "1030 の stop,0 は当たらない"
    );
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(
        started(&rt, Slot::Balloon, 0),
        Some(at_ms(1050)),
        "止めた印も付かない"
    );
}

/// 抽選の境目の刻みより前の時刻に別の再生の `start,1` が抽選の 1 を始めていたら、抽選は 1 を再生中と
/// 見て乱数を引かない（`runonce` の 0 が 30 に鳴り、`start,1` は 1010・刻みは 1050）。
#[test]
fn lottery_sees_a_play_started_by_an_earlier_call_in_the_same_tick() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,runonce\n\
        animation0.pattern0,overlay,100,980,0,0\n\
        animation0.pattern1,start,1\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,110,0,0,0\n\
        animation1.pattern1,overlay,111,5000,0,0\n}\n";
    let (lottery, probe) = counting_rng(&[0]);
    let mut rt = LoopRuntime::new(config(TEXT, lottery, seeded_rng(0)));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(30)).expect("Show");
    rt.on_tick(at_ms(1050), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 1), Some(at_ms(1010)));
    assert_eq!(probe.lock().unwrap().calls, 0, "1 は 1010 から再生中");
}

/// 面を出し直して始め直した一番上の `always` にも、合図の時刻より前の呼び出しは当たらない（抽選の 1 が
/// 1000 に始まり、`stop,0` は 1050 と 1150。1100 の刻みで止まった 0 を 1170 の出し直しが始め直す）。
#[test]
fn earlier_stop_does_not_hit_an_always_restarted_by_reshow() {
    const TEXT: &str = "surface0\n{\n\
        animation0.interval,always\n\
        animation0.pattern0,overlay,100,0,0,0\n\
        animation0.pattern1,overlay,101,100,0,0\n\
        animation1.interval,random,2\n\
        animation1.pattern0,overlay,110,50,0,0\n\
        animation1.pattern1,stop,0\n\
        animation1.pattern2,overlay,111,100,0,0\n\
        animation1.pattern3,stop,0\n\
        animation1.pattern4,overlay,120,5000,0,0\n}\n";
    let (lottery, _probe) = counting_rng(&[0]);
    let (mut rt, mut states) = shell_shown(TEXT, lottery, seeded_rng(0));
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    rt.on_tick(at_ms(1100), &mut states);
    assert_eq!(started(&rt, Slot::Shell, 0), None, "前提: 1050 に止まる");
    assert!(rt.on_surface_shown(&scope(), Slot::Shell));
    rt.refresh(&scope(), Slot::Shell, at_ms(1170), &mut states);
    assert_eq!(
        started(&rt, Slot::Shell, 0),
        Some(at_ms(1170)),
        "1150 の stop,0 は当たらない"
    );
}
