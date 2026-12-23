//! 定常と選択肢の返事がパラレルの 1 本だったときの分け（最上位の `step` から通す）。
//!
//! 主のトークの側の期待値は、同じ状態へ台本の無い返事を入れた結果から取る。

use super::test_support::{choice_input_of, steady_with_ledger};
use crate::anchor_input::AnchorInput;
use crate::change::{GapRaise, MarkedEnd, ShioriMethod, TalkGap};
use crate::host_post::PostOptions;
use crate::msg::{
    ClickButton, KanadeConfig, MouseEventKind, MouseInput, ShioriCall, ShioriOutcome,
};
use crate::other_ghost::OtherGhostId;
use crate::schedule::balloon_events::ShownTalk;
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use crate::schedule::sstp::{SAKURASCRIPT_TOOL, SstpAsk};
use crate::schedule::translate::Translated;
use crate::schedule::translate_test_support::{active, config, fingerprint, steady, warn_or_above};
use crate::schedule::{
    Action, CascadeNext, ChoicePhase, Input, Phase, State, current_talk_id, script_log, step,
    talk_gap,
};
use crate::status::ExecutionStatus;
use crate::talk::{
    ScriptOrigin, StartTalk, TalkDone, TalkEndReason, TalkId, TalkRunner, TalkSender,
};
use areka_talk::SecurityLevel;
use std::sync::Arc;
use tracing::Level;

const PARALLEL: &str = r"\![parallel]\0\s[5]\_w[300]\s[0]\e";
const CHOICE: &str = "選択1";
const MAIN: TalkId = TalkId(3);

fn run_with(
    state: State,
    input: Input,
    config: &KanadeConfig,
) -> (State, Vec<Action>, Vec<CapturedEvent>) {
    let mut out = None;
    let events = capture(|| out = Some(step(state, input, config)));
    let (state, actions) = out.expect("一歩の結果");
    (state, actions, events)
}

fn run(state: State, input: Input) -> (State, Vec<Action>, Vec<CapturedEvent>) {
    run_with(state, input, &config())
}

fn reply(outcome: ShioriOutcome, origin: &'static str) -> Input {
    Input::ShioriReply { outcome, origin }
}

fn parallel_reply(origin: &'static str) -> Input {
    reply(
        ShioriOutcome::Value(PARALLEL.to_string(), SecurityLevel::Local),
        origin,
    )
}

fn done(talk_id: TalkId, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id,
        reason,
        quit_reserved: false,
    })
}

/// 一括の並びの綴り。
fn shape(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            Action::StartTalk(start) => format!("talk {}", start.talk_id.0),
            Action::StartParallel(start) => format!("parallel {}", start.talk_id.0),
            Action::ResolveChoice { talk_id, id } => format!("resolve {} {id}", talk_id.0),
            Action::CancelChoice { talk_id } => format!("cancel {}", talk_id.0),
            Action::ShioriRequest(ShioriCall::Get { id, .. }) => format!("get {}", id.as_str()),
            Action::Translate(_) => "translate".to_string(),
            Action::Answered(_) => "answered".to_string(),
            _ => "other".to_string(),
        })
        .collect()
}

/// 番号の数え手を除いた、主のトークの側の状態の綴り。
fn main_side(mut state: State) -> String {
    state.next_talk_id = 0;
    let ledger = state.choice.as_ref().map(|ledger| {
        (
            ledger.talk_id,
            ledger.deadline,
            super::choice_phase_label(&ledger.phase),
        )
    });
    format!(
        "{} ledger={ledger:?} left={} waits={} anchor={:?} click={:?} shown={:?} status={:?}",
        fingerprint(&state),
        state.choice_left.is_some(),
        state.waits.entries().count(),
        state.anchor,
        state.mouse_click,
        state.shown,
        ExecutionStatus::derive(&state.snapshot()),
    )
}

fn parallel_of(actions: &[Action]) -> &StartTalk {
    actions
        .iter()
        .find_map(|action| match action {
            Action::StartParallel(start) => Some(start),
            _ => None,
        })
        .expect("パラレルの開始")
}

fn script_records(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter(|e| e.target == script_log::TARGET)
        .map(|e| {
            (
                e.message.clone().unwrap_or_default(),
                e.fields.get("label").cloned().unwrap_or_default(),
            )
        })
        .collect()
}

fn shown(talk_id: TalkId, origin: ScriptOrigin, sender: TalkSender) -> ShownTalk {
    ShownTalk {
        talk_id,
        script: r"\0元のトーク\e".to_string(),
        origin,
        sender,
        close_sent: false,
        timeout_sent: false,
        timeout_pending: false,
    }
}

