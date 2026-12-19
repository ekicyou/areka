//! 乗っている名前と、着ている組・見た目の組の分け目の決定論テスト。

use dola::TimePoint;

use super::*;
use crate::bind::tests::groups_of;
use crate::bind::{BindResolver, apply_bind_directive, parse_bind_directive};
use crate::resolve::SurfaceTarget;
use crate::test_support::one_frame_pattern;

const SHELL: &str = "charset,UTF-8\r\n\
sakura.bindgroup1500.name,ボタン,閉じる\r\n\
sakura.bindgroup1500.hover,閉じる\r\n\
sakura.bindgroup20.name,目,ノーマル\r\n\
sakura.bindgroup21.name,目,ジト\r\n\
sakura.bindgroup20.default,1\r\n\
sakura.bindgroup21.hover,目\r\n\
sakura.bindoption0.group,目,mustselect\r\n\
sakura.bindgroup30.name,腕,金\r\n\
sakura.bindgroup30.default,1\r\n\
sakura.bindgroup30.hover,腕\r\n\
sakura.bindgroup40.hover,Close\r\n\
kero.bindgroup1500.hover,閉じる\r\n";

const CLOSE: u32 = 1500;
const NORMAL: u32 = 20;
const JITO: u32 = 21;
const ARM: u32 = 30;

fn at(ms: i64) -> TimePoint {
    TimePoint::from_ticks(ms * 10_000)
}

fn ids(binds: &BindSet) -> Vec<u32> {
    binds.ids().to_vec()
}

/// 既定（目のノーマル・腕の金）を着て面 10 を出したスコープ 0 と 1、名前の表。
fn setup() -> (ScopeStates, BindResolver, ActorKey, ActorKey) {
    let groups = groups_of(SHELL);
    let mut states = ScopeStates::new(DefaultBinds::from_groups(&groups));
    let s0 = ActorKey::from("0");
    let s1 = ActorKey::from("1");
    states.apply(&s0, SurfaceTarget::Show(10));
    states.apply(&s1, SurfaceTarget::Show(10));
    (states, BindResolver::from_groups(&groups), s0, s1)
}

#[test]
fn entering_adds_the_bound_group_and_leaving_restores_the_worn_set() {
    let (mut states, _, s0, _) = setup();

    let entered = states.set_hover(&s0, Some("閉じる"), at(100));

    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM, CLOSE]);
    assert_eq!(ids(states.worn_binds(&s0)), [NORMAL, ARM]);
    assert_eq!(states.hover_region(&s0), Some("閉じる"));
    assert_eq!(states.hover_since(&s0), Some(at(100)));
    let BindApplyOutcome::Changed(DisplayCommand::Show {
        surface_id, binds, ..
    }) = entered
    else {
        panic!("乗ったら見た目の組で面を出し直す: {entered:?}");
    };
    assert_eq!(surface_id, 10);
    assert_eq!(ids(&binds), [NORMAL, ARM, CLOSE]);

    let left = states.set_hover(&s0, None, at(200));

    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM]);
    assert_eq!(states.hover_region(&s0), None);
    assert_eq!(states.hover_since(&s0), None);
    let BindApplyOutcome::Changed(DisplayCommand::Show { binds, .. }) = left else {
        panic!("離れたら着ている組で面を出し直す: {left:?}");
    };
    assert_eq!(ids(&binds), [NORMAL, ARM]);
}

#[test]
fn the_same_name_again_keeps_the_entry_time() {
    let (mut states, _, s0, _) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));

    let again = states.set_hover(&s0, Some("閉じる"), at(300));

    assert_eq!(again, BindApplyOutcome::Unchanged);
    assert_eq!(states.hover_since(&s0), Some(at(100)));
}

#[test]
fn names_match_only_exactly() {
    let (mut states, _, s0, _) = setup();

    for near in ["閉じ", "閉じる ", "close", "CLOSE"] {
        assert_eq!(
            states.set_hover(&s0, Some(near), at(100)),
            BindApplyOutcome::Unchanged,
            "{near}"
        );
        assert_eq!(states.hover_region(&s0), Some(near));
        assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM], "{near}");
    }
    states.set_hover(&s0, Some("Close"), at(100));
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM, 40]);
}

#[test]
fn a_worn_group_stays_on_whether_or_not_the_cursor_is_over_it() {
    let (mut states, _, s0, _) = setup();

    assert_eq!(
        states.set_hover(&s0, Some("腕"), at(100)),
        BindApplyOutcome::Unchanged
    );
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM]);
    assert_eq!(
        states.set_hover(&s0, None, at(200)),
        BindApplyOutcome::Unchanged
    );
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM]);
}

#[test]
fn taking_off_a_group_while_hovered_keeps_it_visible_until_leaving() {
    let (mut states, _, s0, _) = setup();
    states.set_hover(&s0, Some("腕"), at(100));

    let off = states.apply_bind(&s0, ARM, false);

    assert_eq!(ids(states.worn_binds(&s0)), [NORMAL]);
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM]);
    let BindApplyOutcome::Changed(DisplayCommand::Show { binds, .. }) = off else {
        panic!("着ている組が替わったら出し直す: {off:?}");
    };
    assert_eq!(ids(&binds), [NORMAL, ARM]);

    states.set_hover(&s0, None, at(200));
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL]);
}

