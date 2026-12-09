//! post の完了の知らせ（`OnHostComplete`）が殻を通って SHIORI へ出る順と、殻の返事の材料の檻。
//!
//! 本物の殻を偽の shiori のスレッドにつなぐ。待ちはすべて受信端の受け取りで揃え、期限はハングを
//! 失敗に変えるための上限であり、実時間の経過に結果は依らない。

use super::raise_reply_tests::{
    LIMIT, RAISED, Respond, Rig, boot_to_steady, close, drain, raise, spawn_fake_shiori, spawn_with,
};
use super::*;
use crate::change::ShioriMethod;
use crate::host_post::{HostPost, PostOptions};
use crate::msg::{CloseReason, KanadeStopCause, KanadeStopped};
use crate::schedule::Phase;
use crate::schedule::resources::ResourceSink;
use crate::schedule::sstp::SstpAsk;
use crate::schedule::translate_test_support::config;
use crate::sstp::SstpNotifyOutcome;
use crate::talk::{TalkDone, TalkEndReason, TalkId};
use std::sync::mpsc;

/// 外から頼むイベントの名前（許可の表に無い名前）。
const OUTSIDE: &str = "UserDefinedX";
/// `OUTSIDE`・`RAISED` への偽の shiori の答え。`OnHostComplete` には 204 を返すので、完了の答えが
/// 返事に紛れれば台本の無い返事に変わる。
const RETURNED: &str = r"\h\s[0]頼まれた台本\e";

fn events_answer_scripts() -> Respond {
    Box::new(|id| match id {
        OUTSIDE | RAISED => Some(ShioriOutcome::Value(
            RETURNED.into(),
            areka_talk::SecurityLevel::Local,
        )),
        _ => None,
    })
}

/// 翻訳しない `Tag` 付きの SEND の post。
fn post(tag: &str, nobreak: bool) -> HostPost {
    HostPost::Send {
        script: format!(r"\h\s[0]{tag} の台本\e"),
        options: PostOptions {
            nobreak,
            notranslate: true,
            strict: false,
        },
        tag: Some(tag.to_string()),
    }
}

fn send_post(rig: &Rig, tag: &str, nobreak: bool) {
    rig.kanade
        .send(KanadeMsg::HostPost(post(tag, nobreak)))
        .expect("kanade に届く");
}

/// 次に届く再生の開始の番号。
fn next_talk(rig: &Rig) -> TalkId {
    match rig.talks.recv_timeout(LIMIT).expect("再生の開始が届く") {
        TalkCommand::Start(start) => start.talk_id,
        other => panic!("再生の開始のはず: {other:?}"),
    }
}

/// 偽の shiori の記録での `OnHostComplete` 1 つの綴り。
fn completion(tag: &str, status: &str, references: &[&str]) -> String {
    format!("GET OnHostComplete {tag} {status} {references:?}")
}

/// 終了の握手が始まると、控えた完了が並べた順に SHIORI へ出て、そのあとに `OnClose` と降ろす往復が続く。
#[test]
fn close_sends_the_held_completions_before_on_close_in_the_placed_order() {
    let rig = spawn_with(Box::new(|_| None));
    boot_to_steady(&rig);
    while rig.talks.try_recv().is_ok() {}

    send_post(&rig, "t7", false);
    let talk_id = next_talk(&rig);
    send_post(&rig, "t9", true);
    rig.kanade
        .send(KanadeMsg::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        })
        .expect("kanade に届く");
    rig.kanade
        .send(KanadeMsg::TalkDone(TalkDone {
            talk_id,
            reason: TalkEndReason::Ended,
            quit_reserved: false,
        }))
        .expect("kanade に届く");

    loop {
        match rig.notices.recv_timeout(LIMIT).expect("停止の通知が届く") {
            KanadeNotice::Stopped(KanadeStopped {
                cause: KanadeStopCause::CloseSilent,
                ..
            }) => break,
            KanadeNotice::Stopped(other) => panic!("OnClose が 204 の終了のはず: {other:?}"),
            _ => {}
        }
    }
    rig.handle.join().expect("kanade は自分で止まる");
    assert_eq!(
        drain(&rig.calls),
        vec![
            completion("t7", "200", &["SEND", "completed"]),
            completion("t9", "204", &["SEND"]),
            "GET OnClose".to_string(),
            "Unload".to_string(),
            "Close".to_string(),
        ]
    );
}

