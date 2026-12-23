//! 列も完了の控えも空のとき、出口の規則の有無で `step` の結果が変わらないことの檻。
//!
//! 同じ入力の列を、規則を通す本物の `step` と、規則を素通しにした `step_with` の 2 本で流し、
//! 毎回の状態の綴りと一括の綴りを見比べる。

use super::super::translate::{ScriptSource, Translated};
use super::super::translate_test_support::{CHOICE_ID, config, fingerprint, steady_none};
use super::super::{Action, Input, State, current_talk_id, phase_label, step, step_with};
use super::Before;
use crate::msg::{
    ChoiceInput, CloseReason, MouseButton, MouseEventKind, MouseInput, ShioriCall, ShioriOutcome,
};
use crate::talk::{TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use dola::time::testing::at_ms;

type Feed = Box<dyn Fn(&State) -> Input>;

fn without_rules(
    _: &mut State,
    _: Before,
    actions: Vec<Action>,
) -> (Vec<Action>, Option<ScriptSource>) {
    (actions, None)
}

fn shape(action: &Action) -> String {
    match action {
        Action::StartTalk(t) => format!("StartTalk({t:?})"),
        Action::StartParallel(t) => format!("StartParallel({t:?})"),
        Action::ShioriRequest(
            ShioriCall::Get {
                id,
                references,
                status,
            }
            | ShioriCall::Notify {
                id,
                references,
                status,
            },
        ) => format!("Shiori({}, {references:?}, {status:?})", id.as_str()),
        Action::ShioriUnload => "Unload".to_string(),
        Action::ResolveChoice { talk_id, id } => format!("ResolveChoice({}, {id})", talk_id.0),
        Action::CancelChoice { talk_id } => format!("CancelChoice({})", talk_id.0),
        Action::ArmChoiceWake(at) => format!("ArmChoiceWake({at:?})"),
        Action::Notice(n) => format!("Notice({n:?})"),
        Action::Answered(a) => format!("Answered({a:?})"),
        Action::Translate(r) => {
            format!("Translate({:?}, {:?}, {:?})", r.script, r.source, r.status)
        }
        Action::StopSelf => "StopSelf".to_string(),
        Action::RecordBoot => "RecordBoot".to_string(),
        Action::ResourceOutcome { .. } => "ResourceOutcome".to_string(),
        Action::BootDefaultPositions => "BootDefaultPositions".to_string(),
    }
}

fn state_shape(s: &State) -> String {
    format!(
        "{} shown={:?} break={} gap={} last_now={:?}",
        fingerprint(s),
        s.shown.as_ref().map(|shown| shown.talk_id.0),
        s.user_break_talk.is_some(),
        s.talk_gap.is_some(),
        s.last_now,
    )
}

/// 入力の列を流し、毎回の `step` の結果の綴りを返す。列と完了の控えが空のままであることも確かめる。
fn run(start: fn() -> State, feeds: &[Feed], with_rules: bool) -> Vec<String> {
    let cfg = config();
    let mut s = start();
    let mut trace = Vec::new();
    for feed in feeds {
        let input = feed(&s);
        let (next, actions) = if with_rules {
            step(s, input, &cfg)
        } else {
            step_with(s, input, &cfg, without_rules)
        };
        assert!(
            next.waits.is_empty()
                && next.completes.pending.is_empty()
                && next.completes.playing.is_none()
                && next.completes.awaiting.is_none(),
            "列も完了の控えも空のまま"
        );
        let actions: Vec<String> = actions.iter().map(shape).collect();
        trace.push(format!("{} | {actions:?}", state_shape(&next)));
        s = next;
    }
    trace
}

/// 規則の有無で毎回の結果が同じで、筋書きが `last_phase` に着く。
fn assert_same_with_and_without_rules(start: fn() -> State, feeds: &[Feed], last_phase: &str) {
    let with = run(start, feeds, true);
    let without = run(start, feeds, false);
    assert_eq!(with, without);
    let last = with.last().expect("入力が 1 つ以上ある");
    assert!(
        last.starts_with(&format!("phase={last_phase} ")),
        "筋書きが {last_phase} に着く: {last}"
    );
}

fn reply(outcome: fn() -> ShioriOutcome, origin: &'static str) -> Feed {
    Box::new(move |_| Input::ShioriReply {
        outcome: outcome(),
        origin,
    })
}

fn value(script: &'static str, origin: &'static str) -> Feed {
    Box::new(move |_| Input::ShioriReply {
        outcome: ShioriOutcome::Value(script.to_string(), SecurityLevel::Local),
        origin,
    })
}

fn translated(script: &'static str) -> Feed {
    Box::new(move |_| Input::TranslateDone(Ok(Translated::local(script))))
}

fn done(reason: TalkEndReason) -> Feed {
    Box::new(move |s| {
        Input::TalkDone(TalkDone {
            talk_id: current_talk_id(&s.phase).unwrap_or(TalkId(0)),
            reason,
            quit_reserved: false,
        })
    })
}

fn tick(now: i64) -> Feed {
    Box::new(move |_| Input::Tick { now: at_ms(now) })
}

fn double_click() -> Feed {
    Box::new(|_| {
        Input::Mouse(MouseInput {
            scope: 0,
            x: 10,
            y: 20,
            region: None,
            kind: MouseEventKind::DoubleClick {
                button: MouseButton::Left,
            },
        })
    })
}

fn talk_started_by_pump() -> Vec<Feed> {
    vec![
        tick(2_000),
        value("\\h元の台詞\\e", "OnSecondChange"),
        translated("\\h最終の台詞\\e"),
    ]
}

#[test]
fn boot_is_unchanged_by_the_rules() {
    let feeds = vec![
        Box::new(|_: &State| Input::Boot) as Feed,
        reply(|| ShioriOutcome::Notified, "test"),
        reply(|| ShioriOutcome::NoContent, "test"),
        value("\\h挨拶\\e", "test"),
        translated("\\h挨拶\\e"),
        reply(|| ShioriOutcome::Notified, "test"),
        done(TalkEndReason::Ended),
        tick(2_000),
        reply(|| ShioriOutcome::NoContent, "OnSecondChange"),
    ];
    assert_same_with_and_without_rules(State::initial, &feeds, "Steady");
}

#[test]
fn steady_talks_and_user_break_are_unchanged_by_the_rules() {
    let mut feeds = talk_started_by_pump();
    feeds.extend([
        double_click(),
        value("\\h別の台詞\\e", "OnMouseDoubleClick"),
        translated("\\h別の台詞\\e"),
        Box::new(|s: &State| Input::UserBreak {
            scope: 0,
            talk_id: current_talk_id(&s.phase),
        }) as Feed,
        done(TalkEndReason::Interrupted),
        reply(|| ShioriOutcome::NoContent, "OnBalloonBreak"),
        tick(3_000),
    ]);
    assert_same_with_and_without_rules(steady_none, &feeds, "Steady");
}

#[test]
fn choice_is_unchanged_by_the_rules() {
    let mut feeds = talk_started_by_pump();
    feeds.extend([
        Box::new(|s: &State| Input::ChoiceWaiting {
            talk_id: current_talk_id(&s.phase).unwrap_or(TalkId(0)),
            choice_ids: vec![CHOICE_ID.to_string()],
            display_end: at_ms(3_000),
            timeout_directive: None,
        }) as Feed,
        Box::new(|_: &State| {
            Input::Choice(ChoiceInput {
                id: CHOICE_ID.to_string(),
                label: "選択その1".to_string(),
                scope: 0,
                references: Vec::new(),
            })
        }),
        reply(|| ShioriOutcome::NoContent, "OnChoiceSelectEx"),
        value("\\h答え\\e", "OnChoiceSelect"),
        translated("\\h答え\\e"),
        done(TalkEndReason::Ended),
    ]);
    assert_same_with_and_without_rules(steady_none, &feeds, "Steady");
}

#[test]
fn exit_is_unchanged_by_the_rules() {
    let mut feeds = talk_started_by_pump();
    feeds.extend([
        Box::new(|_: &State| Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        }) as Feed,
        done(TalkEndReason::Ended),
        value("\\hさようなら\\e", "OnClose"),
        translated("\\hさようなら\\e"),
        done(TalkEndReason::Ended),
        reply(|| ShioriOutcome::Unloaded, "Unload"),
    ]);
    assert_same_with_and_without_rules(
        steady_none,
        &feeds,
        phase_label(&super::super::Phase::Stopped),
    );
}
