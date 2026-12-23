//! 完了の帳簿の要求の組み立ての決定論テスト（`schedule/host_complete.rs` の兄弟）。

use super::{Completion, PostResult, complete_call};
use crate::host_post::{COMPLETE_EVENT, PostTicket};
use crate::msg::{EventId, ShioriCall};
use crate::schedule::Input;
use crate::schedule::log_capture::{assert_not_logged, logged_once, step_capturing};
use crate::schedule::translate_test_support::{
    active, config, fingerprint, non_steady_states, steady,
};
use crate::talk::{ParallelDone, ParallelEndReason, TalkId};
use tracing::Level;

fn build(
    command: &str,
    tag: &str,
    result: PostResult,
) -> (Vec<(String, String)>, Vec<String>, bool) {
    let call = complete_call(&Completion {
        ticket: PostTicket {
            command: command.to_string(),
            tag: tag.to_string(),
        },
        result,
    });
    let ShioriCall::Get {
        id,
        references,
        status,
    } = call
    else {
        panic!("OnHostComplete は GET");
    };
    assert_eq!(id.as_str(), COMPLETE_EVENT);
    let EventId::HostComplete(extra) = id else {
        panic!("追加のヘッダを運ぶ id");
    };
    (extra, references, status.render().is_none())
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn six_outcomes_carry_status_and_references() {
    let table = [
        (PostResult::Completed, "200", vec!["cmd", "completed"]),
        (PostResult::Interrupted, "200", vec!["cmd", "interrupted"]),
        (PostResult::Answered, "200", vec!["cmd"]),
        (PostResult::Dropped, "204", vec!["cmd"]),
        (PostResult::Invalid, "400", vec!["cmd"]),
        (PostResult::Failed, "500", vec!["cmd"]),
    ];
    for (result, code, refs) in table {
        let (extra, references, state_empty) = build("cmd", "t1", result);
        assert_eq!(
            extra,
            vec![
                ("Tag".to_string(), "t1".to_string()),
                ("Status".to_string(), code.to_string())
            ],
            "{result:?}"
        );
        assert_eq!(references, strings(&refs), "{result:?}");
        assert!(state_empty, "{result:?}");
    }
}

#[test]
fn empty_command_stays_as_empty_reference0() {
    let (_, references, _) = build("", "t", PostResult::Completed);
    assert_eq!(references, strings(&["", "completed"]));
}

#[test]
fn tag_is_preserved_verbatim() {
    for tag in ["", " ", "  a b  ", "タグ　全角\u{3000}"] {
        let (extra, _, _) = build("c", tag, PostResult::Answered);
        assert_eq!(extra[0], ("Tag".to_string(), tag.to_string()));
    }
}

/// 札の無いパラレルの 1 本の終わりは、どの相でも記録だけを残し、主のトークの完了として扱わない。
#[test]
fn parallel_done_without_a_ticket_only_leaves_a_record() {
    let mut states = non_steady_states();
    states.push(("Steady{None}", steady(None)));
    states.push(("Steady{Some}", steady(active(3, "OnSecondChange"))));
    for (label, state) in states {
        let before = fingerprint(&state);
        let (state, actions, events) = step_capturing(
            state,
            Input::ParallelDone(ParallelDone {
                talk_id: TalkId(3),
                reason: ParallelEndReason::Ended,
            }),
            &config(),
        );
        assert!(actions.is_empty(), "{label}");
        assert_eq!(fingerprint(&state), before, "{label}");
        logged_once(&events, Level::TRACE, "parallel_done_without_ticket");
        assert_not_logged(&events, "unknown_talk_done");
    }
}
