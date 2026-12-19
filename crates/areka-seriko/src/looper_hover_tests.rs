//! 乗るたびの始め直しの檻: 乗った時刻が最初のコマの時刻になり、1 回の形は再生中なら始め直さない。

use dola::time::testing::at_ms;

use super::bind_tests::bare_stage;
use super::hover_gate_tests::{LOOP, face, hover, three};
use super::test_support::{cell, started};
use super::*;
use crate::test_support::{capture_logs, count, scope};

const FIRED: &str = "runonce を鳴らした";

/// 101 → 500ms で 102 → 500ms で 103 を保つ 1 回の形。
const ONCE: &str = "animation3.interval,hover+runonce,閉じる\nanimation3.pattern0,overlay,101,0\n\
     animation3.pattern1,overlay,102,500\nanimation3.pattern2,overlay,103,500\n";

/// 離れてもう一度乗ると、ループの形は乗り直した時刻の最初のコマから繰り返す。
#[test]
fn entering_again_restarts_a_loop_from_its_first_frame() {
    let mut st = face(LOOP);
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 1000);
    st.tick(1600);
    assert_eq!(three(&st), (Some(at_ms(1000)), Some(102)));
    hover(&mut st, None, 1700);
    hover(&mut st, Some("閉じる"), 2000);
    assert_eq!(three(&st), (Some(at_ms(2000)), Some(101)));
    st.tick(2600);
    assert_eq!(three(&st), (Some(at_ms(2000)), Some(102)));
}

/// pattern定義の `stop` で止めたループの形も、離れてもう一度乗ると最初のコマから繰り返す。
#[test]
fn entering_again_restarts_a_loop_stopped_by_a_pattern() {
    let lines = format!(
        "{LOOP}animation6.interval,runonce\nanimation6.pattern0,overlay,103,0\n\
         animation6.pattern1,overlay,103,600\nanimation6.pattern2,stop,3\n"
    );
    let mut st = face(&lines);
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 100);
    st.tick(700);
    assert_eq!(three(&st), (None, None), "止まった");
    hover(&mut st, None, 1000);
    hover(&mut st, Some("閉じる"), 1500);
    assert_eq!(three(&st), (Some(at_ms(1500)), Some(101)));
}

/// 同じ名前のまま動いても始め直さない。
#[test]
fn moving_within_the_same_name_does_not_restart() {
    for lines in [LOOP, ONCE] {
        let mut st = face(lines);
        st.show(0, 0);
        hover(&mut st, Some("閉じる"), 1000);
        st.tick(1200);
        hover(&mut st, Some("閉じる"), 1300);
        assert_eq!(three(&st), (Some(at_ms(1000)), Some(101)), "{lines}");
        st.tick(1600);
        assert_eq!(three(&st).1, Some(102), "{lines}");
    }
}

/// 1 回の形は乗った時刻から始まり、途中で離れて乗り直しても始め直さず最後まで進む。
#[test]
fn entering_again_in_the_middle_of_a_once_does_not_restart() {
    let mut st = face(ONCE);
    st.show(0, 0);
    let logs = capture_logs(|| {
        hover(&mut st, Some("閉じる"), 1000);
        assert_eq!(three(&st), (Some(at_ms(1000)), Some(101)));
        hover(&mut st, None, 1200);
        hover(&mut st, Some("閉じる"), 1300);
        assert_eq!(three(&st), (Some(at_ms(1000)), Some(101)));
        st.tick(1600);
        assert_eq!(three(&st).1, Some(102));
        st.tick(2100);
        assert_eq!(three(&st).1, Some(103));
    });
    assert_eq!(count(&logs, FIRED), 1, "{logs:#?}");
}

/// 1 回の形が終わった後に乗り直すと、乗り直した時刻からもう 1 回。離れている間は最後の絵が残る。
#[test]
fn entering_again_after_a_once_finished_plays_it_once_more() {
    let mut st = face(ONCE);
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 1000);
    st.tick(2500);
    assert_eq!(three(&st).1, Some(103));
    hover(&mut st, None, 2600);
    st.tick(3000);
    assert_eq!(three(&st).1, Some(103));
    let logs = capture_logs(|| {
        hover(&mut st, Some("閉じる"), 3500);
        assert_eq!(three(&st), (Some(at_ms(3500)), Some(101)));
        st.tick(4100);
        assert_eq!(three(&st).1, Some(102));
    });
    assert_eq!(count(&logs, FIRED), 1, "{logs:#?}");
}

/// 面が替わると前の面の絵が消え、持ち越した名前で新しい面の animation が替わった時刻から始まる。
#[test]
fn changing_surface_erases_the_old_frames_and_starts_on_the_new_surface() {
    let mut st = bare_stage(
        &format!(
            "surface0\n{{\n{LOOP}}}\nsurface1\n{{\nanimation4.interval,hover,閉じる\n\
             animation4.pattern0,overlay,103,0\n}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n\
             surface103\n{{\n}}\n"
        ),
        &[],
    );
    st.show(0, 0);
    hover(&mut st, Some("閉じる"), 500);
    st.tick(1100);
    assert_eq!(three(&st), (Some(at_ms(500)), Some(102)));
    st.show(1, 1200);
    assert_eq!(three(&st), (None, None));
    assert_eq!(started(&st.rt, Slot::Shell, 4), Some(at_ms(1200)));
    assert_eq!(cell(&st.states, Slot::Shell, 4), Some(103));
    assert_eq!(st.states.hover_region(&scope()), Some("閉じる"));
}
