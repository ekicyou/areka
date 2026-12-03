//! `OnHostComplete` の応答の腕の決定論テスト（`schedule/host_complete.rs` の兄弟）。

use crate::host_post::COMPLETE_EVENT;
use crate::msg::{EventId, ShioriFailure, ShioriOutcome};
use crate::schedule::events::SourceEvent;
use crate::schedule::log_capture::{assert_not_logged, logged_once, step_capturing};
use crate::schedule::translate::ScriptSource;
use crate::schedule::translate_test_support::{
    active, config, fingerprint, non_steady_states, steady,
};
use crate::schedule::wait_queue::Waiting;
use crate::schedule::{Action, Input, Phase, State, current_talk_id, phase_label};
use crate::talk::{ScriptOrigin, TalkId, TalkSender};
use areka_talk::SecurityLevel;
use tracing::Level;

fn sent_source() -> SourceEvent {
    SourceEvent {
        id: EventId::HostComplete(vec![
            ("Tag".to_string(), "t1".to_string()),
            ("Status".to_string(), "200".to_string()),
        ]),
        references: vec!["SEND".to_string(), "completed".to_string()],
    }
}

fn awaiting(mut state: State) -> State {
    state.completes.awaiting = Some(sent_source());
    state
}

fn reply(outcome: ShioriOutcome) -> Input {
    Input::ShioriReply {
        outcome,
        origin: COMPLETE_EVENT,
    }
}

fn queued(state: &State) -> Vec<Waiting> {
    state.waits.entries().cloned().collect()
}

#[test]
fn returned_script_joins_the_queue_without_replacing_the_current_talk() {
    let state = awaiting(steady(active(3, "OnSecondChange")));
    let next_before = state.next_talk_id;
    let (state, actions, events) = step_capturing(
        state,
        reply(ShioriOutcome::Value(
            "\\h返事\\e".to_string(),
            SecurityLevel::Local,
        )),
        &config(),
    );
    assert!(actions.is_empty());
    assert!(state.completes.awaiting.is_none());
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(3)));
    assert_eq!(state.next_talk_id, next_before);
    assert_eq!(
        queued(&state),
        vec![Waiting {
            script: "\\h返事\\e".to_string(),
            label: "HostComplete",
            origin: ScriptOrigin::GHOST,
            sender: TalkSender::Runner,
            strict: false,
            source: ScriptSource::Event(sent_source()),
            translate: true,
            command: "",
            tagged: false,
            ticket: None,
        }]
    );
    logged_once(&events, Level::INFO, "wait_queue_pushed");
    assert_not_logged(&events, "script_security_lowered");
}

#[test]
fn external_reply_lowers_the_ghost_origin_and_records_it() {
    let state = awaiting(steady(active(3, "OnSecondChange")));
    let (state, actions, events) = step_capturing(
        state,
        reply(ShioriOutcome::Value(
            "\\h外\\e".to_string(),
            SecurityLevel::External,
        )),
        &config(),
    );
    assert!(actions.is_empty());
    let entries = queued(&state);
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].origin,
        ScriptOrigin::GHOST.lowered_by(SecurityLevel::External)
    );
    let lowered = logged_once(&events, Level::INFO, "script_security_lowered");
    assert_eq!(
        lowered.fields.get("by").map(String::as_str),
        Some("response")
    );
}

#[test]
fn returned_script_in_a_live_boot_phase_joins_the_queue() {
    for phase in [
        Phase::Idle,
        Phase::BootMain,
        Phase::BootVersion { talk: None },
    ] {
        let label = phase_label(&phase);
        let state = awaiting(State {
            phase,
            ..State::initial()
        });
        let (state, actions, _) = step_capturing(
            state,
            reply(ShioriOutcome::Value(
                "\\h返事\\e".to_string(),
                SecurityLevel::Local,
            )),
            &config(),
        );
        assert!(actions.is_empty(), "{label}");
        assert_eq!(phase_label(&state.phase), label);
        assert_eq!(queued(&state).len(), 1, "{label}");
    }
}

#[test]
fn returned_script_outside_the_live_phases_is_dropped_and_recorded() {
    for (label, state) in non_steady_states() {
        if matches!(
            state.phase,
            Phase::Idle | Phase::BootInit | Phase::BootPrefetch | Phase::BootType | Phase::BootMain
        ) || matches!(state.phase, Phase::BootVersion { .. })
        {
            continue;
        }
        let state = awaiting(state);
        let before = fingerprint(&state);
        let (state, actions, events) = step_capturing(
            state,
            reply(ShioriOutcome::Value(
                "\\h返事\\e".to_string(),
                SecurityLevel::Local,
            )),
            &config(),
        );
        assert!(actions.is_empty(), "{label}");
        assert!(state.completes.awaiting.is_none(), "{label}");
        assert!(state.waits.is_empty(), "{label}");
        assert_eq!(fingerprint(&state), before, "{label}");
        logged_once(&events, Level::INFO, "host_complete_reply_dropped");
        assert_not_logged(&events, "wait_queue_pushed");
    }
}

#[test]
fn empty_or_no_content_does_nothing() {
    for outcome in [
        ShioriOutcome::Value(String::new(), SecurityLevel::Local),
        ShioriOutcome::NoContent,
    ] {
        let state = awaiting(steady(active(3, "OnSecondChange")));
        let before = fingerprint(&state);
        let (state, actions, events) = step_capturing(state, reply(outcome), &config());
        assert!(actions.is_empty());
        assert!(state.completes.awaiting.is_none());
        assert!(state.waits.is_empty());
        assert_eq!(fingerprint(&state), before);
        assert_not_logged(&events, "wait_queue_pushed");
        assert_not_logged(&events, "host_complete_reply_dropped");
    }
}

#[test]
fn transport_failure_warns_one_undelivered_and_goes_to_the_fault_transition() {
    let state = awaiting(steady(active(3, "OnSecondChange")));
    let (state, actions, events) = step_capturing(
        state,
        reply(ShioriOutcome::Failed(ShioriFailure::Ipc(
            "broken".to_string(),
        ))),
        &config(),
    );
    assert!(state.completes.awaiting.is_none());
    assert!(state.waits.is_empty());
    assert!(
        matches!(state.phase, Phase::Unloading { .. }),
        "{}",
        phase_label(&state.phase)
    );
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    let failed = logged_once(&events, Level::WARN, "host_complete_failed");
    assert_eq!(failed.fields.get("count").map(String::as_str), Some("1"));
}

#[test]
fn completion_reply_is_taken_before_a_pending_notify_note() {
    let mut state = awaiting(steady(active(3, "OnSecondChange")));
    state.sstp_notify = Some(crate::schedule::sstp::NotifyStage {
        ask: crate::schedule::sstp::SstpAsk::mcp_notify(None),
        source: SourceEvent {
            id: EventId::Sstp(
                "OnX".into(),
                crate::request_origin::RequestOrigin::MCP_NOTIFY,
            ),
            references: Vec::new(),
        },
    });
    let (state, actions, _) = step_capturing(
        state,
        reply(ShioriOutcome::Value(
            "\\h返事\\e".to_string(),
            SecurityLevel::Local,
        )),
        &config(),
    );
    assert!(actions.is_empty());
    assert!(state.completes.awaiting.is_none());
    assert!(state.sstp_notify.is_some());
    assert_eq!(queued(&state).len(), 1);
}
