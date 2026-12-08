//! 窓の閉じ・新しい出番・窓の知らせの面・`\b[番号]` の振る舞いの決定論テスト。
//!
//! 同じ pattern定義を一番上と子の部品 100 に書き、窓の知らせで進めた絵が両方で一致することを見る。
//! 刻みと知らせの時刻は注入の絶対時刻。

use super::test_support::*;
use super::*;
use crate::looper::tests::{always_fire, counting_rng};
use crate::output::DisplayCommand;
use crate::test_support::{capture_logs, cue, part_frames, scope, table_of};
use areka_sakura::CueCommand;
use dola::time::testing::{at_ms, ms};

type Cells = Vec<(u32, u32)>;
type Ticks = Vec<(i64, Option<Cells>)>;

const WORDS: &str = "animation0.interval,runonce
animation0.pattern0,overlay,101,0,0,0
animation0.pattern1,overlay,102,100,0,0
animation1.interval,periodic,2
animation1.pattern0,overlay,111,0,0,0
animation1.pattern1,overlay,-1,100,0,0
animation2.interval,always
animation2.pattern0,overlay,121,0,0,0
animation2.pattern1,overlay,122,100,0,0
animation2.pattern2,overlay,121,100,0,0
";

const TAIL: &str = "animation0.interval,runonce
animation0.pattern0,overlay,201,0,0,0
animation0.pattern1,overlay,202,100,0,0
animation0.pattern2,overlay,203,100,0,0
";

const RANDOM: &str = "animation0.interval,random,2
animation0.pattern0,overlay,301,0,0,0
animation0.pattern1,overlay,-1,100,0,0
";

fn on_top_and_part(body: &str) -> String {
    format!("surface1\n{{\nelement0,overlay,100,0,0\n{body}}}\nsurface100\n{{\n{body}}}\n")
}

fn rig_with(table: &str, rng: crate::LoopRng) -> ActorRig {
    ActorRig::with_config(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(table))]),
        rng,
        pick_rng: crate::seeded_rng(0),
        wait_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
        naming_defaults: Default::default(),
    })
}

fn note(open: bool, face: u32, generation: u64, at: TimePoint) -> SerikoMsg {
    SerikoMsg::Stage {
        note: StageNote::Balloon {
            scope: scope(),
            open,
            face,
            generation,
        },
        at,
    }
}

fn balloon_cue(key: &str, at: TimePoint) -> SerikoMsg {
    SerikoMsg::Cue(fired(
        at,
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: key.into() },
            ms(0),
        ),
    ))
}

/// 指令の列の最後の `ShowBalloon` の一番上の欄と子 100 の欄（一番上と子が同じなら 1 組で足りる）。
fn shown(cmds: &[DisplayCommand]) -> Option<(Cells, Cells)> {
    cmds.iter().rev().find_map(|c| match c {
        DisplayCommand::ShowBalloon { pattern, .. } => {
            Some((top_frames(pattern), part_frames(pattern, 100)))
        }
        _ => None,
    })
}

/// 刻みの列を流し、(時刻, 出た欄) の列にする。一番上と子の欄が違えばその場で落とす。
fn run_ticks(rig: &mut ActorRig, times: &[i64]) -> Ticks {
    times
        .iter()
        .map(|&t| {
            let cells = shown(&rig.tick(at_ms(t))).map(|(top, part)| {
                assert_eq!(top, part, "刻み {t}: 一番上と部品が一致する");
                top
            });
            (t, cells)
        })
        .collect()
}

const AFTER_OPEN: [i64; 6] = [3350, 3450, 3550, 5250, 5350, 5450];

