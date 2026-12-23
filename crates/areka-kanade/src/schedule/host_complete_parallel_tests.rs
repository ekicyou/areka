//! `Tag` つきのパラレルの 1 本の完了が、流れの終わりか降ろす時に 1 回だけ決まること（最上位の `step` から通す）。

use super::{Completion, PostResult};
use crate::host_post::{COMPLETE_EVENT, PostOptions, PostTicket};
use crate::msg::{CloseReason, ShioriCall, ShioriDownKind, ShioriOutcome};
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, logged_once, step_capturing};
use crate::schedule::sstp::SstpAsk;
use crate::schedule::translate_test_support::{
    active, change_request, config, decided_completions, fingerprint, other_than_completions,
    steady, warn_or_above,
};
use crate::schedule::{Action, Input, Phase, State, step};
use crate::talk::{ParallelDone, ParallelEndReason, TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use tracing::Level;

const PARALLEL: &str = r"\![parallel]\0\s[5]\_w[300]\s[0]\e";
const MAIN: &str = r"\0主\e";

fn run(state: State, input: Input) -> (State, Vec<Action>) {
    step(state, input, &config())
}

fn send(script: &str, tag: Option<&str>, nobreak: bool) -> Input {
    let options = PostOptions {
        nobreak,
        notranslate: true,
        strict: false,
    };
    Input::SstpSend {
        script: script.to_string(),
        ask: SstpAsk::post(options, tag.map(str::to_string), "SEND"),
    }
}

fn parallel_done(talk_id: TalkId, reason: ParallelEndReason) -> Input {
    Input::ParallelDone(ParallelDone { talk_id, reason })
}

fn talk_done(talk_id: TalkId, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id,
        reason,
        quit_reserved: false,
    })
}

fn no_content() -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::NoContent,
        origin: COMPLETE_EVENT,
    }
}

fn ticket(tag: &str) -> PostTicket {
    PostTicket {
        command: "SEND".into(),
        tag: tag.into(),
    }
}

fn completion(tag: &str, result: PostResult) -> Completion {
    Completion {
        ticket: ticket(tag),
        result,
    }
}

fn start_parallel(state: State, tag: Option<&str>) -> (State, TalkId) {
    let (state, actions) = run(state, send(PARALLEL, tag, false));
    let [Action::StartParallel(start)] = actions.as_slice() else {
        panic!("届いた時点ではパラレルの開始だけ");
    };
    let talk_id = start.talk_id;
    (state, talk_id)
}

fn start_main(state: State, tag: &str) -> (State, TalkId) {
    let (state, actions) = run(state, send(MAIN, Some(tag), false));
    let [Action::StartTalk(start)] = actions.as_slice() else {
        panic!("主のトークの開始だけ");
    };
    let talk_id = start.talk_id;
    (state, talk_id)
}

fn held(state: &State) -> Vec<&str> {
    let tickets = state.completes.parallel.values();
    tickets.map(|ticket| ticket.tag.as_str()).collect()
}

/// 流れが終わったら `completed`、止められたら `interrupted` を 1 回だけ送り、主のトークの側は変えない。
#[test]
fn the_end_of_the_flow_sends_the_completion_once() {
    let ends = [
        (ParallelEndReason::Ended, PostResult::Completed),
        (ParallelEndReason::Stopped, PostResult::Interrupted),
    ];
    for (reason, result) in ends {
        for (at, talk) in [("話していない", None), ("話している", active(3, "OnTest"))] {
            let label = format!("{reason:?} {at}");
            let (state, talk_id) = start_parallel(steady(talk), Some("t1"));
            let before = fingerprint(&state);

            let (state, actions, events) =
                step_capturing(state, parallel_done(talk_id, reason), &config());

            assert_eq!(actions.len(), 1, "{label}");
            assert_eq!(
                decided_completions(&state, &actions),
                [completion("t1", result)],
                "{label}"
            );
            assert!(held(&state).is_empty(), "{label}");
            logged_once(&events, Level::INFO, "host_complete_decided");
            logged_once(&events, Level::DEBUG, "host_complete_sent");
            assert_not_logged(&events, "parallel_done_without_ticket");

            let (state, actions) = run(state, no_content());
            assert!(actions.is_empty(), "{label}");
            assert_eq!(fingerprint(&state), before, "{label}");
            assert_second_end_is_ignored(state, talk_id);
        }
    }
}

