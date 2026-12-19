//! 排他の門・相手の停止・終了の記録の檻（時刻は注入）。

use areka_emo_compose::{Cell, PatternFrame, PatternState};
use dola::time::testing::at_ms;

use super::*;
use crate::looper::hover_gate_tests::hover;
use crate::looper::talk_tests::Stage;
use crate::looper::test_support::{cell, started};
use crate::looper::tests::{cfg, counting_rng};
use crate::pace::Pace;
use crate::test_support::{capture_logs, count, table_of};

/// 1: 3 だけが相手の排他（200 ms で末尾）、5: 200 ms で `-1` に着く排他、6: `always` の排他。
const GATE: &str = "surface0\n{\n\
     animation1.interval,random,2\n\
     animation1.option,exclusive,(3)\n\
     animation1.pattern0,overlay,100,100,0,0\n\
     animation1.pattern1,overlay,101,100,0,0\n\
     animation2.interval,random,2\n\
     animation2.pattern0,overlay,100,100,0,0\n\
     animation3.interval,random,2\n\
     animation3.pattern0,overlay,100,100,0,0\n\
     animation5.interval,random,2\n\
     animation5.option,exclusive\n\
     animation5.pattern0,overlay,100,100,0,0\n\
     animation5.pattern1,overlay,-1,100,0,0\n\
     animation5.pattern2,overlay,102,100,0,0\n\
     animation6.interval,always\n\
     animation6.option,exclusive,(3)\n\
     animation6.pattern0,overlay,100,100,0,0\n\
     }\n";

fn anim(table: &AnimationTable, id: u32) -> &LoopAnimation {
    table.animations(0).iter().find(|a| a.id == id).unwrap()
}

fn play_from(ms: i64) -> Playback {
    Playback {
        started_at: at_ms(ms),
        acts_through: None,
        pace: Pace::REST,
    }
}

fn plays(entries: &[(u32, i64)]) -> SlotPlayback {
    entries
        .iter()
        .map(|&(id, ms)| (id, play_from(ms)))
        .collect()
}

fn frame(surface_id: u32) -> PatternFrame {
    PatternFrame {
        surface_id,
        method: areka_emo_compose::ComposeMethod::Overlay,
        x: 0,
        y: 0,
    }
}

fn gates() -> SlotGates<'static> {
    static NONE: std::sync::LazyLock<areka_emo_compose::BindSet> =
        std::sync::LazyLock::new(areka_emo_compose::BindSet::default);
    SlotGates {
        binds: &NONE,
        hover: None,
    }
}

fn key() -> (ActorKey, Slot) {
    (ActorKey::from("0"), Slot::Shell)
}

#[test]
fn gate_holds_while_playing_and_opens_after_last_frame() {
    let table = table_of(GATE);
    let three = anim(&table, 3);
    let p = plays(&[(1, 1000)]);
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(990)),
        None
    );
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(1050)),
        Some(1)
    );
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(1150)),
        Some(1)
    );
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(1200)),
        None
    );
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, anim(&table, 2), at_ms(1050)),
        None
    );
}

#[test]
fn gate_opens_once_the_stop_frame_is_reached() {
    let table = table_of(GATE);
    let p = plays(&[(5, 0)]);
    let two = anim(&table, 2);
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, two, at_ms(150)),
        Some(5)
    );
    assert_eq!(holder_at(&p, (&table, &gates()), 0, two, at_ms(250)), None);
}

#[test]
fn always_exclusive_holds_from_its_start() {
    let table = table_of(GATE);
    let p = plays(&[(6, 500)]);
    let three = anim(&table, 3);
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(400)),
        None
    );
    assert_eq!(
        holder_at(&p, (&table, &gates()), 0, three, at_ms(60_000)),
        Some(6)
    );
}

