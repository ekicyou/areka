//! 外からの台本・頼まれたイベントの返事・完了の知らせの返事がパラレルの 1 本だったときの分け（最上位の `step` から通す）。

use super::{NOTIFY_ORIGIN, RAISE_EVENT_TOOL, SAKURASCRIPT_TOOL, SstpAsk};
use crate::events::SourceEvent;
use crate::host_post::{COMPLETE_EVENT, PostOptions, PostTicket};
use crate::msg::{CloseReason, EventId, ShioriCall, ShioriOutcome};
use crate::schedule::host_complete::{Completion, PostResult};
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, logged_once, step_capturing};
use crate::schedule::steady::test_support::{choice_input_of, steady_with_ledger};
use crate::schedule::translate_test_support::{
    active, boot_until_greeting_playing, change_request, config, decided_completions, fingerprint,
    non_steady_states, steady, warn_or_above,
};
use crate::schedule::{
    Action, ChoicePhase, Input, Phase, State, current_talk_id, is_live_phase, script_log,
};
use crate::status::ExecutionStatus;
use crate::talk::{ScriptOrigin, StartTalk, TalkDone, TalkEndReason, TalkId, TalkSender};
use areka_talk::SecurityLevel;
use tracing::Level;

const PARALLEL: &str = r"\![parallel]\0\s[5]\_w[300]\s[0]\e";
/// 改行を取り除いて初めて印で始まる綴り。
const BROKEN_LINES: &str = "\r\n\\![para\nllel]\\0\\s[5]\\_w[300]\\s[0]\\e\0";
const CHOICE: &str = "選択1";
const QUEUED: &str = r"\0待った\e";
const MAIN: TalkId = TalkId(3);

type Make = fn() -> State;

const STEADY: [(&str, Make); 3] = [
    ("話していない", || steady(None)),
    ("話している", || steady(active(3, "OnTest"))),
    ("選択肢の待ち", || {
        steady_with_ledger(MAIN, 10, &[CHOICE], ChoicePhase::Waiting)
    }),
];

fn run(state: State, input: Input) -> (State, Vec<Action>, Vec<CapturedEvent>) {
    step_capturing(state, input, &config())
}

fn send(script: &str, ask: SstpAsk) -> Input {
    Input::SstpSend {
        script: script.to_string(),
        ask,
    }
}

/// `strict` の頼みは翻訳もさせない（2 つの頼みの組を両方通すため）。
fn post(command: &str, nobreak: bool, strict: bool, tag: Option<&str>) -> SstpAsk {
    let options = PostOptions {
        nobreak,
        notranslate: strict,
        strict,
    };
    SstpAsk::post(options, tag.map(str::to_string), command)
}

fn reply(script: &str, level: SecurityLevel, origin: &'static str) -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Value(script.to_string(), level),
        origin,
    }
}

/// 一括の並びの綴り。
fn shape(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            Action::StartTalk(start) => format!("talk {}", start.talk_id.0),
            Action::StartParallel(start) => format!("parallel {}", start.talk_id.0),
            Action::ShioriRequest(ShioriCall::Get { id, .. }) => format!("get {}", id.as_str()),
            Action::Translate(_) => "translate".to_string(),
            Action::Answered(_) => "answered".to_string(),
            _ => "other".to_string(),
        })
        .collect()
}

/// 番号の数え手と、往復の元のイベントの控えを除いた状態の綴り。
fn main_side(state: &mut State) -> String {
    let next = std::mem::take(&mut state.next_talk_id);
    let source = state.reply_source.take();
    let ledger = state.choice.as_ref().map(|ledger| {
        (
            ledger.talk_id,
            ledger.deadline,
            matches!(ledger.phase, ChoicePhase::Waiting),
        )
    });
    let text = format!(
        "{} ledger={ledger:?} left={} waits={} playing={:?} no_translate={:?} status={:?}",
        fingerprint(state),
        state.choice_left.is_some(),
        state.waits.entries().count(),
        state.completes.playing,
        state.completes.no_translate,
        ExecutionStatus::derive(&state.snapshot()),
    );
    state.next_talk_id = next;
    state.reply_source = source;
    text
}

fn only_parallel(actions: &[Action]) -> &StartTalk {
    assert_eq!(shape(actions), ["parallel 10"]);
    let Action::StartParallel(start) = &actions[0] else {
        unreachable!()
    };
    assert_eq!(start.script, PARALLEL);
    start
}

