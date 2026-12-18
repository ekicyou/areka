//! 入れ子の部品に書いた hover の animation が、窓の乗っている名前に一番上の面と同じに従う檻。
//!
//! 面 0 は部品 100 を置き、部品 100 は部品 101 を置く。番号 3 がループの形、番号 4 が 1 回の形。

use dola::time::testing::at_ms;

use super::bind_tests::bare_stage;
use super::talk_tests::Stage;
use super::*;
use crate::test_support::{part_frames, scope};

const WORDS: &str = "animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,102,0\n\
     animation4.interval,hover+runonce,閉じる\nanimation4.pattern0,overlay,103,0\n\
     animation4.pattern1,overlay,102,500\n";

fn stage() -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\nelement0,overlay,100,0,0\n\
             animation3.interval,hover,閉じる\nanimation3.pattern0,overlay,102,0\n}}\n\
             surface100\n{{\nelement0,overlay,101,0,0\n}}\n\
             surface101\n{{\n{WORDS}}}\nsurface102\n{{\n}}\nsurface103\n{{\n}}\n"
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