/// 1: 2・3・4・5・7 が相手の排他（4・5 は `always`）、7: 6 が相手の排他。
const SETTLE: &str = "surface0\n{\n\
     animation1.interval,random,2\n\
     animation1.option,exclusive,(2,3,4,5,7)\n\
     animation1.pattern0,overlay,100,100,0,0\n\
     animation1.pattern1,overlay,101,100,0,0\n\
     animation2.interval,random,2\n\
     animation2.pattern0,overlay,102,100,0,0\n\
     animation2.pattern1,overlay,103,100,0,0\n\
     animation3.interval,random,2\n\
     animation3.pattern0,overlay,103,100,0,0\n\
     animation4.interval,always\n\
     animation4.pattern0,overlay,104,100,0,0\n\
     animation5.interval,always\n\
     animation5.pattern0,overlay,105,100,0,0\n\
     animation6.interval,random,2\n\
     animation6.pattern0,overlay,106,100,0,0\n\
     animation7.interval,random,2\n\
     animation7.option,exclusive,(6)\n\
     animation7.pattern0,overlay,107,100,0,0\n\
     animation7.pattern1,overlay,108,100,0,0\n\
     }\n";

#[test]
fn settle_removes_playing_and_held_targets_and_blanks_always() {
    let table = table_of(SETTLE);
    let mut p = plays(&[(1, 1000), (2, 900), (4, 0), (6, 900)]);
    let mut pattern = PatternState::default();
    pattern.set(2, frame(102));
    pattern.set(3, frame(103));
    pattern.set(4, frame(104));
    pattern.set(6, frame(106));
    let mut history = CellHistory::default();

    let logs = capture_logs(|| {
        settle(
            &mut p,
            &mut pattern,
            &mut history,
            &key(),
            (&table, &gates()),
            0,
            at_ms(1050),
        );
    });

    let mut left: Vec<u32> = p.keys().copied().collect();
    left.sort_unstable();
    assert_eq!(left, [1, 6]);
    assert_eq!(pattern.cell(None, 2), Cell::Rest);
    assert_eq!(pattern.cell(None, 3), Cell::Rest);
    assert_eq!(pattern.cell(None, 4), Cell::Blank);
    assert_eq!(pattern.cell(None, 5), Cell::Blank);
    assert!(pattern.holds(None, 6));
    let mut stopped: Vec<u32> = history.0.iter().map(|r| r.animation).collect();
    stopped.sort_unstable();
    assert_eq!(stopped, [2, 3, 4, 5]);
    let infos: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("排他のアニメーションが相手を止めた"))
        .collect();
    assert_eq!(infos.len(), 4, "{logs:#?}");
    for id in [2, 3, 4, 5] {
        assert!(
            infos
                .iter()
                .any(|l| l.starts_with("level=INFO") && l.contains(&format!("stopped={id}"))),
            "{logs:#?}"
        );
    }
}

#[test]
fn settle_does_nothing_without_a_playing_exclusive_or_targets() {
    let table = table_of(SETTLE);
    let mut history = CellHistory::default();
    // 排他が最後のコマを過ぎている。
    let mut p = plays(&[(1, 0), (2, 900)]);
    let mut pattern = PatternState::default();
    pattern.set(2, frame(102));
    let before = PatternState::from_shared(&pattern);
    let logs = capture_logs(|| {
        settle(
            &mut p,
            &mut pattern,
            &mut history,
            &key(),
            (&table, &gates()),
            0,
            at_ms(1000),
        );
    });
    assert!(p.contains_key(&2));
    assert!(pattern.shares_tables_with(&before));
    assert!(history.0.is_empty() && logs.is_empty(), "{logs:#?}");

    // 相手がもう外れている（`always` は消えている）ときも欄を触らない。
    let mut p = plays(&[(1, 1000)]);
    let mut pattern = PatternState::default();
    pattern.set_blank(4);
    pattern.set_blank(5);
    let before = PatternState::from_shared(&pattern);
    let logs = capture_logs(|| {
        settle(
            &mut p,
            &mut pattern,
            &mut history,
            &key(),
            (&table, &gates()),
            0,
            at_ms(1050),
        );
    });
    assert!(pattern.shares_tables_with(&before));
    assert!(history.0.is_empty() && logs.is_empty(), "{logs:#?}");
}

