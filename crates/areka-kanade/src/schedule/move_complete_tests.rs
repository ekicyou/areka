//! 移動の終わりの知らせを送るかの判断と、その名前と References の運行表のテスト。

use crate::msg::{EventId, MoveCompleteNotice, MoveResult, ShioriCall};
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use crate::schedule::translate_test_support::{
    active, change_request, config as cfg, non_steady_states, steady,
};
use crate::schedule::{Action, Input, State, step};
use crate::talk::{FlowId, ParallelId, TalkId};
use tracing::Level;

fn notice(id: &str) -> MoveCompleteNotice {
    MoveCompleteNotice {
        id: id.to_string(),
        scope: 1,
        result: MoveResult::Canceled,
        position: Some((-12, 340)),
        remaining: Some((750, -5)),
        elapsed_ms: 250,
    }
}

fn input(id: &str, talk: Option<u64>, notify: bool) -> Input {
    Input::MoveComplete {
        flow: talk.map(|t| FlowId::Main(TalkId(t))),
        notice: notice(id),
        notify,
    }
}

fn run(s: State, input: Input) -> (Vec<Action>, Vec<CapturedEvent>) {
    let mut out = None;
    let ev = capture(|| out = Some(step(s, input, &cfg())));
    (out.expect("step は必ず結果を返す").1, ev)
}

fn playing() -> State {
    steady(active(4, "OnMouseClick"))
}

fn sent(actions: &[Action]) -> &ShioriCall {
    match actions {
        [Action::ShioriRequest(call)] => call,
        _ => panic!("要求がちょうど 1 件のはず（{} 件）", actions.len()),
    }
}

fn parts(call: &ShioriCall) -> (&EventId, &[String]) {
    match call {
        ShioriCall::Get { id, references, .. } | ShioriCall::Notify { id, references, .. } => {
            (id, references)
        }
    }
}

#[test]
fn an_id_starting_with_on_is_the_event_name_and_others_send_on_move_complete() {
    for (id, name) in [
        ("OnArrived", "OnArrived"),
        ("arrived", "OnMoveComplete"),
        ("onArrived", "OnMoveComplete"),
    ] {
        let (actions, _) = run(steady(None), input(id, None, false));
        let (event, references) = parts(sent(&actions));
        assert_eq!(*event, EventId::MoveComplete(name.to_string()), "{id}");
        assert_eq!(references[0], id, "Reference0 はいつも ID");
    }
}

#[test]
fn references_are_the_eight_fields_in_order() {
    let (actions, _) = run(steady(None), input("OnX", None, false));
    assert_eq!(
        parts(sent(&actions)).1,
        ["OnX", "1", "canceled", "-12", "340", "750", "-5", "250"]
    );
}

#[test]
fn a_missing_window_leaves_position_and_remaining_empty_and_complete_is_spelled() {
    let mut n = notice("OnX");
    n.result = MoveResult::Complete;
    n.position = None;
    n.remaining = None;
    let (actions, _) = run(
        steady(None),
        Input::MoveComplete {
            flow: None,
            notice: n,
            notify: false,
        },
    );
    assert_eq!(
        parts(sent(&actions)).1,
        ["OnX", "1", "complete", "", "", "", "", "250"]
    );
}

#[test]
fn a_sync_move_is_a_notify_and_an_async_move_is_a_get() {
    let (actions, ev) = run(playing(), input("OnX", Some(4), true));
    assert!(matches!(sent(&actions), ShioriCall::Notify { .. }));
    let sent_log = logged_once(&ev, Level::DEBUG, "move_complete_sent");
    assert_eq!(sent_log.fields["talk_id"], "Some(4)");
    assert!(!sent_log.fields.contains_key("flow"));
    let (actions, _) = run(playing(), input("OnX", Some(4), false));
    assert!(matches!(sent(&actions), ShioriCall::Get { .. }));
}

#[test]
fn a_sync_move_of_an_old_talk_sends_nothing() {
    for state in [playing(), steady(None)] {
        let (actions, ev) = run(state, input("OnX", Some(3), true));
        assert!(actions.is_empty());
        logged_once(&ev, Level::INFO, "move_complete_replaced");
        assert_not_logged(&ev, "move_complete_sent");
    }
}

#[test]
fn a_sync_move_of_a_parallel_flow_is_sent_whatever_the_current_talk_is() {
    for parallel in [
        ParallelId::Script(TalkId(2)),
        ParallelId::Section {
            talk: TalkId(3),
            index: 1,
        },
    ] {
        for state in [playing(), steady(None)] {
            let mut moved = input("OnX", None, true);
            if let Input::MoveComplete { flow, .. } = &mut moved {
                *flow = Some(FlowId::Parallel(parallel));
            }
            let (actions, ev) = run(state, moved);
            assert!(matches!(sent(&actions), ShioriCall::Notify { .. }));
            assert_not_logged(&ev, "move_complete_replaced");
        }
    }
}

#[test]
fn an_async_move_is_sent_whichever_talk_started_it() {
    let (actions, _) = run(playing(), input("OnX", Some(3), false));
    assert!(matches!(sent(&actions), ShioriCall::Get { .. }));
}

#[test]
fn the_record_of_a_parallel_flow_names_the_flow() {
    let mut moved = input("OnX", None, false);
    if let Input::MoveComplete { flow, .. } = &mut moved {
        *flow = Some(FlowId::Parallel(ParallelId::Script(TalkId(4))));
    }
    let (_, ev) = run(playing(), moved);
    let sent_log = logged_once(&ev, Level::DEBUG, "move_complete_sent");
    assert_eq!(sent_log.fields["flow"], "Script(TalkId(4))");
}

#[test]
fn non_steady_phases_and_pending_close_or_change_send_nothing_with_one_warn() {
    let parallel = FlowId::Parallel(ParallelId::Script(TalkId(2)));
    for (moved_by, notify) in [(None, false), (Some(parallel), true)] {
        let mut cases = non_steady_states();
        let mut change = steady(None);
        change.pending_change = Some(change_request());
        cases.push(("change_pending", change));
        for (label, state) in cases {
            let moved = Input::MoveComplete {
                flow: moved_by,
                notice: notice("OnX"),
                notify,
            };
            let (actions, ev) = run(state, moved);
            assert!(actions.is_empty(), "{label} {moved_by:?}");
            logged_once(&ev, Level::WARN, "move_complete_not_steady");
        }
    }
}

#[test]
fn a_line_break_in_the_id_is_not_sent() {
    let (actions, ev) = run(steady(None), input("OnX\r\nID: OnBoot", None, false));
    assert!(actions.is_empty());
    logged_once(&ev, Level::WARN, "move_complete_invalid");
}
