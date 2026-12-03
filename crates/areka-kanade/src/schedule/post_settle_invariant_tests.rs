//! post の筋書きを横断する約束（`Tag` ごとの完了の数・切られた側への知らせ・記録の形）。

use super::super::log_capture::{CapturedEvent, step_capturing};
use super::super::script_log;
use super::super::sstp::{NOTIFY_ORIGIN, SstpAsk};
use super::super::translate::Translated;
use super::super::translate_test_support::{
    active, boot_until_greeting_deferred, config, decided_completions, steady,
};
use super::super::{Action, Input, Phase, State, current_talk_id};
use crate::host_post::{COMPLETE_EVENT, PostOptions, PostTicket};
use crate::msg::{
    CloseReason, EventId, MouseButton, MouseEventKind, MouseInput, ShioriCall, ShioriFailure,
    ShioriOutcome,
};
use crate::talk::{TalkDone, TalkEndReason};
use areka_talk::SecurityLevel;
use tracing::Level;

const BODY: &str = "本文の印";
const REFERENCE: &str = "引数の印";
const TAG_MARK: &str = "札の印";

/// post の行方の記録（受け付けた・不正・捨てた・始めた・結果）。
const POST_RECORDS: [&str; 9] = [
    "sstp_send_started",
    "sstp_notify_sent",
    "sstp_notify_talk",
    "sstp_notify_invalid",
    "host_post_dropped",
    "wait_queue_pushed",
    "wait_queue_started",
    "host_complete_decided",
    "host_complete_sent",
];

fn tag(name: &str, tagged: bool) -> Option<String> {
    tagged.then(|| format!("{TAG_MARK}{name}"))
}

fn options(nobreak: bool) -> PostOptions {
    PostOptions {
        nobreak,
        notranslate: false,
        strict: false,
    }
}

fn send(name: &str, tagged: bool, nobreak: bool) -> Input {
    Input::SstpSend {
        script: format!("\\h{BODY}{name}\\e"),
        ask: SstpAsk::post(options(nobreak), tag(name, tagged), "SEND"),
    }
}

fn notify(event: &str, name: &str, tagged: bool, nobreak: bool) -> Input {
    Input::SstpNotify {
        event: event.into(),
        references: vec![format!("{REFERENCE}{name}")],
        ask: SstpAsk::post(options(nobreak), tag(name, tagged), "NOTIFY"),
    }
}

fn value(origin: &'static str, name: &str) -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Value(format!("\\h{BODY}{name}\\e"), SecurityLevel::Local),
        origin,
    }
}

fn done(state: &State, reason: TalkEndReason) -> Input {
    Input::TalkDone(TalkDone {
        talk_id: current_talk_id(&state.phase).expect("トークが流れている"),
        reason,
        quit_reserved: false,
    })
}

fn is_host_complete(action: &Action) -> bool {
    matches!(
        action,
        Action::ShioriRequest(ShioriCall::Get {
            id: EventId::HostComplete(_),
            ..
        })
    )
}

fn last_round_trip(actions: &[Action]) -> Option<&Action> {
    actions.iter().rev().find(|action| {
        matches!(
            action,
            Action::ShioriRequest(_) | Action::ShioriUnload | Action::Translate(_)
        )
    })
}

/// 1 つの筋書きの走り。殻の代わりに翻訳と `OnHostComplete` の往復だけを自分で答える。
struct Run {
    state: Option<State>,
    batches: Vec<Vec<Action>>,
    events: Vec<CapturedEvent>,
}

impl Run {
    fn new(state: State) -> Self {
        Self {
            state: Some(state),
            batches: Vec::new(),
            events: Vec::new(),
        }
    }

    fn state(&self) -> &State {
        self.state.as_ref().expect("状態")
    }

    fn step(&mut self, input: Input) {
        let (state, actions, events) =
            step_capturing(self.state.take().expect("状態"), input, &config());
        self.state = Some(state);
        self.events.extend(events);
        self.batches.push(actions);
    }

    /// 入力を 1 つ与え、一括の最後の往復が翻訳か `OnHostComplete` である限り答え続ける。
    fn feed(&mut self, input: Input) -> &[Action] {
        self.step(input);
        loop {
            let actions = self.batches.last().expect("一括");
            let answer = match last_round_trip(actions) {
                Some(Action::Translate(request)) => {
                    Input::TranslateDone(Ok(Translated::local(request.script.clone())))
                }
                Some(action) if is_host_complete(action) => Input::ShioriReply {
                    outcome: ShioriOutcome::NoContent,
                    origin: COMPLETE_EVENT,
                },
                _ => return self.batches.last().expect("一括"),
            };
            self.step(answer);
        }
    }

    /// 流れているトークを、列が尽きるまで最後まで流す。
    fn end_all(&mut self) {
        for _ in 0..16 {
            if current_talk_id(&self.state().phase).is_none() {
                return;
            }
            let input = done(self.state(), TalkEndReason::Ended);
            self.feed(input);
        }
        panic!("トークが終わらない");
    }

