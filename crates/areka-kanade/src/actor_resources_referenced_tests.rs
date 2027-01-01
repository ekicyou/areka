//! Reference つきのリソース 1 件の照会の決定論テスト。

use super::*;
use crate::actor::spawn_kanade_with_stop_sink;
use crate::change::ShioriMethod;
use crate::msg::{
    CloseReason, HoverEdge, KanadeMsg, MouseEventKind, MouseInput, ShioriCall, ShioriFailure,
    ShioriOutcome,
};
use crate::schedule::log_capture::{CapturedEvent, capture, logged_once};
use crate::schedule::translate_test_support::{change_request, config};
use crate::schedule::{ActiveTalk, TermCause};
use areka_actor::reply_channel;
use areka_talk::{SecurityLevel, TalkCommand, TalkId};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use tracing::Level;

const TOOLTIP: ResourceId = ResourceId::Fixed("tooltip");

/// ハングを失敗に変えるための上限（結果は実時間に依らない）。
const LIMIT: Duration = Duration::from_secs(30);

fn references() -> Vec<String> {
    ["12", "-34", "0", "1", "Head", "0"]
        .map(str::to_owned)
        .to_vec()
}

fn active_talk() -> ActiveTalk {
    ActiveTalk {
        talk_id: TalkId(7),
        origin: "test",
        script: String::new(),
    }
}

fn steady(talk: Option<ActiveTalk>) -> State {
    let mut state = State::initial();
    state.phase = Phase::Steady { talk };
    state
}

/// 1 件を照会し、（答え・SHIORI へ届いた GET の綴りと Reference と Status・記録）を返す。
#[allow(clippy::type_complexity)]
fn ask(
    state: &State,
    id: ResourceId,
    outcome: ShioriOutcome,
) -> (
    Option<ResourceOutcome>,
    Vec<(String, Vec<String>, Option<String>)>,
    Vec<CapturedEvent>,
) {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        let mut outcome = Some(outcome);
        let mut seen = Vec::new();
        while let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() {
            let ShioriCall::Get {
                id,
                references,
                status,
            } = call
            else {
                panic!("リソース照会は GET");
            };
            seen.push((id.as_str().to_owned(), references, status.render()));
            let _ = reply.send(outcome.take().expect("問い合わせは 1 回だけ"));
        }
        seen
    });
    let (reply, reply_rx) = reply_channel();
    let events = capture(|| {
        answer_referenced(
            state,
            &shiori_tx,
            ReferencedResourceQuery {
                id,
                references: references(),
                reply,
            },
        );
    });
    drop(shiori_tx);
    let seen = fake.join().expect("偽 SHIORI は panic しない");
    (reply_rx.recv().expect("応答は必ず 1 回返る"), seen, events)
}

fn count(events: &[CapturedEvent], event: &str) -> usize {
    events
        .iter()
        .filter(|e| e.event.as_deref() == Some(event))
        .count()
}

fn value(body: &str) -> ShioriOutcome {
    ShioriOutcome::Value(body.to_owned(), SecurityLevel::Local)
}

#[test]
fn six_references_go_out_in_order_even_while_talking() {
    for (talk, status) in [(None, None), (Some(active_talk()), Some("talking"))] {
        let (answer, seen, _) = ask(&steady(talk), TOOLTIP, value("頭"));
        assert_eq!(answer, Some(ResourceOutcome::Value("頭".to_owned())));
        assert_eq!(
            seen,
            vec![(
                "tooltip".to_owned(),
                references(),
                status.map(str::to_owned)
            )]
        );
    }
}

