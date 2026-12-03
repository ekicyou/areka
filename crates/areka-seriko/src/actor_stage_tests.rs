//! 窓の知らせ `SerikoMsg::Stage` と合図 `StageAck` の決定論テスト。
//!
//! バルーンの表はスコープ 0 に `parts_film_tests` の子の表（面 1 は終わりなしの子 `ENDLESS`＝コマ
//! 10・11・12 各 100ms と、合計 1 回の子 `ONCE`＝コマ 20・21 各 100ms を置く）。刻みと知らせの時刻は
//! 注入の絶対時刻、乱数は使わない（子の表に抽選は無い）。

use super::test_support::*;
use super::*;
use crate::looper::parts_emo2_tests::emo2_shell_table;
use crate::looper::tests::{always_fire, cfg};
use crate::output::{DisplayCommand, MockSurfaceOutput};
use crate::parts::film_tests::{ENDLESS, ONCE, table as film_table};
use crate::test_support::{film_picture, part_frames, scope, table_of};
use areka_emo_compose::{BindSet, FilmId};
use areka_sakura::CueCommand;
use dola::time::testing::{at_ms, ms};

fn stage(open: bool, generation: u64, at: TimePoint) -> SerikoMsg {
    SerikoMsg::Stage {
        note: StageNote::Balloon {
            scope: scope(),
            open,
            face: 1,
            generation,
        },
        at,
    }
}

fn ack(generation: u64) -> DisplayCommand {
    DisplayCommand::StageAck {
        scope: scope(),
        generation,
    }
}

/// この檻の足場（本体は兄弟の足場 `ActorRig`）。
type Rig = ActorRig;

impl Rig {
    /// バルーンのスコープ 0 だけに子の表。
    fn films() -> Self {
        Self::with_config(SerikoLoopConfig {
            shell_table: AnimationTable::empty(),
            balloon_tables: BTreeMap::from([(scope(), film_table())]),
            rng: always_fire(),
            pick_rng: crate::seeded_rng(0),
            text_routing: crate::TextRouting::default(),
        })
    }
}

/// `ShowBalloon` の欄の子 `film` の絵（`None`＝載っていない＝経過 0）。
fn film(cmd: &DisplayCommand, film: FilmId) -> Option<u32> {
    let DisplayCommand::ShowBalloon {
        surface_id: 1,
        pattern,
        ..
    } = cmd
    else {
        panic!("面 1 の ShowBalloon を期待: {cmd:?}");
    };
    film_picture(pattern, film)
}

fn count_acks(cmds: &[DisplayCommand]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, DisplayCommand::StageAck { .. }))
        .count()
}

/// 開いた窓（世代 1）で回数つきがコマ 21 まで進んだ状態を作る（刻み 1100）。
fn rig_running() -> Rig {
    let mut rig = Rig::films();
    assert_eq!(
        rig.send(stage(true, 1, at_ms(1000))),
        vec![ack(1)],
        "最初の出番: 合図だけ（経過 0 は欄に載らない）"
    );
    let cmds = rig.tick(at_ms(1100));
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert_eq!(film(&cmds[0], ENDLESS), Some(11));
    assert_eq!(film(&cmds[0], ONCE), Some(21), "前提: 回数つきが進んでいる");
    rig
}

/// 世代が進んだ知らせ（閉じた知らせを挟まない）: 出力は「合図 → `ShowBalloon`」の順で、回数つきは
/// 捨てられて知らせの時刻 1150 で作り直され、終わりなしは続きから。
#[test]
fn newer_generation_acks_first_then_restarts_finite_clocks_at_the_note_time() {
    let mut rig = rig_running();

    let cmds = rig.send(stage(true, 2, at_ms(1150)));
    assert_eq!(cmds.len(), 2, "合図と指令の 2 件: {cmds:?}");
    assert_eq!(cmds[0], ack(2), "合図が先");
    assert_eq!(film(&cmds[1], ONCE), None, "回数つきは経過 0 へ戻る");
    assert_eq!(film(&cmds[1], ENDLESS), Some(11), "終わりなしは続き");

    let cmds = rig.tick(at_ms(1240));
    assert_eq!(film(&cmds[0], ENDLESS), Some(12), "終わりなしは 1000 から");
    assert_eq!(film(&cmds[0], ONCE), None, "1150 から 90ms＝まだ経過 0");
    let cmds = rig.tick(at_ms(1260));
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert_eq!(film(&cmds[0], ONCE), Some(21), "1150 から 110ms");
}