fn field<'a>(event: &'a CapturedEvent, name: &str) -> Option<&'a str> {
    event.fields.get(name).map(String::as_str)
}

fn script_labels(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.target == script_log::TARGET)
        .map(|e| field(e, "label").unwrap_or_default().to_string())
        .collect()
}

fn assert_quiet(events: &[CapturedEvent], label: &str) {
    assert!(warn_or_above(events).is_empty(), "{label}");
    assert_not_logged(events, "wait_queue_pushed");
    assert_not_logged(events, "translate_begin");
}

/// 受け付けた外からの台本は、`nobreak` でも列へ入れずに始め、主のトーク・待ち・控えに触らない。
#[test]
fn an_accepted_send_only_starts_the_parallel() {
    let tool = TalkSender::Tool(SAKURASCRIPT_TOOL.into());
    let asks = [
        ("mcp", SstpAsk::mcp_send(None), tool.clone(), false),
        ("mcp strict", SstpAsk::mcp_send(Some(true)), tool, true),
        (
            "post",
            post("SEND", false, false, None),
            TalkSender::Runner,
            false,
        ),
        (
            "post nobreak strict",
            post("SEND", true, true, None),
            TalkSender::Runner,
            true,
        ),
    ];
    for (who, ask, sender, strict) in asks {
        for script in [PARALLEL, BROKEN_LINES] {
            for (at, make) in STEADY {
                let label = format!("{who} {at} {script:?}");
                let before = main_side(&mut make());

                let (mut state, actions, events) = run(make(), send(script, ask.clone()));

                let start = only_parallel(&actions);
                assert_eq!(start.origin, ask.origin.origin, "{label}");
                assert_eq!(start.meta.sender, sender, "{label}");
                assert_eq!(start.strict, strict, "{label}");
                assert_eq!(state.next_talk_id, 11, "{label}");
                assert_eq!(main_side(&mut state), before, "{label}");
                assert_quiet(&events, &label);
                let started = logged_once(&events, Level::INFO, "sstp_send_started");
                assert_eq!(field(started, "parallel"), Some("true"), "{label}");
                assert_eq!(script_labels(&events), [script_log::SSTP_SEND_LABEL]);
            }
        }
    }
}

/// 受け付けない間は、`nobreak` でも列へ入れず、印の無い台本を断るときと同じに断る。
#[test]
fn a_refused_send_is_dropped_like_an_unmarked_one() {
    let refusing = || {
        let mut closing = steady(active(3, "OnTest"));
        closing.pending_close = Some(CloseReason::System);
        let mut changing = steady(active(3, "OnTest"));
        changing.pending_change = Some(change_request());
        let mut states = non_steady_states();
        states.extend([
            ("起動の挨拶の間", boot_until_greeting_playing(&config())),
            ("終了の保留", closing),
            ("切り替えの保留", changing),
        ]);
        states
    };
    let asks: [fn(bool) -> SstpAsk; 3] = [
        |nobreak| post("SEND", nobreak, true, Some("t1")),
        |nobreak| post("SEND", nobreak, false, None),
        |nobreak| SstpAsk {
            nobreak,
            ..SstpAsk::mcp_send(None)
        },
    ];
    for ask in asks {
        for nobreak in [false, true] {
            for ((at, state), (_, plain)) in refusing().into_iter().zip(refusing()) {
                let label = format!("{at} nobreak={nobreak} {:?}", ask(nobreak));
                let (mut plain, plain_actions, plain_events) =
                    run(plain, send(r"\0ふつう\e", ask(false)));

                let (mut state, actions, events) = run(state, send(BROKEN_LINES, ask(nobreak)));

                assert_eq!(shape(&actions), shape(&plain_actions), "{label}");
                assert_eq!(main_side(&mut state), main_side(&mut plain), "{label}");
                assert_eq!(state.next_talk_id, plain.next_talk_id, "{label}");
                assert_eq!(state.waits.entries().count(), 0, "{label}");
                assert_eq!(
                    decided_completions(&state, &actions),
                    decided_completions(&plain, &plain_actions),
                    "{label}"
                );
                let records = |events: &[CapturedEvent]| {
                    events
                        .iter()
                        .map(|e| format!("{:?} {:?} {:?}", e.level, e.message, e.fields))
                        .collect::<Vec<_>>()
                };
                assert_eq!(records(&events), records(&plain_events), "{label}");
                logged_once(&events, Level::DEBUG, "sstp_not_accepted");
            }
        }
    }
}

