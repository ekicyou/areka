//! バルーンの面の頼まれ方の控えと面の選び直しの決定論テスト。

use super::super::{ApplyOutcome, Slot, StageNote};
use super::*;
use crate::output::DisplayCommand;
use crate::resolve::SurfaceTarget;
use crate::test_support::{fresh_states, one_frame_pattern, scope};

type Faces = BTreeMap<ActorKey, BTreeSet<u32>>;

fn faces(ids: &[u32]) -> Faces {
    faces_of(&[("0", ids)])
}

fn faces_of(scopes: &[(&str, &[u32])]) -> Faces {
    scopes
        .iter()
        .map(|(scope, ids)| (ActorKey::from(*scope), ids.iter().copied().collect()))
        .collect()
}

/// スコープ 0 のバルーンに `ids` の面が在ると知っている状態。
fn knowing(ids: &[u32]) -> ScopeStates {
    let mut states = fresh_states();
    states.install_balloon_faces(faces(ids));
    states
}

/// 数の `\b[id]`: 無い面なら断り、在る・まだ知らない面なら適用する。`None` は断った。
fn ask(states: &mut ScopeStates, id: u32) -> Option<ApplyOutcome> {
    if states.refuse_missing_balloon(&scope(), id) {
        return None;
    }
    Some(states.apply_balloon(&scope(), SurfaceTarget::Show(id)))
}

fn hide(states: &mut ScopeStates) -> ApplyOutcome {
    states.apply_balloon(&scope(), SurfaceTarget::Hide)
}

fn note_window(states: &mut ScopeStates, face: u32) {
    states.note_stage(&StageNote::Balloon {
        scope: scope(),
        open: true,
        face,
        generation: 1,
    });
}

/// 控え（頼んだ面, 前の面）。
fn record(states: &ScopeStates) -> Option<(u32, u32)> {
    let ask = states.balloon_asks.get(&scope())?;
    Some((ask.requested, ask.selected))
}

fn face(states: &ScopeStates) -> Option<ScopeState> {
    states.balloon.get(&scope()).cloned()
}

fn shown(id: u32) -> Option<ScopeState> {
    Some(ScopeState::Shown(id))
}

/// 代わりを選んだ分を（スコープ, 頼んだ面, 選んだ面）に開く。
fn opened(fallbacks: Vec<BalloonFaceFallback>) -> Vec<(String, u32, u32)> {
    fallbacks
        .into_iter()
        .map(|BalloonFaceFallback { scope, missing, to }| (scope.to_string(), missing, to))
        .collect()
}

fn fell(missing: u32, to: u32) -> Vec<(String, u32, u32)> {
    vec![("0".to_string(), missing, to)]
}

fn is_show(outcome: &Option<ApplyOutcome>, id: u32) -> bool {
    matches!(
        outcome,
        Some(ApplyOutcome::Changed(DisplayCommand::ShowBalloon { surface_id, .. })) if *surface_id == id
    )
}

// ---- `\b[在る面]` ----

#[test]
fn asking_an_existing_face_records_both_and_shows_it() {
    let mut states = knowing(&[0, 2]);
    let outcome = ask(&mut states, 2);
    assert!(is_show(&outcome, 2), "{outcome:?}");
    assert_eq!(record(&states), Some((2, 2)));
    assert_eq!(face(&states), shown(2));
}

#[test]
fn asking_the_same_face_again_rewrites_the_record_without_a_command() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    assert_eq!(ask(&mut states, 9), None);
    assert_eq!(record(&states), Some((9, 2)));

    assert_eq!(ask(&mut states, 2), Some(ApplyOutcome::Unchanged));
    assert_eq!(record(&states), Some((2, 2)));
}

// ---- `\b[無い面]` ----

#[test]
fn asking_a_missing_face_remembers_only_the_number() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    states.commit_pattern(&scope(), Slot::Balloon, one_frame_pattern(3, 40));
    let revision = states.stage_revision();

    assert_eq!(ask(&mut states, 9), None);
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), shown(2));
    assert_eq!(
        states.current_pattern(&scope(), Slot::Balloon),
        &one_frame_pattern(3, 40)
    );
    assert_eq!(states.stage_revision(), revision);
}

#[test]
fn a_missing_face_as_the_first_ask_starts_from_face_0_and_leaves_the_face_to_the_window_note() {
    let mut states = knowing(&[0, 2]);
    note_window(&mut states, 2);

    assert_eq!(ask(&mut states, 9), None);
    assert_eq!(record(&states), Some((9, 0)));
    assert_eq!(face(&states), None);
    assert_eq!(states.surface_of(&scope(), Slot::Balloon), Some(2));
}

