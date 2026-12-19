//! 排他のアニメーションの再生が外れる所ごとの終了の記録の檻（時刻は注入）。

use std::collections::BTreeSet;

use crate::looper::hover_gate_tests::hover;
use crate::looper::talk_tests::Stage;
use crate::state::Slot;
use crate::test_support::capture_logs;

/// 終了の記録の (animation ID, 原因) の列。
fn ends(logs: &[String]) -> Vec<(u32, String)> {
    logs.iter()
        .filter(|l| l.contains("排他のアニメーションが終わった"))
        .map(|l| {
            let field = |name: &str| {
                l.split([' ', ','])
                    .find_map(|t| t.strip_prefix(name))
                    .unwrap_or("?")
                    .to_owned()
            };
            (
                field("animation_id=").parse().unwrap_or(u32::MAX),
                field("cause="),
            )
        })
        .collect()
}

fn end(id: u32, cause: &str) -> Vec<(u32, String)> {
    vec![(id, cause.to_owned())]
}

/// 面 0 の animation の行 `lines`（描く絵は 101〜109）と、何も無い面 1 の表。
fn text(lines: &str) -> String {
    let faces: String = (101..=109)
        .map(|id| format!("surface{id}\n{{\n}}\n"))
        .collect();
    format!("surface0\n{{\n{lines}}}\nsurface1\n{{\n}}\n{faces}")
}

/// 面 0 を 0 ms に出した舞台の、`run` の間の記録。
fn run(lines: &str, f: impl FnOnce(&mut Stage)) -> Vec<String> {
    let mut st = Stage::shell(&text(lines));
    capture_logs(|| {
        st.show(0, 0);
        f(&mut st);
    })
}

/// 1: 300 ms で最後のコマを過ぎる排他、2: 同じ形の排他でない animation。
const FINISHING: &str = "animation1.interval,runonce\n\
     animation1.option,exclusive,(9)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,300,0,0\n\
     animation2.interval,runonce\n\
     animation2.pattern0,overlay,103,0,0,0\n\
     animation2.pattern1,overlay,104,300,0,0\n\
     animation9.interval,never\n\
     animation9.pattern0,overlay,105,100,0,0\n";

#[test]
fn passing_the_last_frame_records_one_finished_end() {
    let logs = run(FINISHING, |st| {
        for t in [100, 400, 500, 2000] {
            st.tick(t);
        }
    });
    assert_eq!(ends(&logs), end(1, "Finished"), "{logs:#?}");
}

#[test]
fn reaching_a_stop_frame_records_one_stopped_end() {
    let logs = run(
        "animation1.interval,runonce\n\
         animation1.option,exclusive\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,-1,200,0,0\n\
         animation1.pattern2,overlay,102,200,0,0\n\
         animation2.interval,always\n\
         animation2.pattern0,overlay,103,0,0,0\n\
         animation2.pattern1,overlay,-1,100,0,0\n",
        |st| {
            for t in [100, 300, 600, 2000] {
                st.tick(t);
            }
        },
    );
    assert_eq!(ends(&logs), end(1, "Stopped"), "{logs:#?}");
}

#[test]
fn a_stop_call_records_one_called_end() {
    let logs = run(
        "animation1.interval,always\n\
         animation1.option,exclusive,(9)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,100,0,0\n\
         animation2.interval,runonce\n\
         animation2.pattern0,overlay,103,0,0,0\n\
         animation2.pattern1,overlay,104,500,0,0\n\
         animation3.interval,runonce\n\
         animation3.pattern0,overlay,105,700,0,0\n\
         animation3.pattern1,stop,1\n\
         animation3.pattern2,stop,2\n\
         animation3.pattern3,stop,1\n\
         animation9.interval,never\n\
         animation9.pattern0,overlay,106,100,0,0\n",
        |st| {
            for t in [500, 1000, 2000] {
                st.tick(t);
            }
        },
    );
    assert_eq!(ends(&logs), end(1, "Called"), "{logs:#?}");
}