/// 同じ世代・古い世代の知らせでは合図が出ず、回数つきの時計も捨てない。
#[test]
fn same_or_older_generation_sends_no_ack_and_keeps_finite_clocks() {
    let mut rig = rig_running();

    assert!(rig.send(stage(true, 1, at_ms(1150))).is_empty(), "同じ世代");
    assert!(rig.send(stage(true, 0, at_ms(1160))).is_empty(), "古い世代");
    let cmds = rig.tick(at_ms(1200));
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert_eq!(film(&cmds[0], ENDLESS), Some(12));
    assert_eq!(film(&cmds[0], ONCE), Some(21), "回数つきは 1000 からの続き");

    // 古い知らせで覚えた世代が戻らない: 1 を飛ばして 2 が来たら合図が出る。
    assert_eq!(rig.send(stage(true, 2, at_ms(1210)))[0], ack(2));
    assert!(rig.send(stage(true, 1, at_ms(1220))).is_empty());
    assert!(rig.send(stage(true, 2, at_ms(1230))).is_empty());
}

/// 閉じた知らせは合図を出さず回数つきを捨てる。知らせだけでは `HideBalloon`・`Hide` を出さない
/// （窓の開け閉めは表示層の持ち物）。次の出番で合図が先に出る。
#[test]
fn closed_note_drops_finite_clocks_and_notes_never_hide() {
    let mut rig = rig_running();

    let cmds = rig.send(stage(false, 1, at_ms(1150)));
    assert_eq!(count_acks(&cmds), 0, "閉じた知らせに合図は無い: {cmds:?}");
    assert_eq!(cmds.len(), 1, "回数つきの欄が経過 0 へ戻る 1 件: {cmds:?}");
    assert_eq!(film(&cmds[0], ONCE), None);
    assert_eq!(film(&cmds[0], ENDLESS), Some(11), "終わりなしは残る");

    let cmds = rig.send(stage(true, 2, at_ms(1500)));
    assert_eq!(cmds.first(), Some(&ack(2)), "次の出番は合図が先: {cmds:?}");
    let cmds = rig.tick(at_ms(1650));
    assert_eq!(film(&cmds[0], ONCE), Some(21), "回数つきは 1500 から");

    rig.send(stage(false, 2, at_ms(1700)));
    rig.send(stage(true, 3, at_ms(1800)));
    rig.send(stage(true, 3, at_ms(1900)));
    assert!(
        rig.all().iter().all(|c| !matches!(
            c,
            DisplayCommand::Hide { .. } | DisplayCommand::HideBalloon { .. }
        )),
        "知らせから Hide・HideBalloon は出ない: {:?}",
        rig.all()
    );
}

/// 知らせの無い流れ（emo2 のシェルの表・子の表のバルーンを `\b` で出して刻む）では合図が 1 件も
/// 出ない。
#[test]
fn flows_without_notes_emit_no_stage_ack() {
    let mut rig = Rig::with_config(SerikoLoopConfig {
        shell_table: emo2_shell_table(),
        balloon_tables: BTreeMap::from([(scope(), film_table())]),
        rng: always_fire(),
        pick_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
    });
    rig.tick(at_ms(0));
    rig.hear(cue(
        ms(0),
        "0",
        CueCommand::Emote { key: "0".into() },
        ms(0),
    ));
    rig.hear(cue(
        ms(0),
        "0",
        CueCommand::BalloonSurface { key: "1".into() },
        ms(0),
    ));
    for i in 1..=100 {
        rig.tick(at_ms(i * 40));
    }
    let all = rig.all();
    assert!(
        all.iter()
            .any(|c| matches!(c, DisplayCommand::ShowBalloon { .. })),
        "前提: バルーンのコマが進んでいる"
    );
    assert!(
        all.iter().any(|c| matches!(c, DisplayCommand::Show { .. })),
        "前提: シェルの指令が出ている"
    );
    assert_eq!(count_acks(&all), 0, "知らせが無ければ合図は 0 件");

    // emo2 のシェルだけの流れも同じ。
    let mut rig = Rig::with_config(cfg(emo2_shell_table(), always_fire()));
    rig.tick(at_ms(0));
    rig.hear(cue(
        ms(0),
        "0",
        CueCommand::Emote { key: "0".into() },
        ms(0),
    ));
    for i in 1..=100 {
        rig.tick(at_ms(i * 40));
    }
    assert!(!rig.all().is_empty(), "前提: 指令が出ている");
    assert_eq!(count_acks(&rig.all()), 0);
}