#[test]
fn a_missing_face_after_hiding_does_not_unhide() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    hide(&mut states);

    assert_eq!(ask(&mut states, 9), None);
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), Some(ScopeState::Hidden));

    assert_eq!(
        opened(states.rebase_balloon_faces(faces(&[0, 2]))),
        fell(9, 2)
    );
    assert_eq!(face(&states), Some(ScopeState::Hidden));
    assert_eq!(states.selected_balloon_face(&scope()), 2);
}

// ---- `\b[-1]` ----

#[test]
fn hiding_keeps_the_record_and_emits_every_time() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    ask(&mut states, 9);

    let hidden = ApplyOutcome::Changed(DisplayCommand::HideBalloon { scope: scope() });
    assert_eq!(hide(&mut states), hidden);
    assert_eq!(hide(&mut states), hidden);
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), Some(ScopeState::Hidden));
}

#[test]
fn hiding_first_creates_no_record() {
    let mut states = knowing(&[0, 2]);
    hide(&mut states);
    assert_eq!(record(&states), None);
}

// ---- 在る面をまだ知らないスコープ・集まりの到着 ----

#[test]
fn an_unknown_scope_accepts_any_face_as_asked() {
    let mut states = fresh_states();
    states.install_balloon_faces(faces_of(&[("1", &[0])]));

    let outcome = ask(&mut states, 9);
    assert!(is_show(&outcome, 9), "{outcome:?}");
    assert_eq!(record(&states), Some((9, 9)));
    assert_eq!(face(&states), shown(9));
}

#[test]
fn faces_arriving_late_reselect_the_record_but_not_the_face() {
    let mut states = fresh_states();
    ask(&mut states, 9);
    let revision = states.stage_revision();

    assert_eq!(
        opened(states.install_balloon_faces(faces(&[0, 2]))),
        fell(9, 0)
    );
    assert_eq!(record(&states), Some((9, 0)));
    assert_eq!(face(&states), shown(9));
    assert_eq!(states.stage_revision(), revision);

    assert_eq!(ask(&mut states, 7), None, "届いた後は無い面を断る");
    states.rebase_balloon_faces(faces(&[0, 2]));
    assert_eq!(face(&states), shown(0));
}

#[test]
fn the_same_faces_arriving_again_change_nothing() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    ask(&mut states, 9);

    states.install_balloon_faces(faces(&[0, 2]));
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), shown(2));
}

#[test]
fn a_scope_absent_from_the_arriving_faces_becomes_unknown_again() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);

    assert_eq!(
        opened(states.install_balloon_faces(faces_of(&[("1", &[0])]))),
        []
    );
    assert_eq!(record(&states), Some((2, 2)));
    assert!(is_show(&ask(&mut states, 9), 9));
}

// ---- 窓の知らせ ----

#[test]
fn a_window_note_leaves_the_record_and_the_face() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    ask(&mut states, 9);
    note_window(&mut states, 0);
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), shown(2));
}

// ---- 切り替え ----

/// 頼んだ面 → 前の面 → 面 0 の順で、最初に在る面を選ぶ。
#[test]
fn switching_picks_requested_then_previous_then_face_0() {
    for (asks, next, selected, fallback) in [
        (&[2, 9][..], &[0, 2, 9][..], 9, vec![]),
        (&[2, 9], &[0, 2], 2, fell(9, 2)),
        (&[2, 9], &[0], 0, fell(9, 0)),
        (&[4], &[0, 2], 0, fell(4, 0)),
        (&[4], &[0, 4], 4, vec![]),
        (&[9], &[0, 9], 9, vec![]),
        (&[9], &[0, 2], 0, fell(9, 0)),
    ] {
        let mut states = knowing(&[0, 2, 4]);
        for &id in asks {
            ask(&mut states, id);
        }
        let before = states.stage_revision();
        let case = format!("{asks:?} -> {next:?}");

        assert_eq!(
            opened(states.rebase_balloon_faces(faces(next))),
            fallback,
            "{case}"
        );
        assert_eq!(
            record(&states),
            Some((*asks.last().unwrap(), selected)),
            "{case}"
        );
        assert_eq!(face(&states), shown(selected), "{case}");
        assert_eq!(states.selected_balloon_face(&scope()), selected, "{case}");
        assert_ne!(states.stage_revision(), before, "{case}");
    }
}

#[test]
fn switching_twice_returns_to_the_requested_face() {
    let mut states = knowing(&[0, 4]);
    ask(&mut states, 4);

    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0]))), fell(4, 0));
    assert_eq!(face(&states), shown(0));

    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0, 4]))), []);
    assert_eq!(record(&states), Some((4, 4)));
    assert_eq!(face(&states), shown(4));
}