#[test]
fn settle_records_the_end_of_an_evicted_exclusive() {
    let table = table_of(SETTLE);
    let mut p = plays(&[(1, 1000), (7, 1000), (6, 1000)]);
    let mut pattern = PatternState::default();
    let mut history = CellHistory::default();
    let logs = capture_logs(|| {
        settle(
            &mut p,
            &mut pattern,
            &mut history,
            &key(),
            (&table, &gates()),
            0,
            at_ms(1050),
        );
    });
    let mut left: Vec<u32> = p.keys().copied().collect();
    left.sort_unstable();
    assert_eq!(left, [1, 6], "7 が外れたので 6 は止まらない");
    let ends: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("排他のアニメーションが終わった"))
        .collect();
    assert_eq!(ends.len(), 1, "{logs:#?}");
    assert!(
        ends[0].starts_with("level=INFO")
            && ends[0].contains("animation_id=7")
            && ends[0].contains("Evicted"),
        "{logs:#?}"
    );
}

/// 1: 2・3・4・5 が相手の抽選の排他（1510 ms で最後のコマ）、2: 長く再生する抽選、3: `always`、4: 1 コマで
/// 絵が残る抽選、5: hover の乗っている間ループ。
const TICK: &str = "surface0\n{\n\
     animation1.interval,random,2\n\
     animation1.option,exclusive,(2,3,4,5)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,1510,0,0\n\
     animation2.interval,random,2\n\
     animation2.pattern0,overlay,103,0,0,0\n\
     animation2.pattern1,overlay,104,5000,0,0\n\
     animation3.interval,always\n\
     animation3.pattern0,overlay,105,0,0,0\n\
     animation3.pattern1,overlay,106,100,0,0\n\
     animation3.pattern2,overlay,105,100,0,0\n\
     animation4.interval,random,2\n\
     animation4.pattern0,overlay,107,0,0,0\n\
     animation5.interval,hover,閉じる\n\
     animation5.pattern0,overlay,108,0,0,0\n\
     animation5.pattern1,overlay,109,500,0,0\n\
     animation5.pattern2,overlay,108,500,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface103\n{\n}\nsurface104\n{\n}\n\
     surface105\n{\n}\nsurface106\n{\n}\nsurface107\n{\n}\nsurface108\n{\n}\n\
     surface109\n{\n}\n";

type Probe = std::sync::Arc<std::sync::Mutex<crate::looper::tests::RngProbe>>;

/// 面 0 を 0 ms に出して最初の刻みを済ませた舞台（抽選の当たりは `draws` の順・`0` が当たり）。
fn stage(text: &str, draws: &[u32]) -> (Stage, Probe) {
    let (rng, probe) = counting_rng(draws);
    let mut st = Stage::new(cfg(table_of(text), rng));
    st.show(0, 0);
    st.tick(0);
    (st, probe)
}

fn draws(probe: &Probe) -> usize {
    probe.lock().unwrap().calls
}

/// 一番上の欄 `id` の中身（`always` は `Rest` で経過 0 の絵を描き、`Blank` で何も描かない）。
fn top_cell(st: &Stage, id: u32) -> Cell<'_> {
    st.states
        .current_pattern(&ActorKey::from("0"), Slot::Shell)
        .cell(None, id)
}

#[test]
fn an_exclusive_lottery_start_clears_its_targets_and_holds_them_until_it_ends() {
    // 1000 ms: 1 は外れ・2 と 4 が当たる。2000 ms: 1 が当たる。4000 ms: 1 は外れ・2 が当たる・4 は外れ。
    let (mut st, probe) = stage(TICK, &[1, 0, 0, 0, 1, 0, 1]);
    st.tick(1000);
    assert_eq!(draws(&probe), 3);
    assert_eq!(cell(&st.states, Slot::Shell, 2), Some(103));
    assert_eq!(cell(&st.states, Slot::Shell, 4), Some(107));
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(0)));

    let logs = capture_logs(|| {
        st.tick(2000);
    });
    assert_eq!(draws(&probe), 4, "相手の 4 は乱数を引かない");
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(2000)));
    assert_eq!(top_cell(&st, 3), Cell::Blank);
    for id in [2, 3, 4] {
        assert_eq!(started(&st.rt, Slot::Shell, id), None, "{id}");
        assert_eq!(cell(&st.states, Slot::Shell, id), None, "{id}");
        assert!(
            logs.iter()
                .any(|l| l.contains("排他のアニメーションが相手を止めた")
                    && l.contains(&format!("stopped={id}"))),
            "{id}: {logs:#?}"
        );
    }
    assert!(st.rt.stopped_always.is_empty());

    st.tick(3000);
    assert_eq!(draws(&probe), 4, "排他の再生中は相手が乱数を引かない");
    assert_eq!(started(&st.rt, Slot::Shell, 2), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);
    assert_eq!(top_cell(&st, 3), Cell::Blank);

    st.tick(3600);
    assert_eq!(
        started(&st.rt, Slot::Shell, 3),
        Some(at_ms(3510)),
        "排他が最後のコマを過ぎた時刻から頭で始まる"
    );
    assert_eq!(top_cell(&st, 3), Cell::Rest, "頭のコマ");
    st.tick(3700);
    assert_eq!(cell(&st.states, Slot::Shell, 3), Some(106));

    st.tick(4000);
    assert_eq!(draws(&probe), 7, "次の抽選から今どおり引く");
    assert_eq!(started(&st.rt, Slot::Shell, 2), Some(at_ms(4000)));
    assert_eq!(started(&st.rt, Slot::Shell, 4), None);
}