/// MCP の `raise_event`（外から頼まれたイベント）と汎用の通知の入口の返事は、同じ依頼の処理の中で
/// 送った `OnHostComplete` の答えでなく、頼まれたイベントの答えから作る。
#[test]
fn replies_come_from_the_raised_event_not_from_the_completion_sent_alongside() {
    let rig = spawn_with(events_answer_scripts());
    boot_to_steady(&rig);
    while rig.talks.try_recv().is_ok() {}

    send_post(&rig, "t7", false);
    next_talk(&rig);
    let (reply, rx) = areka_actor::reply_channel::<SstpNotifyOutcome>();
    rig.kanade
        .send(KanadeMsg::SstpNotify {
            event: OUTSIDE.into(),
            references: Vec::new(),
            strict: None,
            reply,
        })
        .expect("kanade に届く");
    assert_eq!(
        rx.recv_timeout(LIMIT).expect("返事が届く"),
        SstpNotifyOutcome::Script(RETURNED.into())
    );
    assert_eq!(
        drain(&rig.calls),
        vec![
            format!("GET {OUTSIDE}"),
            "GET OnTranslate".to_string(),
            completion("t7", "200", &["SEND", "interrupted"]),
        ],
        "割り込まれた t7 の完了は同じ依頼の処理の中で送った"
    );
    next_talk(&rig);

    send_post(&rig, "t8", false);
    next_talk(&rig);
    assert_eq!(raise(&rig, RAISED, ShioriMethod::Get), RaiseOutcome::Script);
    assert_eq!(
        drain(&rig.calls),
        vec![
            format!("GET {RAISED}"),
            "GET OnTranslate".to_string(),
            completion("t8", "200", &["SEND", "interrupted"]),
        ],
        "割り込まれた t8 の完了は同じ依頼の処理の中で送った"
    );
    close(rig);
}

/// 定常の依頼の処理の始まりでは、完了の控えも応答待ちの控えも空（決まった完了は同じ処理の中で送り切る）。
#[test]
fn every_request_processing_starts_with_no_held_completion() {
    let (shiori, calls) = spawn_fake_shiori(events_answer_scripts());
    let (sakura, _talks) = mpsc::channel::<TalkCommand>();
    let sink: ResourceSink = Box::new(|_, _| {});
    let mut state = State {
        phase: Phase::Steady { talk: None },
        ..State::initial()
    };
    let process = |state: &mut State, input: Input| {
        assert!(state.completes.pending.is_empty(), "始まりで完了の控えは空");
        assert!(state.completes.awaiting.is_none(), "始まりで応答待ちは無い");
        let (flow, _) = drive(state, input, &config(), &shiori, &sakura, &sink, None);
        assert!(matches!(flow, Drive::Continue), "止まらない");
    };

    process(
        &mut state,
        crate::actor_host_post::input_of(post("t7", false)),
    );
    process(
        &mut state,
        crate::actor_host_post::input_of(post("t9", true)),
    );
    process(
        &mut state,
        Input::SstpNotify {
            event: OUTSIDE.into(),
            references: Vec::new(),
            ask: SstpAsk::mcp_notify(None),
        },
    );
    process(
        &mut state,
        Input::RaiseEvent {
            id: RAISED.into(),
            references: Vec::new(),
            method: ShioriMethod::Get,
        },
    );
    process(
        &mut state,
        crate::actor_host_post::input_of(post("t10", false)),
    );
    let Phase::Steady {
        talk: Some(playing),
    } = &state.phase
    else {
        panic!("t10 が流れているはず");
    };
    let talk_id = playing.talk_id;
    process(
        &mut state,
        Input::TalkDone(TalkDone {
            talk_id,
            reason: TalkEndReason::Ended,
            quit_reserved: false,
        }),
    );
    assert!(state.completes.pending.is_empty());
    assert!(state.completes.awaiting.is_none());

    let sent: Vec<String> = drain(&calls)
        .into_iter()
        .filter(|call| call.starts_with("GET OnHostComplete"))
        .collect();
    assert_eq!(
        sent,
        vec![
            completion("t7", "200", &["SEND", "interrupted"]),
            completion("t10", "200", &["SEND", "completed"]),
        ]
    );
}
