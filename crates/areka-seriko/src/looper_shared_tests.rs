//! `\s` の切り替えをまたいで `shared-index` の再生を同じ pattern 番号のコマから続ける檻（時刻は注入）。
//!
//! 引き継がない場面は、同じ表から `shared-index` の行を外した表で同じ時刻を踏んだ答えと比べる。

use std::collections::BTreeSet;

use dola::TimePoint;
use dola::time::testing::at_ms;

use crate::looper::hover_gate_tests::hover;
use crate::looper::talk_tests::Stage;
use crate::looper::test_support::{cell, started};
use crate::looper::tests::part_clock;
use crate::resolve::SurfaceTarget;
use crate::state::Slot;
use crate::stop_log::StopCause;
use crate::test_support::{capture_logs, scope};

const SHARED: &str = "animation5.option,shared-index\n";

/// animation5 の行: interval と `(pattern 番号, 絵, 待ち)` のコマ（`shared` なら `shared-index` を付ける）。
fn anim(interval: &str, shared: bool, frames: &[(u32, u32, u32)]) -> String {
    let mut s = format!("animation5.interval,{interval}\n");
    if shared {
        s.push_str(SHARED);
    }
    for (p, picture, wait) in frames {
        s.push_str(&format!(
            "animation5.pattern{p},overlay,{picture},{wait},0,0\n"
        ));
    }
    s
}

/// 面 0 と面 1 の表（絵は 101〜103・111〜113）。
fn shell(face0: &str, face1: &str) -> String {
    let pictures: String = [101, 102, 103, 111, 112, 113]
        .iter()
        .map(|id| format!("surface{id}\n{{\n}}\n"))
        .collect();
    format!("surface0\n{{\n{face0}}}\nsurface1\n{{\n{face1}}}\n{pictures}")
}

type Seen = Vec<(Option<TimePoint>, Option<u32>)>;

/// 面 0 を 0 ms に出し、`before` の刻みの後 `switch_ms` に面 1 へ切り替え、切り替えの直後と `after` の刻みごとに
/// animation5 の（開始の時刻, 欄の絵）を見る。`prepare` は面 0 を出す前に舞台へ当てる。
fn run(
    text: &str,
    prepare: impl FnOnce(&mut Stage),
    before: &[i64],
    switch_ms: i64,
    after: &[i64],
) -> (Seen, Vec<String>) {
    let mut st = Stage::shell(text);
    let mut seen = Vec::new();
    let logs = capture_logs(|| {
        prepare(&mut st);
        st.show(0, 0);
        for &t in before {
            st.tick(t);
        }
        st.show(1, switch_ms);
        let look = |st: &Stage| {
            (
                started(&st.rt, Slot::Shell, 5),
                cell(&st.states, Slot::Shell, 5),
            )
        };
        seen.push(look(&st));
        for &t in after {
            st.tick(t);
            seen.push(look(&st));
        }
    });
    (seen, logs)
}

fn carried(logs: &[String]) -> Vec<&String> {
    logs.iter()
        .filter(|l| l.contains("shared-index で前の面の続きから再生"))
        .collect()
}

/// `text` と、`shared-index` の行を外した表で、同じ時刻を踏んだ答えが同じこと（引き継がない）。
fn same_as_without_shared(
    text: &str,
    prepare: fn(&mut Stage),
    before: &[i64],
    switch_ms: i64,
    after: &[i64],
) {
    let (seen, logs) = run(text, prepare, before, switch_ms, after);
    let (plain, _) = run(&text.replace(SHARED, ""), prepare, before, switch_ms, after);
    assert_eq!(seen, plain, "{logs:#?}");
    assert!(carried(&logs).is_empty(), "{logs:#?}");
}

/// 面 0: 101 を 100 ms・102 を 300 ms・103 を 600 ms に出す `always`（pattern 0〜2）。
fn face0_always(shared: bool) -> String {
    anim(
        "always",
        shared,
        &[(0, 101, 100), (1, 102, 200), (2, 103, 300)],
    )
}

