//! SHIORI の post の頼みで外からの台本の腕が分かれる所の決定論テスト（`schedule/sstp.rs` の兄弟）。

use super::{SEND_ORIGIN, SstpAsk};
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::CloseReason;
use crate::request_origin::{RequestOrigin, SenderName};
use crate::schedule::host_complete::{Completion, PostResult};
use crate::schedule::log_capture::{assert_not_logged, capture, logged_once};
use crate::schedule::translate::ScriptSource;
use crate::schedule::translate_test_support::{
    active, boot_until_greeting_playing, change_request, config, decided_completions,
    non_steady_states, other_than_completions, steady,
};
use crate::schedule::wait_queue::{Waiting, start_next};
use crate::schedule::{Action, Input, State, current_talk_id, step};
use crate::talk::{ScriptOrigin, TalkId, TalkSender};
use tracing::Level;

const POST_ORIGIN: RequestOrigin = RequestOrigin {
    sender: SenderName::Areka,
    origin: ScriptOrigin::HOST_POST,
};

fn ticket() -> PostTicket {
    PostTicket {
        command: "SEND".into(),
        tag: "t1".into(),
    }
}

fn options(nobreak: bool, notranslate: bool, strict: bool) -> PostOptions {
    PostOptions {
        nobreak,
        notranslate,
        strict,
    }
}

fn post_send(script: &str, options: PostOptions, tagged: bool) -> Input {
    Input::SstpSend {
        script: script.into(),
        ask: SstpAsk::post(options, tagged.then(|| "t1".into()), "SEND"),
    }
}

fn queued(state: &State) -> Vec<Waiting> {
    state.waits.entries().cloned().collect()
}

fn pending(state: &State) -> Vec<Completion> {
    state.completes.pending.iter().cloned().collect()
}

fn dropped() -> Vec<Completion> {
    vec![Completion {
        ticket: ticket(),
        result: PostResult::Dropped,
    }]
}