/// 窓を 3300 で開き直した後の刻みの列。1000 の最初の出番・1600 の閉じた知らせ（`close` のとき）を挟む。
/// 開く前の最後の刻みは 3050（3000 に鳴った `periodic` は 3100 に `-1` で止まっている）。
fn reopen_run(close: bool) -> (Ticks, Ticks) {
    let mut rig = rig_with(&on_top_and_part(WORDS), always_fire());
    rig.send(note(true, 1, 1, at_ms(1000)));
    run_ticks(&mut rig, &[1050, 1150, 1250, 1500]);
    if close {
        rig.send(note(false, 1, 1, at_ms(1600)));
    }
    let closed = run_ticks(&mut rig, &[2000, 3050]);
    let cmds = rig.send(note(true, 1, 2, at_ms(3300)));
    let (top, part) = shown(&cmds).expect("開いた直後の絵");
    assert_eq!(top, part, "開いた直後: 一番上と部品が一致する");
    let mut after = vec![(3300, Some(top))];
    after.extend(run_ticks(&mut rig, &AFTER_OPEN));
    (closed, after)
}

fn expected_after_open() -> Ticks {
    let held: Cells = vec![(0, 102)];
    let always: Cells = vec![(0, 102), (2, 122)];
    vec![
        (3300, Some(always.clone())),
        (3350, None),
        (3450, Some(held.clone())),
        (3550, Some(always)),
        (5250, Some(held.clone())),
        (5350, Some(vec![(0, 102), (1, 111), (2, 122)])),
        (5450, Some(held)),
    ]
}

/// 閉じた窓では `periodic` が始まらず、開いた時刻 3300 が新しい起点（2 秒後の 5300 の刻み 5350 で鳴る）。
/// `runonce` は鳴り直さず末尾のコマのまま。一番上と部品は毎回同じ。
#[test]
fn closing_and_reopening_restarts_periodic_at_the_open_time_on_top_and_parts() {
    let (closed, after) = reopen_run(true);
    assert_eq!(
        closed,
        vec![(2000, None), (3050, None)],
        "閉じている間に `periodic` は始まらない"
    );
    assert_eq!(after, expected_after_open());
}

/// 閉じた知らせなしの新しい出番も、閉じて開いたのと同じ絵・同じ `periodic` の起点になる。
#[test]
fn new_stage_without_close_note_matches_close_and_reopen() {
    let (closed, after) = reopen_run(false);
    assert_eq!(
        closed,
        vec![
            (2000, Some(vec![(0, 102)])),
            (3050, Some(vec![(0, 102), (1, 111)]))
        ],
        "前提: 閉じなければ前の起点 1000 から 2 秒の 3000 で鳴っている"
    );
    assert_eq!(after, expected_after_open());
}

/// 閉じている間に `runonce` の再生が末尾に着いたら、開いた後も末尾のコマのまま（鳴り直さない）。
/// 閉じた知らせの有無で同じで、一番上と部品も同じ。
#[test]
fn runonce_reaching_the_tail_while_closed_holds_the_tail_after_reopen() {
    for close in [true, false] {
        let mut rig = rig_with(&on_top_and_part(TAIL), always_fire());
        let first = shown(&rig.send(note(true, 1, 1, at_ms(1000)))).expect("最初の絵");
        assert_eq!(first, (vec![(0, 201)], vec![(0, 201)]), "close={close}");
        rig.tick(at_ms(1050));
        if close {
            rig.send(note(false, 1, 1, at_ms(1060)));
        }
        let reached = run_ticks(&mut rig, &[1500]);
        assert_eq!(reached, vec![(1500, Some(vec![(0, 203)]))], "close={close}");

        let cmds = rig.send(note(true, 1, 2, at_ms(1600)));
        assert!(
            shown(&cmds).is_none(),
            "鳴り直さない・絵は変わらない: {cmds:?}"
        );
        assert_eq!(
            run_ticks(&mut rig, &[1700, 2000]),
            vec![(1700, None), (2000, None)]
        );
        let last = rig
            .all()
            .iter()
            .rev()
            .find_map(|c| shown(std::slice::from_ref(c)))
            .expect("ShowBalloon");
        assert_eq!(
            last,
            (vec![(0, 203)], vec![(0, 203)]),
            "末尾のコマが出ている"
        );
    }
}

