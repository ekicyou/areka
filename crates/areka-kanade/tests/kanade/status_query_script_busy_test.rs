//! 殻の状態の問い合わせの返事に載る `scriptbusy` の時点の統合檻。
//!
//! 偽の sakura は始めたトークの `TalkDone` をすべて握ったまま返さず、トークの終わりはテストが
//! `KanadeMsg::TalkDone` を送って決める。問い合わせは他の入力と同じ受信箱に並ぶので、先に送った
//! 入力の処理が済んだ後の状態が返る。

use areka_actor::reply_channel;
use areka_kanade::{
    KanadeConfig, KanadeMsg, RaiseOutcome, ShioriMethod, StatusQueryReply, TalkGap,
    host_post::{HostPost, PostOptions},
    sstp::SstpSendOutcome,
};
use areka_talk::{TalkDone, TalkEndReason, TalkId};
use dola::time::testing::at_ms;

use super::common::{
    DEFAULT_TIMEOUT, Fixture, Harness, QuitPolicy, send, spawn_harness_gated, tick,
};

const RAISED: &str = "OnInstallCompleteEx";
const CHOICE_ID: &str = "頻度変更";

fn harness() -> Harness {
    let (harness, _gate) = spawn_harness_gated(
        KanadeConfig::new("master", "1.0.0"),
        Fixture::default()
            .without_boot_greeting()
            .with_response(RAISED, r"\0\s[0]入れてくれてありがとう\e".to_string()),
        QuitPolicy::Fixed(false),
        (0..8).collect(),
    );
    send(&harness, KanadeMsg::Boot);
    harness
}

fn status(harness: &Harness) -> String {
    let (reply, receiver) = reply_channel::<StatusQueryReply>();
    send(harness, KanadeMsg::StatusQuery { reply });
    receiver
        .recv_timeout(DEFAULT_TIMEOUT)
        .expect("問い合わせはその場で答えられるはず")
        .render()
}

fn sstp_send(harness: &Harness, script: &str) -> SstpSendOutcome {
    let (reply, receiver) = reply_channel::<SstpSendOutcome>();
    send(
        harness,
        KanadeMsg::SstpSend {
            script: script.to_string(),
            strict: None,
            reply,
        },
    );
    receiver
        .recv_timeout(DEFAULT_TIMEOUT)
        .expect("台本を送る要求の返事が届くはず")
}

fn nobreak_post(harness: &Harness, script: &str) {
    send(
        harness,
        KanadeMsg::HostPost(HostPost::Send {
            script: script.to_string(),
            options: PostOptions {
                nobreak: true,
                ..PostOptions::default()
            },
            tag: None,
        }),
    );
}

fn talk_done(harness: &Harness, id: u64) {
    send(
        harness,
        KanadeMsg::TalkDone(TalkDone {
            talk_id: TalkId(id),
            reason: TalkEndReason::Ended,
            quit_reserved: false,
        }),
    );
}

fn stop(harness: Harness, what: &str) {
    send(&harness, KanadeMsg::Close);
    harness.finish(what);
}

#[test]
fn script_busy_right_after_send_reply_and_gone_after_talk_done() {
    let harness = harness();
    assert_eq!(status(&harness), "", "起動直後は台本が無い");

    assert_eq!(
        sstp_send(&harness, r"\0\s[0]こんにちは\e"),
        SstpSendOutcome::Accepted
    );
    assert_eq!(status(&harness), "talking,scriptbusy");

    talk_done(&harness, 1);
    assert_eq!(
        status(&harness),
        "",
        "TalkDone の後は scriptbusy が外れるはず"
    );
    stop(harness, "scriptbusy send");
}

#[test]
fn script_busy_right_after_raise_event_reply_that_plays_a_script() {
    let harness = harness();
    let (reply, receiver) = reply_channel::<RaiseOutcome>();
    send(
        &harness,
        KanadeMsg::RaiseEvent {
            id: RAISED.to_string(),
            references: Vec::new(),
            method: ShioriMethod::Get,
            reply: Some(reply),
        },
    );
    assert_eq!(
        receiver.recv_timeout(DEFAULT_TIMEOUT).expect("返事が届く"),
        RaiseOutcome::Script
    );
    assert_eq!(status(&harness), "talking,scriptbusy");

    talk_done(&harness, 1);
    assert_eq!(status(&harness), "");
    stop(harness, "scriptbusy raise");
}

#[test]
fn queued_nobreak_script_is_busy_without_talking_before_it_starts() {
    let harness = harness();
    assert_eq!(
        sstp_send(&harness, r"\0\s[0]ひとつめ\e"),
        SstpSendOutcome::Accepted
    );
    let (gap_reply, gap) = reply_channel::<TalkGap>();
    send(
        &harness,
        KanadeMsg::AwaitTalkGap {
            raise: None,
            reply: gap_reply,
        },
    );
    nobreak_post(&harness, r"\0\s[0]ふたつめ\e");
    assert_eq!(status(&harness), "talking,scriptbusy");

    talk_done(&harness, 1);
    assert_eq!(
        gap.recv_timeout(DEFAULT_TIMEOUT)
            .expect("切れ目の結果が届く"),
        TalkGap::Reached {
            marked: None,
            script: None
        }
    );
    assert_eq!(
        status(&harness),
        "scriptbusy",
        "列の台本が始まる前は talking が無く scriptbusy が残るはず"
    );

    tick(&harness, at_ms(1_000));
    assert_eq!(status(&harness), "talking,scriptbusy", "列の台本が始まった");

    talk_done(&harness, 2);
    assert_eq!(status(&harness), "");
    stop(harness, "scriptbusy queued");
}

#[test]
fn click_wait_is_busy() {
    let harness = harness();
    assert_eq!(
        sstp_send(&harness, r"\0\s[0]押してね\x\e"),
        SstpSendOutcome::Accepted
    );
    assert_eq!(
        status(&harness),
        "talking,scriptbusy",
        "クリック待ちで止まったトークは再生中のまま"
    );
    talk_done(&harness, 1);
    assert_eq!(status(&harness), "");
    stop(harness, "scriptbusy click wait");
}

#[test]
fn choice_wait_is_not_busy_unless_another_script_is_queued() {
    let harness = harness();
    assert_eq!(
        sstp_send(&harness, r"\0\s[0]どうする？\q[頻度,頻度変更]\e"),
        SstpSendOutcome::Accepted
    );
    send(
        &harness,
        KanadeMsg::ChoiceWaiting {
            talk_id: TalkId(1),
            choice_ids: vec![CHOICE_ID.to_string()],
            display_end: at_ms(0),
            timeout_directive: None,
        },
    );
    assert_eq!(
        status(&harness),
        "talking,choosing",
        "選択肢の選びの待ちは台本の再生の終わった後"
    );

    nobreak_post(&harness, r"\0\s[0]あとで\e");
    assert_eq!(
        status(&harness),
        "talking,choosing,scriptbusy",
        "選びの待ちでも列に別の台本があれば立つ"
    );
    stop(harness, "scriptbusy choice");
}