fn ledger(phase: ChoicePhase) -> State {
    steady_with_ledger(MAIN, 10, &[CHOICE], phase)
}

fn cascading(next: Option<CascadeNext>) -> State {
    ledger(ChoicePhase::Cascading {
        choice_id: CHOICE.to_string(),
        next,
    })
}

/// 置き換える出どころでも置き換えない出どころでも、話していてもいなくても、すぐに始めて主のトークに触らない。
#[test]
fn a_steady_reply_only_starts_the_parallel() {
    type Make = fn() -> State;
    let states: [(&str, Make); 3] = [
        ("話していない", || steady(None)),
        ("話している", || steady(active(3, "OnTest"))),
        ("選択肢の待ち", || ledger(ChoicePhase::Waiting)),
    ];
    for origin in [
        "OnMouseEnter",
        "OnSecondChange",
        "OnShellScaling",
        "OnBalloonScaling",
        "OnRaiseOtherFailure",
        "OnNotifyOtherFailure",
    ] {
        for (label, make) in states {
            let (quiet, none, _) = run(make(), reply(ShioriOutcome::NoContent, origin));
            assert!(none.is_empty(), "{origin} {label}: 台本なしの前提");

            let (state, actions, events) = run(make(), parallel_reply(origin));

            assert_eq!(shape(&actions), ["parallel 10"], "{origin} {label}");
            assert_eq!(state.next_talk_id, 11, "{origin} {label}");
            assert_eq!(main_side(state), main_side(quiet), "{origin} {label}");
            assert!(warn_or_above(&events).is_empty(), "{origin} {label}");
            for dropped in [
                "steady_talk",
                "steady_talk_replace",
                "scale_reply_dropped_while_talking",
                "wait_queue_pushed",
            ] {
                assert_not_logged(&events, dropped);
            }
        }
    }
}

/// アンカーとクリックの段の返事なら、続きの段を送らない。
#[test]
fn an_anchor_or_click_stage_stops_at_the_parallel() {
    let anchor = || {
        Input::Anchor(AnchorInput {
            id: "あいさつ".to_string(),
            text: "挨拶".to_string(),
            scope: 0,
            references: Vec::new(),
        })
    };
    let click = || {
        Input::Mouse(MouseInput {
            scope: 0,
            x: 1,
            y: 2,
            region: None,
            kind: MouseEventKind::ButtonUp {
                button: ClickButton::Left,
                second_of_double: false,
            },
        })
    };
    for (input, origin) in [(anchor(), "OnAnchorSelectEx"), (click(), "OnMouseUp")] {
        let (state, actions, _) = run(steady(active(3, "OnTest")), input);
        assert_eq!(shape(&actions)[0], format!("get {origin}"));

        let (state, actions, _) = run(state, parallel_reply(origin));

        assert_eq!(shape(&actions), ["parallel 10"], "{origin}");
        assert!(state.anchor.is_none() && state.mouse_click.is_none());
        assert_eq!(current_talk_id(&state.phase), Some(MAIN), "{origin}");
        assert_eq!(state.prev_talk, None, "{origin}");
    }
}

/// 選択肢の段の返事なら、残りの段を送らずに待ちを解き、最後の段まで台本が無かったときと同じに閉じる。
#[test]
fn a_choice_stage_reply_resolves_the_wait_beside_the_parallel() {
    let (quiet, none, quiet_events) = run(
        cascading(None),
        reply(ShioriOutcome::NoContent, "OnChoiceSelect"),
    );
    assert_eq!(shape(&none), ["resolve 3 選択1"]);
    let quiet = main_side(quiet);
    let quiet_resolved = logged_once(&quiet_events, Level::INFO, "choice_resolved");

    for (next, origin) in [
        (Some(CascadeNext::Select), "OnChoiceSelectEx"),
        (None, "OnChoiceSelect"),
    ] {
        let (state, actions, events) = run(cascading(next), parallel_reply(origin));

        assert_eq!(
            shape(&actions),
            ["resolve 3 選択1", "parallel 10"],
            "{origin}"
        );
        assert_eq!(main_side(state), quiet, "{origin}");
        let resolved = logged_once(&events, Level::INFO, "choice_resolved");
        assert_eq!(resolved.fields, quiet_resolved.fields, "{origin}");
        assert_not_logged(&events, "choice_cascade_stage");
        assert_not_logged(&events, "steady_talk");
    }
}