#[test]
fn a_riding_hover_loop_restarts_from_its_head_when_the_exclusive_ends() {
    let (mut st, probe) = stage(TICK, &[0, 1, 1]);
    hover(&mut st, Some("閉じる"), 500);
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(500)));

    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 5), None);
    assert_eq!(cell(&st.states, Slot::Shell, 5), None);

    st.tick(2000);
    assert_eq!(draws(&probe), 1, "排他の再生中は相手が乱数を引かない");
    assert_eq!(started(&st.rt, Slot::Shell, 5), None);

    st.tick(2600);
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(2510)));
    assert_eq!(cell(&st.states, Slot::Shell, 5), Some(108));
}

/// 6: 3 が相手の `always` の排他、3: `always`（ID は 6 より小さい）。
const ALWAYS: &str = "surface0\n{\n\
     animation3.interval,always\n\
     animation3.pattern0,overlay,105,0,0,0\n\
     animation3.pattern1,overlay,106,100,0,0\n\
     animation6.interval,always\n\
     animation6.option,exclusive,(3)\n\
     animation6.pattern0,overlay,101,0,0,0\n\
     animation6.pattern1,overlay,102,100,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface105\n{\n}\nsurface106\n{\n}\n";

#[test]
fn an_always_exclusive_starts_before_and_holds_its_always_target() {
    let (mut st, _probe) = stage(ALWAYS, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(0)));
    for t in [0, 500, 5000] {
        st.tick(t);
        assert_eq!(started(&st.rt, Slot::Shell, 3), None, "{t}");
        assert_eq!(top_cell(&st, 3), Cell::Blank, "{t}");
    }
    assert!(st.rt.stopped_always.is_empty());
}

/// 1: 3 が相手の抽選の排他（長く再生する）、6: 3 が相手の `always` の排他、3: `always`、2: 1 を 1300 に止める
/// `runonce`、4: 6 を 700 に止める `runonce`。
fn stopped_by_a_call(exclusive: &str, stop: &str) -> String {
    format!(
        "surface0\n{{\n\
         {exclusive}\
         animation3.interval,always\n\
         animation3.pattern0,overlay,105,0,0,0\n\
         animation3.pattern1,overlay,106,100,0,0\n\
         {stop}\
         }}\n\
         surface101\n{{\n}}\nsurface102\n{{\n}}\nsurface105\n{{\n}}\nsurface106\n{{\n}}\n"
    )
}

#[test]
fn an_always_target_restarts_at_the_time_a_call_stopped_the_exclusive() {
    let text = stopped_by_a_call(
        "animation1.interval,random,2\n\
         animation1.option,exclusive,(3)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,5000,0,0\n",
        "animation2.interval,runonce\n\
         animation2.pattern0,overlay,105,1300,0,0\n\
         animation2.pattern1,stop,1\n",
    );
    let (mut st, _probe) = stage(&text, &[0]);
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);
    st.tick(1500);
    assert_eq!(started(&st.rt, Slot::Shell, 1), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(1300)));
}

