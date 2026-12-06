//! 再生中の控えの決着と、列の先頭の再生・完了の送出の筋書き。`step` に入力を順に与えて確かめる。

use super::super::host_complete::{Completion, PostResult};
use super::super::log_capture::{CapturedEvent, assert_not_logged, logged_once, step_capturing};
use super::super::script_log;
use super::super::sstp::SstpAsk;
use super::super::talk_gap::take_outcome;
use super::super::translate::Translated;
use super::super::translate_test_support::{
    boot_until_greeting_deferred, boot_until_greeting_playing, config, decided_completions, steady,
};
use super::super::{Action, Input, Phase, State, current_talk_id, step};
use crate::change::TalkGap;
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::{EventId, MouseButton, MouseEventKind, MouseInput, ShioriCall, ShioriOutcome};
use crate::status::ExecutionStateUpdate;
use crate::talk::{TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use tracing::Level;

fn send(tag: Option<&str>) -> Input {
    Input::SstpSend {
        script: "\\h頼まれた台本\\e".into(),
        ask: SstpAsk::post(
            PostOptions {
                nobreak: false,
                notranslate: true,
                strict: false,
            },
            tag.map(str::to_string),
            "SEND",
        ),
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

fn pending(s: &State) -> Vec<Completion> {
    s.completes.pending.iter().cloned().collect()
}

fn done(talk_id: TalkId, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id,
        reason,
        quit_reserved: false,
    })
}

/// 定常で `tag` の付いた（`None` なら付かない）SEND のトークを始める。
fn playing(tag: Option<&str>) -> (State, TalkId) {
    let (s, _) = step(steady(None), send(tag), &config());
    let talk_id = current_talk_id(&s.phase).expect("SEND のトークが流れている");
    assert_eq!(s.completes.playing, tag.map(|tag| (talk_id, ticket(tag))));
    (s, talk_id)
}

fn assert_decided_once(events: &[CapturedEvent], outcome: &str) {
    let line = logged_once(events, Level::INFO, "host_complete_decided");
    assert_eq!(
        line.fields.get("outcome").map(String::as_str),
        Some(outcome)
    );
}

#[test]
fn tagged_talk_that_runs_to_the_end_is_completed() {
    for reason in [TalkEndReason::Ended, TalkEndReason::Quit] {
        let (s, talk_id) = playing(Some("t1"));
        let (s, actions, events) = step_capturing(s, done(talk_id, reason), &config());
        assert_eq!(s.completes.playing, None);
        assert_decided_once(&events, "completed");
        if reason == TalkEndReason::Ended {
            assert_eq!(
                decided_completions(&s, &actions),
                vec![completion("t1", PostResult::Completed)]
            );
        }
    }
}

#[test]
fn tagged_talk_replaced_by_another_tagged_talk_is_interrupted() {
    let (s, old) = playing(Some("t1"));
    let (s, actions, events) = step_capturing(s, send(Some("t2")), &config());
    let new = current_talk_id(&s.phase).expect("新しいトークが流れている");
    assert_ne!(new, old);
    assert_eq!(
        decided_completions(&s, &actions),
        vec![completion("t1", PostResult::Interrupted)]
    );
    assert_eq!(s.completes.playing, Some((new, ticket("t2"))));
    assert_decided_once(&events, "interrupted");
}

#[test]
fn tagged_talk_cut_by_an_event_reply_is_interrupted() {
    let (s, talk_id) = playing(Some("t1"));
    let (s, actions) = step(
        s,
        Input::Mouse(MouseInput {
            scope: 0,
            x: 10,
            y: 20,
            region: None,
            kind: MouseEventKind::DoubleClick {
                button: MouseButton::Left,
            },
        }),
        &config(),
    );
    assert!(matches!(actions.as_slice(), [Action::ShioriRequest(_)]));
    assert!(pending(&s).is_empty(), "流れ続けている間は決めない");
    assert_eq!(s.completes.playing, Some((talk_id, ticket("t1"))));

    let (s, actions, events) = step_capturing(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Value("\\h答え\\e".into(), SecurityLevel::Local),
            origin: "OnMouseDoubleClick",
        },
        &config(),
    );
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    assert_eq!(pending(&s), vec![completion("t1", PostResult::Interrupted)]);
    assert_eq!(s.completes.playing, None);
    assert_decided_once(&events, "interrupted");

    let (s, actions) = step(
        s,
        Input::TranslateDone(Ok(Translated::local("\\h答え\\e"))),
        &config(),
    );
    assert_eq!(
        decided_completions(&s, &actions),
        vec![completion("t1", PostResult::Interrupted)],
        "決まった結果は 1 度だけ"
    );
}