/// 時間切れの返事なら、台本が無かったときと同じに待ちを取り消し、トークの終わりで定常へ戻る。
#[test]
fn a_timeout_reply_cancels_the_wait_beside_the_parallel() {
    let waiting = || ledger(ChoicePhase::TimeoutInFlight);
    let (quiet, none, quiet_events) = run(
        waiting(),
        reply(ShioriOutcome::NoContent, "OnChoiceTimeout"),
    );
    assert_eq!(shape(&none), ["cancel 3"]);

    let (state, actions, events) = run(waiting(), parallel_reply("OnChoiceTimeout"));

    assert_eq!(shape(&actions), ["cancel 3", "parallel 10"]);
    assert_eq!(state.prev_talk, None, "主のトークは置き換わっていない");
    assert_eq!(
        logged_once(&events, Level::INFO, "choice_timeout_cancelled").fields,
        logged_once(&quiet_events, Level::INFO, "choice_timeout_cancelled").fields,
    );
    assert_not_logged(&events, "steady_talk");

    let end = || done(MAIN, TalkEndReason::Interrupted);
    let (quiet, _, _) = run(quiet, end());
    let (state, actions, _) = run(state, end());
    assert!(actions.is_empty());
    assert!(matches!(state.phase, Phase::Steady { talk: None }));
    assert_eq!(main_side(state), main_side(quiet));
}

/// 選択肢の `script:` なら、待ちを解いて始め、元のトークの出どころと送り手を写す。
#[test]
fn a_script_choice_starts_the_parallel_with_the_original_sender() {
    let id = format!("script:{PARALLEL}");
    let sender = TalkSender::Tool(SAKURASCRIPT_TOOL.into());
    let external = ScriptOrigin::MCP_SEND.lowered_by(SecurityLevel::External);
    let mut state = steady_with_ledger(MAIN, 10, &[&id], ChoicePhase::Waiting);
    state.shown = Some(shown(MAIN, external, sender.clone()));

    let (state, actions, events) = run(state, Input::Choice(choice_input_of(&id, "見る", &[])));

    let resolved = format!("resolve 3 {id}");
    assert_eq!(
        shape(&actions),
        [resolved.as_str(), "parallel 10", "answered"]
    );
    let start = parallel_of(&actions);
    assert_eq!(start.script, PARALLEL);
    assert_eq!((start.origin, &start.meta.sender), (external, &sender));
    assert_eq!(current_talk_id(&state.phase), Some(MAIN));
    assert!(state.choice.is_none() && state.choice_left.is_none());
    assert_eq!(state.prev_talk, None);
    assert_eq!(
        state.shown,
        Some(shown(MAIN, external, sender)),
        "主のトークの控えのまま"
    );
    let started = logged_once(&events, Level::INFO, "choice_script_started");
    assert_eq!(
        started.fields.get("parallel").map(String::as_str),
        Some("true")
    );

    let (state, _, events) = run(state, done(MAIN, TalkEndReason::Ended));
    assert!(matches!(state.phase, Phase::Steady { talk: None }));
    assert!(
        warn_or_above(&events).is_empty(),
        "元のトークの終わりを知っている"
    );
}

/// 印の無い `script:` の記録に、パラレルの欄は出ない。
#[test]
fn a_script_choice_without_the_mark_logs_no_parallel_field() {
    let mut state = steady_with_ledger(MAIN, 10, &[r"script:\e"], ChoicePhase::Waiting);
    state.shown = Some(shown(MAIN, ScriptOrigin::GHOST, TalkSender::Runner));
    let (_, actions, events) = run(
        state,
        Input::Choice(choice_input_of(r"script:\e", "閉じる", &[])),
    );
    assert_eq!(shape(&actions)[1], "talk 10");
    let started = logged_once(&events, Level::INFO, "choice_script_started");
    assert!(!started.fields.contains_key("parallel"));
}