#[test]
fn an_always_target_restarts_at_the_time_a_call_stopped_an_always_exclusive() {
    let text = stopped_by_a_call(
        "animation6.interval,always\n\
         animation6.option,exclusive,(3)\n\
         animation6.pattern0,overlay,101,0,0,0\n\
         animation6.pattern1,overlay,102,100,0,0\n",
        "animation4.interval,runonce\n\
         animation4.pattern0,overlay,105,700,0,0\n\
         animation4.pattern1,stop,6\n",
    );
    let (mut st, _probe) = stage(&text, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(0)));
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 6), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(700)));
}

/// 6: 3 が相手の、乗っている間ループの排他、3: `always`。
const HOVER: &str = "surface0\n{\n\
     animation3.interval,always\n\
     animation3.pattern0,overlay,105,0,0,0\n\
     animation3.pattern1,overlay,106,100,0,0\n\
     animation6.interval,hover,閉じる\n\
     animation6.option,exclusive,(3)\n\
     animation6.pattern0,overlay,101,0,0,0\n\
     animation6.pattern1,overlay,102,100,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface105\n{\n}\nsurface106\n{\n}\n";

#[test]
fn an_always_target_restarts_when_the_hover_leaves_a_riding_exclusive() {
    let (mut st, _probe) = stage(HOVER, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(0)));
    hover(&mut st, Some("閉じる"), 500);
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(500)));
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);

    hover(&mut st, None, 1300);
    assert_eq!(started(&st.rt, Slot::Shell, 6), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(1300)));
    st.tick(2000);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(1300)));
}

#[test]
fn an_always_target_starts_in_the_tick_that_sees_the_hover_gone() {
    let (mut st, _probe) = stage(HOVER, &[]);
    hover(&mut st, Some("閉じる"), 500);
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);

    st.states.set_hover(&ActorKey::from("0"), None, at_ms(1300));
    st.tick(2000);
    assert_eq!(started(&st.rt, Slot::Shell, 6), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(2000)));
}

#[test]
fn a_riding_hover_loop_never_starts_before_the_hover_began() {
    let (mut st, _probe) = stage(TICK, &[0, 1]);
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    // 1 は 2510 に最後のコマを過ぎ、乗ったのは 2600。
    st.states
        .set_hover(&ActorKey::from("0"), Some("閉じる"), at_ms(2600));
    st.tick(2700);
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(2600)));
}

/// 1: 2・3・4・7・8・10 が相手の `runonce` の排他（0〜1500 ms・300 ms に自身の呼び出しで 8 を始める）、
/// 2: `periodic,1`、3: `runonce`、4: `hover+runonce`、6: 相手でない `runonce`（500 ms に 7 を始める）、
/// 7・8: 呼ばれるだけ、10: 1 の相手の `runonce` の排他。
const TRIGGERS: &str = "surface0\n{\n\
     animation1.interval,runonce\n\
     animation1.option,exclusive,(2,3,4,7,8,10)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,300,0,0\n\
     animation1.pattern2,start,8\n\
     animation1.pattern3,overlay,101,1200,0,0\n\
     animation2.interval,periodic,1\n\
     animation2.pattern0,overlay,201,0,0,0\n\
     animation2.pattern1,overlay,202,100,0,0\n\
     animation3.interval,runonce\n\
     animation3.pattern0,overlay,301,0,0,0\n\
     animation3.pattern1,overlay,302,100,0,0\n\
     animation4.interval,hover+runonce,閉じる\n\
     animation4.pattern0,overlay,401,0,0,0\n\
     animation4.pattern1,overlay,402,100,0,0\n\
     animation6.interval,runonce\n\
     animation6.pattern0,overlay,601,0,0,0\n\
     animation6.pattern1,overlay,602,500,0,0\n\
     animation6.pattern2,start,7\n\
     animation6.pattern3,overlay,601,2000,0,0\n\
     animation7.interval,never\n\
     animation7.pattern0,overlay,701,0,0,0\n\
     animation7.pattern1,overlay,702,100,0,0\n\
     animation8.interval,never\n\
     animation8.pattern0,overlay,801,0,0,0\n\
     animation8.pattern1,overlay,802,100,0,0\n\
     animation10.interval,runonce\n\
     animation10.option,exclusive\n\
     animation10.pattern0,overlay,111,0,0,0\n\
     animation10.pattern1,overlay,112,100,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface111\n{\n}\nsurface112\n{\n}\n\
     surface201\n{\n}\nsurface202\n{\n}\nsurface301\n{\n}\nsurface302\n{\n}\n\
     surface401\n{\n}\nsurface402\n{\n}\nsurface601\n{\n}\nsurface602\n{\n}\n\
     surface701\n{\n}\nsurface702\n{\n}\nsurface801\n{\n}\nsurface802\n{\n}\n";