/// 閉じている間に刻みが無くても、開いた最初の絵で一番上も部品も末尾のコマ 203 を出す。末尾の記録は
/// 一番上で 1 行だけ（開いたときに出し、続く刻みでは出さない）。
#[test]
fn runonce_tail_reached_without_a_tick_while_closed_shows_on_the_reopen() {
    for close in [true, false] {
        let mut rig = rig_with(&on_top_and_part(TAIL), always_fire());
        rig.send(note(true, 1, 1, at_ms(1000)));
        assert_eq!(
            run_ticks(&mut rig, &[1050]),
            vec![(1050, None)],
            "close={close}"
        );
        if close {
            rig.send(note(false, 1, 1, at_ms(1060)));
        }
        let mut cmds = vec![];
        let lines: Vec<String> = capture_logs(|| {
            cmds = rig.send(note(true, 1, 2, at_ms(1600)));
            run_ticks(&mut rig, &[1700, 2000]);
        })
        .into_iter()
        .filter(|l| l.contains("seriko: loop 末尾残留"))
        .collect();
        assert_eq!(
            shown(&cmds),
            Some((vec![(0, 203)], vec![(0, 203)])),
            "close={close}"
        );
        assert_eq!(lines.len(), 1, "close={close}: {lines:#?}");
        assert!(lines[0].contains("animation_id=0"), "{}", lines[0]);
    }
}

/// 面 1 と 2 のそれぞれに `runonce`（animation 0）と `periodic,1`（animation 1）。面 1 には終わりなしの
/// `always`（animation 2）も置く。
const FACES: &str = "surface1
{
animation0.interval,runonce
animation0.pattern0,overlay,401,0,0,0
animation0.pattern1,overlay,402,100,0,0
animation1.interval,periodic,1
animation1.pattern0,overlay,411,0,0,0
animation1.pattern1,overlay,-1,300,0,0
animation2.interval,always
animation2.pattern0,overlay,421,0,0,0
animation2.pattern1,overlay,422,100,0,0
animation2.pattern2,overlay,421,100,0,0
}
surface2
{
animation0.interval,runonce
animation0.pattern0,overlay,501,0,0,0
animation0.pattern1,overlay,502,100,0,0
animation1.interval,periodic,1
animation1.pattern0,overlay,511,0,0,0
animation1.pattern1,overlay,-1,100,0,0
}
";

fn top(cmds: &[DisplayCommand]) -> Option<Cells> {
    shown(cmds).map(|(top, _)| top)
}

/// 知らせで面 1 に入り（1000）、刻み 2150 まで進めた所: `periodic`（1）と `always`（2）が再生中、
/// 終えた `runonce`（0）は末尾のコマ。
fn on_face1() -> ActorRig {
    let mut rig = rig_with(FACES, always_fire());
    rig.send(note(true, 1, 1, at_ms(1000)));
    assert_eq!(
        top(&rig.tick(at_ms(2150))),
        Some(vec![(0, 402), (1, 411), (2, 422)]),
        "前提"
    );
    rig
}

fn stop_lines(logs: Vec<String>) -> Vec<String> {
    logs.into_iter().filter(|l| l.contains("停止")).collect()
}

/// 知らせだけで面の番号が替わった場面: 捨てた再生ごとに 1 行ずつ（終えた `runonce` の行は出ない）。
/// `runonce` は知らせの時刻 2190 で鳴り、`periodic` の起点も 2190。
#[test]
fn noted_face_change_logs_one_stop_per_playing_animation_and_restarts_at_the_note_time() {
    let mut rig = on_face1();
    let mut cmds = vec![];
    let lines = stop_lines(capture_logs(|| {
        cmds = rig.send(note(true, 2, 1, at_ms(2190)));
    }));
    assert_eq!(top(&cmds), Some(vec![(0, 501)]), "面 1 のコマは残らない");
    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, id) in lines.iter().zip([1, 2]) {
        assert!(
            line.contains("seriko: loop 停止（窓の知らせで面が替わって捨てた）"),
            "{line}"
        );
        assert!(line.contains("slot=Balloon"), "{line}");
        assert!(line.contains(&format!("animation_id={id}")), "{line}");
    }
    assert_eq!(
        run_ticks_top(&mut rig, &[3050, 3150, 3250, 3350]),
        vec![
            (3050, Some(vec![(0, 502)])),
            (3150, None),
            (3250, Some(vec![(0, 502), (1, 511)])),
            (3350, Some(vec![(0, 502)])),
        ],
        "起点 2190 から 1 秒の 3190 で `periodic` が鳴る（面 1 の起点 1000 のままなら 3000 で鳴る）"
    );
}

