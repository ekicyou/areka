//! パラレルの 1 本の開始が状態に触らないことと、出口の決まりの当て分け。

use super::super::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use super::super::translate::{ScriptSource, TranslateWait, Translated};
use super::super::translate_test_support::{active, config, fingerprint, steady, steady_none};
use super::super::wait_queue::Waiting;
use super::super::{
    ChoicePhase, ChoiceState, Input, other_ghost, script_log, start_talk, step, talk_origin,
    talk_spoken, translate,
};
use super::{Action, ScriptOrigin, StartTalk, State, TalkId, start_if};
use crate::events::SourceEvent;
use crate::msg::{EventId, KanadeConfig, ShioriOutcome};
use crate::status::ExecutionStatus;
use crate::talk::{TalkRunner, TalkSender};
use areka_talk::{AppendHead, SecurityLevel};
use dola::time::testing::at_ms;
use tracing::Level;

const PARALLEL: &str = r"\![parallel]\0\s[5]\_w[300]\s[0]\e";

fn begin(state: &mut State) -> Action {
    let Ok((talk_id, action)) = start_if(state, PARALLEL.to_string(), ScriptOrigin::MCP_NOTIFY)
    else {
        panic!("印で始まる台本はパラレルの 1 本のはず");
    };
    let Action::StartParallel(start) = &action else {
        panic!("主のトークの開始とは別の種類のはず");
    };
    assert_eq!((start.talk_id, start.script.as_str()), (talk_id, PARALLEL));
    assert_eq!(start.origin, ScriptOrigin::MCP_NOTIFY, "渡した出どころ");
    action
}

fn only_parallel(actions: Vec<Action>) -> StartTalk {
    let len = actions.len();
    match actions.into_iter().next() {
        Some(Action::StartParallel(start)) if len == 1 => start,
        _ => panic!("パラレルの開始だけが返るはず（{len} 件）"),
    }
}

