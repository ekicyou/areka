//! SHIORI の post の NOTIFY で外から頼まれたイベントの腕と応答の腕が分かれる所の決定論テスト
//! （`schedule/sstp.rs` の兄弟）。

use super::{NOTIFY_ORIGIN, SstpAsk};
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::{CloseReason, EventId, ShioriCall, ShioriFailure, ShioriOutcome};
use crate::request_origin::{RequestOrigin, SenderName};
use crate::schedule::events::SourceEvent;
use crate::schedule::host_complete::{Completion, PostResult};
use crate::schedule::log_capture::{assert_not_logged, capture, logged_once};
use crate::schedule::translate::ScriptSource;
use crate::schedule::translate_test_support::{
    active, config, decided_completions, other_than_completions, steady, strings,
};
use crate::schedule::wait_queue::Waiting;
use crate::schedule::{Action, Input, State, current_talk_id, step};
use crate::talk::{ScriptOrigin, TalkId, TalkSender};
use areka_talk::SecurityLevel;
use tracing::Level;

const POST_ORIGIN: RequestOrigin = RequestOrigin {
    sender: SenderName::Areka,
    origin: ScriptOrigin::HOST_POST,
};

fn ticket() -> PostTicket {
    PostTicket {
        command: "NOTIFY".into(),
        tag: "t1".into(),
    }
}

fn options(nobreak: bool, notranslate: bool) -> PostOptions {
    PostOptions {
        nobreak,
        notranslate,
        strict: false,
    }
}

fn post_notify(event: &str, options: PostOptions, tagged: bool) -> Input {
    Input::SstpNotify {
        event: event.into(),
        references: strings(&["r0"]),
        ask: SstpAsk::post(options, tagged.then(|| "t1".into()), "NOTIFY"),
    }
}

fn reply(outcome: ShioriOutcome) -> Input {
    Input::ShioriReply {
        outcome,
        origin: NOTIFY_ORIGIN,
    }
}

fn script(text: &str, level: SecurityLevel) -> ShioriOutcome {
    ShioriOutcome::Value(text.into(), level)
}

fn pending(state: &State) -> Vec<Completion> {
    state.completes.pending.iter().cloned().collect()
}

fn decided(result: PostResult) -> Vec<Completion> {
    vec![Completion {
        ticket: ticket(),
        result,
    }]
}

fn sent_event() -> SourceEvent {
    SourceEvent {
        id: EventId::Sstp("OnPostEvent".into(), POST_ORIGIN),
        references: strings(&["r0"]),
    }
}

/// 今のトーク 9 が流れている所へ post の NOTIFY を送り、GET 1 つが出たことを確かめてから応答を入れる。
fn notify_then_reply(
    options: PostOptions,
    tagged: bool,
    outcome: ShioriOutcome,
) -> (State, Vec<Action>) {
    let cfg = config();
    let (state, actions) = step(
        steady(active(9, "OnMouseDoubleClick")),
        post_notify("OnPostEvent", options, tagged),
        &cfg,
    );
    match actions.as_slice() {
        [Action::ShioriRequest(ShioriCall::Get { id, references, .. })] => {
            assert_eq!(id, &sent_event().id);
            assert_eq!(references, &sent_event().references);
        }
        _ => panic!("任意の名前の GET 1 つのはず"),
    }
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(9)));
    assert!(pending(&state).is_empty(), "答えるまで結果は決まらない");
    step(state, reply(outcome), &cfg)
}

/// 受け付けない状態では送らずに捨てて info に残し、控えが在れば 204。
#[test]
fn notify_not_accepted_is_dropped_with_204() {
    for tagged in [true, false] {
        let mut state = steady(active(9, "OnMouseDoubleClick"));
        state.pending_close = Some(CloseReason::System);
        let mut out = None;
        let input = post_notify("OnPostEvent", options(true, false), tagged);
        let events = capture(|| out = Some(step(state, input, &config())));
        let (state, actions) = out.unwrap();
        assert!(other_than_completions(&actions).is_empty(), "送らない");
        assert!(state.sstp_notify.is_none());
        let expected = if tagged {
            decided(PostResult::Dropped)
        } else {
            Vec::new()
        };
        assert_eq!(decided_completions(&state, &actions), expected);
        let record = logged_once(&events, Level::INFO, "host_post_dropped");
        assert_eq!(
            record.fields.get("command").map(String::as_str),
            Some("NOTIFY")
        );
    }
}

/// 名前が検査を破れば送らずに warn、控えが在れば 400。
#[test]
fn notify_breaking_the_check_is_not_sent_and_records_400() {
    let mut out = None;
    let input = post_notify("", options(false, false), true);
    let events = capture(|| out = Some(step(steady(None), input, &config())));
    let (state, actions) = out.unwrap();
    assert!(other_than_completions(&actions).is_empty());
    assert!(state.sstp_notify.is_none());
    assert_eq!(
        decided_completions(&state, &actions),
        decided(PostResult::Invalid)
    );
    logged_once(&events, Level::WARN, "sstp_notify_invalid");
}

/// 空でない台本で `nobreak` でなければ割り込んで始め、送り手は頼んだ者（`Runner`）・翻訳へ預ける。200。
#[test]
fn reply_script_interrupts_and_answers_200() {
    let (state, actions) = notify_then_reply(
        options(false, false),
        true,
        script("\\h返事\\e", SecurityLevel::Local),
    );
    match actions.as_slice() {
        [Action::Translate(req)] => assert_eq!(req.source, ScriptSource::Event(sent_event())),
        _ => panic!("翻訳の依頼 1 つのはず"),
    }
    match state.translate.as_ref().map(|w| w.deferred.as_slice()) {
        Some([Action::StartTalk(start)]) => {
            assert_eq!(start.talk_id, TalkId(10));
            assert_eq!(start.origin, ScriptOrigin::HOST_POST);
            assert_eq!(start.meta.sender, TalkSender::Runner);
        }
        _ => panic!("翻訳の帳簿に再生の開始 1 つのはず"),
    }
    assert_eq!(current_talk_id(&state.phase), Some(TalkId(10)));
    assert!(state.waits.is_empty());
    assert_eq!(pending(&state), decided(PostResult::Answered));
}

