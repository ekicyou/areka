//! 窓の知らせとバルーンの面の番号の檻。
//!
//! バルーンの面の番号は、`\b[番号]` を受けていればその番号（`\b[-1]` なら面なし）、受けていなければ
//! 知らせの面。`stage_slots` と `commit_pattern` のバルーンの腕は同じ番号を使う。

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

fn balloon_slots(states: &ScopeStates) -> Vec<(ActorKey, u32, bool)> {
    states
        .stage_slots()
        .into_iter()
        .filter(|(_, slot, ..)| *slot == Slot::Balloon)
        .map(|(scope, _, id, open)| (scope, id, open))
        .collect()
}

/// `\b` を受けていないスコープは知らせの面を使う（進行の対象にも、`ShowBalloon` の面にも）。
#[test]
fn scope_without_balloon_cue_uses_the_noted_face() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    assert!(
        balloon_slots(&states).is_empty(),
        "知らせの前は面が分からない"
    );

    states.note_stage(&note(&scope, false, 3));
    assert_eq!(balloon_slots(&states), vec![(scope.clone(), 3, false)]);

    states.note_stage(&note(&scope, true, 4));
    assert_eq!(balloon_slots(&states), vec![(scope.clone(), 4, true)]);
    assert_eq!(
        states.commit_pattern(&scope, Slot::Balloon, pat(0, 9)),
        PatternApplyOutcome::Changed(DisplayCommand::ShowBalloon {
            scope: scope.clone(),
            surface_id: 4,
            pattern: pat(0, 9),
        }),
        "`commit_pattern` のバルーンの腕も知らせの面"
    );
}

/// `\b[番号]` を受けた後は、知らせの面を使わない（古い知らせで上書きしない）。窓の開け閉めは
/// 知らせに従う。
#[test]
fn balloon_cue_wins_over_the_noted_face() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    states.note_stage(&note(&scope, true, 3));
    states.apply_balloon(&scope, SurfaceTarget::Show(5));
    assert_eq!(balloon_slots(&states), vec![(scope.clone(), 5, true)]);

    states.note_stage(&note(&scope, false, 3));
    assert_eq!(
        balloon_slots(&states),
        vec![(scope.clone(), 5, false)],
        "面は `\\b` のまま・窓は知らせ"
    );
    assert_eq!(
        states.commit_pattern(&scope, Slot::Balloon, pat(0, 9)),
        PatternApplyOutcome::Changed(DisplayCommand::ShowBalloon {
            scope: scope.clone(),
            surface_id: 5,
            pattern: pat(0, 9),
        }),
        "窓が閉じていても指令は出す（出すか隠すかは表示層・要件 6.3）"
    );
}

/// `\b[-1]` を受けたら面なし（知らせが在っても進行の対象にならず、指令も出さない）。
#[test]
fn balloon_hide_cue_leaves_no_face() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    states.note_stage(&note(&scope, true, 3));
    states.apply_balloon(&scope, SurfaceTarget::Hide);
    assert!(balloon_slots(&states).is_empty());
    assert_eq!(
        states.commit_pattern(&scope, Slot::Balloon, pat(0, 9)),
        PatternApplyOutcome::Unchanged
    );
}

/// 知らせを送らない流れ（知らせを使わないテストなど）では、`\b` で表示中の面を開いた窓として扱い、シェルは
/// `shown_slots` と同じ（見えている＝真）。並びはスコープの昇順 → シェル → バルーン。
#[test]
fn without_notes_stage_slots_match_shown_slots() {
    let mut states = fresh_states();
    let (s0, s1) = (ActorKey::from("0"), ActorKey::from("1"));
    states.apply(&s1, SurfaceTarget::Show(10));
    states.apply_balloon(&s1, SurfaceTarget::Show(0));
    states.apply(&s0, SurfaceTarget::Show(0));
    states.apply_balloon(&s0, SurfaceTarget::Show(2));
    states.apply(&ActorKey::from("2"), SurfaceTarget::Hide);

    assert_eq!(
        states.stage_slots(),
        vec![
            (s0.clone(), Slot::Shell, 0, true),
            (s0, Slot::Balloon, 2, true),
            (s1.clone(), Slot::Shell, 10, true),
            (s1, Slot::Balloon, 0, true),
        ]
    );
}

/// 出ている面の列（`shown_slots`）もスコープの昇順 → シェル → バルーン（抽選で乱数を引く順）。
/// スコープを回し終えてからバルーンを回す形では 0 バルーンが 1 シェルの後へずれる。
#[test]
fn shown_slots_go_scope_ascending_then_shell_then_balloon() {
    let mut states = fresh_states();
    let (s0, s1) = (ActorKey::from("0"), ActorKey::from("1"));
    states.apply(&s1, SurfaceTarget::Show(10));
    states.apply_balloon(&s1, SurfaceTarget::Show(0));
    states.apply(&s0, SurfaceTarget::Show(0));
    states.apply_balloon(&s0, SurfaceTarget::Show(2));

    assert_eq!(
        states.shown_slots(),
        vec![
            (s0.clone(), Slot::Shell, 0),
            (s0, Slot::Balloon, 2),
            (s1.clone(), Slot::Shell, 10),
            (s1, Slot::Balloon, 0),
        ]
    );
}

