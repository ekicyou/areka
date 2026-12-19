//! 一番上の面の hover の animation が、乗っている名前の門で始まり・止まる檻。
//!
//! 乗り降りは受け口と同じ並び（進める → 名前を当てる → 作り直す）で踏み、保っている絵と再生の開始の時刻を見る。

use dola::time::testing::at_ms;

use super::bind_tests::bare_stage;
use super::bind_top_tests::STOPPED;
use super::talk_tests::Stage;
use super::test_support::{cell, started};
use super::*;
use crate::test_support::{capture_logs, count, scope};

/// 101 を 500ms、102 を 500ms 出して戻るループの形。
pub(super) const LOOP: &str = "animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,101,0\n\
     animation3.pattern1,overlay,102,500\nanimation3.pattern2,overlay,101,500\n";

pub(super) fn face(lines: &str) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\n{lines}}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n\
             surface103\n{{\n}}\n"
        ),
        &[],
    )
}

/// 名前 `region` に乗る（`None` は離れる）。出す指令を返す。
pub(super) fn hover(st: &mut Stage, region: Option<&str>, at: i64) -> Option<DisplayCommand> {
    let caught = st
        .rt
        .catch_up(&scope(), Slot::Shell, at_ms(at), &mut st.states);
    st.states.set_hover(&scope(), region, at_ms(at));
    (st.rt
        .refresh(&scope(), Slot::Shell, at_ms(at), &mut st.states))
    .or(caught)
}

/// 番号 3 の（再生の開始の時刻, 欄のコマ）。
pub(super) fn three(st: &Stage) -> (Option<TimePoint>, Option<u32>) {
    (
        started(&st.rt, Slot::Shell, 3),
        cell(&st.states, Slot::Shell, 3),
    )
}

fn shown_three(cmd: Option<DisplayCommand>) -> Option<u32> {
    match cmd.expect("Show が出る") {
        DisplayCommand::Show { pattern, .. } => pattern.get(3).map(|f| f.surface_id),
        other => panic!("Show を期待: {other:?}"),
    }
}

/// 乗っていない間と違う名前の間は 1 枚も出ず、完全に同じ名前に乗った時刻から繰り返し、離れると途中の
/// コマでも同じ回で消えて戻らない（止めた記録は出さない）。
#[test]
fn a_loop_hover_runs_only_while_the_name_matches() {
    let mut st = face(LOOP);
    st.show(0, 0);
    for t in [0, 600, 1100] {
        assert_eq!(st.tick(t), [], "{t}");
        assert_eq!(three(&st), (None, None), "{t}");
    }
    for (other, t) in [("閉じ", 1200), ("閉じる ", 1300), ("頭", 1400)] {
        hover(&mut st, Some(other), t);
        st.tick(t + 50);
        assert_eq!(three(&st), (None, None), "{other}");
    }

    hover(&mut st, Some("閉じる"), 1800);
    assert_eq!(three(&st), (Some(at_ms(1800)), Some(101)));
    for (t, frame) in [
        (2200, Some(101)),
        (2400, Some(102)),
        (2900, Some(101)),
        (3400, Some(102)),
    ] {
        st.tick(t);
        assert_eq!(three(&st), (Some(at_ms(1800)), frame), "{t}");
    }

    let logs = capture_logs(|| assert_eq!(shown_three(hover(&mut st, None, 3500)), None));
    assert_eq!(count(&logs, STOPPED), 0, "{logs:#?}");
    assert_eq!(three(&st), (None, None));
    for t in [4400, 5000] {
        assert_eq!(st.tick(t), [], "{t}");
        assert_eq!(three(&st), (None, None), "{t}");
    }
}

/// 待ち 0 の 1 枚絵のループの形は、乗っている間ずっと同じ絵を出し続け、離れると消える。
#[test]
fn a_single_frame_loop_hover_stays_while_hovered() {
    let mut st = face("animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,102,0\n");
    st.show(0, 0);
    st.tick(100);
    assert_eq!(three(&st), (None, None));
    hover(&mut st, Some("閉じる"), 200);
    for t in [300, 5000, 60_000] {
        st.tick(t);
        assert_eq!(three(&st).1, Some(102), "{t}");
    }
    assert_eq!(shown_three(hover(&mut st, None, 60_100)), None);
    st.tick(61_000);
    assert_eq!(three(&st), (None, None));
}

/// 1 回の形は途中で離れても最後まで進み、最後の絵が単独の `runonce` と同じに残る。乗っていなければ始まらない。
#[test]
fn a_once_hover_runs_to_the_end_like_a_lone_runonce() {
    let once = |interval: &str| {
        format!(
            "animation3.interval,{interval}\nanimation3.pattern0,overlay,101,0\n\
             animation3.pattern1,overlay,102,500\nanimation3.pattern2,overlay,103,500\n"
        )
    };
    let mut lone = face(&once("runonce"));
    lone.show(0, 0);
    let mut hovered = face(&once("hover+runonce,閉じる"));
    hovered.states.set_hover(&scope(), Some("閉じる"), at_ms(0));
    hovered.show(0, 0);
    let mut away = face(&once("hover+runonce,閉じる"));
    away.show(0, 0);

    hover(&mut hovered, None, 200);
    for t in [300, 600, 1100, 2000, 9000] {
        lone.tick(t);
        hovered.tick(t);
        away.tick(t);
        assert_eq!(three(&hovered).1, three(&lone).1, "{t}");
        assert_eq!(three(&away), (None, None), "{t}");
    }
    assert_eq!(three(&hovered).1, Some(103));
}

/// pattern定義から呼ばれても、ループの形は乗っていなければ同じ刻みのうちに止まり、乗っていれば動く。
#[test]
fn a_called_loop_hover_stops_unless_hovered() {
    let lines = format!("animation0.interval,runonce\nanimation0.pattern0,start,3\n{LOOP}");
    let mut away = face(&lines);
    away.show(0, 0);
    let mut hovered = face(&lines);
    hovered.states.set_hover(&scope(), Some("閉じる"), at_ms(0));
    hovered.show(0, 0);
    for t in [100, 600, 1100, 1600] {
        away.tick(t);
        hovered.tick(t);
        assert_eq!(three(&away), (None, None), "{t}");
    }
    assert_eq!(three(&hovered).1, Some(102));
}
