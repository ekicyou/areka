//! 排他の相手の範囲（ID の並び・着せ替え・部品・スコープ）と、刻みの途中の終わりの檻（時刻は注入）。

use areka_emo_compose::{BindSet, Cell};
use dola::time::testing::at_ms;

use super::*;
use crate::looper::talk_tests::Stage;
use crate::looper::test_support::{cell, started};
use crate::looper::tests::{cfg, counting_rng, part_clock};
use crate::parts::PartAnim;
use crate::resolve::SurfaceTarget;
use crate::state::ScopeStates;
use crate::test_support::{capture_logs, scope, table_of};

/// 面 0 の animation の行 `lines`、部品 100 の行 `part`、描く絵 `ids` の表で、着せ替え `binds` を着て面 0 を
/// 0 ms に出し最初の刻みを済ませた舞台（抽選の当たりは `draws` の順・`0` が当たり）。
fn stage(lines: &str, part: &str, ids: &[u32], binds: &[u32], draws: &[u32]) -> Stage {
    let faces: String = ids
        .iter()
        .map(|id| format!("surface{id}\n{{\n}}\n"))
        .collect();
    let text = format!("surface0\n{{\n{lines}}}\nsurface100\n{{\n{part}}}\n{faces}");
    let (rng, _probe) = counting_rng(draws);
    let mut st = Stage::new(cfg(table_of(&text), rng));
    st.states = ScopeStates::new(crate::DefaultBinds::uniform(BindSet::from_ids(
        binds.iter().copied(),
    )));
    st.show(0, 0);
    st.tick(0);
    st
}

fn top_cell<'a>(st: &'a Stage, who: &ActorKey, id: u32) -> Cell<'a> {
    st.states.current_pattern(who, Slot::Shell).cell(None, id)
}

fn started_in(st: &Stage, who: &ActorKey, id: u32) -> Option<TimePoint> {
    st.rt
        .playback
        .get(&(who.clone(), Slot::Shell))
        .and_then(|pb| pb.get(&id))
        .map(|p| p.started_at)
}

#[test]
fn a_listed_exclusive_stops_only_the_listed_animation() {
    let mut st = stage(
        "animation1.interval,random,2\n\
         animation1.option,exclusive,(30)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,1000,0,0\n\
         animation30.interval,always\n\
         animation30.pattern0,overlay,301,0,0,0\n\
         animation30.pattern1,overlay,302,100,0,0\n\
         animation31.interval,always\n\
         animation31.pattern0,overlay,311,0,0,0\n\
         animation31.pattern1,overlay,312,100,0,0\n\
         animation32.interval,runonce\n\
         animation32.pattern0,overlay,321,0,0,0\n\
         animation32.pattern1,overlay,322,5000,0,0\n",
        "",
        &[101, 102, 301, 302, 311, 312, 321, 322],
        &[],
        &[0],
    );
    assert_eq!(started(&st.rt, Slot::Shell, 30), Some(at_ms(0)));
    let logs = capture_logs(|| {
        st.tick(1000);
    });
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 30), None);
    assert_eq!(top_cell(&st, &scope(), 30), Cell::Blank);
    assert_eq!(started(&st.rt, Slot::Shell, 31), Some(at_ms(0)));
    assert_eq!(started(&st.rt, Slot::Shell, 32), Some(at_ms(0)));
    let stops: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("排他のアニメーションが相手を止めた"))
        .collect();
    assert_eq!(stops.len(), 1, "{logs:#?}");
    assert!(stops[0].contains("stopped=30"), "{logs:#?}");

    st.tick(1500);
    assert_ne!(top_cell(&st, &scope(), 31), Cell::Blank);
    assert_eq!(cell(&st.states, Slot::Shell, 32), Some(321));
    st.tick(2100);
    assert_eq!(started(&st.rt, Slot::Shell, 30), Some(at_ms(2000)));
}

