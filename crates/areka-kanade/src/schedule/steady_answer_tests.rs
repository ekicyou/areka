//! 選択肢とアンカーの受理の一括の末尾に出る「答えを受けた」を、最上位の `step` から確かめるテスト。

use super::test_support::{
    choice_input_of, config, expect_get_call, steady_none, steady_some, steady_with_ledger,
};
use super::*;
use crate::anchor_input::AnchorInput;
use crate::answer::{AcceptedAnswer, AnswerKind};
use crate::schedule::translate_test_support::{non_steady_states, strip_answer};
use crate::schedule::{ChoiceState, step};

fn answers(actions: &[Action]) -> Vec<&AcceptedAnswer> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Answered(answer) => Some(answer),
            _ => None,
        })
        .collect()
}

fn last_answer(actions: &[Action]) -> &AcceptedAnswer {
    match actions.last() {
        Some(Action::Answered(answer)) => answer,
        _ => panic!("一括の末尾に答えが無い"),
    }
}

fn choose(state: State, id: &str, label: &str, references: &[&str]) -> Vec<Action> {
    let mut input = choice_input_of(id, label, references);
    input.scope = 1;
    step(state, Input::Choice(input), &config()).1
}

fn anchor(id: &str, text: &str, references: &[&str]) -> AnchorInput {
    AnchorInput {
        id: id.to_string(),
        text: text.to_string(),
        scope: 1,
        references: references.iter().map(|s| s.to_string()).collect(),
    }
}

fn expected(
    kind: AnswerKind,
    id: &str,
    text: &str,
    references: &[&str],
    to_ghost: bool,
) -> AcceptedAnswer {
    AcceptedAnswer {
        kind,
        id: id.to_string(),
        text: text.to_string(),
        references: references.iter().map(|s| s.to_string()).collect(),
        scope: 1,
        to_ghost,
    }
}

// --- 選択肢の受理 ---

#[test]
fn canonical_choice_appends_one_answer_after_the_get() {
    let s = steady_with_ledger(TalkId(3), 6, &["choice1"], ChoicePhase::Waiting);
    let actions = choose(s, "choice1", "ラベル", &["r0", "r1"]);
    let rest = strip_answer(&actions);
    assert_eq!(rest.len(), 1);
    assert_eq!(expect_get_call(&rest[0]).0, "OnChoiceSelectEx");
    assert_eq!(
        *last_answer(&actions),
        expected(AnswerKind::Choice, "choice1", "ラベル", &["r0", "r1"], true)
    );
}

#[test]
fn named_choice_appends_one_answer_after_the_get() {
    let s = steady_with_ledger(TalkId(3), 6, &["OnMenu"], ChoicePhase::Waiting);
    let actions = choose(s, "OnMenu", "メニュー", &["a0"]);
    let rest = strip_answer(&actions);
    assert_eq!(rest.len(), 1);
    assert_eq!(expect_get_call(&rest[0]).0, "OnMenu");
    assert_eq!(
        *last_answer(&actions),
        expected(AnswerKind::Choice, "OnMenu", "メニュー", &["a0"], true)
    );
}

#[test]
fn script_choice_answer_is_not_for_the_ghost_and_follows_the_talk_start() {
    let s = steady_with_ledger(TalkId(3), 6, &["script:\\e"], ChoicePhase::Waiting);
    let actions = choose(s, "script:\\e", "閉じる", &["x", "y"]);
    assert!(matches!(
        strip_answer(&actions),
        [Action::ResolveChoice { .. }, Action::StartTalk(_)]
    ));
    assert_eq!(
        *last_answer(&actions),
        expected(
            AnswerKind::Choice,
            "script:\\e",
            "閉じる",
            &["x", "y"],
            false
        )
    );
}

#[test]
fn empty_script_choice_answer_follows_the_resolve_only() {
    let s = steady_with_ledger(TalkId(3), 6, &["script:"], ChoicePhase::Waiting);
    let actions = choose(s, "script:", "空", &[]);
    assert!(matches!(
        strip_answer(&actions),
        [Action::ResolveChoice { .. }]
    ));
    assert_eq!(
        *last_answer(&actions),
        expected(AnswerKind::Choice, "script:", "空", &[], false)
    );
}

#[test]
fn rejected_choices_produce_no_answer() {
    let other_talk = {
        let mut s = steady_some(TalkId(3), 6);
        s.choice = Some(ChoiceState {
            talk_id: TalkId(999),
            since: TalkId(999),
            candidates: vec!["OnMenu".to_string()],
            deadline: None,
            phase: ChoicePhase::Waiting,
            timeout_directive: None,
            reached: true,
        });
        s
    };
    let cases = [
        ("no ledger", steady_some(TalkId(3), 6)),
        ("other talk", other_talk),
        (
            "busy",
            steady_with_ledger(TalkId(3), 6, &["OnMenu"], ChoicePhase::TimeoutInFlight),
        ),
        (
            "unknown id",
            steady_with_ledger(TalkId(3), 6, &["choice1"], ChoicePhase::Waiting),
        ),
    ];
    for (name, s) in cases {
        let actions = choose(s, "OnMenu", "メニュー", &[]);
        assert!(answers(&actions).is_empty(), "{name}");
    }
}

#[test]
fn choices_outside_steady_produce_no_answer() {
    for (name, mut s) in non_steady_states() {
        s.choice = Some(ChoiceState {
            talk_id: TalkId(9),
            since: TalkId(9),
            candidates: vec!["OnMenu".to_string()],
            deadline: None,
            phase: ChoicePhase::Waiting,
            timeout_directive: None,
            reached: true,
        });
        let actions = choose(s, "OnMenu", "メニュー", &[]);
        assert!(answers(&actions).is_empty(), "{name}");
    }
}

// --- アンカーの受理 ---

#[test]
fn anchor_appends_one_answer_for_the_ghost_after_the_get() {
    for (id, event) in [("詳細", "OnAnchorSelectEx"), ("OnMenu", "OnMenu")] {
        let (_, actions) = step(
            steady_none(5),
            Input::Anchor(anchor(id, "くわしく", &["a,b", ""])),
            &config(),
        );
        let rest = strip_answer(&actions);
        assert_eq!(rest.len(), 1, "{id}");
        assert_eq!(expect_get_call(&rest[0]).0, event);
        assert_eq!(
            *last_answer(&actions),
            expected(AnswerKind::Anchor, id, "くわしく", &["a,b", ""], true)
        );
    }
}

#[test]
fn anchors_outside_steady_produce_no_answer() {
    for (name, s) in non_steady_states() {
        let (_, actions) = step(s, Input::Anchor(anchor("詳細", "x", &[])), &config());
        assert!(answers(&actions).is_empty(), "{name}");
    }
}
