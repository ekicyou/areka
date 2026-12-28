//! 今の借り口が、面を替える・隠す・差し替えるのどの道でも、最後に出した面の借り口になるかの檻。

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_emo_compose::{AssetColorSpace, LenderFacts, LenderKey, Lenders, SetId};
use areka_parsers::package::{BindGroupDefaults, ScopeBinds};
use areka_parsers::shell::LenderId;
use dola::cue::ActorKey;

use crate::{DefaultBinds, ScopeStates, ShellSurfaceFallback, SurfaceTarget};

const OWN: LenderId = LenderId(0);
const FIRST: LenderId = LenderId(1);
const SECOND: LenderId = LenderId(2);

/// 相手の名前と、割り当てた番号 → 相手での番号。
pub(crate) type Lent<'a> = (&'a str, &'a [(u32, u32)]);

/// 合成シェル `home` の既定。借り口は `lent` の並びの順に 1 番から付く。
pub(crate) fn composite(home: &str, lent: &[Lent]) -> DefaultBinds {
    let facts = lent
        .iter()
        .map(|&(name, _)| LenderFacts {
            key: LenderKey {
                borrower: (home.into(), 0),
                lender: (name.into(), 0),
            },
            set: SetId(1),
            asset_space: AssetColorSpace::default(),
            animation_sort: None,
            binds: ScopeBinds::default(),
            direct: true,
        })
        .collect();
    let surfaces = (1..)
        .map(LenderId)
        .zip(lent)
        .flat_map(|(lender, (_, numbers))| numbers.iter().map(move |&(at, n)| (at, (lender, n))))
        .collect();
    DefaultBinds::with_lenders(
        &BindGroupDefaults::default(),
        Arc::new(Lenders::new(home.into(), facts, surfaces, BTreeMap::new())),
    )
}

/// 甲の 1 番を 100・乙の 1 番を 200 に割り当てた合成シェル。
fn two() -> DefaultBinds {
    composite("home", &[("甲", &[(100, 1)]), ("乙", &[(200, 1)])])
}

fn scope() -> ActorKey {
    ActorKey::from("0")
}

fn show(states: &mut ScopeStates, id: u32) -> LenderId {
    states.apply(&scope(), SurfaceTarget::Show(id));
    states.current_lender(&scope())
}

fn hide(states: &mut ScopeStates) -> LenderId {
    states.apply(&scope(), SurfaceTarget::Hide);
    states.current_lender(&scope())
}

/// 差し替えて戻り先を当てた後の答え。
fn swap(states: &mut ScopeStates, to: DefaultBinds, known: &[u32], candidate: u32) -> LenderId {
    states.rebase_shell(to);
    states.fall_back_shell_surfaces(&ShellSurfaceFallback {
        renumber: Default::default(),
        surface_ids: known.iter().copied().collect(),
        candidates: [(scope(), vec![candidate])].into(),
    });
    states.current_lender(&scope())
}

#[test]
fn own_shell_answers_before_anything_was_shown() {
    let mut states = ScopeStates::new(two());
    assert_eq!(states.current_lender(&scope()), OWN);
    assert_eq!(hide(&mut states), OWN, "出さずに隠しただけ");
}

#[test]
fn shown_surface_decides_the_lender_of_its_scope_only() {
    let mut states = ScopeStates::new(two());
    assert_eq!(show(&mut states, 100), FIRST);
    assert_eq!(show(&mut states, 200), SECOND);
    assert_eq!(show(&mut states, 0), OWN);
    assert_eq!(show(&mut states, 100), FIRST);
    assert_eq!(states.current_lender(&ActorKey::from("1")), OWN);
}

#[test]
fn hidden_scope_keeps_the_lender_of_the_last_shown_surface() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    assert_eq!(hide(&mut states), FIRST);
    assert_eq!(hide(&mut states), FIRST, "続けて隠しても替わらない");
    assert_eq!(show(&mut states, 200), SECOND);
    assert_eq!(hide(&mut states), SECOND);
    assert_eq!(show(&mut states, 0), OWN);
    assert_eq!(hide(&mut states), OWN, "前に隠したときの面が残らない");
}

#[test]
fn balloon_face_does_not_change_the_lender() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    states.apply_balloon(&scope(), SurfaceTarget::Show(200));
    assert_eq!(states.current_lender(&scope()), FIRST);
    hide(&mut states);
    states.apply_balloon(&scope(), SurfaceTarget::Hide);
    assert_eq!(states.current_lender(&scope()), FIRST);
}

#[test]
fn hidden_surface_follows_the_renumbering() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    hide(&mut states);
    // 甲の 1 番は 200 へ移り、借り口も 2 番になる。前の番号 100 は丙の物になる。
    let moved = || composite("home", &[("丙", &[(100, 1)]), ("甲", &[(200, 1)])]);
    assert_eq!(swap(&mut states, moved(), &[0, 100, 200], 0), SECOND);
    assert_eq!(swap(&mut states, two(), &[0, 100, 200], 0), FIRST, "戻す");
}

#[test]
fn hidden_surface_that_is_gone_returns_to_the_own_shell() {
    let other_lender = || composite("home", &[("丙", &[(100, 1)])]);
    let other_home = || composite("away", &[("甲", &[(100, 1)])]);
    for new in [other_lender, other_home] {
        let mut states = ScopeStates::new(two());
        show(&mut states, 100);
        hide(&mut states);
        assert_eq!(swap(&mut states, new(), &[0, 100], 0), OWN);
        assert_eq!(
            swap(&mut states, two(), &[0, 100], 0),
            OWN,
            "無くなった面は戻らない"
        );
    }
}

#[test]
fn own_surface_whose_number_was_assigned_to_a_lender_stays_own() {
    for old in [DefaultBinds::default(), composite("home", &[])] {
        let mut states = ScopeStates::new(old);
        show(&mut states, 100);
        hide(&mut states);
        assert_eq!(swap(&mut states, two(), &[0, 100, 200], 0), OWN);
    }
}

#[test]
fn fallback_surface_decides_the_lender() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    let new = composite("home", &[("乙", &[(200, 1)])]);
    assert_eq!(swap(&mut states, new, &[0, 200], 200), FIRST);
    assert_eq!(hide(&mut states), FIRST);
}

#[test]
fn scope_hidden_by_the_swap_forgets_every_earlier_surface() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 200);
    hide(&mut states);
    show(&mut states, 100);
    let new = composite("home", &[("甲", &[]), ("乙", &[(200, 1)])]);
    assert_eq!(swap(&mut states, new, &[0, 200], 7), OWN);
    assert_eq!(states.surface_of(&scope(), crate::Slot::Shell), None);
}

#[test]
fn ordinary_shell_always_answers_the_own_shell() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    assert_eq!(
        swap(&mut states, DefaultBinds::default(), &[0, 100], 0),
        OWN
    );
    assert_eq!(hide(&mut states), OWN);
    assert_eq!(show(&mut states, 200), OWN);
}

#[test]
fn forgotten_scope_starts_over() {
    let mut states = ScopeStates::new(two());
    show(&mut states, 100);
    hide(&mut states);
    states.retain_scopes(&Default::default());
    assert_eq!(states.current_lender(&scope()), OWN);
}