/// 面 1: 待ち 50・70・80 の `always`（pattern 0〜2）。
fn face1_always(shared: bool) -> String {
    anim(
        "always",
        shared,
        &[(0, 111, 50), (1, 112, 70), (2, 113, 80)],
    )
}

#[test]
fn a_shared_play_continues_from_the_same_pattern_and_waits_from_the_switch() {
    let text = shell(&face0_always(true), &face1_always(true));
    let (seen, logs) = run(&text, |_| {}, &[350], 400, &[479, 480]);
    assert_eq!(
        seen,
        [
            (Some(at_ms(280)), Some(112)),
            (Some(at_ms(280)), Some(112)),
            (Some(at_ms(280)), Some(113)),
        ],
        "{logs:#?}"
    );
    let lines = carried(&logs);
    assert_eq!(lines.len(), 1, "{logs:#?}");
    assert!(
        lines[0].contains("animation_id=5") && lines[0].contains("pattern=1"),
        "{lines:#?}"
    );
}

#[test]
fn the_pattern_number_picks_the_frame_not_the_position() {
    let face1 = anim("always", true, &[(1, 111, 50), (2, 112, 70), (3, 113, 80)]);
    let text = shell(&face0_always(true), &face1);
    let (seen, logs) = run(&text, |_| {}, &[620], 650, &[729, 730]);
    assert_eq!(
        seen,
        [
            (Some(at_ms(530)), Some(112)),
            (Some(at_ms(530)), Some(112)),
            (Some(at_ms(530)), Some(113)),
        ],
        "{logs:#?}"
    );
    assert!(carried(&logs)[0].contains("pattern=2"), "{logs:#?}");
}

#[test]
fn a_play_before_its_first_frame_continues_from_the_first_frame_at_the_switch() {
    let face1 = anim("sometimes", true, &[(0, 111, 50), (1, 112, 70)]);
    let text = shell(&face0_always(true), &face1);
    let (seen, logs) = run(&text, |_| {}, &[], 60, &[109, 110, 180]);
    assert_eq!(
        seen,
        [
            (Some(at_ms(60)), None),
            (Some(at_ms(60)), None),
            (Some(at_ms(60)), Some(111)),
            (None, Some(112)),
        ],
        "{logs:#?}"
    );
    assert_eq!(carried(&logs).len(), 1, "{logs:#?}");
}

#[test]
fn only_the_left_face_having_shared_index_starts_over() {
    let text = shell(&face0_always(true), &face1_always(false));
    same_as_without_shared(&text, |_| {}, &[350], 400, &[449, 450, 520]);
}

#[test]
fn only_the_entered_face_having_shared_index_starts_over() {
    let text = shell(&face0_always(false), &face1_always(true));
    same_as_without_shared(&text, |_| {}, &[350], 400, &[449, 450, 520]);
}

#[test]
fn a_missing_pattern_number_starts_over() {
    let face1 = anim("always", true, &[(0, 111, 50), (2, 113, 80)]);
    let text = shell(&face0_always(true), &face1);
    same_as_without_shared(&text, |_| {}, &[350], 400, &[449, 450, 530]);
}

#[test]
fn a_finished_play_on_the_left_face_is_not_carried() {
    let face0 = anim("runonce", true, &[(0, 101, 100), (1, 102, 200)]);
    let text = shell(&face0, &face1_always(true));
    same_as_without_shared(&text, |_| {}, &[350], 400, &[449, 450, 520]);
}

#[test]
fn a_closed_gate_on_the_entered_face_is_not_carried() {
    let face1 = anim("hover,閉じる", true, &[(0, 111, 50), (1, 112, 70)]);
    let text = shell(&face0_always(true), &face1);
    same_as_without_shared(&text, |_| {}, &[350], 400, &[449, 450, 520]);
}