fn assert_second_end_is_ignored(state: State, talk_id: TalkId) -> State {
    let (state, actions, events) = step_capturing(
        state,
        parallel_done(talk_id, ParallelEndReason::Stopped),
        &config(),
    );
    assert!(actions.is_empty());
    assert!(decided_completions(&state, &actions).is_empty());
    assert_not_logged(&events, "host_complete_decided");
    logged_once(&events, Level::TRACE, "parallel_done_without_ticket");
    state
}

/// 札の無い 1 本の終わりは何も送らず、並んで走る札つきの 1 本の札を減らさない。
#[test]
fn an_untagged_end_leaves_the_tagged_one_alone() {
    let (state, tagged) = start_parallel(steady(None), Some("t1"));
    let (state, untagged) = start_parallel(state, None);

    let state = assert_second_end_is_ignored(state, untagged);

    assert_eq!(held(&state), ["t1"]);
    let (state, actions) = run(state, parallel_done(tagged, ParallelEndReason::Ended));
    assert_eq!(
        decided_completions(&state, &actions),
        [completion("t1", PostResult::Completed)]
    );
}

/// 何本届いても札を全部持ち、届いた順と違う順に終わっても、それぞれの札をそれぞれの終わり方で決める。
#[test]
fn many_tickets_are_not_mixed_up() {
    const COUNT: usize = 300;
    let mut state = steady(None);
    let mut flows = Vec::new();
    for n in 0..COUNT {
        let tag = format!("t{n}");
        let (next, talk_id) = start_parallel(state, Some(&tag));
        state = next;
        flows.push((talk_id, tag));
    }
    assert_eq!(state.completes.parallel.len(), COUNT);

    for (n, (talk_id, tag)) in flows.into_iter().enumerate().rev() {
        let (reason, result) = if n % 2 == 0 {
            (ParallelEndReason::Ended, PostResult::Completed)
        } else {
            (ParallelEndReason::Stopped, PostResult::Interrupted)
        };
        let (next, actions) = run(state, parallel_done(talk_id, reason));
        assert_eq!(
            decided_completions(&next, &actions),
            [completion(&tag, result)]
        );
        assert_eq!(next.completes.parallel.len(), n);
        (state, _) = run(next, no_content());
    }
}

/// パラレルの終わりは主のトークの札を、主のトークの終わりはパラレルの札を決めない。
#[test]
fn main_and_parallel_tickets_do_not_touch_each_other() {
    let begin = || {
        let (state, main) = start_main(steady(None), "main");
        let (state, flow) = start_parallel(state, Some("flow"));
        (state, main, flow)
    };

    let (state, main, flow) = begin();
    let (state, actions) = run(state, parallel_done(flow, ParallelEndReason::Ended));
    assert_eq!(
        decided_completions(&state, &actions),
        [completion("flow", PostResult::Completed)]
    );
    assert_eq!(state.completes.playing, Some((main, ticket("main"))));

    for (cut, result) in [
        (false, PostResult::Completed),
        (true, PostResult::Interrupted),
    ] {
        let (state, main, _) = begin();
        let input = if cut {
            send(MAIN, None, false)
        } else {
            talk_done(main, TalkEndReason::Ended)
        };
        let (state, actions) = run(state, input);
        assert_eq!(
            decided_completions(&state, &actions),
            [completion("main", result)]
        );
        assert_eq!(held(&state), ["flow"]);
    }
}

/// 主のトーク・2 本のパラレル・列の台本が、どれも札つきで在る状態。
fn everything_tagged() -> (State, TalkId, [TalkId; 2]) {
    let (state, main) = start_main(steady(None), "main");
    let (state, first) = start_parallel(state, Some("p1"));
    let (state, second) = start_parallel(state, Some("p2"));
    let (state, actions) = run(state, send(MAIN, Some("queued"), true));
    assert!(actions.is_empty());
    (state, main, [first, second])
}