fn run_ticks_top(rig: &mut ActorRig, times: &[i64]) -> Ticks {
    times
        .iter()
        .map(|&t| (t, top(&rig.tick(at_ms(t)))))
        .collect()
}

/// 同じ番号の知らせは何も出さず記録も出さない。`\b[番号]` を受けた後の面の番号の変化も同じ。
#[test]
fn same_noted_face_and_noted_change_after_a_cue_log_no_stop() {
    let mut rig = on_face1();
    let mut cmds = vec![];
    let lines = stop_lines(capture_logs(|| {
        cmds = rig.send(note(true, 1, 1, at_ms(2190)));
    }));
    assert!(cmds.is_empty(), "{cmds:?}");
    assert!(lines.is_empty(), "{lines:#?}");

    let mut rig = on_face1();
    rig.send(balloon_cue("1", at_ms(2190)));
    let mut cmds = vec![];
    let lines = stop_lines(capture_logs(|| {
        cmds = rig.send(note(true, 2, 1, at_ms(2195)));
    }));
    assert!(cmds.is_empty(), "{cmds:?}");
    assert!(lines.is_empty(), "{lines:#?}");
}

/// `\b[番号]` で別の番号へ替えると、その時刻 1200 で `runonce` が鳴り、`periodic` の起点も 1200。
#[test]
fn balloon_cue_to_another_face_fires_runonce_and_anchors_periodic_at_that_time() {
    let mut rig = rig_with(FACES, always_fire());
    rig.send(balloon_cue("1", at_ms(1000)));
    rig.tick(at_ms(1150));
    let cmds = rig.send(balloon_cue("2", at_ms(1200)));
    assert_eq!(top(&cmds), Some(vec![(0, 501)]), "知らせの時刻で `runonce`");
    assert_eq!(
        run_ticks_top(&mut rig, &[1500, 2150, 2250, 2350]),
        vec![
            (1500, Some(vec![(0, 502)])),
            (2150, None),
            (2250, Some(vec![(0, 502), (1, 511)])),
            (2350, Some(vec![(0, 502)])),
        ],
        "前の起点 1000 の 2000 では鳴らず、1200 から 1 秒の周で鳴る"
    );
}

/// 同じ番号を指し直しても構え直さない: 指令が出ず、`runonce` は鳴り直さず、`periodic` の起点は元のまま。
#[test]
fn balloon_cue_to_the_same_face_does_not_rearm() {
    let mut rig = rig_with(FACES, always_fire());
    rig.send(balloon_cue("2", at_ms(1000)));
    rig.tick(at_ms(1150));
    let cmds = rig.send(balloon_cue("2", at_ms(1200)));
    assert!(top(&cmds).is_none(), "{cmds:?}");
    assert_eq!(
        run_ticks_top(&mut rig, &[1500, 2050, 2150, 2250]),
        vec![
            (1500, None),
            (2050, Some(vec![(0, 502), (1, 511)])),
            (2150, Some(vec![(0, 502)])),
            (2250, None),
        ],
        "起点は 1000 のまま: 2000 から 100ms の `periodic`"
    );
}