#[test]
fn bind_commands_while_hovered_never_mix_the_hover_group_into_the_worn_set() {
    let (mut states, resolver, s0, _) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));

    assert_eq!(
        states.apply_bind(&s0, CLOSE, false),
        BindApplyOutcome::Unchanged
    );
    states.apply_bind(&s0, ARM, false);
    assert_eq!(ids(states.worn_binds(&s0)), [NORMAL]);
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, CLOSE]);

    states.set_hover(&s0, None, at(200));
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL]);

    // 切り替えの形は着ている組を見る: 乗っていて見えていても、着ていなければ着る。
    states.set_hover(&s0, Some("閉じる"), at(300));
    let toggle = parse_bind_directive(&["ボタン", "閉じる"]);
    let applied = apply_bind_directive(&mut states, &resolver, &s0, &toggle);
    assert!(applied[0].on);
    assert_eq!(ids(states.worn_binds(&s0)), [NORMAL, CLOSE]);
    states.set_hover(&s0, None, at(400));
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, CLOSE]);
}

#[test]
fn the_union_ignores_exclusive_and_mustselect() {
    let (mut states, _, s0, _) = setup();

    states.set_hover(&s0, Some("目"), at(100));

    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, JITO, ARM]);
    assert_eq!(ids(states.worn_binds(&s0)), [NORMAL, ARM]);
}

#[test]
fn the_worn_copy_never_holds_hover_groups() {
    let (mut states, _, s0, _) = setup();
    let copy = states.worn_copy();

    states.set_hover(&s0, Some("閉じる"), at(100));
    assert_eq!(copy.get(&s0), None);

    states.apply_bind(&s0, ARM, false);
    assert_eq!(copy.get(&s0).as_ref().map(ids), Some(vec![NORMAL]));

    states.set_hover(&s0, Some("腕"), at(200));
    assert_eq!(copy.get(&s0).as_ref().map(ids), Some(vec![NORMAL]));
}

#[test]
fn a_hidden_scope_only_updates_state() {
    let (mut states, _, s0, _) = setup();
    states.apply(&s0, SurfaceTarget::Hide);

    assert_eq!(
        states.set_hover(&s0, Some("閉じる"), at(100)),
        BindApplyOutcome::StateOnly
    );
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM, CLOSE]);
}

#[test]
fn changing_surface_keeps_the_hovered_name() {
    let (mut states, _, s0, _) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));

    let shown = states.apply(&s0, SurfaceTarget::Show(11));

    assert_eq!(states.hover_region(&s0), Some("閉じる"));
    let ApplyOutcome::Changed(DisplayCommand::Show { binds, .. }) = shown else {
        panic!("新しい面を出す: {shown:?}");
    };
    assert_eq!(ids(&binds), [NORMAL, ARM, CLOSE]);
}

#[test]
fn leaving_drops_the_held_frame_of_the_group_that_went_away() {
    let (mut states, _, s0, _) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));
    states.commit_pattern(&s0, Slot::Shell, one_frame_pattern(CLOSE, 7));
    assert!(states.current_pattern(&s0, Slot::Shell).holds(None, CLOSE));

    let left = states.set_hover(&s0, None, at(200));

    let BindApplyOutcome::Changed(DisplayCommand::Show { pattern, .. }) = left else {
        panic!("離れたら出し直す: {left:?}");
    };
    assert!(!pattern.holds(None, CLOSE));
    assert!(!states.current_pattern(&s0, Slot::Shell).holds(None, CLOSE));
}

#[test]
fn replacing_the_shell_recomputes_with_the_new_hover_keys() {
    let (mut states, _, s0, _) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));

    states.rebase_shell(DefaultBinds::uniform(BindSet::from_ids([5])));
    assert_eq!(states.hover_region(&s0), Some("閉じる"));
    assert_eq!(ids(states.current_binds(&s0)), [5]);

    states.rebase_shell(DefaultBinds::from_groups(&groups_of(SHELL)));
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM, CLOSE]);
}

#[test]
fn forgetting_a_scope_drops_its_hovered_name() {
    let (mut states, _, s0, s1) = setup();
    states.set_hover(&s0, Some("閉じる"), at(100));
    states.set_hover(&s1, Some("閉じる"), at(100));

    states.retain_scopes(&BTreeSet::from([s1.clone()]));

    assert_eq!(states.hover_region(&s0), None);
    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM]);
    assert_eq!(ids(states.current_binds(&s1)), [CLOSE]);
}

#[test]
fn each_scope_keeps_its_own_hovered_name() {
    let (mut states, _, s0, s1) = setup();

    states.set_hover(&s0, Some("閉じる"), at(100));

    assert_eq!(ids(states.current_binds(&s0)), [NORMAL, ARM, CLOSE]);
    assert_eq!(states.hover_region(&s1), None);
    assert!(states.current_binds(&s1).ids().is_empty());

    states.set_hover(&s1, Some("閉じる"), at(200));
    states.set_hover(&s0, None, at(300));
    assert_eq!(ids(states.current_binds(&s1)), [CLOSE]);
}