/// 先に列で待っていた台本は場所を保ち、今のトークの後に始まる。
#[test]
fn a_waiting_script_keeps_its_turn_beside_a_nobreak_parallel() {
    let (state, actions, _) = run(
        steady(active(3, "OnTest")),
        send(QUEUED, post("SEND", true, false, None)),
    );
    assert!(actions.is_empty());

    let (state, actions, _) = run(state, send(PARALLEL, post("SEND", true, false, None)));
    only_parallel(&actions);
    let waiting: Vec<_> = state.waits.entries().map(|w| w.script.as_str()).collect();
    assert_eq!(waiting, [QUEUED]);

    let end = Input::TalkDone(TalkDone {
        talk_id: MAIN,
        reason: TalkEndReason::Ended,
        quit_reserved: false,
    });
    let (state, actions, _) = run(state, end);
    assert_eq!(shape(&actions), ["translate"]);
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(11)));
}

/// 選択肢の待ちの間に届いても、その後の選択はそのまま受け付ける。
#[test]
fn a_choice_can_still_be_answered_after_the_parallel() {
    let (_, choosing) = STEADY[2];
    let (state, actions, _) = run(choosing(), send(PARALLEL, SstpAsk::mcp_send(None)));
    only_parallel(&actions);

    let (_, actions, events) = run(state, Input::Choice(choice_input_of(CHOICE, "はい", &[])));

    assert_eq!(shape(&actions), ["get OnChoiceSelectEx", "answered"]);
    assert_not_logged(&events, "choice_rejected_no_wait");
}

/// `Tag` つきでも届いた時点では完了を決めずに札を番号で持ち、主のトークの控えにも触らない。
#[test]
fn a_tagged_parallel_decides_nothing_on_arrival() {
    let mut state = steady(active(3, "OnTest"));
    let playing = Some((
        MAIN,
        PostTicket {
            command: "SEND".into(),
            tag: "主".into(),
        },
    ));
    state.completes.playing = playing.clone();

    let (state, actions, _) = run(
        state,
        send(PARALLEL, post("SEND", false, false, Some("t1"))),
    );

    only_parallel(&actions);
    assert!(decided_completions(&state, &actions).is_empty());
    assert_eq!(state.completes.playing, playing);
    let held: Vec<_> = state.completes.parallel.iter().collect();
    let ticket = PostTicket {
        command: "SEND".into(),
        tag: "t1".into(),
    };
    assert_eq!(held, [(&TalkId(10), &ticket)]);
}

/// 外から頼まれたイベントの返事は、`nobreak` でも列へ入れずに始め、頼み手の出どころを応答のレベルで下げる。
#[test]
fn a_notify_reply_only_starts_the_parallel() {
    let tool = TalkSender::Tool(RAISE_EVENT_TOOL.into());
    let asks = [
        ("mcp", SstpAsk::mcp_notify(None), tool.clone(), false),
        ("mcp strict", SstpAsk::mcp_notify(Some(true)), tool, true),
        (
            "post",
            post("NOTIFY", false, false, None),
            TalkSender::Runner,
            false,
        ),
        (
            "post nobreak strict",
            post("NOTIFY", true, true, None),
            TalkSender::Runner,
            true,
        ),
    ];
    for (who, ask, sender, strict) in asks {
        for level in [SecurityLevel::Local, SecurityLevel::External] {
            for (at, make) in STEADY {
                let label = format!("{who} {at} {level:?}");
                let before = main_side(&mut make());
                let notify = Input::SstpNotify {
                    event: "OnAsked".to_string(),
                    references: Vec::new(),
                    ask: ask.clone(),
                };
                let (state, actions, _) = run(make(), notify);
                assert_eq!(shape(&actions), ["get OnAsked"], "{label}");

                let (mut state, actions, events) =
                    run(state, reply(PARALLEL, level, NOTIFY_ORIGIN));

                let start = only_parallel(&actions);
                assert_eq!(start.origin, ask.origin.origin.lowered_by(level), "{label}");
                assert_eq!(start.meta.sender, sender, "{label}");
                assert_eq!(start.strict, strict, "{label}");
                assert_eq!(main_side(&mut state), before, "{label}");
                assert_quiet(&events, &label);
                let started = logged_once(&events, Level::INFO, "sstp_notify_talk");
                assert_eq!(field(started, "parallel"), Some("true"), "{label}");
                assert_eq!(script_labels(&events), [script_log::event_label("OnAsked")]);
            }
        }
    }
}