/// 抽選（`random,2`）の乱数は、窓の閉じ・新しい出番・同じ番号の知らせの有無で引く回数が変わらない。
#[test]
fn window_notes_do_not_change_the_lottery_draw_count() {
    let draws = |notes: fn(&mut ActorRig)| {
        let (rng, probe) = counting_rng(&[]);
        let mut rig = rig_with(&on_top_and_part(RANDOM), rng);
        rig.send(note(true, 1, 1, at_ms(1000)));
        run_ticks(&mut rig, &[1500, 2050]);
        notes(&mut rig);
        run_ticks(&mut rig, &[2500, 3050, 4050, 5050]);
        probe.lock().unwrap().calls
    };
    let baseline = draws(|_| {});
    assert_eq!(baseline, 4, "前提: 抽選の乱数を引いている");
    assert_eq!(
        draws(|rig| {
            rig.send(note(false, 1, 1, at_ms(2100)));
            rig.send(note(true, 1, 2, at_ms(2200)));
        }),
        baseline,
        "閉じて開く"
    );
    assert_eq!(
        draws(|rig| {
            rig.send(note(true, 1, 2, at_ms(2200)));
        }),
        baseline,
        "新しい出番"
    );
    assert_eq!(
        draws(|rig| {
            rig.send(note(true, 1, 1, at_ms(2200)));
        }),
        baseline,
        "同じ面の知らせ"
    );
}

const MIXED_RANDOM: &str = "animation0.interval,random,2
animation0.pattern0,overlay,301,0,0,0
animation0.pattern1,overlay,-1,100,0,0
animation1.interval,random,3
animation1.pattern0,overlay,311,0,0,0
animation1.pattern1,overlay,-1,100,0,0
animation2.interval,random,5
animation2.pattern0,overlay,321,0,0,0
animation2.pattern1,overlay,-1,100,0,0
";

/// 抽選の乱数の引数（animation ごとに違う間隔）の並びは、窓の閉じ・新しい出番・同じ番号の知らせの有無で
/// 変わらない。
#[test]
fn window_notes_do_not_change_the_lottery_draw_order() {
    let bounds = |notes: fn(&mut ActorRig)| {
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u32>::new()));
        let sink = std::sync::Arc::clone(&log);
        let rng: crate::LoopRng = Box::new(move |bound| {
            sink.lock().unwrap().push(bound);
            1
        });
        let mut rig = rig_with(&on_top_and_part(MIXED_RANDOM), rng);
        rig.send(note(true, 1, 1, at_ms(1000)));
        run_ticks(&mut rig, &[1500, 2050]);
        notes(&mut rig);
        run_ticks(&mut rig, &[2500, 3050, 4050, 5050]);
        log.lock().unwrap().clone()
    };
    let baseline = bounds(|_| {});
    for k in [2, 3, 5] {
        assert!(baseline.contains(&k), "前提: 間隔 {k} を引く: {baseline:?}");
    }
    assert_eq!(
        bounds(|rig| {
            rig.send(note(false, 1, 1, at_ms(2100)));
            rig.send(note(true, 1, 2, at_ms(2200)));
        }),
        baseline,
        "閉じて開く"
    );
    assert_eq!(
        bounds(|rig| {
            rig.send(note(true, 1, 2, at_ms(2200)));
        }),
        baseline,
        "新しい出番"
    );
    assert_eq!(
        bounds(|rig| {
            rig.send(note(true, 1, 1, at_ms(2200)));
        }),
        baseline,
        "同じ面の知らせ"
    );
}

/// 知らせで面 1 に入った（1000）後の `\b[1]`（1600）までを流す。`cue` が偽なら 1600 に刻みを 1 つ入れる双子。
/// 1600 の指令と止めた記録、その後の刻みの欄を返す。
fn first_cue_on_noted_face(cue: bool) -> (Vec<DisplayCommand>, Vec<String>, Ticks) {
    let mut rig = rig_with(&on_top_and_part(WORDS), always_fire());
    rig.send(note(true, 1, 1, at_ms(1000)));
    run_ticks(&mut rig, &[1050, 1150, 1250, 1500]);
    let mut cmds = vec![];
    let lines = stop_lines(capture_logs(|| {
        if cue {
            cmds = rig.send(balloon_cue("1", at_ms(1600)));
        } else {
            rig.tick(at_ms(1600));
        }
    }));
    let after = run_ticks(&mut rig, &[2000, 3050, 3150, 3250]);
    (cmds, lines, after)
}

