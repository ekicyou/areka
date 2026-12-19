//! 排他の門・相手の停止・終了の記録の檻（時刻は注入）。

use areka_emo_compose::{Cell, PatternFrame, PatternState};
use dola::time::testing::at_ms;

use super::*;
use crate::pace::Pace;
use crate::test_support::{capture_logs, table_of};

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

fn key() -> (ActorKey, Slot) {
    (ActorKey::from("0"), Slot::Shell)
}

#[test]
fn gate_holds_while_playing_and_opens_after_last_frame() {
    let table = table_of(GATE);
    let three = anim(&table, 3);
    let p = plays(&[(1, 1000)]);
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(990)), None);
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(1050)), Some(1));
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(1150)), Some(1));
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(1200)), None);
    assert_eq!(holder_at(&p, &table, 0, anim(&table, 2), at_ms(1050)), None);
}

#[test]
fn gate_opens_once_the_stop_frame_is_reached() {
    let table = table_of(GATE);
    let p = plays(&[(5, 0)]);
    let two = anim(&table, 2);
    assert_eq!(holder_at(&p, &table, 0, two, at_ms(150)), Some(5));
    assert_eq!(holder_at(&p, &table, 0, two, at_ms(250)), None);
}

#[test]
fn always_exclusive_holds_from_its_start() {
    let table = table_of(GATE);
    let p = plays(&[(6, 500)]);
    let three = anim(&table, 3);
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(400)), None);
    assert_eq!(holder_at(&p, &table, 0, three, at_ms(60_000)), Some(6));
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
            &table,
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
            &table,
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
            &table,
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
            &table,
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