#[test]
fn switching_while_hidden_selects_a_face_but_stays_hidden() {
    let mut states = knowing(&[0, 4]);
    ask(&mut states, 4);
    hide(&mut states);

    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0]))), fell(4, 0));
    assert_eq!(record(&states), Some((4, 0)));
    assert_eq!(face(&states), Some(ScopeState::Hidden));
    assert_eq!(states.selected_balloon_face(&scope()), 0);

    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0, 4]))), []);
    assert_eq!(face(&states), Some(ScopeState::Hidden));
    assert_eq!(states.selected_balloon_face(&scope()), 4);
}

#[test]
fn switching_without_a_record_changes_nothing_and_selects_face_0() {
    let mut states = knowing(&[0, 2]);
    note_window(&mut states, 2);
    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0]))), []);
    assert_eq!(record(&states), None);
    assert_eq!(face(&states), None);
    assert_eq!(states.selected_balloon_face(&scope()), 0);

    hide(&mut states);
    assert_eq!(opened(states.rebase_balloon_faces(faces(&[0, 2]))), []);
    assert_eq!(record(&states), None);
    assert_eq!(face(&states), Some(ScopeState::Hidden));
    assert_eq!(states.selected_balloon_face(&scope()), 0);
}

#[test]
fn switching_to_faces_without_any_candidate_keeps_the_previous_face() {
    let mut states = knowing(&[0, 2]);
    ask(&mut states, 2);
    ask(&mut states, 9);
    assert_eq!(opened(states.rebase_balloon_faces(faces(&[5]))), []);
    assert_eq!(record(&states), Some((9, 2)));
    assert_eq!(face(&states), shown(2));
}

#[test]
fn scopes_select_independently() {
    let mut states = fresh_states();
    let scopes = ["0", "1", "2"].map(ActorKey::from);
    states.install_balloon_faces(faces_of(&[("0", &[0, 4]), ("1", &[0, 4]), ("2", &[0, 2])]));
    for (scope, id) in scopes.iter().zip([4, 4, 2]) {
        states.apply_balloon(scope, SurfaceTarget::Show(id));
    }
    assert!(states.refuse_missing_balloon(&scopes[2], 4));
    assert!(!states.refuse_missing_balloon(&scopes[1], 4));

    let next = faces_of(&[("0", &[0]), ("1", &[0, 4]), ("2", &[0, 2])]);
    assert_eq!(
        opened(states.rebase_balloon_faces(next)),
        [("0".to_string(), 4, 0), ("2".to_string(), 4, 2)]
    );
    assert_eq!(
        scopes.map(|scope| states.surface_of(&scope, Slot::Balloon)),
        [Some(0), Some(4), Some(2)]
    );
}

#[test]
fn asking_after_a_switch_works_against_the_new_faces() {
    let switched = || {
        let mut states = knowing(&[0, 4]);
        ask(&mut states, 4);
        states.rebase_balloon_faces(faces(&[0, 2]));
        assert_eq!(face(&states), shown(0));
        states
    };

    let mut states = switched();
    assert_eq!(ask(&mut states, 0), Some(ApplyOutcome::Unchanged));
    assert_eq!(record(&states), Some((0, 0)));

    let mut states = switched();
    assert!(is_show(&ask(&mut states, 2), 2));
    assert_eq!(record(&states), Some((2, 2)));

    let mut states = switched();
    assert_eq!(ask(&mut states, 4), None);
    assert_eq!(record(&states), Some((4, 0)));
    assert_eq!(face(&states), shown(0));
}

// ---- スコープが外れる ----

#[test]
fn a_dropped_scope_forgets_its_faces_and_record() {
    let mut states = fresh_states();
    let kept = ActorKey::from("1");
    states.install_balloon_faces(faces_of(&[("0", &[0, 2]), ("1", &[0, 2])]));
    // 断られた `\b` だけのスコープ（面の欄が無い）も、捨てたスコープとして返る。
    assert!(states.refuse_missing_balloon(&scope(), 9));
    assert!(states.refuse_missing_balloon(&kept, 9));

    let forgotten = states.retain_scopes(&BTreeSet::from([kept.clone()]));
    assert_eq!(forgotten, BTreeSet::from([scope()]));
    assert_eq!(record(&states), None);
    assert!(!states.refuse_missing_balloon(&scope(), 9));
    assert!(states.balloon_asks.contains_key(&kept));
    assert!(states.refuse_missing_balloon(&kept, 9));
}