/// `id` の再生が始まった記録（引き金・呼び出し・抽選）の時刻の列。
fn begun(logs: &[String], id: u32) -> Vec<String> {
    let who = format!("animation_id={id}");
    logs.iter()
        .filter(|l| {
            (l.contains("を鳴らした")
                || l.contains("呼び出しで再生を始めた")
                || l.contains("抽選発火"))
                && l.split([' ', ',']).any(|t| t == who)
        })
        .map(|l| {
            l.split(' ')
                .find_map(|t| t.strip_prefix("started_at=").or(t.strip_prefix("at=")))
                .unwrap_or("?")
                .to_owned()
        })
        .collect()
}

#[test]
fn no_trigger_or_call_starts_a_target_while_the_exclusive_plays() {
    let logs = capture_logs(|| {
        let (mut st, _probe) = stage(TRIGGERS, &[]);
        assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(0)));
        assert_eq!(
            started(&st.rt, Slot::Shell, 6),
            Some(at_ms(0)),
            "相手でない"
        );
        st.tick(400);
        st.tick(600);
        hover(&mut st, Some("閉じる"), 700);
        st.tick(1100);
        assert_eq!(started(&st.rt, Slot::Shell, 2), None);
        st.tick(1600);
        assert_eq!(started(&st.rt, Slot::Shell, 1), None, "1500 に終わった");
        assert_eq!(
            started(&st.rt, Slot::Shell, 2),
            None,
            "止めていた時機をためない"
        );
        st.tick(2050);
        assert_eq!(
            started(&st.rt, Slot::Shell, 2),
            Some(at_ms(2000)),
            "次の時機から"
        );
        st.tick(3000);
    });
    for id in [3, 4, 7, 8, 10] {
        assert_eq!(begun(&logs, id), Vec::<String>::new(), "{id}");
    }
    assert_eq!(begun(&logs, 2).len(), 2, "{:?}", begun(&logs, 2));
    assert!(
        count(&logs, "排他のアニメーションの再生中ゆえ始めない") >= 6,
        "{logs:#?}"
    );
}

/// 1: 2 が相手の `periodic,1` の排他、2: 1050 ms に 3 を始める長い `runonce`、3: 呼ばれるだけ（相手でない）。
const MID_TICK: &str = "surface0\n{\n\
     animation1.interval,periodic,1\n\
     animation1.option,exclusive,(2)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,300,0,0\n\
     animation2.interval,runonce\n\
     animation2.pattern0,overlay,201,0,0,0\n\
     animation2.pattern1,overlay,202,1050,0,0\n\
     animation2.pattern2,start,3\n\
     animation2.pattern3,overlay,201,5000,0,0\n\
     animation3.interval,never\n\
     animation3.pattern0,overlay,301,0,0,0\n\
     animation3.pattern1,overlay,302,5000,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface201\n{\n}\nsurface202\n{\n}\n\
     surface301\n{\n}\nsurface302\n{\n}\n";

#[test]
fn a_triggered_exclusive_stops_its_target_before_the_target_calls_later_in_the_tick() {
    let (mut st, _probe) = stage(MID_TICK, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 2), Some(at_ms(0)));
    let logs = capture_logs(|| {
        st.tick(1100);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 2), None);
    assert_eq!(cell(&st.states, Slot::Shell, 2), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), None, "{logs:#?}");
    assert!(
        logs.iter()
            .any(|l| l.contains("相手を止めた") && l.contains("stopped=2")),
        "{logs:#?}"
    );
}

