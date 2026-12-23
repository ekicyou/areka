//! 待ちの列の決定論テスト（`schedule/wait_queue.rs` の兄弟）。

use super::{WaitQueue, Waiting, start_next};
use crate::host_post::PostTicket;
use crate::msg::EventId;
use crate::request_origin::RequestOrigin;
use crate::schedule::events::SourceEvent;
use crate::schedule::log_capture::{assert_not_logged, capture, logged_once};
use crate::schedule::script_log::{self, SSTP_SEND_LABEL, event_label};
use crate::schedule::translate::ScriptSource;
use crate::schedule::translate_test_support::{active, config, steady};
use crate::schedule::{Action, Phase, State};
use crate::talk::{ScriptOrigin, TalkId, TalkSender};
use tracing::Level;

fn ticket(tag: &str) -> PostTicket {
    PostTicket {
        command: "SEND".to_string(),
        tag: tag.to_string(),
    }
}

fn waiting(script: &str, ticket: Option<PostTicket>) -> Waiting {
    Waiting {
        script: script.to_string(),
        label: "SstpSend",
        origin: ScriptOrigin::HOST_POST,
        sender: TalkSender::Runner,
        strict: false,
        source: ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE),
        translate: false,
        command: "SEND",
        tagged: ticket.is_some(),
        ticket,
    }
}

fn idle_steady() -> State {
    steady(None)
}

fn playing_script(state: &State) -> (TalkId, &'static str, String) {
    match &state.phase {
        Phase::Steady { talk: Some(talk) } => (talk.talk_id, talk.origin, talk.script.clone()),
        _ => panic!("トークが流れている Steady のはず"),
    }
}

#[test]
fn takes_scripts_in_the_order_they_were_pushed() {
    let mut state = idle_steady();
    for script in ["\\h一\\e", "\\h二\\e", "\\h三\\e"] {
        state.waits.push(waiting(script, None));
    }
    for expected in ["\\h一\\e", "\\h二\\e", "\\h三\\e"] {
        let (actions, _) = start_next(&mut state).expect("列に台本が在る");
        let (talk_id, _, script) = playing_script(&state);
        assert_eq!(script, expected);
        match actions.as_slice() {
            [Action::StartTalk(start)] => {
                assert_eq!(start.talk_id, talk_id);
                assert_eq!(start.script, expected);
            }
            _ => panic!("翻訳に通さない台本は再生の開始をそのまま返す"),
        }
    }
    assert!(state.waits.is_empty());
}

#[test]
fn empty_queue_leaves_state_unchanged() {
    let mut state = steady(active(3, "OnSecondChange"));
    let next_before = state.next_talk_id;
    let events = capture(|| assert!(start_next(&mut state).is_none()));
    assert_eq!(state.next_talk_id, next_before);
    assert_eq!(playing_script(&state).0, TalkId(3));
    assert!(state.completes.playing.is_none());
    assert!(state.translate.is_none());
    assert!(state.prev_talk.is_none());
    assert!(state.waits.is_empty());
    assert_not_logged(&events, "wait_queue_started");
}

#[test]
fn starting_a_ticketed_script_places_the_playing_ticket_and_marks() {
    let mut state = idle_steady();
    let mut entry = waiting("\\hつき\\e", Some(ticket("t1")));
    entry.strict = true;
    entry.sender = TalkSender::Tool("sakurascript".to_string());
    state.waits.push(entry);

    let (actions, source) = start_next(&mut state).expect("列に台本が在る");
    let (talk_id, label, _) = playing_script(&state);
    assert_eq!(label, "SstpSend");
    assert_eq!(state.completes.playing, Some((talk_id, ticket("t1"))));
    assert_eq!(
        source,
        ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE)
    );
    match actions.as_slice() {
        [Action::StartTalk(start)] => {
            assert!(start.strict);
            assert_eq!(start.origin, ScriptOrigin::HOST_POST);
            assert_eq!(
                start.meta.sender,
                TalkSender::Tool("sakurascript".to_string())
            );
        }
        _ => panic!("再生の開始が 1 つ"),
    }
}

#[test]
fn starting_without_ticket_leaves_playing_slot_empty() {
    let mut state = idle_steady();
    state.waits.push(waiting("\\h無し\\e", None));
    start_next(&mut state).expect("列に台本が在る");
    assert!(state.completes.playing.is_none());
}