#[test]
fn tagged_talk_broken_by_user_is_interrupted() {
    let (s, talk_id) = playing(Some("t1"));
    let (s, _) = step(
        s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk_id),
        },
        &config(),
    );
    assert!(pending(&s).is_empty(), "止まった知らせが来るまでは決めない");
    assert_eq!(s.completes.playing, Some((talk_id, ticket("t1"))));

    let (s, _, events) = step_capturing(s, done(talk_id, TalkEndReason::Interrupted), &config());
    assert_eq!(pending(&s), vec![completion("t1", PostResult::Interrupted)]);
    assert_eq!(s.completes.playing, None);
    assert_decided_once(&events, "interrupted");
}

#[test]
fn talk_without_a_note_notifies_nothing_when_cut_or_ended() {
    let (s, first) = playing(None);
    let (s, _, replaced) = step_capturing(s, send(None), &config());
    let second = current_talk_id(&s.phase).expect("新しいトークが流れている");
    assert_ne!(second, first);
    let (s, _, broken) = step_capturing(s, done(second, TalkEndReason::Interrupted), &config());
    assert!(pending(&s).is_empty());
    assert_eq!(s.completes.playing, None);
    assert_not_logged(&replaced, "host_complete_decided");
    assert_not_logged(&broken, "host_complete_decided");
}

fn post(script: &str, tag: Option<&str>, nobreak: bool, notranslate: bool) -> Input {
    Input::SstpSend {
        script: script.into(),
        ask: SstpAsk::post(
            PostOptions {
                nobreak,
                notranslate,
                strict: false,
            },
            tag.map(str::to_string),
            "SEND",
        ),
    }
}

fn reply(origin: &'static str, script: &str) -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Value(script.into(), SecurityLevel::Local),
        origin,
    }
}

fn translated(script: &str) -> Input {
    Input::TranslateDone(Ok(Translated::local(script)))
}

/// 何も起こさない入力（往復の無い一括で終わる）。
fn nudge() -> Input {
    Input::ExecutionState(ExecutionStateUpdate::NoUserBreak(false))
}

/// 一括の綴り: 再生の開始は台本、`OnHostComplete` は `Tag`・`Status`・Reference、GET はイベント名。
fn shape(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            Action::StartTalk(start) => format!("StartTalk({})", start.script),
            Action::ShioriRequest(ShioriCall::Get { id, references, .. })
                if matches!(id, EventId::HostComplete(_)) =>
            {
                let extra: Vec<&str> = id
                    .extra_headers()
                    .iter()
                    .map(|(_, value)| value.as_str())
                    .collect();
                format!("HostComplete({}, {references:?})", extra.join(" "))
            }
            Action::ShioriRequest(ShioriCall::Get { id, .. }) => format!("Get({})", id.as_str()),
            Action::Translate(_) => "Translate".to_string(),
            other => format!("{:?}", std::mem::discriminant(other)),
        })
        .collect()
}

fn host_complete(tag: &str, outcome: &str) -> String {
    format!("HostComplete({tag} 200, [\"SEND\", \"{outcome}\"])")
}

fn start(script: &str) -> String {
    format!("StartTalk({script})")
}

fn queued(s: &State) -> Vec<String> {
    s.waits.entries().map(|w| w.script.clone()).collect()
}

/// `first` のトークを最後まで流し、一括の綴りと続きの状態を返す。
fn end(s: State, talk_id: TalkId) -> (State, Vec<String>) {
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Ended), &config());
    (s, shape(&actions))
}

fn now_playing(s: &State) -> TalkId {
    current_talk_id(&s.phase).expect("トークが流れている")
}

#[test]
fn send_into_a_tagged_talk_plays_first_and_the_completion_reply_waits() {
    let cfg = config();
    let (s, _) = playing(Some("t7"));
    let (s, actions) = step(s, post("\\h割り込み\\e", Some("t8"), false, false), &cfg);
    assert_eq!(shape(&actions), ["Translate"]);
    let second = now_playing(&s);

    let (s, actions) = step(s, translated("\\h割り込み\\e"), &cfg);
    assert_eq!(
        shape(&actions),
        [start("\\h割り込み\\e"), host_complete("t7", "interrupted")],
        "割り込んだトークの再生の開始が完了の知らせより先"
    );
    assert!(s.completes.awaiting.is_some());

    let (s, actions) = step(s, reply("OnHostComplete", "\\h返事\\e"), &cfg);
    assert!(actions.is_empty());
    assert_eq!(now_playing(&s), second, "割り込んだトークは切られない");
    assert_eq!(queued(&s), ["\\h返事\\e"]);

    let (s, shape_done) = end(s, second);
    assert_eq!(shape_done, ["Translate"]);
    let (s, actions) = step(s, translated("\\h返事\\e"), &cfg);
    assert_eq!(
        shape(&actions),
        [start("\\h返事\\e"), host_complete("t8", "completed")]
    );
    assert!(s.waits.is_empty());
    assert!(s.completes.pending.is_empty());
}