/// 5: 2 が相手の呼ばれるだけの排他、2: 550 ms に 3 を始める長い `runonce`、3: 呼ばれるだけ（相手でない）、
/// 6: 500 ms に 5 を始める `runonce`。
const CALLED: &str = "surface0\n{\n\
     animation2.interval,runonce\n\
     animation2.pattern0,overlay,201,0,0,0\n\
     animation2.pattern1,overlay,202,550,0,0\n\
     animation2.pattern2,start,3\n\
     animation2.pattern3,overlay,201,5000,0,0\n\
     animation3.interval,never\n\
     animation3.pattern0,overlay,301,0,0,0\n\
     animation3.pattern1,overlay,302,5000,0,0\n\
     animation5.interval,never\n\
     animation5.option,exclusive,(2)\n\
     animation5.pattern0,overlay,101,0,0,0\n\
     animation5.pattern1,overlay,102,300,0,0\n\
     animation6.interval,runonce\n\
     animation6.pattern0,overlay,601,500,0,0\n\
     animation6.pattern1,start,5\n\
     animation6.pattern2,overlay,601,5000,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface201\n{\n}\nsurface202\n{\n}\n\
     surface301\n{\n}\nsurface302\n{\n}\nsurface601\n{\n}\n";

#[test]
fn a_called_exclusive_stops_its_playing_target_at_the_call() {
    let (mut st, _probe) = stage(CALLED, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 2), Some(at_ms(0)));
    st.tick(600);
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(500)));
    assert_eq!(started(&st.rt, Slot::Shell, 2), None);
    assert_eq!(cell(&st.states, Slot::Shell, 2), None);
    assert_eq!(
        started(&st.rt, Slot::Shell, 3),
        None,
        "相手の呼び出しは当たらない"
    );
}

/// 0: `talk,3` の口、1: 0 が相手の、面に入って 1000 ms 再生する `runonce` の排他。
const TALK: &str = "surface0\n{\n\
     animation0.interval,talk,3\n\
     animation0.pattern0,overlay,601,0,0,0\n\
     animation0.pattern1,overlay,602,40,0,0\n\
     animation0.pattern2,overlay,-1,40,0,0\n\
     animation1.interval,runonce\n\
     animation1.option,exclusive,(0)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,1000,0,0\n\
     }\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface601\n{\n}\nsurface602\n{\n}\n";

#[test]
fn talk_is_held_while_the_exclusive_plays_and_resumes_from_the_next_glyphs() {
    use crate::test_support::{clear_all, text};
    use dola::time::testing::ms;
    let mut st = Stage::shell(TALK);
    st.tick(1000);
    st.show(0, 1000);
    let logs = capture_logs(|| {
        st.hear(1000, clear_all());
        st.hear(1000, text(ms(0), "0", "あいうえおかきくけ"));
        st.tick(1500);
        st.tick(2100);
    });
    assert_eq!(begun(&logs, 0), Vec::<String>::new(), "{logs:#?}");
    let logs = capture_logs(|| {
        st.hear(2500, clear_all());
        st.hear(2500, text(ms(0), "0", "あいうえおかきくけ"));
        st.tick(3000);
    });
    let after = begun(&logs, 0);
    assert_eq!(after, ["2.6000000", "2.7500000", "2.9000000"], "{logs:#?}");
}

/// 空の面 `ids` の定義（overlay の絵の番号）。
fn faces(ids: &[u32]) -> String {
    ids.iter()
        .map(|id| format!("surface{id}\n{{\n}}\n"))
        .collect()
}

/// 面 0 の animation の行 `lines` と、それが描く面 `ids` の表。
fn surface(lines: &str, ids: &[u32]) -> String {
    format!("surface0\n{{\n{lines}}}\n{}", faces(ids))
}

#[test]
fn a_lottery_target_drawn_in_the_same_tick_leaves_no_start_record() {
    let text = surface(
        "animation1.interval,random,2\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,100,0,0\n\
         animation5.interval,random,2\n\
         animation5.option,exclusive,(1)\n\
         animation5.pattern0,overlay,501,0,0,0\n\
         animation5.pattern1,overlay,502,1000,0,0\n",
        &[101, 102, 501, 502],
    );
    let (mut st, probe) = stage(&text, &[0, 0]);
    let logs = capture_logs(|| {
        st.tick(1000);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 1), None);
    assert_eq!(draws(&probe), 1, "相手は乱数を引かない");
    assert_eq!(begun(&logs, 1), Vec::<String>::new(), "{logs:#?}");
}