/// `Tag` つきの NOTIFY の結果は、今どおり返事が届いた時に決まる。
#[test]
fn a_tagged_notify_is_answered_beside_the_parallel() {
    let notify = Input::SstpNotify {
        event: "OnAsked".to_string(),
        references: Vec::new(),
        ask: post("NOTIFY", true, false, Some("t1")),
    };
    let (state, _, _) = run(steady(active(3, "OnTest")), notify);
    let (state, actions, _) = run(state, reply(PARALLEL, SecurityLevel::Local, NOTIFY_ORIGIN));
    assert_eq!(shape(&actions), ["parallel 10", "get OnHostComplete"]);
    let answered = Completion {
        ticket: PostTicket {
            command: "NOTIFY".into(),
            tag: "t1".into(),
        },
        result: PostResult::Answered,
    };
    assert_eq!(decided_completions(&state, &actions), [answered]);
}

/// 完了の知らせの返事は、列へ入れずに始める。
#[test]
fn a_completion_reply_only_starts_the_parallel() {
    for level in [SecurityLevel::Local, SecurityLevel::External] {
        for (at, make) in STEADY {
            let label = format!("{at} {level:?}");
            let before = main_side(&mut make());
            let ticket = PostTicket {
                command: "SEND".into(),
                tag: "t1".into(),
            };
            let (state, actions, _) = run(make(), Input::PostInvalid { ticket });
            assert_eq!(shape(&actions), ["get OnHostComplete"], "{label}");

            let (mut state, actions, events) = run(state, reply(PARALLEL, level, COMPLETE_EVENT));

            let start = only_parallel(&actions);
            assert_eq!(start.origin, ScriptOrigin::GHOST.lowered_by(level));
            assert_eq!(
                (&start.meta.sender, start.strict),
                (&TalkSender::Runner, false)
            );
            assert!(state.completes.awaiting.is_none(), "{label}");
            assert_eq!(main_side(&mut state), before, "{label}");
            assert_quiet(&events, &label);
            assert_eq!(
                script_labels(&events),
                [script_log::event_label(COMPLETE_EVENT)]
            );
        }
    }
}

/// 完了の知らせの返事は、生きている相なら始め、終了・切り替えの途中なら今どおり捨てて記録する。
#[test]
fn a_completion_reply_follows_the_live_phases() {
    for (label, mut state) in non_steady_states() {
        state.completes.awaiting = Some(SourceEvent {
            id: EventId::HostComplete(Vec::new()),
            references: Vec::new(),
        });
        let live = is_live_phase(&state.phase);
        let before = main_side(&mut state);

        let (mut state, actions, events) =
            run(state, reply(PARALLEL, SecurityLevel::Local, COMPLETE_EVENT));

        assert_eq!(main_side(&mut state), before, "{label}");
        if live {
            only_parallel(&actions);
            assert_not_logged(&events, "host_complete_reply_dropped");
        } else {
            assert!(actions.is_empty(), "{label}");
            assert_eq!(state.next_talk_id, 10, "{label}");
            logged_once(&events, Level::INFO, "host_complete_reply_dropped");
        }
    }
}

/// 印の無い台本は今どおり主のトークになり、記録にパラレルの欄は出ない。
#[test]
fn unmarked_scripts_log_no_parallel_field() {
    const PLAIN: &str = r"\0ふつう\![parallel]\e";
    let (state, actions, events) = run(steady(None), send(PLAIN, post("SEND", false, false, None)));
    assert_eq!(shape(&actions), ["translate"]);
    assert!(matches!(state.phase, Phase::Steady { talk: Some(_) }));
    let started = logged_once(&events, Level::INFO, "sstp_send_started");
    assert_eq!(field(started, "parallel"), None);

    let notify = Input::SstpNotify {
        event: "OnAsked".to_string(),
        references: Vec::new(),
        ask: SstpAsk::mcp_notify(None),
    };
    let (state, _, _) = run(steady(None), notify);
    let (_, actions, events) = run(state, reply(PLAIN, SecurityLevel::Local, NOTIFY_ORIGIN));
    assert_eq!(shape(&actions), ["translate"]);
    let started = logged_once(&events, Level::INFO, "sstp_notify_talk");
    assert_eq!(field(started, "parallel"), None);
}