#[test]
fn user_break_sends_balloon_break_first_and_both_reply_scripts_play() {
    let cfg = config();
    let (s, talk_id) = playing(Some("t1"));
    let (s, _) = step(
        s,
        Input::UserBreak {
            scope: 0,
            talk_id: Some(talk_id),
        },
        &cfg,
    );
    let (s, actions) = step(s, done(talk_id, TalkEndReason::Interrupted), &cfg);
    assert_eq!(shape(&actions), ["Get(OnBalloonBreak)"]);

    let (s, actions) = step(s, reply("OnBalloonBreak", "\\h中断の返事\\e"), &cfg);
    assert_eq!(shape(&actions), ["Translate"]);
    let (s, actions) = step(s, translated("\\h中断の返事\\e"), &cfg);
    assert_eq!(
        shape(&actions),
        [
            start("\\h中断の返事\\e"),
            host_complete("t1", "interrupted")
        ]
    );
    let break_talk = now_playing(&s);

    let (s, actions) = step(s, reply("OnHostComplete", "\\h完了の返事\\e"), &cfg);
    assert!(actions.is_empty());
    assert_eq!(now_playing(&s), break_talk);
    let (s, shape_done) = end(s, break_talk);
    assert_eq!(shape_done, ["Translate"]);
    let (_, actions) = step(s, translated("\\h完了の返事\\e"), &cfg);
    assert_eq!(shape(&actions), [start("\\h完了の返事\\e")]);
}

#[test]
fn nobreak_sends_start_one_by_one_in_the_order_they_came() {
    let cfg = config();
    let (mut s, _) = playing(None);
    for script in ["\\h1\\e", "\\h2\\e", "\\h3\\e"] {
        let (next, actions) = step(s, post(script, None, true, true), &cfg);
        assert!(actions.is_empty(), "流れているトークを切らない");
        s = next;
    }
    assert_eq!(queued(&s), ["\\h1\\e", "\\h2\\e", "\\h3\\e"]);
    for script in ["\\h1\\e", "\\h2\\e", "\\h3\\e"] {
        let talk_id = now_playing(&s);
        let (next, actions) = end(s, talk_id);
        assert_eq!(actions, [start(script)]);
        s = next;
    }
    assert!(s.waits.is_empty());
    let talk_id = now_playing(&s);
    let (_, actions) = end(s, talk_id);
    assert!(actions.is_empty(), "列が空なら何も始めない");
}

#[test]
fn interrupting_talks_leave_the_queue_as_is_and_it_continues_from_the_head() {
    let cfg = config();
    let (s, _) = playing(None);
    let (s, _) = step(s, post("\\h1\\e", Some("q1"), true, true), &cfg);
    let (s, _) = step(s, post("\\h2\\e", None, true, true), &cfg);
    let before: Vec<_> = s.waits.entries().cloned().collect();

    let (s, actions) = step(s, post("\\h割り込み\\e", None, false, true), &cfg);
    assert_eq!(shape(&actions), [start("\\h割り込み\\e")]);
    assert_eq!(s.waits.entries().cloned().collect::<Vec<_>>(), before);

    let (s, actions) = step(
        s,
        Input::Mouse(MouseInput {
            scope: 0,
            x: 10,
            y: 20,
            region: None,
            kind: MouseEventKind::DoubleClick {
                button: MouseButton::Left,
            },
        }),
        &cfg,
    );
    assert_eq!(shape(&actions), ["Get(OnMouseDoubleClick)"]);
    let (s, _) = step(s, reply("OnMouseDoubleClick", "\\h答え\\e"), &cfg);
    let (s, actions) = step(s, translated("\\h答え\\e"), &cfg);
    assert_eq!(shape(&actions), [start("\\h答え\\e")]);
    assert_eq!(s.waits.entries().cloned().collect::<Vec<_>>(), before);

    let talk_id = now_playing(&s);
    let (s, actions) = end(s, talk_id);
    assert_eq!(actions, [start("\\h1\\e")]);
    let first = now_playing(&s);
    assert_eq!(s.completes.playing, Some((first, ticket("q1"))));
    let (_, actions) = end(s, first);
    assert_eq!(
        actions,
        [start("\\h2\\e"), host_complete("q1", "completed")]
    );
}