/// 知らせを覚えた結果: 初めて・同じ・変わった（離れた番号つき）・`\b[番号]` を受けている。変わったときだけ
/// バルーンの欄を消す。
#[test]
fn note_stage_reports_how_the_face_moved_and_clears_the_balloon_cells_on_change() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    assert_eq!(states.note_stage(&note(&scope, true, 3)), StageFace::First);
    states.commit_pattern(&scope, Slot::Balloon, pat(0, 9));

    assert_eq!(states.note_stage(&note(&scope, false, 3)), StageFace::Same);
    assert_eq!(
        states.current_pattern(&scope, Slot::Balloon),
        &pat(0, 9),
        "同じ番号では欄を残す"
    );

    assert_eq!(
        states.note_stage(&note(&scope, true, 4)),
        StageFace::Changed { left: 3 }
    );
    assert_eq!(
        states.current_pattern(&scope, Slot::Balloon),
        &PatternState::default(),
        "変わったら前の面の欄を消す"
    );

    states.commit_pattern(&scope, Slot::Balloon, pat(0, 9));
    states.apply_balloon(&scope, SurfaceTarget::Show(5));
    states.commit_pattern(&scope, Slot::Balloon, pat(0, 7));
    assert_eq!(
        states.note_stage(&note(&scope, true, 6)),
        StageFace::Explicit
    );
    assert_eq!(states.current_pattern(&scope, Slot::Balloon), &pat(0, 7));
}

/// 知らせの面と同じ番号の最初の `\b[番号]` は面が替わらないので指令を出さず、格納済みの欄も残す。
#[test]
fn first_cue_to_the_noted_face_is_unchanged_and_keeps_the_cells() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    states.note_stage(&note(&scope, true, 3));
    states.commit_pattern(&scope, Slot::Balloon, pat(0, 9));

    assert_eq!(
        states.apply_balloon(&scope, SurfaceTarget::Show(3)),
        ApplyOutcome::Unchanged
    );
    assert_eq!(states.current_pattern(&scope, Slot::Balloon), &pat(0, 9));
    assert_eq!(
        states.shown_slots(),
        vec![(scope.clone(), Slot::Balloon, 3)]
    );

    assert_eq!(
        states.note_stage(&note(&scope, true, 4)),
        StageFace::Explicit
    );
    assert_eq!(states.current_pattern(&scope, Slot::Balloon), &pat(0, 9));
}

/// 知らせの面と違う番号・隠す指令・隠した後の指令・知らせの無い別のスコープは、これまでどおり面が替わる。
#[test]
fn first_cue_that_changes_the_face_still_reports_a_change() {
    let mut states = fresh_states();
    let (s0, s1) = (ActorKey::from("0"), ActorKey::from("1"));
    states.note_stage(&note(&s0, true, 3));
    states.commit_pattern(&s0, Slot::Balloon, pat(0, 9));

    assert_eq!(
        states.apply_balloon(&s0, SurfaceTarget::Show(4)),
        ApplyOutcome::Changed(DisplayCommand::ShowBalloon {
            scope: s0.clone(),
            surface_id: 4,
            pattern: PatternState::default(),
        })
    );
    assert_eq!(
        states.current_pattern(&s0, Slot::Balloon),
        &PatternState::default()
    );

    let mut states = fresh_states();
    states.note_stage(&note(&s0, true, 3));
    assert_eq!(
        states.apply_balloon(&s0, SurfaceTarget::Hide),
        ApplyOutcome::Changed(DisplayCommand::HideBalloon { scope: s0.clone() })
    );
    assert!(matches!(
        states.apply_balloon(&s0, SurfaceTarget::Show(3)),
        ApplyOutcome::Changed(DisplayCommand::ShowBalloon { surface_id: 3, .. })
    ));

    let mut states = fresh_states();
    states.note_stage(&note(&s0, true, 3));
    states.commit_pattern(&s0, Slot::Balloon, pat(0, 9));
    assert!(matches!(
        states.apply_balloon(&s1, SurfaceTarget::Show(3)),
        ApplyOutcome::Changed(DisplayCommand::ShowBalloon { surface_id: 3, .. })
    ));
    assert_eq!(states.current_pattern(&s0, Slot::Balloon), &pat(0, 9));
    assert_eq!(
        states.stage_slots(),
        vec![(s0, Slot::Balloon, 3, true), (s1, Slot::Balloon, 3, true)]
    );
}

/// 窓が閉じていると知らせていても、面の番号が同じなら最初の `\b[番号]` は面が替わらない。
#[test]
fn first_cue_to_the_face_of_a_closed_notice_is_unchanged() {
    let mut states = fresh_states();
    let scope = ActorKey::from("0");
    states.note_stage(&note(&scope, false, 3));

    assert_eq!(
        states.apply_balloon(&scope, SurfaceTarget::Show(3)),
        ApplyOutcome::Unchanged
    );
    assert_eq!(balloon_slots(&states), vec![(scope, 3, false)]);
}
