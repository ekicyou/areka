//! 持ち続ける舞台の答えの見張り。
//!
//! 面・バルーンの面・窓を書き換える口は全部、世代を進める 1 か所を通る。通らない書き換えが入ると、
//! 世代が変わらないまま答えだけが変わり、ここで持ち続けた答えと作り直した答えが食い違う。

use std::collections::{BTreeMap, BTreeSet};

use super::test_support::*;
use super::*;
use crate::test_support::one_frame_pattern as pat;

fn note(scope: &ActorKey, open: bool, face: u32) -> StageNote {
    StageNote::Balloon {
        scope: scope.clone(),
        open,
        face,
        generation: 0,
    }
}

/// 持ち続けた答えを世代で読み直し、毎回作り直した答えと比べる。
fn assert_view_fresh(view: &mut StageView, states: &ScopeStates, step: &str) {
    view.sync(states);
    assert_eq!(view.stage(), states.stage_slots().as_slice(), "{step}");
    assert_eq!(view.shown(), states.shown_slots().as_slice(), "{step}");
}

#[test]
fn every_writer_of_the_stage_moves_the_generation() {
    let mut states = fresh_states();
    let mut view = StageView::default();
    let (s0, s1) = (ActorKey::from("0"), ActorKey::from("1"));
    assert_view_fresh(&mut view, &states, "始まり");

    states.apply(&s0, SurfaceTarget::Show(10));
    assert_view_fresh(&mut view, &states, "シェルの面を出す");
    states.apply(&s1, SurfaceTarget::Show(5));
    assert_view_fresh(&mut view, &states, "別のスコープ");
    states.apply(&s0, SurfaceTarget::Show(11));
    assert_view_fresh(&mut view, &states, "面の切り替え");
    states.apply(&s0, SurfaceTarget::Hide);
    assert_view_fresh(&mut view, &states, "隠す");
    states.apply(&s0, SurfaceTarget::Show(10));
    assert_view_fresh(&mut view, &states, "出し直す");

    states.note_stage(&note(&s1, false, 3));
    assert_view_fresh(&mut view, &states, "閉じた窓の知らせ");
    states.note_stage(&note(&s1, true, 3));
    assert_view_fresh(&mut view, &states, "窓が開いた");
    states.note_stage(&note(&s1, true, 4));
    assert_view_fresh(&mut view, &states, "知らせの面が替わった");
    states.apply_balloon(&s1, SurfaceTarget::Show(4));
    assert_view_fresh(&mut view, &states, "知らせと同じ面の `\\b`");
    states.apply_balloon(&s0, SurfaceTarget::Show(2));
    assert_view_fresh(&mut view, &states, "バルーンの面を出す");
    states.apply_balloon(&s0, SurfaceTarget::Hide);
    assert_view_fresh(&mut view, &states, "バルーンを隠す");

    let fallback = ShellSurfaceFallback {
        renumber: Default::default(),
        surface_ids: BTreeSet::from([20, 21]),
        candidates: BTreeMap::from([(s0.clone(), vec![21])]),
    };
    states.fall_back_shell_surfaces(&fallback);
    assert_view_fresh(&mut view, &states, "シェルの差し替えの戻り先");

    states.retain_scopes(&BTreeSet::from([s0.clone()]));
    assert_view_fresh(&mut view, &states, "スコープを忘れる");
}

#[test]
fn writers_outside_the_stage_keep_the_generation() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    states.apply(&scope, SurfaceTarget::Show(10));
    states.note_stage(&note(&scope, true, 3));
    let before = states.stage_revision();

    states.apply(&scope, SurfaceTarget::Show(10));
    states.commit_pattern(&scope, Slot::Shell, pat(0, 9));
    states.commit_pattern(&scope, Slot::Balloon, pat(0, 8));
    states.apply_bind(&scope, 1100, true);
    states.rebase_balloon();
    states.rebase_shell(DefaultBinds::default());

    assert_eq!(states.stage_revision(), before);
}