/// `notranslate` なら翻訳へ預けずに再生を始め、翻訳しない印はその歩で読み尽くす。
#[test]
fn notranslate_reply_starts_without_translation() {
    let (state, actions) = notify_then_reply(
        options(false, true),
        true,
        script("\\h返事\\e", SecurityLevel::Local),
    );
    match other_than_completions(&actions).as_slice() {
        [Action::StartTalk(start)] => {
            assert_eq!(start.talk_id, TalkId(10));
            assert_eq!(start.script, "\\h返事\\e");
        }
        _ => panic!("再生の開始 1 つのはず"),
    }
    assert!(state.translate.is_none());
    assert_eq!(state.completes.no_translate, None, "印は 1 回だけ読む");
    assert_eq!(
        decided_completions(&state, &actions),
        decided(PostResult::Answered)
    );
}

/// 別のトークに残った翻訳しない印は、次の台詞の応答の翻訳を止めず、その歩で消える。
#[test]
fn stale_no_translate_mark_does_not_block_another_talk() {
    let cfg = config();
    let (mut state, _) = step(
        steady(None),
        Input::SstpNotify {
            event: "OnX".into(),
            references: Vec::new(),
            ask: SstpAsk::mcp_notify(None),
        },
        &cfg,
    );
    state.completes.no_translate = Some(TalkId(99));
    let (state, actions) = step(
        state,
        reply(script("\\h返事\\e", SecurityLevel::Local)),
        &cfg,
    );
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    assert_eq!(state.completes.no_translate, None);
}

/// `nobreak` の応答の台本は今のトークを切らず、出どころを応答のレベルで下げて列の最後へ入る。200。
#[test]
fn nobreak_reply_script_is_queued_with_the_lowered_origin() {
    for (level, notranslate) in [
        (SecurityLevel::Local, false),
        (SecurityLevel::External, true),
    ] {
        let mut out = None;
        let events = capture(|| {
            out = Some(notify_then_reply(
                options(true, notranslate),
                true,
                script("\\h後で\\e", level),
            ))
        });
        let (state, actions) = out.unwrap();
        assert!(
            other_than_completions(&actions).is_empty(),
            "{level:?}: 割り込まない"
        );
        assert_eq!(current_talk_id(&state.phase), Some(TalkId(9)));
        let waits: Vec<Waiting> = state.waits.entries().cloned().collect();
        assert_eq!(
            waits,
            vec![Waiting {
                script: "\\h後で\\e".into(),
                label: NOTIFY_ORIGIN,
                origin: ScriptOrigin::HOST_POST.lowered_by(level),
                sender: TalkSender::Runner,
                strict: false,
                source: ScriptSource::Event(sent_event()),
                translate: !notranslate,
                command: "NOTIFY",
                tagged: true,
                ticket: None,
            }],
            "{level:?}"
        );
        assert_eq!(
            decided_completions(&state, &actions),
            decided(PostResult::Answered)
        );
        if level == SecurityLevel::External {
            logged_once(&events, Level::INFO, "script_security_lowered");
        } else {
            assert_not_logged(&events, "script_security_lowered");
        }
    }
}

/// 空・204（エラー応答は殻が 204 に写す）は何もせず今のトークを残し、控えが在れば 200。
#[test]
fn empty_or_no_content_reply_does_nothing_and_answers_200() {
    for (label, outcome) in [
        ("empty", script("", SecurityLevel::Local)),
        ("204", ShioriOutcome::NoContent),
    ] {
        let (state, actions) = notify_then_reply(options(false, false), true, outcome);
        assert_eq!(current_talk_id(&state.phase), Some(TalkId(9)), "{label}");
        assert!(state.waits.is_empty(), "{label}");
        assert!(state.translate.is_none(), "{label}");
        assert_eq!(
            decided_completions(&state, &actions),
            decided(PostResult::Answered),
            "{label}"
        );
    }
}

/// 輸送路の失敗は今どおり故障の遷移へ進み、控えが在れば 500 に決まるが、送れないので件数だけ残る。
#[test]
fn transport_failure_faults_and_records_500() {
    let mut out = None;
    let events = capture(|| {
        out = Some(notify_then_reply(
            options(false, false),
            true,
            ShioriOutcome::Failed(ShioriFailure::Ipc("broken".into())),
        ))
    });
    let (state, actions) = out.unwrap();
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    assert!(!super::super::is_live_phase(&state.phase));
    let record = logged_once(&events, Level::INFO, "host_complete_decided");
    assert_eq!(record.fields.get("status").map(String::as_str), Some("500"));
    let record = logged_once(&events, Level::WARN, "host_complete_undelivered");
    assert_eq!(record.fields.get("count").map(String::as_str), Some("1"));
    assert!(pending(&state).is_empty());
}

/// 控えの無い post の NOTIFY は答えても結果を残さない。
#[test]
fn untagged_notify_reply_records_no_completion() {
    let (state, _) = notify_then_reply(
        options(false, false),
        false,
        script("\\h返事\\e", SecurityLevel::Local),
    );
    assert!(pending(&state).is_empty());
}
