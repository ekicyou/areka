//! 部品の走査の並び・手間・起点の遅れへの依存の檻。
//!
//! 時刻は注入した `at_ms`、乱数は呼ばれた境界を記録する注入列で、どちらも決定論。

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use dola::time::testing::at_ms;

use super::test_support::switch;
use super::tests::{cfg, part_clock};
use super::*;
use crate::parts::PartAnim;
use crate::resolve::SurfaceTarget;
use crate::test_support::{part_playing, table_of};

/// 呼ばれた境界を `log` へ記録し、`fire_first` なら最初の 1 回だけ 0（発火）、あとは 1（非発火）を返す。
fn logging_rng(fire_first: bool) -> (LoopRng, Arc<Mutex<Vec<u32>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let handle = Arc::clone(&log);
    let rng: LoopRng = Box::new(move |bound: u32| {
        let mut log = log.lock().unwrap();
        log.push(bound);
        u32::from(!(fire_first && log.len() == 1))
    });
    (rng, handle)
}

fn runtime(text: &str, binds: &[u32], rng: LoopRng) -> (LoopRuntime, ScopeStates) {
    let mut rt = LoopRuntime::new(cfg(table_of(text), rng));
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(BindSet::from_ids(
        binds.iter().copied(),
    )));
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0));
    (rt, states)
}

/// 部品 `id` が `bound` 分の 1 の `random` を持つ面の本文（先の面 `target` を 5 秒出して止まる）。
fn lottery_part(id: u32, bound: u32, target: Option<u32>, element: Option<u32>) -> String {
    let mut s = format!("surface{id}\n{{\n");
    if let Some(child) = element {
        writeln!(s, "element0,overlay,{child},0,0").unwrap();
    }
    writeln!(s, "animation0.interval,random,{bound}").unwrap();
    writeln!(
        s,
        "animation0.pattern0,overlay,{},0,0,0",
        target.unwrap_or(9000)
    )
    .unwrap();
    writeln!(s, "animation0.pattern1,overlay,-1,5000,0,0\n}}").unwrap();
    s
}

fn leaves(ids: &[u32]) -> String {
    ids.iter().fold(String::new(), |mut s, id| {
        writeln!(s, "surface{id}\n{{\n}}").unwrap();
        s
    })
}

/// 親より番号の小さい子 50 が、部品 100 の抽選のコマ（③）で見える。100 が引いた後に 50 が、その後に
/// 一番上から見えている 200 が引く（見えると分かった未評価のうち番号の最も小さいもの）。
#[test]
fn lower_numbered_child_seen_by_a_frame_draws_right_after_its_parent() {
    let text = format!(
        "surface0\n{{\nelement0,overlay,100,0,0\nelement1,overlay,200,0,0\n}}\n{}{}{}{}",
        lottery_part(100, 7, Some(50), None),
        lottery_part(50, 5, None, None),
        lottery_part(200, 3, None, None),
        leaves(&[9000]),
    );
    let (rng, log) = logging_rng(true);
    let (mut rt, mut states) = runtime(&text, &[], rng);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(*log.lock().unwrap(), vec![7, 5, 3]);
}

/// element定義だけの入れ子（100 の子 10、一番上の子 200）では、番号の昇順（10・100・200）。
#[test]
fn element_only_nesting_draws_in_ascending_part_order() {
    let text = format!(
        "surface0\n{{\nelement0,overlay,100,0,0\nelement1,overlay,200,0,0\n}}\n{}{}{}{}",
        lottery_part(100, 3, None, Some(10)),
        lottery_part(10, 2, None, None),
        lottery_part(200, 4, None, None),
        leaves(&[9000]),
    );
    let (rng, log) = logging_rng(false);
    let (mut rt, mut states) = runtime(&text, &[], rng);
    rt.on_tick(at_ms(0), &mut states);
    rt.on_tick(at_ms(1000), &mut states);
    assert_eq!(*log.lock().unwrap(), vec![2, 3, 4]);
}

/// 部品 `k` の `always` の経過 0 のコマが部品 `k + 1` を見せる深さ `depth` の鎖。
fn chain(depth: u32) -> String {
    let mut s = String::from("surface0\n{\nelement0,overlay,1,0,0\n}\n");
    for k in 1..=depth {
        writeln!(s, "surface{k}\n{{").unwrap();
        if k < depth {
            writeln!(s, "animation0.interval,always").unwrap();
            writeln!(s, "animation0.pattern0,overlay,{},0,0,0", k + 1).unwrap();
            writeln!(s, "animation0.pattern1,overlay,-1,1000,0,0").unwrap();
        }
        writeln!(s, "}}").unwrap();
    }
    s
}

fn edge_calls(text: &str) -> usize {
    let (rt, _states) = runtime(text, &[], logging_rng(false).0);
    rt.parts.walk_edge_calls()
}

#[test]
fn chain_walk_calls_the_edge_once_per_visible_part_plus_the_top() {
    assert_eq!(edge_calls(&chain(64)), 64 + 1);
    assert_eq!(edge_calls(&chain(1000)), 1000 + 1);
}

#[test]
fn fan_walk_calls_the_edge_once_per_visible_part_plus_the_top() {
    let mut s = String::from("surface0\n{\n");
    for i in 0..1000 {
        writeln!(s, "element{i},overlay,{},0,0", 100 + i).unwrap();
    }
    s.push_str("}\n");
    for i in 0..1000 {
        let id = 100 + i;
        writeln!(s, "surface{id}\n{{\nanimation0.interval,always\nanimation0.pattern0,overlay,-1,0,0,0\nanimation0.pattern1,overlay,-1,1000,0,0\n}}").unwrap();
    }
    assert_eq!(edge_calls(&s), 1000 + 1);
}