#[test]
fn nothing_is_sent_outside_steady_or_while_a_close_or_change_is_pending() {
    let mut cases: Vec<(&str, State)> = [
        ("起動前", Phase::Idle),
        ("起動中", Phase::BootVersion { talk: None }),
        ("終了の握手", Phase::ClosePending { then: None }),
        ("切り替えの握手", Phase::ChangePending),
        (
            "後始末",
            Phase::Unloading {
                cause: TermCause::Quit,
            },
        ),
        ("停止", Phase::Stopped),
    ]
    .into_iter()
    .map(|(label, phase)| {
        let mut state = State::initial();
        state.phase = phase;
        (label, state)
    })
    .collect();
    let mut closing = steady(Some(active_talk()));
    closing.pending_close = Some(CloseReason::User { scope: 0 });
    cases.push(("終了の保留", closing));
    let mut changing = steady(Some(active_talk()));
    changing.pending_change = Some(change_request());
    cases.push(("切り替えの保留", changing));

    for (label, state) in cases {
        let (answer, seen, events) = ask(&state, TOOLTIP, value("頭"));
        assert_eq!(answer, None, "{label}: 送らなかったことが分かる");
        assert_eq!(seen, vec![], "{label}: SHIORI へ 1 通も送らない");
        assert_eq!(
            count(&events, "referenced_resource_query_not_sent"),
            1,
            "{label}"
        );
    }
}

#[test]
fn pending_close_and_change_do_not_stop_the_plain_resource_query() {
    let mut state = steady(Some(active_talk()));
    state.pending_close = Some(CloseReason::User { scope: 0 });
    state.pending_change = Some(change_request());
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        while let Ok(ShioriMsg::Request { reply, .. }) = shiori_rx.recv() {
            let _ = reply.send(value("終了"));
        }
    });
    let id = ResourceId::Fixed("closebutton.caption");
    let (reply, reply_rx) = reply_channel();
    answer(&state, &shiori_tx, vec![id.clone()], reply);
    drop(shiori_tx);
    fake.join().expect("偽 SHIORI は panic しない");
    assert_eq!(
        reply_rx.recv().expect("応答は必ず 1 回返る"),
        vec![(id, ResourceOutcome::Value("終了".to_owned()))]
    );
}

#[test]
fn each_shiori_answer_maps_to_its_outcome() {
    let timeout = ShioriFailure::Timeout("1000ms".into());
    let ipc = ShioriFailure::Ipc("切れた".into());
    let failed = [&timeout, &ipc].map(|failure| ResourceOutcome::Failed(failure.to_string()));
    let [timed_out, cut] = failed.map(Some);
    let cases = [
        (
            value("つつかれると痛い"),
            Some(ResourceOutcome::Value("つつかれると痛い".to_owned())),
            0,
        ),
        (value(""), Some(ResourceOutcome::Value(String::new())), 0),
        (
            ShioriOutcome::NoContent,
            Some(ResourceOutcome::NoContent),
            0,
        ),
        (
            ShioriOutcome::Failed(ShioriFailure::Shiori("500 Internal Server Error".into())),
            Some(ResourceOutcome::NoContent),
            1,
        ),
        (
            ShioriOutcome::Failed(ShioriFailure::Status {
                status: 400,
                detail: "SHIORI error status 400".into(),
            }),
            Some(ResourceOutcome::NoContent),
            1,
        ),
        (ShioriOutcome::Failed(timeout), timed_out, 0),
        (ShioriOutcome::Failed(ipc), cut, 0),
    ];
    for (outcome, expected, error_responses) in cases {
        let (answer, seen, events) = ask(&steady(None), TOOLTIP, outcome);
        assert_eq!(answer, expected);
        assert_eq!(seen.len(), 1, "問い合わせは 1 回");
        assert_eq!(
            count(&events, "shiori_error_response"),
            error_responses,
            "{expected:?}"
        );
    }
}

#[test]
fn an_id_outside_the_table_fails_without_a_round_trip() {
    let (answer, seen, events) = ask(&steady(None), ResourceId::Fixed("OnBoot"), value("x"));
    assert!(
        matches!(&answer, Some(ResourceOutcome::Failed(why)) if why.contains("OnBoot")),
        "{answer:?}"
    );
    assert_eq!(seen, vec![]);
    logged_once(&events, Level::ERROR, "resource_id_not_allowed");
}

/// 受け手が待ちをやめていても落ちず、捨てたことを残す。
#[test]
fn a_dropped_receiver_is_only_logged() {
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (reply, reply_rx) = reply_channel();
    drop(reply_rx);
    let events = capture(|| {
        answer_referenced(
            &State::initial(),
            &shiori_tx,
            ReferencedResourceQuery {
                id: TOOLTIP,
                references: references(),
                reply,
            },
        );
    });
    assert_eq!(count(&events, "resource_query_reply_dropped"), 1);
}