/// `send_stage` は渡した時刻を載せ、実のアクターが合図を先に出す。受け手が消えた後の `send_stage` は
/// `debug!` で捨てる。
#[test]
fn send_stage_carries_the_given_time_and_logs_debug_after_the_actor_is_gone() {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::from_ids([])),
        BindResolver::empty(),
        SerikoLoopConfig {
            shell_table: AnimationTable::empty(),
            balloon_tables: BTreeMap::from([(scope(), film_table())]),
            rng: always_fire(),
            pick_rng: crate::seeded_rng(0),
            text_routing: crate::TextRouting::default(),
        },
        out,
    );
    sink.send_tick(at_ms(900));
    sink.send_stage(
        StageNote::Balloon {
            scope: scope(),
            open: true,
            face: 1,
            generation: 1,
        },
        at_ms(1000),
    );
    sink.send_tick(at_ms(1050));
    sink.send_tick(at_ms(1100));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");
    let records = records.lock().unwrap().clone();
    assert_eq!(records.first(), Some(&ack(1)), "合図が先: {records:?}");
    assert_eq!(records.len(), 2, "刻み 1100 で 1 件だけ: {records:?}");
    assert_eq!(
        film(&records[1], ONCE),
        Some(21),
        "時計は知らせの時刻 1000 で始まる（直前の刻み 900 なら 1050 で出ている）"
    );

    let logs = capture_text(|| {
        sink.send_stage(
            StageNote::Balloon {
                scope: scope(),
                open: false,
                face: 1,
                generation: 1,
            },
            at_ms(1100),
        )
    });
    assert!(
        logs.contains("level=DEBUG") && logs.contains("窓の知らせを配送できず破棄した"),
        "{logs}"
    );
}

/// 一番上の面 1 が子 100 を置き、一番上と子のそれぞれに `runonce`（animation 0＝201／101 を 100ms で `-1`）と
/// `periodic,1`（animation 1＝211／111 を 100ms で `-1`）を書いたバルーンの表。
const WORDS: &str = "surface1\n{\nelement0,overlay,100,0,0\nanimation0.interval,runonce\nanimation0.pattern0,overlay,201,0,0,0\nanimation0.pattern1,overlay,-1,100,0,0\nanimation1.interval,periodic,1\nanimation1.pattern0,overlay,211,0,0,0\nanimation1.pattern1,overlay,-1,100,0,0\n}\nsurface100\n{\nanimation0.interval,runonce\nanimation0.pattern0,overlay,101,0,0,0\nanimation0.pattern1,overlay,-1,100,0,0\nanimation1.interval,periodic,1\nanimation1.pattern0,overlay,111,0,0,0\nanimation1.pattern1,overlay,-1,100,0,0\n}\n";

/// (animation の番号, コマの番号) の列。
type Cells = Vec<(u32, u32)>;

/// 最後の `ShowBalloon` の一番上の欄と子 100 の欄。
fn words(cmds: &[DisplayCommand]) -> (Cells, Cells) {
    let Some(DisplayCommand::ShowBalloon { pattern, .. }) = cmds.last() else {
        panic!("ShowBalloon を期待: {cmds:?}");
    };
    (top_frames(pattern), part_frames(pattern, 100))
}

/// 閉じた知らせなしの新しい出番は「閉じて開いた」と同じ: 一番上でも部品でも、知らせの時刻 1500 が
/// `periodic` の新しい起点になり（前の起点 1000 からの 2000 では鳴らない）、`runonce` は鳴り直さない。
#[test]
fn new_stage_without_close_restarts_periodic_at_the_note_time_on_top_and_parts() {
    let mut rig = Rig::with_config(SerikoLoopConfig {
        shell_table: AnimationTable::empty(),
        balloon_tables: BTreeMap::from([(scope(), table_of(WORDS))]),
        rng: always_fire(),
        pick_rng: crate::seeded_rng(0),
        text_routing: crate::TextRouting::default(),
    });
    assert_eq!(
        words(&rig.send(stage(true, 1, at_ms(1000)))),
        (vec![(0, 201)], vec![(0, 101)]),
        "前提: 最初の出番で `runonce` が鳴る"
    );
    rig.tick(at_ms(1200));

    assert_eq!(rig.send(stage(true, 2, at_ms(1500))), vec![ack(2)]);
    assert!(rig.tick(at_ms(1550)).is_empty(), "`runonce` は鳴り直さない");
    let cmds = rig.tick(at_ms(2050));
    assert!(
        cmds.is_empty(),
        "前の起点 1000 からの 2000 では鳴らない: {cmds:?}"
    );
    assert_eq!(
        words(&rig.tick(at_ms(2550))),
        (vec![(1, 211)], vec![(1, 111)]),
        "知らせの時刻 1500 から 1 秒の 2500 で鳴る"
    );
}