#[test]
fn an_open_gate_on_the_entered_face_is_carried() {
    let face1 = anim(
        "hover,閉じる",
        true,
        &[(0, 111, 50), (1, 112, 70), (2, 113, 80)],
    );
    let text = shell(&face0_always(true), &face1);
    let (seen, logs) = run(
        &text,
        |st| {
            hover(st, Some("閉じる"), 0);
        },
        &[350],
        400,
        &[480],
    );
    assert_eq!(
        seen,
        [(Some(at_ms(280)), Some(112)), (Some(at_ms(280)), Some(113))],
        "{logs:#?}"
    );
}

/// animation1 の `always`（`option` があればその行を付ける）。
fn anim1(option: Option<&str>) -> String {
    let option = option.map_or(String::new(), |o| format!("animation1.option,{o}\n"));
    format!(
        "animation1.interval,always\n{option}\
         animation1.pattern0,overlay,101,100,0,0\n\
         animation1.pattern1,overlay,102,200,0,0\n"
    )
}

#[test]
fn a_carry_closed_by_an_exclusive_placed_before_it_is_not_carried() {
    let text = shell(
        &(anim1(Some("shared-index")) + &face0_always(true)),
        &(anim1(Some("exclusive+shared-index,(5)")) + &face1_always(true)),
    );
    let plain = shell(
        &(anim1(None) + &face0_always(false)),
        &(anim1(Some("exclusive,(5)")) + &face1_always(false)),
    );
    let after = [449, 450, 520];
    let (seen, logs) = run(&text, |_| {}, &[350], 400, &after);
    let (expected, _) = run(&plain, |_| {}, &[350], 400, &after);
    assert_eq!(seen, expected, "{logs:#?}");
    let lines = carried(&logs);
    assert!(
        lines.iter().any(|l| l.contains("animation_id=1")),
        "{logs:#?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains("animation_id=5")),
        "{logs:#?}"
    );
}

#[test]
fn a_placed_play_does_not_redo_the_calls_before_the_carried_frame() {
    let face1 = "animation5.interval,always\n\
                 animation5.option,shared-index\n\
                 animation5.pattern0,start,6\n\
                 animation5.pattern1,overlay,112,70,0,0\n\
                 animation5.pattern2,overlay,113,80,0,0\n\
                 animation6.interval,never\n\
                 animation6.pattern0,overlay,111,500,0,0\n";
    let text = shell(&face0_always(true), face1);
    let mut st = Stage::shell(&text);
    let logs = capture_logs(|| {
        st.show(0, 0);
        st.tick(350);
        st.show(1, 400);
        assert_eq!(started(&st.rt, Slot::Shell, 6), None);
        st.tick(479);
        assert_eq!(started(&st.rt, Slot::Shell, 6), None);
        st.tick(480);
        assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(480)));
    });
    let lines = carried(&logs);
    assert!(
        lines.len() == 1 && lines[0].contains("pattern=1"),
        "{logs:#?}"
    );
}

/// animation5 の排他の終了の記録の原因の列。
fn ends_of_5(logs: &[String]) -> Vec<&str> {
    logs.iter()
        .filter(|l| l.contains("排他のアニメーションが終わった") && l.contains("animation_id=5"))
        .map(|l| {
            l.split([' ', ','])
                .find_map(|t| t.strip_prefix("cause="))
                .unwrap_or("?")
        })
        .collect()
}

/// animation6 の `always`（排他の相手）。
const TARGET6: &str = "animation6.interval,always\n\
                       animation6.pattern0,overlay,103,100,0,0\n\
                       animation6.pattern1,overlay,113,100,0,0\n";

#[test]
fn a_carried_runonce_does_not_start_again_when_the_face_is_shown() {
    let face1 = anim("runonce", true, &[(0, 111, 50), (1, 112, 70), (2, 113, 80)]);
    let text = shell(&face0_always(true), &face1);
    let (seen, logs) = run(&text, |_| {}, &[350], 400, &[479, 480, 1000, 2000]);
    assert_eq!(
        seen,
        [
            (Some(at_ms(280)), Some(112)),
            (Some(at_ms(280)), Some(112)),
            (None, Some(113)),
            (None, Some(113)),
            (None, Some(113)),
        ],
        "{logs:#?}"
    );
    assert_eq!(carried(&logs).len(), 1, "{logs:#?}");
}