#[test]
fn an_exclusive_leaves_bind_always_and_part_animations_playing() {
    let mut st = stage(
        "element0,overlay,100,0,0\n\
         animation1.interval,random,2\n\
         animation1.option,exclusive\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,1000,0,0\n\
         animation5.interval,bind+always\n\
         animation5.pattern0,overlay,501,0,0,0\n\
         animation5.pattern1,overlay,502,100,0,0\n\
         animation6.interval,always\n\
         animation6.pattern0,overlay,601,0,0,0\n\
         animation6.pattern1,overlay,602,100,0,0\n",
        "animation2.interval,always\n\
         animation2.pattern0,overlay,201,0,0,0\n\
         animation2.pattern1,overlay,202,100,0,0\n",
        &[101, 102, 201, 202, 501, 502, 601, 602],
        &[5],
        &[0],
    );
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(0)));
    assert_eq!(started(&st.rt, Slot::Shell, 6), Some(at_ms(0)));
    st.tick(1000);
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(1000)));
    assert_eq!(started(&st.rt, Slot::Shell, 6), None, "相手");
    assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(0)));
    st.tick(1550);
    assert_ne!(top_cell(&st, &scope(), 5), Cell::Blank);
    assert!(
        matches!(
            part_clock(&st.rt, Slot::Shell, 100, 2),
            Some(PartAnim::Playing { started_at, .. }) if started_at == at_ms(0)
        ),
        "{:?}",
        part_clock(&st.rt, Slot::Shell, 100, 2)
    );
}

#[test]
fn an_exclusive_in_one_scope_leaves_the_other_scope_playing() {
    let kero = ActorKey::from("1");
    let (rng, _probe) = counting_rng(&[0, 1]);
    let text = "surface0\n{\n\
         animation1.interval,random,2\n\
         animation1.option,exclusive\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,1000,0,0\n\
         animation6.interval,always\n\
         animation6.pattern0,overlay,601,0,0,0\n\
         animation6.pattern1,overlay,602,100,0,0\n\
         }\n\
         surface101\n{\n}\nsurface102\n{\n}\nsurface601\n{\n}\nsurface602\n{\n}\n";
    let mut st = Stage::new(cfg(table_of(text), rng));
    st.show(0, 0);
    st.states.apply(&kero, SurfaceTarget::Show(0));
    st.rt.refresh(&kero, Slot::Shell, at_ms(0), &mut st.states);
    st.tick(0);
    assert_eq!(started_in(&st, &kero, 6), Some(at_ms(0)));

    st.tick(1000);
    assert_eq!(started_in(&st, &scope(), 1), Some(at_ms(1000)));
    assert_eq!(started_in(&st, &scope(), 6), None);
    assert_eq!(top_cell(&st, &scope(), 6), Cell::Blank);
    assert_eq!(started_in(&st, &kero, 1), None, "\\1 は外れ");
    assert_eq!(started_in(&st, &kero, 6), Some(at_ms(0)));
    assert_eq!(top_cell(&st, &kero, 6), Cell::Rest);
}

#[test]
fn a_periodic_target_starts_at_its_timing_after_the_exclusive_ends_mid_tick() {
    let mut st = stage(
        "animation1.interval,runonce\n\
         animation1.option,exclusive,(2)\n\
         animation1.pattern0,overlay,101,0,0,0\n\
         animation1.pattern1,overlay,102,1990,0,0\n\
         animation2.interval,periodic,1\n\
         animation2.pattern0,overlay,201,0,0,0\n\
         animation2.pattern1,overlay,202,5000,0,0\n",
        "",
        &[101, 102, 201, 202],
        &[],
        &[],
    );
    assert_eq!(started(&st.rt, Slot::Shell, 1), Some(at_ms(0)));
    for t in (33..=1980).step_by(33) {
        st.tick(t);
        assert_eq!(started(&st.rt, Slot::Shell, 2), None, "{t}");
    }
    st.tick(2013);
    assert_eq!(started(&st.rt, Slot::Shell, 1), None);
    assert_eq!(started(&st.rt, Slot::Shell, 2), Some(at_ms(2000)));
}