/// 本物の殻へ `event` と `resource` の照会を続けて送り、最後に SHIORI へ届いた GET 2 本（綴りと Reference）を
/// 届いた順に返す。台本の形の答えが字のまま返り、再生が始まらないことも確かめる。
fn last_two_gets(
    event: KanadeMsg,
    resource: &'static str,
    references: Vec<String>,
) -> [(String, Vec<String>); 2] {
    const ANSWER: &str = r"\0\s[0]なに？\e";
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, sakura_rx) = mpsc::channel::<TalkCommand>();
    let fake = thread::spawn(move || {
        let mut gets = Vec::new();
        while let Ok(msg) = shiori_rx.recv() {
            match msg {
                ShioriMsg::Request { call, reply } => {
                    let outcome = match call {
                        ShioriCall::Get { id, references, .. } => {
                            let id = id.as_str().to_owned();
                            let outcome = if id == resource {
                                value(ANSWER)
                            } else {
                                ShioriOutcome::NoContent
                            };
                            gets.push((id, references));
                            outcome
                        }
                        ShioriCall::Notify { .. } => ShioriOutcome::Notified,
                    };
                    let _ = reply.send(outcome);
                }
                ShioriMsg::Unload { reply } => {
                    let _ = reply.send(ShioriOutcome::Unloaded);
                }
                ShioriMsg::Close => break,
            }
        }
        gets
    });
    let (kanade_tx, kanade) =
        spawn_kanade_with_stop_sink(config(), shiori_tx, sakura_tx, Box::new(|_, _| {}), None);
    let (reply, reply_rx) = reply_channel();
    for msg in [
        KanadeMsg::Boot,
        event,
        KanadeMsg::ReferencedResourceQuery(ReferencedResourceQuery {
            id: ResourceId::Fixed(resource),
            references,
            reply,
        }),
        KanadeMsg::Close,
    ] {
        kanade_tx.send(msg).expect("kanade に届く");
    }
    drop(kanade_tx);
    assert_eq!(
        reply_rx.recv_timeout(LIMIT).expect("答えが届く"),
        Some(ResourceOutcome::Value(ANSWER.to_owned()))
    );
    kanade.join().expect("kanade が止まる");
    let mut gets = fake.join().expect("偽 SHIORI は panic しない");
    assert!(
        !sakura_rx
            .try_iter()
            .any(|command| matches!(command, TalkCommand::Start(_))),
        "リソースの答えは再生されない"
    );
    gets.split_off(gets.len().saturating_sub(2))
        .try_into()
        .expect("GET が 2 本以上届く")
}

/// 本物の殻で、止まりの知らせに続けた照会が `OnMouseHover` の後に届き、台本の形の答えでも再生が始まらない。
#[test]
fn the_query_reaches_shiori_after_on_mouse_hover_and_starts_no_script() {
    let rest = KanadeMsg::Mouse(MouseInput {
        scope: 1,
        x: 12,
        y: -34,
        region: Some("Head".to_owned()),
        kind: MouseEventKind::Hover(HoverEdge::Rest),
    });
    let [(hover, hover_refs), (query, query_refs)] = last_two_gets(rest, "tooltip", references());
    assert_eq!(
        (hover.as_str(), query.as_str()),
        ("OnMouseHover", "tooltip")
    );
    assert_eq!(query_refs, references());
    assert_eq!(
        hover_refs[..6],
        query_refs[..],
        "座標・スコープ・当たり判定名の並びは OnMouseHover と同じ"
    );
}

/// 本物の殻で、リンクの照会が `OnChoiceHover` の後に同じ Reference で届き、台本の形の答えでも再生が始まらない。
#[test]
fn the_link_query_reaches_shiori_after_on_choice_hover_and_starts_no_script() {
    let link = ["題", "https://example.com/", "", "引数"]
        .map(str::to_owned)
        .to_vec();
    let event = KanadeMsg::RaiseEvent {
        id: "OnChoiceHover".to_owned(),
        references: link.clone(),
        method: ShioriMethod::Get,
        reply: None,
    };
    assert_eq!(
        last_two_gets(event, "balloon_tooltip", link.clone()),
        [
            ("OnChoiceHover".to_owned(), link.clone()),
            ("balloon_tooltip".to_owned(), link),
        ]
    );
}