const WORDS: &str = "animation2.interval,runonce
animation2.pattern0,overlay,101,0,0,0
animation2.pattern1,overlay,102,5000,0,0
animation3.interval,periodic,1
animation3.pattern0,overlay,103,0,0,0
animation3.pattern1,overlay,104,5000,0,0
";

/// 一番上の面 0 の animation の行が `top`、部品 100（element定義の子 110 を持つ）と 110 が 3 語を持つ表。
fn scenario_text(top: &str) -> String {
    format!(
        "surface0\n{{\n{top}}}\nsurface100\n{{\nelement0,overlay,110,0,0\n{WORDS}}}\nsurface110\n{{\n{WORDS}}}\n{}",
        leaves(&[101, 102, 103, 104, 200]),
    )
}

#[derive(Clone, Copy)]
enum Event {
    Cue,
    BindOff,
}

/// 刻みを 16 ms ごとに `end` まで流し、`gap` の内側の刻みだけ抜く。`event` は時刻 `at` の後の最初の
/// 刻みの前に入れる（合図は `catch_up`、着せ替えの外れは合図と同じ順の `catch_up` → 外す → `refresh`）。
/// 部品 100 と 110 の `runonce`（2）と `periodic`（3）の時計を返す。
fn replay(
    top: &str,
    gap: (i64, i64),
    event: Option<(i64, Event)>,
    end: i64,
) -> [Option<PartAnim>; 4] {
    let (mut rt, mut states) = runtime(&scenario_text(top), &[5], logging_rng(false).0);
    let scope = crate::test_support::scope();
    let mut pending = event;
    for t in (16..=end).step_by(16) {
        if t > gap.0 && t < gap.1 {
            continue;
        }
        if let Some((at, kind)) = pending
            && t > at
        {
            pending = None;
            rt.catch_up(&scope, Slot::Shell, at_ms(at), &mut states);
            if matches!(kind, Event::BindOff) {
                states.apply_bind(&scope, 5, false);
                rt.refresh(&scope, Slot::Shell, at_ms(at), &mut states);
            }
        }
        rt.on_tick(at_ms(t), &mut states);
    }
    [(100, 2), (100, 3), (110, 2), (110, 3)].map(|(p, id)| part_clock(&rt, Slot::Shell, p, id))
}

/// 見え始めた時刻 `start` から `runonce` が鳴り、`periodic,1` の最初の周が `start` の 1 秒後に鳴るのを、
/// 遅れない刻みの列と、`gap` の間を抜いた列の両方で確かめる。
fn assert_same_origin(
    top: &str,
    start: i64,
    gap: (i64, i64),
    event: Option<(i64, Event)>,
    end: i64,
) {
    let steady = replay(top, (0, 0), event, end);
    let delayed = replay(top, gap, event, end);
    let (s, lap) = (
        part_playing(at_ms(start)),
        part_playing(at_ms(start + 1000)),
    );
    assert_eq!(steady, [s, lap, s, lap], "遅らせない列");
    assert_eq!(delayed, steady, "遅らせた列");
}

/// ③: 一番上の `runonce` のコマが 100 から部品 100 を見せる。着せ替え 5 は保持コマを持って外れる。
const FRAME_TOP: &str = "animation1.interval,runonce
animation1.pattern0,overlay,200,0,0,0
animation1.pattern1,overlay,100,100,0,0
animation5.interval,bind
animation5.pattern0,overlay,200,0,0,0
animation6.interval,runonce
animation6.pattern0,start,5
";

/// ②: 着せ替え 5 の手順が描く 100 を、再生のコマが覆い、100 の時刻に `-1` で止まると見える。
const BIND_TOP: &str = "animation5.interval,bind
animation5.pattern0,overlay,100,0,0,0
animation5.pattern1,overlay,200,50,0,0
animation5.pattern2,overlay,-1,50,0,0
animation6.interval,runonce
animation6.pattern0,start,5
";

/// ②': `always` の周の頭（経過 0）の先の 100 は、3000 に周が頭へ戻ると見える。
const ALWAYS_TOP: &str = "animation1.interval,always
animation1.pattern0,overlay,100,0,0,0
animation1.pattern1,overlay,200,2000,0,0
animation1.pattern2,overlay,200,1000,0,0
";

#[test]
fn late_tick_does_not_move_the_origin_of_a_part_shown_by_a_frame() {
    assert_same_origin(FRAME_TOP, 100, (64, 314), None, 1600);
}

#[test]
fn late_tick_does_not_move_the_origin_of_a_part_uncovered_by_a_stop() {
    assert_same_origin(BIND_TOP, 100, (64, 314), None, 1600);
}

#[test]
fn late_tick_does_not_move_the_origin_of_a_part_shown_at_a_lap_head() {
    assert_same_origin(ALWAYS_TOP, 3000, (2800, 3050), None, 4096);
}

#[test]
fn cue_rebuild_between_the_first_sight_and_the_next_tick_keeps_the_origin() {
    let cue = |at| Some((at, Event::Cue));
    assert_same_origin(FRAME_TOP, 100, (64, 314), cue(105), 1600);
    assert_same_origin(BIND_TOP, 100, (64, 314), cue(105), 1600);
    assert_same_origin(ALWAYS_TOP, 3000, (2800, 3050), cue(3010), 4096);
}

#[test]
fn bind_turning_off_and_emptying_the_top_cell_keeps_the_origin() {
    assert_same_origin(FRAME_TOP, 100, (64, 314), Some((105, Event::BindOff)), 1600);
}