/// 知らせの面と同じ番号の最初の `\b[番号]` は指し直しと同じ: 止めた記録を出さず、`runonce` は鳴り直さず、
/// `periodic` の起点は知らせの 1000 のまま。一番上と部品は毎回同じ。
#[test]
fn first_balloon_cue_matching_the_noted_face_does_not_rearm_on_top_and_parts() {
    let (cmds, lines, after) = first_cue_on_noted_face(true);
    assert!(lines.is_empty(), "{lines:#?}");
    let shows: Vec<_> = cmds
        .iter()
        .filter_map(|c| shown(std::slice::from_ref(c)))
        .collect();
    assert!(shows.len() <= 1, "{cmds:?}");
    for (top, part) in &shows {
        assert_eq!(top, part, "1600: 一番上と部品が一致する");
        assert_eq!(top, &vec![(0, 102)], "1600 の時点の絵");
    }
    assert_eq!(
        after.iter().find(|(t, _)| *t == 3050),
        Some(&(3050, Some(vec![(0, 102), (1, 111)]))),
        "起点 1000 から 2 秒の 3000 で `periodic` が鳴る（構え直せば 3600）"
    );
    assert!(
        after
            .iter()
            .filter_map(|(_, cells)| cells.as_ref())
            .chain(shows.iter().map(|(top, _)| top))
            .all(|cells| !cells.contains(&(0, 101))),
        "`runonce` は鳴り直さない: {after:?}"
    );
    let (_, _, twin) = first_cue_on_noted_face(false);
    assert_eq!(after, twin, "後の刻みは 1600 に刻みを入れた回と同じ");
}

/// 知らせの前の最初の `\b[番号]` は構える: その時刻 1000 で `runonce` が鳴り、`periodic` の起点も 1000。
#[test]
fn first_balloon_cue_before_any_note_arms_at_the_cue_time() {
    let mut rig = rig_with(FACES, always_fire());
    let cmds = rig.send(balloon_cue("1", at_ms(1000)));
    assert_eq!(top(&cmds), Some(vec![(0, 401)]), "{cmds:?}");
    assert_eq!(
        run_ticks_top(&mut rig, &[1950, 2050]),
        vec![
            (1950, Some(vec![(0, 402), (2, 422)])),
            (2050, Some(vec![(0, 402), (1, 411)])),
        ],
        "起点 1000 から 1 秒の 2000 で `periodic` が鳴る"
    );
}

/// 知らせの面と違う番号の最初の `\b[番号]` は面の切り替え: 再生中の animation ごとに止めた記録が 1 行、
/// `runonce` はその時刻 2190 で鳴り、`periodic` の起点も 2190。
#[test]
fn first_balloon_cue_to_another_face_than_noted_logs_stops_and_restarts_at_the_cue_time() {
    let mut rig = on_face1();
    let mut cmds = vec![];
    let lines = stop_lines(capture_logs(|| {
        cmds = rig.send(balloon_cue("2", at_ms(2190)));
    }));
    assert_eq!(top(&cmds), Some(vec![(0, 501)]), "面 1 のコマは残らない");
    assert_eq!(lines.len(), 2, "{lines:#?}");
    for (line, id) in lines.iter().zip([1, 2]) {
        assert!(
            line.contains("seriko: loop 停止（面の切り替えで捨てた）"),
            "{line}"
        );
        assert!(line.contains("slot=Balloon"), "{line}");
        assert!(line.contains(&format!("animation_id={id}")), "{line}");
    }
    assert_eq!(
        run_ticks_top(&mut rig, &[3050, 3150, 3250, 3350]),
        vec![
            (3050, Some(vec![(0, 502)])),
            (3150, None),
            (3250, Some(vec![(0, 502), (1, 511)])),
            (3350, Some(vec![(0, 502)])),
        ],
        "起点 2190 から 1 秒の 3190 で `periodic` が鳴る（面 1 の起点 1000 のままなら 3000 で鳴る）"
    );
}