#[test]
fn a_closing_hover_gate_records_one_gate_closed_end() {
    let logs = run(
        "animation1.interval,hover,閉じる\n\
         animation1.option,exclusive,(9)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,100,0,0\n\
         animation2.interval,hover,閉じる\n\
         animation2.pattern0,overlay,103,0,0,0\n\
         animation2.pattern1,overlay,104,100,0,0\n\
         animation9.interval,never\n\
         animation9.pattern0,overlay,105,100,0,0\n",
        |st| {
            hover(st, Some("閉じる"), 500);
            st.tick(1000);
            hover(st, None, 1300);
            st.tick(2000);
            st.tick(3000);
        },
    );
    assert_eq!(ends(&logs), end(1, "GateClosed"), "{logs:#?}");
}

/// 1: `always` の排他、2: `always`、3: 長く再生する排他。
const PLAYING: &str = "animation1.interval,always\n\
     animation1.option,exclusive,(9)\n\
     animation1.pattern0,overlay,101,0,0,0\n\
     animation1.pattern1,overlay,102,100,0,0\n\
     animation2.interval,always\n\
     animation2.pattern0,overlay,103,0,0,0\n\
     animation2.pattern1,overlay,104,100,0,0\n\
     animation3.interval,runonce\n\
     animation3.option,exclusive,(9)\n\
     animation3.pattern0,overlay,105,0,0,0\n\
     animation3.pattern1,overlay,106,5000,0,0\n\
     animation9.interval,never\n\
     animation9.pattern0,overlay,107,100,0,0\n";

fn sorted(mut v: Vec<(u32, String)>) -> Vec<(u32, String)> {
    v.sort();
    v
}

#[test]
fn a_surface_switch_records_one_surface_changed_end_per_exclusive() {
    let logs = run(PLAYING, |st| {
        st.tick(500);
        st.show(1, 1000);
        st.tick(1500);
        st.tick(8000);
    });
    assert_eq!(
        sorted(ends(&logs)),
        [(1, "SurfaceChanged".into()), (3, "SurfaceChanged".into())],
        "{logs:#?}"
    );
}

#[test]
fn stopping_the_slot_kind_records_one_replaced_end_per_exclusive() {
    let logs = run(PLAYING, |st| {
        st.tick(500);
        st.rt.stop_slot_kind(Slot::Shell, &st.states);
        st.rt.stop_slot_kind(Slot::Shell, &st.states);
    });
    assert_eq!(
        sorted(ends(&logs)),
        [(1, "Replaced".into()), (3, "Replaced".into())],
        "{logs:#?}"
    );
}

#[test]
fn a_vanished_scope_records_one_replaced_end_per_exclusive() {
    let logs = run(PLAYING, |st| {
        st.tick(500);
        st.rt.retain_scopes(&BTreeSet::new(), &st.states);
        st.rt.retain_scopes(&BTreeSet::new(), &st.states);
    });
    assert_eq!(
        sorted(ends(&logs)),
        [(1, "Replaced".into()), (3, "Replaced".into())],
        "{logs:#?}"
    );
}

#[test]
fn an_evicted_exclusive_records_only_its_eviction() {
    let logs = run(
        "animation1.interval,runonce\n\
         animation1.option,exclusive,(9)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,1000,0,0\n\
         animation2.interval,runonce\n\
         animation2.pattern0,overlay,103,500,0,0\n\
         animation2.pattern1,start,5\n\
         animation5.interval,never\n\
         animation5.option,exclusive,(1)\n\
         animation5.pattern0,overlay,104,0,0,0\n\
         animation5.pattern1,overlay,105,300,0,0\n\
         animation9.interval,never\n\
         animation9.pattern0,overlay,106,100,0,0\n",
        |st| {
            for t in [600, 1500, 3000] {
                st.tick(t);
            }
        },
    );
    assert_eq!(
        ends(&logs),
        [(1, "Evicted".into()), (5, "Finished".into())],
        "{logs:#?}"
    );
}