fn waiting_choice(talk_id: u64) -> ChoiceState {
    ChoiceState {
        talk_id: TalkId(talk_id),
        since: TalkId(talk_id),
        candidates: vec!["選択1".to_string()],
        deadline: Some(at_ms(9_000)),
        timeout_directive: None,
        reached: true,
        phase: ChoicePhase::Waiting,
    }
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

fn record(script: &str, event: &str) -> (String, String) {
    (script.to_string(), script_log::event_label(event))
}

fn mouse_enter() -> SourceEvent {
    SourceEvent {
        id: EventId::Static("OnMouseEnter"),
        references: vec!["1".to_string()],
    }
}

#[test]
fn a_parallel_start_takes_only_a_number() {
    let choosing = State {
        choice: Some(waiting_choice(7)),
        prev_talk: Some(TalkId(6)),
        ..steady(active(7, "OnTest"))
    };
    for (label, mut state) in [
        ("話していない", steady_none()),
        ("話している", steady(active(7, "OnTest"))),
        ("選択肢の待ち", choosing),
    ] {
        let number = state.next_talk_id;
        let status = ExecutionStatus::derive(&state.snapshot());
        // 番号だけ進んだ姿を期待値にする。
        state.next_talk_id = number + 1;
        let expected = fingerprint(&state);
        state.next_talk_id = number;

        let action = begin(&mut state);

        assert!(
            matches!(&action, Action::StartParallel(s) if s.talk_id == TalkId(number)),
            "{label}"
        );
        assert_eq!(fingerprint(&state), expected, "{label}");
        assert_eq!(
            ExecutionStatus::derive(&state.snapshot()),
            status,
            "{label}: Status"
        );
        assert!(state.choice_left.is_none(), "{label}: 引き継ぎの控え");
        if let Some(ledger) = &state.choice {
            assert_eq!(
                (ledger.talk_id, ledger.deadline, ledger.reached),
                (TalkId(7), Some(at_ms(9_000)), true),
                "{label}: 帳簿の中身"
            );
        }
    }
}

#[test]
fn numbers_are_shared_with_main_talks() {
    let mut state = steady_none();
    let main = |state: &mut State| {
        start_talk(state, "OnTest", r"\e".to_string(), ScriptOrigin::GHOST)
            .0
            .0
    };
    let first = main(&mut state);
    let Action::StartParallel(parallel) = begin(&mut state) else {
        unreachable!()
    };
    let last = main(&mut state);
    assert_eq!((parallel.talk_id.0, last), (first + 1, first + 2));
}

#[test]
fn only_a_leading_mark_splits_off() {
    for script in [
        "",
        r"\0ふつう\e",
        r"\0\![parallel]\s[5]\e",
        r"\![parallel,1]\s[5]\![parallel,0]\e",
    ] {
        let mut state = steady(active(7, "OnTest"));
        let before = fingerprint(&state);
        let back = start_if(&mut state, script.to_string(), ScriptOrigin::GHOST).err();
        assert_eq!(back.as_deref(), Some(script), "台本をそのまま返す");
        assert_eq!(fingerprint(&state), before, "{script}: 番号も取らない");
    }
}

/// 返事の側の決まり: 出どころと送り手は載り、元のイベントは載らず、翻訳へ預けない。
#[test]
fn reply_rules_lower_the_origin_and_skip_translation() {
    let mut state = State {
        reply_source: Some(mouse_enter()),
        ..steady(active(7, "OnTest"))
    };
    let input = Input::ShioriReply {
        outcome: ShioriOutcome::Value(PARALLEL.to_string(), SecurityLevel::External),
        origin: "OnMouseEnter",
    };
    let replied = translate::before(&mut state, &input);
    let heard = replied
        .talk_source()
        .as_ref()
        .and_then(talk_spoken::heard_of);
    assert!(heard.is_some(), "元のイベントは分かっている");

    let mut actions = vec![begin(&mut state)];
    let events = capture(|| {
        talk_spoken::stamp_heard(heard, &mut actions);
        actions = talk_origin::stamp(replied.reply_origin(), std::mem::take(&mut actions));
        other_ghost::stamp_sender(Some(TalkSender::Ghost("い".to_string())), &mut actions);
        actions = translate::after(&mut state, replied, std::mem::take(&mut actions));
    });

    let start = only_parallel(actions);
    assert!(state.translate.is_none(), "翻訳へ預けない");
    assert_not_logged(&events, "translate_begin");
    assert_eq!(
        start.origin,
        ScriptOrigin::GHOST.lowered_by(SecurityLevel::External)
    );
    let lowered = logged_once(&events, Level::INFO, "script_security_lowered");
    assert_eq!(
        lowered.fields.get("talk_id"),
        Some(&start.talk_id.0.to_string())
    );
    assert_eq!(start.meta.sender, TalkSender::Ghost("い".to_string()));
    assert!(start.meta.heard.is_none(), "喋った中身の材料は載せない");
}

/// `step` の出口の決まり: 実行役と台本の記録は当たり、喋った中身・バルーンのイベントの控え・待ちの引き継ぎは当たらない。
///
/// 出口だけを通すため、預けた一括を翻訳の結果で返す道に載せる。
#[test]
fn step_exit_rules_split_by_kind() {
    let config = KanadeConfig {
        ghost_name: "あ".to_string(),
        read_append: |_| {
            Some(AppendHead {
                choice_ids: Vec::new(),
                choice_timeout: None,
            })
        },
        ..config()
    };
    let mut state = steady(active(7, "OnTest"));
    let action = begin(&mut state);
    state.choice_left = Some(waiting_choice(6));
    state.translate = Some(TranslateWait {
        talk_id: TalkId(7),
        source: ScriptSource::Event(mouse_enter()),
        deferred: vec![action],
    });

    let mut out = None;
    let events = capture(|| {
        let done = Input::TranslateDone(Ok(Translated::local(r"\0訳\e")));
        out = Some(step(state, done, &config));
    });
    let (state, actions) = out.expect("一歩の結果");
    let start = only_parallel(actions);

    assert_eq!(start.script, PARALLEL);
    let runner = TalkRunner {
        name: "あ".to_string(),
        place: None,
    };
    assert_eq!(start.meta.runner, runner);
    assert_eq!(script_records(&events), [record(PARALLEL, "OnMouseEnter")]);

    assert!(start.meta.spoken.is_none() && state.spoken.is_none());
    assert!(state.shown.is_none(), "バルーンのイベントの控えを替えない");
    assert!(start.meta.choice_carry.is_none() && state.choice.is_none());
}

/// 同じ一歩で待ちの列の台本も始まるとき、記録の語はそれぞれの出どころになる。
///
/// 出口だけを通すため、預けた一括を翻訳の結果で返す道に載せる。
#[test]
fn a_queued_script_started_in_the_same_step_keeps_its_own_label() {
    const QUEUED: &str = r"\0待った\e";
    let translated = |script: &str| Input::TranslateDone(Ok(Translated::local(script)));
    for translate in [false, true] {
        let mut state = steady_none();
        let action = begin(&mut state);
        state.translate = Some(TranslateWait {
            talk_id: TalkId(4),
            source: ScriptSource::Event(mouse_enter()),
            deferred: vec![action],
        });
        state.waits.push(Waiting {
            script: QUEUED.to_string(),
            label: "OnQueued",
            origin: ScriptOrigin::GHOST,
            sender: TalkSender::Runner,
            strict: false,
            source: ScriptSource::Event(SourceEvent {
                id: EventId::Static("OnQueued"),
                references: Vec::new(),
            }),
            translate,
            command: "",
            tagged: false,
            ticket: None,
        });

        let mut out = None;
        let events = capture(|| out = Some(step(state, translated(r"\0訳\e"), &config())));
        let (state, actions) = out.expect("一歩の結果");

        let mut expected = vec![record(PARALLEL, "OnMouseEnter")];
        if translate {
            assert!(matches!(
                actions.as_slice(),
                [Action::StartParallel(_), Action::Translate(_)]
            ));
            assert_eq!(script_records(&events), expected, "訳す: 預けた一歩");

            let events = capture(|| drop(step(state, translated(QUEUED), &config())));
            assert_eq!(
                script_records(&events),
                [record(QUEUED, "OnQueued")],
                "訳す: 結果の一歩"
            );
        } else {
            assert!(matches!(
                actions.as_slice(),
                [Action::StartParallel(_), Action::StartTalk(_)]
            ));
            expected.push(record(QUEUED, "OnQueued"));
            assert_eq!(script_records(&events), expected, "訳さない");
        }
    }
}