#[test]
fn a_carried_exclusive_with_exclusive_on_the_entered_face_keeps_its_target_stopped() {
    let face = |shared| anim("always", shared, &[(0, 101, 100), (1, 102, 200)]);
    let option = "animation5.option,exclusive+shared-index,(6)\n";
    let text = shell(
        &(face(false) + option + TARGET6),
        &(face(false) + option + TARGET6),
    );
    let mut st = Stage::shell(&text);
    let logs = capture_logs(|| {
        st.show(0, 0);
        st.tick(150);
        st.show(1, 200);
        st.tick(250);
        st.tick(1000);
    });
    assert_eq!(
        started(&st.rt, Slot::Shell, 5),
        Some(at_ms(100)),
        "{logs:#?}"
    );
    assert_eq!(started(&st.rt, Slot::Shell, 6), None, "{logs:#?}");
    assert_eq!(carried(&logs).len(), 1, "{logs:#?}");
    assert!(ends_of_5(&logs).is_empty(), "{logs:#?}");
}

#[test]
fn a_carried_exclusive_without_exclusive_on_the_entered_face_ends_at_the_switch() {
    let face = |shared| anim("always", shared, &[(0, 101, 100), (1, 102, 200)]);
    let text = shell(
        &(face(false) + "animation5.option,exclusive+shared-index,(6)\n" + TARGET6),
        &(face(true) + TARGET6),
    );
    let mut st = Stage::shell(&text);
    let logs = capture_logs(|| {
        st.show(0, 0);
        st.tick(150);
        st.show(1, 200);
    });
    assert_eq!(
        started(&st.rt, Slot::Shell, 5),
        Some(at_ms(100)),
        "{logs:#?}"
    );
    assert_eq!(
        started(&st.rt, Slot::Shell, 6),
        Some(at_ms(200)),
        "{logs:#?}"
    );
    assert_eq!(ends_of_5(&logs), ["SurfaceChanged"], "{logs:#?}");
}

#[test]
fn an_exclusive_that_cannot_be_placed_ends_once_at_the_switch() {
    let text = shell(
        &(anim("always", false, &[(0, 101, 100), (1, 102, 200)])
            + "animation5.option,exclusive+shared-index,(6)\n"
            + TARGET6),
        &(anim("always", false, &[(1, 112, 100), (2, 113, 200)])
            + "animation5.option,exclusive+shared-index,(6)\n"
            + TARGET6),
    );
    let mut st = Stage::shell(&text);
    let logs = capture_logs(|| {
        st.show(0, 0);
        st.tick(150);
        st.show(1, 200);
        st.tick(250);
    });
    assert!(carried(&logs).is_empty(), "{logs:#?}");
    assert_eq!(ends_of_5(&logs), ["SurfaceChanged"], "{logs:#?}");
}

#[test]
fn hiding_the_face_before_the_switch_carries_nothing() {
    let hide = |text: &str| {
        let mut st = Stage::shell(text);
        let logs = capture_logs(|| {
            st.show(0, 0);
            st.tick(350);
            st.states.apply(&scope(), SurfaceTarget::Hide);
            st.rt
                .on_surface_changed(&scope(), Slot::Shell, 0, StopCause::Hidden, at_ms(400));
            let _ = st
                .rt
                .refresh(&scope(), Slot::Shell, at_ms(400), &mut st.states);
            st.show(1, 450);
            st.tick(520);
        });
        (
            (
                started(&st.rt, Slot::Shell, 5),
                cell(&st.states, Slot::Shell, 5),
            ),
            logs,
        )
    };
    let text = shell(&face0_always(true), &face1_always(true));
    let (seen, logs) = hide(&text);
    let (plain, _) = hide(&text.replace(SHARED, ""));
    assert_eq!(seen, plain, "{logs:#?}");
    assert!(carried(&logs).is_empty(), "{logs:#?}");
}

