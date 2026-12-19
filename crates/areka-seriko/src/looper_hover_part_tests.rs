//! 入れ子の部品に書いた hover の animation が、窓の乗っている名前に一番上の面と同じに従う檻。
//!
//! 面 0 は部品 100 を置き、部品 100 は部品 101 を置く。番号 3 がループの形、番号 4 が 1 回の形。

use dola::time::testing::at_ms;

use super::bind_tests::bare_stage;
use super::talk_tests::Stage;
use super::*;
use crate::test_support::{capture_logs, count, part_frames, scope};

const FIRED: &str = "runonce を鳴らした";

const WORDS: &str = "animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,102,0\n\
     animation4.interval,hover+runonce,閉じる\nanimation4.pattern0,overlay,103,0\n\
     animation4.pattern1,overlay,102,500\n";

fn stage() -> Stage {
    stage_with(WORDS)
}

fn stage_with(words: &str) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\nelement0,overlay,100,0,0\n\
             animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,102,0\n}}\n\
             surface100\n{{\nelement0,overlay,101,0,0\n}}\n\
             surface101\n{{\n{words}}}\nsurface102\n{{\n}}\nsurface103\n{{\n}}\n"
        ),
        &[],
    )
}

fn hover(st: &mut Stage, region: Option<&str>, at: i64) -> Option<DisplayCommand> {
    let caught = st
        .rt
        .catch_up(&scope(), Slot::Shell, at_ms(at), &mut st.states);
    st.states.set_hover(&scope(), region, at_ms(at));
    (st.rt
        .refresh(&scope(), Slot::Shell, at_ms(at), &mut st.states))
    .or(caught)
}

/// 入れ子の部品 101 の番号 `id` のコマ。
fn nested(st: &Stage, id: u32) -> Option<u32> {
    let pattern = st.states.current_pattern(&scope(), Slot::Shell);
    let cells = part_frames(pattern, 101);
    cells.iter().find(|(i, _)| *i == id).map(|(_, sid)| *sid)
}

fn top(st: &Stage) -> Option<u32> {
    let pattern = st.states.current_pattern(&scope(), Slot::Shell);
    pattern.get(3).map(|f| f.surface_id)
}

/// ループの形は、窓が名前に乗っている間だけ入れ子の部品に出て、離れると同じ回で消える。一番上と同じ並びで動く。
#[test]
fn a_nested_loop_hover_follows_the_window_like_the_top() {
    let mut st = stage();
    st.show(0, 0);
    for t in [0, 300] {
        st.tick(t);
        assert_eq!((nested(&st, 3), top(&st)), (None, None), "{t}");
    }
    hover(&mut st, Some("頭"), 400);
    st.tick(500);
    assert_eq!((nested(&st, 3), top(&st)), (None, None));

    hover(&mut st, Some("閉じる"), 600);
    st.tick(700);
    assert_eq!((nested(&st, 3), top(&st)), (Some(102), Some(102)));
    hover(&mut st, None, 800);
    assert_eq!((nested(&st, 3), top(&st)), (None, None));
    st.tick(900);
    assert_eq!((nested(&st, 3), top(&st)), (None, None));
}

/// 1 回の形は乗ると始まり、途中で離れても最後まで進む。乗っていなければ始まらない。
#[test]
fn a_nested_once_hover_runs_to_the_end_after_leaving() {
    let mut st = stage();
    st.show(0, 0);
    st.tick(100);
    assert_eq!(nested(&st, 4), None);
    hover(&mut st, Some("閉じる"), 200);
    st.tick(300);
    assert_eq!(nested(&st, 4), Some(103));
    hover(&mut st, None, 350);
    st.tick(450);
    assert_eq!(nested(&st, 4), Some(103));
    st.tick(900);
    assert_eq!(nested(&st, 4), Some(102));
}

/// 部品が見えてから長く経って乗っても、1 回の形は乗った時刻の最初のコマから始まる。
#[test]
fn a_nested_once_starts_at_the_time_of_hovering() {
    let mut st = stage();
    st.show(0, 0);
    st.tick(100);
    hover(&mut st, Some("閉じる"), 5000);
    assert_eq!(nested(&st, 4), Some(103));
    st.tick(5400);
    assert_eq!(nested(&st, 4), Some(103));
    st.tick(5600);
    assert_eq!(nested(&st, 4), Some(102));
}

/// 1 回の形が終わった後に乗り直すと、乗り直した時刻からもう 1 回。
#[test]
fn entering_again_after_a_nested_once_finished_plays_it_once_more() {
    let mut st = stage();
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 200);
    st.tick(1000);
    assert_eq!(nested(&st, 4), Some(102));
    hover(&mut st, None, 1100);
    let logs = capture_logs(|| {
        hover(&mut st, Some("閉じる"), 2000);
        assert_eq!(nested(&st, 4), Some(103));
        st.tick(2400);
        assert_eq!(nested(&st, 4), Some(103));
        st.tick(2600);
        assert_eq!(nested(&st, 4), Some(102));
    });
    assert_eq!(count(&logs, FIRED), 1, "{logs:#?}");
}

/// 1 回の形の途中で離れて乗り直しても始め直さない。
#[test]
fn entering_again_in_the_middle_of_a_nested_once_does_not_restart() {
    let mut st = stage();
    st.show(0, 0);
    let logs = capture_logs(|| {
        hover(&mut st, Some("閉じる"), 200);
        hover(&mut st, None, 300);
        hover(&mut st, Some("閉じる"), 400);
        assert_eq!(nested(&st, 4), Some(103));
        st.tick(750);
        assert_eq!(nested(&st, 4), Some(102));
    });
    assert_eq!(count(&logs, FIRED), 1, "{logs:#?}");
}

/// 2 コマ以上のループの形は、離れてもう一度乗ると乗り直した時刻の最初のコマから繰り返す。
#[test]
fn entering_again_restarts_a_nested_loop_from_its_first_frame() {
    let mut st = stage_with(
        "animation5.interval,hover,閉じる\nanimation5.pattern0,overlay,102,0\n\
         animation5.pattern1,overlay,103,500\nanimation5.pattern2,overlay,102,500\n",
    );
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 1000);
    st.tick(1600);
    assert_eq!(nested(&st, 5), Some(103));
    hover(&mut st, None, 1700);
    hover(&mut st, Some("閉じる"), 2300);
    assert_eq!(nested(&st, 5), Some(102));
    st.tick(2700);
    assert_eq!(nested(&st, 5), Some(102));
    st.tick(2900);
    assert_eq!(nested(&st, 5), Some(103));
}