/// 本物の返事で通した出口の決まり: 出どころ・送り手・実行役・台本の記録は当たり、翻訳と喋った中身は当たらない。
#[test]
fn a_real_reply_passes_the_exit_rules_of_a_parallel() {
    let config = KanadeConfig {
        ghost_name: "あ".to_string(),
        ..config()
    };
    let hello = Input::OtherGhostEvent {
        id: OtherGhostId {
            name: "OnHello".to_string(),
            from: Some(Arc::from("い")),
            level: SecurityLevel::Local,
        },
        references: Vec::new(),
        method: ShioriMethod::Get,
    };
    let mut state = steady(active(3, "OnTest"));
    let main_shown = shown(MAIN, ScriptOrigin::GHOST, TalkSender::Runner);
    state.shown = Some(main_shown.clone());
    let (state, actions, _) = run_with(state, hello, &config);
    assert_eq!(shape(&actions), ["get OnHello"]);

    let answer = reply(
        ShioriOutcome::Value(PARALLEL.to_string(), SecurityLevel::External),
        crate::schedule::other_ghost::OTHER_GHOST_ORIGIN,
    );
    let (state, actions, events) = run_with(state, answer, &config);

    assert_eq!(shape(&actions), ["parallel 10"]);
    let start = parallel_of(&actions);
    assert_eq!(start.origin.level, SecurityLevel::External);
    logged_once(&events, Level::INFO, "script_security_lowered");
    assert_eq!(start.meta.sender, TalkSender::Ghost("い".to_string()));
    let runner = TalkRunner {
        name: "あ".to_string(),
        place: None,
    };
    assert_eq!(start.meta.runner, runner);
    assert_eq!(
        script_records(&events),
        [(PARALLEL.to_string(), script_log::event_label("OnHello"))]
    );

    assert!(state.translate.is_none());
    assert_not_logged(&events, "translate_begin");
    assert!(start.meta.heard.is_none() && start.meta.spoken.is_none());
    assert!(state.spoken.is_none());
    assert_eq!(state.shown, Some(main_shown));
}

/// 中断の返事がパラレルの 1 本なら、同じ一歩で待ちの列の台本も始まり、記録の語はそれぞれの出どころになる。
#[test]
fn a_break_reply_starts_the_parallel_and_then_the_queued_script() {
    const QUEUED: &str = r"\0待った\e";
    for notranslate in [true, false] {
        let options = PostOptions {
            nobreak: true,
            notranslate,
            strict: false,
        };
        let send = Input::SstpSend {
            script: QUEUED.to_string(),
            ask: SstpAsk::post(options, None, "SEND"),
        };
        let mut state = steady(active(3, "OnTest"));
        state.shown = Some(shown(MAIN, ScriptOrigin::GHOST, TalkSender::Runner));
        let (state, actions, _) = run(state, send);
        assert!(actions.is_empty(), "今のトークの後まで待つ");
        let double_click = Input::UserBreak {
            scope: 0,
            talk_id: Some(MAIN),
        };
        let (state, actions, _) = run(state, double_click);
        assert_eq!(shape(&actions), ["cancel 3"]);
        let (state, actions, _) = run(state, done(MAIN, TalkEndReason::Interrupted));
        assert_eq!(shape(&actions), ["get OnBalloonBreak"]);

        let (state, actions, mut events) = run(state, parallel_reply("OnBalloonBreak"));

        assert_eq!(current_talk_id(&state.phase), Some(TalkId(11)), "列の台本");
        assert_eq!(state.waits.entries().count(), 0);
        if notranslate {
            assert_eq!(shape(&actions), ["parallel 10", "talk 11"]);
        } else {
            assert_eq!(shape(&actions), ["parallel 10", "translate"]);
            assert_eq!(
                script_records(&events).len(),
                1,
                "預けた台本はまだ記録しない"
            );
            let (_, actions, rest) =
                run(state, Input::TranslateDone(Ok(Translated::local(QUEUED))));
            assert_eq!(shape(&actions), ["talk 11"]);
            events.extend(rest);
        }
        assert_eq!(
            script_records(&events),
            [
                (
                    PARALLEL.to_string(),
                    script_log::event_label("OnBalloonBreak")
                ),
                (QUEUED.to_string(), script_log::SSTP_SEND_LABEL.to_string()),
            ],
            "notranslate={notranslate}"
        );
    }
}

/// 台詞の切れ目の見張りは、印のイベントの返事を「台詞なし」と数える。
#[test]
fn a_marked_event_reply_counts_as_no_talk() {
    let raise = GapRaise {
        id: "OnShellChanging".to_string(),
        references: Vec::new(),
        method: ShioriMethod::Get,
    };
    let (state, _, _) = run(steady(None), Input::AwaitTalkGap { raise: Some(raise) });
    let (mut state, actions, _) = run(state, parallel_reply("OnShellChanging"));
    assert_eq!(shape(&actions), ["parallel 10"]);
    assert_eq!(
        talk_gap::take_outcome(&mut state),
        Some(TalkGap::Reached {
            marked: Some(MarkedEnd::NoTalk),
            script: None,
        })
    );
}