/// 面 0 から面 1 へ切り替えて控えを取った直後（作り直しの前）の舞台。
fn captured() -> Stage {
    let mut st = Stage::shell(&shell(&face0_always(true), &face1_always(true)));
    st.show(0, 0);
    st.tick(350);
    st.states.apply(&scope(), SurfaceTarget::Show(1));
    st.rt.on_surface_changed(
        &scope(),
        Slot::Shell,
        0,
        StopCause::SurfaceChanged,
        at_ms(400),
    );
    assert!(st.rt.carry.key.is_some());
    st
}

#[test]
fn stopping_the_slot_kind_empties_the_carry() {
    let mut st = captured();
    st.rt.stop_slot_kind(Slot::Shell, &st.states);
    assert!(st.rt.carry.key.is_none() && st.rt.carry.items.is_empty());
}

#[test]
fn a_vanished_scope_empties_the_carry() {
    let mut st = captured();
    st.rt.retain_scopes(&BTreeSet::new(), &st.states);
    assert!(st.rt.carry.key.is_none() && st.rt.carry.items.is_empty());
}

#[test]
fn a_shell_swap_after_the_capture_carries_nothing() {
    let mut st = captured();
    let logs = capture_logs(|| {
        st.rt.stop_slot_kind(Slot::Shell, &st.states);
        let _ = st
            .rt
            .refresh_replaced(&scope(), Slot::Shell, at_ms(400), &mut st.states);
    });
    assert!(carried(&logs).is_empty(), "{logs:#?}");
    assert_eq!(
        started(&st.rt, Slot::Shell, 5),
        Some(at_ms(400)),
        "{logs:#?}"
    );
}

#[test]
fn the_part_clocks_are_kept_as_they_are() {
    let child = "surface100\n{\n\
                 animation0.interval,always\n\
                 animation0.option,shared-index\n\
                 animation0.pattern0,overlay,101,100,0,0\n\
                 animation0.pattern1,overlay,102,200,0,0\n}\n";
    let element = "element0,overlay,100,0,0\n";
    let text = shell(
        &(element.to_owned() + &face0_always(true)),
        &(element.to_owned() + &face1_always(true)),
    ) + child;
    let clocks = |text: &str| {
        let mut st = Stage::shell(text);
        st.show(0, 0);
        st.tick(350);
        st.show(1, 400);
        let first = part_clock(&st.rt, Slot::Shell, 100, 0);
        st.tick(520);
        (first, part_clock(&st.rt, Slot::Shell, 100, 0))
    };
    let with = clocks(&text);
    assert!(with.0.is_some());
    assert_eq!(
        with,
        clocks(&text.replace("animation0.option,shared-index\n", ""))
    );
}

/// 排他の `shared-index` の再生の控えを取った直後（作り直しの前）に `drop` を 2 回踏んだ間の記録。
fn drop_exclusive_capture(drop: fn(&mut Stage)) -> Vec<String> {
    let face = anim("always", false, &[(0, 101, 100), (1, 102, 200)])
        + "animation5.option,exclusive+shared-index,(6)\n"
        + TARGET6;
    let mut st = Stage::shell(&shell(&face, &face));
    capture_logs(|| {
        st.show(0, 0);
        st.tick(150);
        st.states.apply(&scope(), SurfaceTarget::Show(1));
        st.rt.on_surface_changed(
            &scope(),
            Slot::Shell,
            0,
            StopCause::SurfaceChanged,
            at_ms(200),
        );
        assert!(st.rt.carry.has(5));
        drop(&mut st);
        drop(&mut st);
    })
}

#[test]
fn stopping_the_slot_kind_records_one_surface_changed_end_for_a_captured_exclusive() {
    let logs = drop_exclusive_capture(|st| st.rt.stop_slot_kind(Slot::Shell, &st.states));
    assert_eq!(ends_of_5(&logs), ["SurfaceChanged"], "{logs:#?}");
}

#[test]
fn a_vanished_scope_records_one_surface_changed_end_for_a_captured_exclusive() {
    let logs = drop_exclusive_capture(|st| st.rt.retain_scopes(&BTreeSet::new(), &st.states));
    assert_eq!(ends_of_5(&logs), ["SurfaceChanged"], "{logs:#?}");
}