/// 生きている相（受け付けの判定が偽のものを含む）。
fn live_states() -> Vec<(&'static str, State)> {
    let cfg = config();
    let mut pending_close = steady(active(9, "OnMouseDoubleClick"));
    pending_close.pending_close = Some(CloseReason::System);
    let mut pending_change = steady(active(9, "OnMouseDoubleClick"));
    pending_change.pending_change = Some(change_request());
    let mut states: Vec<(&'static str, State)> = non_steady_states()
        .into_iter()
        .filter(|(_, s)| super::super::is_live_phase(&s.phase))
        .collect();
    states.extend([
        ("Steady{None}", steady(None)),
        ("Steady{talk}", steady(active(9, "OnMouseDoubleClick"))),
        ("起動の挨拶の最中", boot_until_greeting_playing(&cfg)),
        ("保留の終了", pending_close),
        ("保留の切替", pending_change),
    ]);
    states
}

/// `nobreak` は生きている相なら今のトークを切らず、改行を除いた台本を列の最後へ入れる。
#[test]
fn nobreak_send_in_a_live_phase_is_queued_without_breaking_the_talk() {
    for tagged in [true, false] {
        for (label, mut state) in live_states() {
            let talk = current_talk_id(&state.phase);
            let next = state.next_talk_id;
            state.waits.push(Waiting {
                script: "先".into(),
                label: "HostComplete",
                origin: ScriptOrigin::GHOST,
                sender: TalkSender::Runner,
                strict: false,
                source: ScriptSource::SstpSend(RequestOrigin::MCP_SEND_TRANSLATE),
                translate: true,
                command: "",
                tagged: false,
                ticket: None,
            });
            let (state, actions) = step(
                state,
                post_send("\\h後\r\n\u{0}\\e", options(true, false, true), tagged),
                &config(),
            );
            // 枠が空の定常では、同じ step の出口で列の先頭（先に待っていた台本）が始まる。
            let head_starts = label == "Steady{None}";
            if head_starts {
                assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
                assert_eq!(state.next_talk_id, next + 1, "{label}: 先頭を始める");
            } else {
                assert!(actions.is_empty(), "{label}: 行動を返さない");
                assert_eq!(
                    current_talk_id(&state.phase),
                    talk,
                    "{label}: 枠は変わらない"
                );
                assert_eq!(state.next_talk_id, next, "{label}: 採番しない");
            }
            let waits = queued(&state);
            assert_eq!(
                waits.len(),
                if head_starts { 1 } else { 2 },
                "{label}: 最後へ足す"
            );
            assert_eq!(
                *waits.last().unwrap(),
                Waiting {
                    script: "\\h後\\e".into(),
                    label: SEND_ORIGIN,
                    origin: ScriptOrigin::HOST_POST,
                    sender: TalkSender::Runner,
                    strict: true,
                    source: ScriptSource::SstpSend(POST_ORIGIN),
                    translate: true,
                    command: "SEND",
                    tagged,
                    ticket: tagged.then(ticket),
                },
                "{label}"
            );
            assert!(pending(&state).is_empty(), "{label}: 結果はまだ決まらない");
        }
    }
}

/// `notranslate` の待つ台本は取り出した時に翻訳へ通さない。
#[test]
fn nobreak_notranslate_send_is_queued_without_translation() {
    let (state, _) = step(
        steady(active(9, "OnMouseDoubleClick")),
        post_send("\\h後\\e", options(true, true, false), false),
        &config(),
    );
    let waits = queued(&state);
    assert_eq!(waits.len(), 1);
    assert!(!waits[0].translate);
    assert!(!waits[0].strict);
}

/// `nobreak` は生きていない相なら捨てて info に残し、控えが在れば 204。
#[test]
fn nobreak_send_outside_a_live_phase_is_dropped() {
    let labels: Vec<_> = non_steady_states()
        .into_iter()
        .filter(|(_, s)| !super::super::is_live_phase(&s.phase))
        .map(|(label, _)| label)
        .collect();
    assert!(!labels.is_empty());
    for label in labels {
        for tagged in [true, false] {
            let mut out = None;
            let input = post_send("\\h後\\e", options(true, false, false), tagged);
            let events = capture(|| out = Some(step(state_of(label), input, &config())));
            let (state, actions) = out.unwrap();
            assert!(other_than_completions(&actions).is_empty(), "{label}");
            assert!(queued(&state).is_empty(), "{label}: 列へ入れない");
            let sendable = !matches!(state.phase, crate::schedule::Phase::Stopped);
            let expected = if tagged && sendable {
                dropped()
            } else {
                Vec::new()
            };
            assert_eq!(
                decided_completions(&state, &actions),
                expected,
                "{label}: 停止後は送れないので残さない"
            );
            let record = logged_once(&events, Level::INFO, "host_post_dropped");
            assert_eq!(
                record.fields.get("tagged").map(String::as_str),
                Some(if tagged { "true" } else { "false" }),
                "{label}"
            );
        }
    }
}

fn state_of(label: &str) -> State {
    non_steady_states()
        .into_iter()
        .find(|(l, _)| *l == label)
        .unwrap()
        .1
}

/// `nobreak` でなく受け付けるなら今どおり割り込み、控えを再生中の控えへ置く。
/// `notranslate` なら翻訳へ預けずに再生の開始を返す。
#[test]
fn breaking_send_starts_now_and_holds_the_ticket_while_playing() {
    let (state, actions) = step(
        steady(active(9, "OnMouseDoubleClick")),
        post_send("\\h割\r込\\e", options(false, true, true), true),
        &config(),
    );
    assert!(state.translate.is_none(), "翻訳へ預けない");
    match actions.as_slice() {
        [Action::StartTalk(start)] => {
            assert_eq!(start.talk_id, TalkId(10));
            assert_eq!(start.script, "\\h割込\\e");
            assert!(start.strict);
            assert_eq!(start.meta.sender, TalkSender::Runner);
        }
        _ => panic!("再生の開始 1 つのはず"),
    }
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(10)));
    assert_eq!(state.completes.playing, Some((TalkId(10), ticket())));
    assert!(queued(&state).is_empty());
    assert!(pending(&state).is_empty());

    let (state, actions) = step(
        steady(None),
        post_send("\\h訳す\\e", options(false, false, false), false),
        &config(),
    );
    match actions.as_slice() {
        [Action::Translate(req)] => assert_eq!(req.source, ScriptSource::SstpSend(POST_ORIGIN)),
        _ => panic!("翻訳の依頼 1 つのはず"),
    }
    assert_eq!(state.completes.playing, None, "控えの無い post は置かない");
}