    /// 送った `OnHostComplete` の `Tag` と、まだ控えに在る完了の `Tag`。
    fn completion_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self
            .batches
            .iter()
            .flat_map(|actions| decided_completions(&State::initial(), actions))
            .chain(self.state().completes.pending.iter().cloned())
            .map(|completion| completion.ticket.tag)
            .collect();
        tags.sort();
        tags
    }

    fn sent_get(&self, name: &str) -> usize {
        self.batches
            .iter()
            .flatten()
            .filter(|action| {
                matches!(action, Action::ShioriRequest(ShioriCall::Get { id, .. }) if id.as_str() == name)
            })
            .count()
    }

    fn logged(&self, name: &str) -> Vec<&CapturedEvent> {
        self.events
            .iter()
            .filter(|e| e.event.as_deref() == Some(name))
            .collect()
    }
}

type Scenario = fn(bool) -> (Run, Vec<&'static str>);

fn mouse() -> Input {
    Input::Mouse(MouseInput {
        scope: 0,
        x: 10,
        y: 20,
        region: None,
        kind: MouseEventKind::DoubleClick {
            button: MouseButton::Left,
        },
    })
}

fn send_to_the_end(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    run.feed(send("a", tagged, false));
    run.end_all();
    (run, vec!["a"])
}

fn send_into_a_send(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    run.feed(send("a", tagged, false));
    run.feed(send("b", tagged, false));
    run.end_all();
    (run, vec!["a", "b"])
}

fn send_cut_by_an_event_reply(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    run.feed(send("a", tagged, false));
    run.feed(mouse());
    run.feed(value("OnMouseDoubleClick", "答え"));
    run.end_all();
    (run, vec!["a"])
}

fn send_broken_by_the_user(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    run.feed(send("a", tagged, false));
    let talk_id = current_talk_id(&run.state().phase);
    run.feed(Input::UserBreak { scope: 0, talk_id });
    let input = done(run.state(), TalkEndReason::Interrupted);
    run.feed(input);
    run.feed(value("OnBalloonBreak", "中断の返事"));
    run.end_all();
    (run, vec!["a"])
}

fn nobreak_sends_in_a_queue(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(active(3, "OnSecondChange")));
    run.feed(send("a", tagged, true));
    run.feed(send("b", tagged, true));
    run.feed(send("c", tagged, false));
    run.end_all();
    (run, vec!["a", "b", "c"])
}

fn posts_while_booting(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(boot_until_greeting_deferred(&config()));
    run.feed(send("a", tagged, false));
    run.feed(notify("OnTestEvent", "b", tagged, false));
    run.feed(send("c", tagged, true));
    run.feed(Input::TranslateDone(Ok(Translated::local("\\h挨拶\\e"))));
    run.feed(Input::ShioriReply {
        outcome: ShioriOutcome::Notified,
        origin: "test",
    });
    run.end_all();
    (run, vec!["a", "b", "c"])
}

fn notify_answers(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(active(3, "OnSecondChange")));
    run.feed(notify("OnTestEvent", "a", tagged, false));
    run.feed(value(NOTIFY_ORIGIN, "a"));
    run.feed(notify("OnTestEvent", "b", tagged, true));
    run.feed(value(NOTIFY_ORIGIN, "b"));
    run.feed(notify("OnTestEvent", "c", tagged, false));
    run.feed(Input::ShioriReply {
        outcome: ShioriOutcome::NoContent,
        origin: NOTIFY_ORIGIN,
    });
    run.feed(notify("壊れた名前\r", "d", tagged, false));
    run.end_all();
    (run, vec!["a", "b", "c", "d"])
}

fn invalid_post(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    if let Some(tag) = tag("a", tagged) {
        run.feed(Input::PostInvalid {
            ticket: PostTicket {
                command: "SEND".into(),
                tag,
            },
        });
    }
    (run, vec!["a"])
}

fn close_with_a_queue(tagged: bool) -> (Run, Vec<&'static str>) {
    let mut run = Run::new(steady(None));
    run.feed(send("a", tagged, false));
    run.feed(send("b", tagged, true));
    run.feed(Input::CloseRequest {
        reason: CloseReason::User { scope: 0 },
    });
    let input = done(run.state(), TalkEndReason::Ended);
    let actions = run.feed(input);
    assert!(
        matches!(
            last_round_trip(actions),
            Some(Action::ShioriRequest(ShioriCall::Get { id, .. })) if id.as_str() == "OnClose"
        ),
        "完了の後に OnClose"
    );
    (run, vec!["a", "b"])
}

const SCENARIOS: [(&str, Scenario); 9] = [
    ("send_to_the_end", send_to_the_end),
    ("send_into_a_send", send_into_a_send),
    ("send_cut_by_an_event_reply", send_cut_by_an_event_reply),
    ("send_broken_by_the_user", send_broken_by_the_user),
    ("nobreak_sends_in_a_queue", nobreak_sends_in_a_queue),
    ("posts_while_booting", posts_while_booting),
    ("notify_answers", notify_answers),
    ("invalid_post", invalid_post),
    ("close_with_a_queue", close_with_a_queue),
];