#[test]
fn translated_script_is_deferred_once_when_taken() {
    let mut state = idle_steady();
    let source = ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE);
    let mut entry = waiting("\\h訳す\\e", None);
    entry.source = source.clone();
    entry.translate = true;
    state.waits.push(entry);
    assert!(state.translate.is_none());

    let (actions, returned) = start_next(&mut state).expect("列に台本が在る");
    assert_eq!(returned, source);
    match actions.as_slice() {
        [Action::Translate(req)] => {
            assert_eq!(req.script, "\\h訳す\\e");
            assert_eq!(req.source, source);
        }
        _ => panic!("翻訳に預けた一括は翻訳の要求 1 つ"),
    }
    let wait = state.translate.as_ref().expect("翻訳の待ち");
    assert_eq!(wait.talk_id, playing_script(&state).0);
    assert!(matches!(wait.deferred.as_slice(), [Action::StartTalk(_)]));
}

#[test]
fn empty_script_is_not_translated() {
    let mut state = idle_steady();
    let mut entry = waiting("", None);
    entry.translate = true;
    state.waits.push(entry);
    let (actions, _) = start_next(&mut state).expect("列に台本が在る");
    assert!(matches!(actions.as_slice(), [Action::StartTalk(_)]));
    assert!(state.translate.is_none());
}

#[test]
fn untranslated_script_keeps_its_source_for_the_script_log_label() {
    let reply = ScriptSource::Event(SourceEvent {
        id: EventId::Static("OnBoot"),
        references: Vec::new(),
    });
    for (source, label) in [
        (
            ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE),
            SSTP_SEND_LABEL.to_string(),
        ),
        (reply, event_label("OnBoot")),
    ] {
        let mut state = idle_steady();
        let mut entry = waiting("訳さない", None);
        entry.source = source.clone();
        state.waits.push(entry);

        let (actions, returned) = start_next(&mut state).expect("列に台本が在る");
        assert_eq!(returned, source);
        assert!(state.translate.is_none());
        let events = capture(|| script_log::record(&config(), &actions, None, Some(&returned)));
        let labels: Vec<_> = events
            .iter()
            .filter(|e| e.target == script_log::TARGET)
            .map(|e| e.fields.get("label").cloned().unwrap_or_default())
            .collect();
        assert_eq!(labels, vec![label], "即時の道と同じ表示の語");
    }
}

#[test]
fn purge_returns_every_ticket_in_order_and_empties_the_queue() {
    let mut queue = WaitQueue::default();
    queue.push(waiting("\\ha\\e", Some(ticket("a"))));
    queue.push(waiting("\\hb\\e", None));
    queue.push(waiting("\\hc\\e", Some(ticket("c"))));
    assert_eq!(queue.purge("close"), vec![ticket("a"), ticket("c")]);
    assert!(queue.is_empty());
    assert!(queue.purge("close").is_empty());
}

#[test]
fn records_pushed_started_and_purged_without_script_body() {
    let body = "\\h本文は記録に載らない\\e";
    let mut state = idle_steady();
    let events = capture(|| {
        state.waits.push(waiting(body, None));
        state.waits.push(waiting(body, Some(ticket("x"))));
        start_next(&mut state).expect("列に台本が在る");
        state.waits.purge("change");
    });

    let pushed: Vec<_> = events
        .iter()
        .filter(|e| e.event.as_deref() == Some("wait_queue_pushed"))
        .collect();
    assert_eq!(pushed.len(), 2);
    assert!(
        pushed
            .iter()
            .all(|e| e.level == Level::INFO && e.target == "kanade")
    );
    assert_eq!(pushed[0].fields.get("len").map(String::as_str), Some("1"));
    assert_eq!(pushed[1].fields.get("len").map(String::as_str), Some("2"));

    let started = logged_once(&events, Level::INFO, "wait_queue_started");
    assert_eq!(started.target, "kanade");
    let talk_id = playing_script(&state).0;
    assert_eq!(
        started.fields.get("talk_id").map(String::as_str),
        Some(talk_id.0.to_string().as_str())
    );
    assert_eq!(
        started.fields.get("remaining").map(String::as_str),
        Some("1")
    );

    let purged = logged_once(&events, Level::INFO, "wait_queue_purged");
    assert_eq!(purged.target, "kanade");
    assert_eq!(
        purged.fields.get("reason").map(String::as_str),
        Some("change")
    );
    assert_eq!(purged.fields.get("count").map(String::as_str), Some("1"));

    for event in &events {
        assert!(
            event.fields.values().all(|value| !value.contains("本文")),
            "台本の本文を記録に載せない: {event:?}"
        );
    }
}