/// `nobreak` でなく受け付けないなら何もしない。post なら info に残し、控えが在れば 204。
#[test]
fn breaking_send_not_accepted_is_dropped_with_204() {
    let cfg = config();
    for (label, state) in [
        ("起動の挨拶の最中", boot_until_greeting_playing(&cfg)),
        ("ClosePending", state_of("ClosePending")),
    ] {
        let mut out = None;
        let input = post_send("\\h外\\e", options(false, false, false), true);
        let events = capture(|| out = Some(step(state, input, &cfg)));
        let (state, actions) = out.unwrap();
        assert!(other_than_completions(&actions).is_empty(), "{label}");
        assert!(queued(&state).is_empty(), "{label}");
        assert_eq!(decided_completions(&state, &actions), dropped(), "{label}");
        logged_once(&events, Level::INFO, "host_post_dropped");
        logged_once(&events, Level::DEBUG, "sstp_not_accepted");
    }
}

/// MCP の頼みは受け付けなくても完了も post の記録も残さない。
#[test]
fn mcp_send_not_accepted_leaves_no_post_records() {
    let mut out = None;
    let input = Input::SstpSend {
        script: "\\h外\\e".into(),
        ask: SstpAsk::mcp_send(None),
    };
    let events = capture(|| out = Some(step(state_of("ClosePending"), input, &config())));
    let (state, _) = out.unwrap();
    assert!(pending(&state).is_empty());
    assert_not_logged(&events, "host_post_dropped");
}

/// `Tag` 付きの不正な post は 400 を完了の控えへ入れるだけ。
#[test]
fn invalid_post_only_records_400() {
    let state = steady(active(9, "OnMouseDoubleClick"));
    let (state, actions) = step(state, Input::PostInvalid { ticket: ticket() }, &config());
    assert!(other_than_completions(&actions).is_empty());
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(9)));
    assert!(queued(&state).is_empty());
    assert_eq!(
        decided_completions(&state, &actions),
        vec![Completion {
            ticket: ticket(),
            result: PostResult::Invalid,
        }]
    );
}

/// strict の post の台本は、すぐ始めても列から始めても MCP の strict と同じ印を持つ。
#[test]
fn strict_post_carries_the_same_mark_as_mcp_strict() {
    let mcp = Input::SstpSend {
        script: "\\h外\\e".into(),
        ask: SstpAsk::mcp_send(Some(true)),
    };
    let (mcp_state, _) = step(steady(None), mcp, &config());
    let mcp_strict = match mcp_state.translate.as_ref().map(|w| w.deferred.as_slice()) {
        Some([Action::StartTalk(start)]) => start.strict,
        _ => panic!("翻訳の帳簿に再生の開始 1 つのはず"),
    };
    assert!(mcp_strict);

    let (now, _) = step(
        steady(None),
        post_send("\\h外\\e", options(false, false, true), false),
        &config(),
    );
    match now.translate.as_ref().map(|w| w.deferred.as_slice()) {
        Some([Action::StartTalk(start)]) => assert_eq!(start.strict, mcp_strict),
        _ => panic!("翻訳の帳簿に再生の開始 1 つのはず"),
    }

    let (mut queued_state, _) = step(
        steady(active(9, "OnMouseDoubleClick")),
        post_send("\\h外\\e", options(true, true, true), false),
        &config(),
    );
    let (actions, _) = start_next(&mut queued_state).expect("列に 1 つ在る");
    match actions.as_slice() {
        [Action::StartTalk(start)] => assert_eq!(start.strict, mcp_strict),
        _ => panic!("再生の開始 1 つのはず"),
    }
}