/// 生きている相を出る時に、残った札を `interrupted` で決めて最初の往復の前へ並べる。後から届いた終わりは
/// もう決めない。
#[test]
fn leaving_the_live_phases_interrupts_the_remaining_tickets() {
    type Leave = fn(State, TalkId) -> (State, Vec<Action>);
    let force: Leave = |state, _| {
        let reason = CloseReason::System;
        run(state, Input::ForceQuit { reason })
    };
    let quit: Leave = |state, main| run(state, talk_done(main, TalkEndReason::Quit));
    let close: Leave = |state, main| {
        let reason = CloseReason::User { scope: 0 };
        let (state, actions) = run(state, Input::CloseRequest { reason });
        assert!(actions.is_empty());
        assert_eq!(held(&state), ["p1", "p2"], "控えただけでは決めない");
        run(state, talk_done(main, TalkEndReason::Ended))
    };
    let change: Leave = |state, main| {
        let (state, actions) = run(state, Input::ChangeGhost(change_request()));
        assert!(actions.is_empty());
        run(state, talk_done(main, TalkEndReason::Ended))
    };
    let table = [
        ("強制終了", force, PostResult::Interrupted),
        (r"\-", quit, PostResult::Completed),
        ("終了", close, PostResult::Completed),
        ("切り替え", change, PostResult::Completed),
    ];
    for (label, leave, main_result) in table {
        let (state, main, flows) = everything_tagged();

        let (mut state, actions) = leave(state, main);

        let expected = [
            completion("main", main_result),
            completion("p1", PostResult::Interrupted),
            completion("p2", PostResult::Interrupted),
            completion("queued", PostResult::Dropped),
        ];
        assert_eq!(decided_completions(&state, &actions), expected, "{label}");
        assert!(state.completes.pending.is_empty(), "{label}: 全部並べた");
        let rest = other_than_completions(&actions[expected.len()..]);
        assert_eq!(rest.len(), actions.len() - expected.len(), "{label}");
        assert!(!rest.is_empty(), "{label}: 降ろす往復は完了の後");
        assert!(held(&state).is_empty(), "{label}");
        for flow in flows {
            state = assert_second_end_is_ignored(state, flow);
        }
    }
}

/// 終了を控えている間に流れが先に終われば、その時に `completed` を送り、終了の始まりでは決め直さない。
#[test]
fn a_flow_that_ends_before_the_held_close_is_completed() {
    let (state, main) = start_main(steady(None), "main");
    let (state, flow) = start_parallel(state, Some("flow"));
    let reason = CloseReason::User { scope: 0 };
    let (state, _) = run(state, Input::CloseRequest { reason });

    let (state, actions) = run(state, parallel_done(flow, ParallelEndReason::Ended));
    assert_eq!(
        decided_completions(&state, &actions),
        [completion("flow", PostResult::Completed)]
    );
    let (state, _) = run(state, no_content());

    let (state, actions) = run(state, talk_done(main, TalkEndReason::Ended));
    assert!(matches!(state.phase, Phase::ClosePending { .. }));
    assert_eq!(
        decided_completions(&state, &actions),
        [completion("main", PostResult::Completed)]
    );
}

/// 終了の挨拶そのものがパラレルの 1 本でも、札は挨拶を頼む時に決まり、降ろす時に決め直さない。
#[test]
fn a_parallel_farewell_does_not_settle_the_tickets_again() {
    let (state, _) = start_parallel(steady(None), Some("flow"));
    let reason = CloseReason::User { scope: 0 };
    let (state, actions) = run(state, Input::CloseRequest { reason });
    assert_eq!(
        decided_completions(&state, &actions),
        [completion("flow", PostResult::Interrupted)]
    );
    assert!(matches!(
        actions.last(),
        Some(Action::ShioriRequest(ShioriCall::Get { id, .. })) if id.as_str() == "OnClose"
    ));

    let (state, actions) = run(
        state,
        Input::ShioriReply {
            outcome: ShioriOutcome::Value(PARALLEL.into(), SecurityLevel::Local),
            origin: "OnClose",
        },
    );

    assert!(matches!(
        actions.as_slice(),
        [Action::StartParallel(_), Action::ShioriUnload]
    ));
    assert!(decided_completions(&state, &actions).is_empty());
}

/// 故障で降ろす時は送れないので、残った札も送れなかった件数に 1 回だけ数える。
#[test]
fn a_fault_counts_the_remaining_tickets_once() {
    let (state, _, _) = everything_tagged();
    let down = Input::ShioriDown {
        kind: ShioriDownKind::HelperExited,
        reason: "test".into(),
    };

    let (state, actions, events) = step_capturing(state, down, &config());

    assert!(decided_completions(&state, &actions).is_empty());
    assert!(held(&state).is_empty());
    let undelivered = |events: &[CapturedEvent]| {
        let line = logged_once(events, Level::WARN, "host_complete_undelivered");
        line.fields.get("count").cloned()
    };
    assert_eq!(undelivered(&events).as_deref(), Some("4"));

    let unloaded = Input::ShioriReply {
        outcome: ShioriOutcome::Unloaded,
        origin: "Unload",
    };
    let (_, _, events) = step_capturing(state, unloaded, &config());
    assert!(warn_or_above(&events).is_empty());
}