#[test]
fn each_tagged_post_gets_exactly_one_completion_across_the_scenarios() {
    for (label, scenario) in SCENARIOS {
        let (run, names) = scenario(true);
        let mut expected: Vec<String> = names
            .iter()
            .map(|name| tag(name, true).expect("札"))
            .collect();
        expected.sort();
        assert_eq!(run.completion_tags(), expected, "{label}");
        assert!(
            run.state().completes.pending.is_empty(),
            "{label}: 同じ依頼の処理の中で送り切る"
        );
        assert_eq!(
            run.logged("host_complete_decided").len(),
            names.len(),
            "{label}: 結果はひとつの post に 1 回だけ決まる"
        );
    }
}

#[test]
fn untagged_posts_get_no_completion_across_the_scenarios() {
    for (label, scenario) in SCENARIOS {
        let (run, _) = scenario(false);
        assert!(run.completion_tags().is_empty(), "{label}");
        assert_eq!(run.sent_get(COMPLETE_EVENT), 0, "{label}");
        assert!(run.logged("host_complete_decided").is_empty(), "{label}");
        assert!(run.state().completes.playing.is_none(), "{label}");
    }
}

#[test]
fn completions_that_can_never_be_sent_are_only_counted() {
    for tagged in [true, false] {
        let mut run = Run::new(steady(None));
        run.feed(send("a", tagged, false));
        run.feed(send("b", tagged, true));
        run.feed(notify("OnTestEvent", "c", tagged, false));
        run.feed(Input::ShioriReply {
            outcome: ShioriOutcome::Failed(ShioriFailure::Ipc("test".into())),
            origin: NOTIFY_ORIGIN,
        });
        assert_eq!(run.sent_get(COMPLETE_EVENT), 0, "故障では送らない");
        let undelivered = run.logged("host_complete_undelivered");
        if tagged {
            assert_eq!(undelivered.len(), 1);
            assert_eq!(
                undelivered[0].fields.get("count").map(String::as_str),
                Some("3")
            );
            let failed = run
                .logged("host_complete_decided")
                .iter()
                .filter(|e| e.fields.get("status").map(String::as_str) == Some("500"))
                .count();
            assert_eq!(failed, 1, "往復の失敗は 500 と決まる");
        } else {
            assert!(undelivered.is_empty());
        }
        assert!(matches!(run.state().phase, Phase::Unloading { .. }));
        assert!(run.state().completes.pending.is_empty());
    }
}

#[test]
fn post_scripts_that_cut_a_talk_raise_no_balloon_break() {
    for (label, start) in [
        ("SEND", send("a", true, false)),
        ("NOTIFY", notify("OnTestEvent", "a", true, false)),
    ] {
        let mut run = Run::new(steady(None));
        run.feed(send("cut", true, false));
        run.feed(start);
        if label == "NOTIFY" {
            run.feed(value(NOTIFY_ORIGIN, "a"));
        }
        assert_eq!(run.sent_get("OnBalloonBreak"), 0, "{label}");
        assert!(
            run.logged("host_complete_decided").iter().any(|e| e
                .fields
                .get("outcome")
                .map(String::as_str)
                == Some("interrupted")),
            "{label}: 切られた側は OnHostComplete で知る"
        );
    }
}

#[test]
fn post_script_that_cuts_an_event_reply_tells_shiori_nothing() {
    let mut run = Run::new(steady(active(3, "OnSecondChange")));
    run.feed(send("b", false, false));
    let requests = run
        .batches
        .iter()
        .flatten()
        .filter(|a| matches!(a, Action::ShioriRequest(_)))
        .count();
    assert_eq!(requests, 0);
}

#[test]
fn post_records_name_the_command_and_whether_tagged_and_hide_the_values() {
    let mut seen: Vec<&str> = Vec::new();
    for tagged in [true, false] {
        for (label, scenario) in SCENARIOS {
            let (run, _) = scenario(tagged);
            for event in &run.events {
                let Some(name) = event.event.as_deref() else {
                    continue;
                };
                if let Some(&record) = POST_RECORDS.iter().find(|r| **r == name) {
                    if !seen.contains(&record) {
                        seen.push(record);
                    }
                    assert!(
                        event.fields.contains_key("command") && event.fields.contains_key("tagged"),
                        "{label}: {name} に command と tagged が無い: {:?}",
                        event.fields
                    );
                    assert_eq!(
                        event.fields.get("tagged").map(String::as_str),
                        Some(if tagged { "true" } else { "false" }),
                        "{label}: {name}"
                    );
                }
            }
            for event in run.events.iter().filter(|e| e.level <= Level::INFO) {
                if event.target == script_log::TARGET {
                    continue;
                }
                let text = format!("{:?} {:?}", event.fields, event.message);
                for mark in [BODY, REFERENCE, TAG_MARK] {
                    assert!(
                        !text.contains(mark),
                        "{label}: info 以上の記録に本文・値・札が載った: {text}"
                    );
                }
            }
        }
    }
    let missing: Vec<&str> = POST_RECORDS
        .iter()
        .copied()
        .filter(|r| !seen.contains(r))
        .collect();
    assert!(missing.is_empty(), "筋書きが通らなかった記録: {missing:?}");
}