/// 2: 頭のコマで 7 を呼ぶ `periodic,1`（1000 ms ちょうどに時機）、5: 2 が相手の抽選の排他、7: 呼ばれるだけ。
const PERIODIC_AND_LOTTERY: &str = "animation2.interval,periodic,1\n\
     animation2.pattern0,start,7\n\
     animation2.pattern1,overlay,201,100,0,0\n\
     animation5.interval,random,2\n\
     animation5.option,exclusive,(2)\n\
     animation5.pattern0,overlay,501,0,0,0\n\
     animation5.pattern1,overlay,502,1000,0,0\n\
     animation7.interval,never\n\
     animation7.pattern0,overlay,701,0,0,0\n\
     animation7.pattern1,overlay,702,1000,0,0\n";

#[test]
fn a_lottery_exclusive_beats_a_trigger_due_at_the_tick_time() {
    let text = surface(PERIODIC_AND_LOTTERY, &[201, 501, 502, 701, 702]);
    let (mut st, _probe) = stage(&text, &[0]);
    let logs = capture_logs(|| {
        st.tick(1000);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(1000)));
    for id in [2, 7] {
        assert_eq!(started(&st.rt, Slot::Shell, id), None, "{id}");
        assert_eq!(begun(&logs, id), Vec::<String>::new(), "{id}: {logs:#?}");
    }
}

#[test]
fn mutually_exclusive_starts_at_one_time_keep_only_the_smaller_id() {
    let text = surface(
        "animation1.interval,random,2\n\
         animation1.option,exclusive,(5)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,500,0,0\n\
         animation5.interval,periodic,1\n\
         animation5.option,exclusive,(1)\n\
         animation5.pattern0,overlay,501,0,0,0\n\
         animation5.pattern1,overlay,502,500,0,0\n",
        &[101, 102, 501, 502],
    );
    let (mut st, _probe) = stage(&text, &[0]);
    let logs = capture_logs(|| {
        st.tick(1000);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 5), None);
    assert_eq!(begun(&logs, 5), Vec::<String>::new(), "{logs:#?}");
}

#[test]
fn entering_a_surface_starts_the_always_exclusive_before_its_runonce_target() {
    let text = surface(
        "animation3.interval,runonce\n\
         animation3.pattern0,start,7\n\
         animation3.pattern1,overlay,301,100,0,0\n\
         animation6.interval,always\n\
         animation6.option,exclusive,(3)\n\
         animation6.pattern0,overlay,601,0,0,0\n\
         animation6.pattern1,overlay,602,100,0,0\n\
         animation7.interval,never\n\
         animation7.pattern0,overlay,701,0,0,0\n\
         animation7.pattern1,overlay,702,1000,0,0\n",
        &[301, 601, 602, 701, 702],
    );
    let mut st = Stage::shell(&text);
    let logs = capture_logs(|| {
        st.show(0, 0);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(0)));
    for id in [3, 7] {
        assert_eq!(started(&st.rt, Slot::Shell, id), None, "{id}");
        assert_eq!(begun(&logs, id), Vec::<String>::new(), "{id}: {logs:#?}");
    }
}

#[test]
fn a_refresh_that_starts_an_exclusive_clears_its_target_before_drawing() {
    let (mut st, _probe) = stage(HOVER, &[]);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(0)));
    hover(&mut st, Some("閉じる"), 500);
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(500)));
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);
    assert_eq!(top_cell(&st, 3), Cell::Blank);
}

#[test]
fn an_always_target_starts_in_the_tick_a_head_frame_stops_its_exclusive() {
    let text = surface(
        "animation1.interval,always\n\
         animation1.option,exclusive,(3)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,100,0,0\n\
         animation2.interval,random,2\n\
         animation2.pattern0,stop,1\n\
         animation2.pattern1,overlay,201,100,0,0\n\
         animation3.interval,always\n\
         animation3.pattern0,overlay,301,0,0,0\n\
         animation3.pattern1,overlay,302,100,0,0\n",
        &[101, 102, 201, 301, 302],
    );
    let (mut st, _probe) = stage(&text, &[0]);
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(0)));
    assert_eq!(started(&st.rt, Slot::Shell, 3), None);
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 2), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 1), None);
    assert_eq!(started(&st.rt, Slot::Shell, 3), Some(at_ms(1000)));
}