#[test]
fn nobreak_send_into_an_empty_queue_starts_in_the_same_step() {
    let cfg = config();
    let (s, actions) = step(steady(None), post("\\hすぐ\\e", None, true, true), &cfg);
    assert_eq!(shape(&actions), [start("\\hすぐ\\e")]);
    assert!(s.waits.is_empty());

    let (s, actions) = step(
        steady(None),
        post("\\h訳す\\e", Some("t1"), true, false),
        &cfg,
    );
    assert_eq!(
        shape(&actions),
        ["Translate"],
        "翻訳に通す台本は翻訳の依頼 1 つ"
    );
    let talk_id = now_playing(&s);
    assert_eq!(s.completes.playing, Some((talk_id, ticket("t1"))));
    let (_, actions) = step(s, translated("\\h訳した\\e"), &cfg);
    assert_eq!(shape(&actions), [start("\\h訳した\\e")]);
}

#[test]
fn talk_started_from_the_queue_is_logged_with_the_label_of_its_source() {
    let cfg = config();
    let (s, talk_id) = playing(None);
    let (s, _) = step(s, post("\\h待った\\e", None, true, true), &cfg);
    let (_, _, events) = step_capturing(s, done(talk_id, TalkEndReason::Ended), &cfg);
    let labels: Vec<_> = events
        .iter()
        .filter(|e| e.target == script_log::TARGET)
        .map(|e| e.fields.get("label").cloned().unwrap_or_default())
        .collect();
    assert_eq!(labels, [script_log::SSTP_SEND_LABEL]);
    logged_once(&events, Level::INFO, "wait_queue_started");
}

#[test]
fn operation_waiting_for_a_talk_gap_takes_the_gap_before_the_queue() {
    let cfg = config();
    let (s, talk_id) = playing(None);
    let (s, _) = step(s, post("\\h待った\\e", None, true, true), &cfg);
    let (s, actions) = step(s, Input::AwaitTalkGap { raise: None }, &cfg);
    assert!(actions.is_empty());

    let (s, actions) = end(s, talk_id);
    assert!(actions.is_empty(), "待つ操作が在る間は列を始めない");
    assert!(
        s.talk_gap.as_ref().is_some_and(|w| w.outcome.is_some()),
        "切れ目は操作が受けた"
    );
    // 結果が決まって殻が取り出す前（同じ依頼の処理の続きの step）も列を始めない。
    let (mut s, actions) = step(s, nudge(), &cfg);
    assert!(actions.is_empty());
    assert_eq!(queued(&s), ["\\h待った\\e"]);

    assert_eq!(
        take_outcome(&mut s),
        Some(TalkGap::Reached {
            marked: None,
            script: None,
        })
    );
    let (_, actions) = step(s, nudge(), &cfg);
    assert_eq!(
        shape(&actions),
        [start("\\h待った\\e")],
        "待ちが消えた後に続く"
    );
}

#[test]
fn nobreak_send_during_the_boot_greeting_starts_after_the_greeting() {
    let cfg = config();
    let s = boot_until_greeting_playing(&cfg);
    let greeting = now_playing(&s);
    let (s, actions) = step(s, post("\\h挨拶の後\\e", None, true, true), &cfg);
    assert!(actions.is_empty());
    assert_eq!(queued(&s), ["\\h挨拶の後\\e"]);
    let (s, actions) = step(s, done(greeting, TalkEndReason::Ended), &cfg);
    assert_eq!(shape(&actions[..1]), [start("\\h挨拶の後\\e")]);
    assert!(
        matches!(
            &actions[1..],
            [Action::Notice(
                crate::change::KanadeNotice::BootTalkEnded { .. }
            )]
        ),
        "挨拶が次のトークに替わったので起動の台詞の終わりが続く"
    );
    assert!(s.waits.is_empty());
}

#[test]
fn completions_decided_while_booting_are_held_until_steady() {
    let cfg = config();
    let s = boot_until_greeting_deferred(&cfg);
    let (s, actions) = step(s, post("\\h捨てる\\e", Some("t1"), false, true), &cfg);
    assert!(actions.is_empty(), "起動の途中は送らない");
    assert_eq!(s.completes.pending.len(), 1);
    let (s, a) = step(s, translated("\\h挨拶\\e"), &cfg);
    let mut sent = shape(&a);
    let (s, a) = step(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Notified,
            origin: "test",
        },
        &cfg,
    );
    sent.extend(shape(&a));
    assert!(matches!(s.phase, Phase::Steady { talk: Some(_) }));
    assert_eq!(
        sent.iter()
            .filter(|a| a.starts_with("HostComplete"))
            .cloned()
            .collect::<Vec<_>>(),
        ["HostComplete(t1 204, [\"SEND\"])"]
    );
    assert!(s.completes.pending.is_empty());
}
