//! 組を添えて外から頼まれたイベント（`KanadeMsg::SstpQuery`）の往復と返事の檻。
//!
//! 本物の殻と本物の shiori の回り役を同じ置き場でつなぎ、SHIORI だけを偽物にする。返事は一括の
//! 処理の後に送られるので、返事を受けた時点で要求の記録と再生の開始は出そろっている。

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use areka_actor::{ActorHandle, ReplyReceiver, reply_channel};
use areka_shiori_client::{
    CarriedReply, ExitKind, HelperStatus, RequestError, RequestHeaders, ShioriError, ShutdownError,
    ValueReply,
};
use areka_talk::{SecurityLevel, TalkCommand};
use tracing::Level;

use crate::actor::spawn_kanade_translating;
use crate::change::KanadeNotice;
use crate::msg::{KanadeMsg, KanadeStopCause, KanadeStopped, ShioriOutcome, SstpQuery};
use crate::pass_thru::{AnswerFacts, PassThru};
use crate::schedule::log_capture::{capture, logged_once};
use crate::schedule::sstp::{NOTIFY_ORIGIN, SstpAsk};
use crate::schedule::translate_test_support::{config, steady};
use crate::schedule::{Input, step};
use crate::shiori::{ShioriBackend, ShioriProbe, spawn_shiori_actor};
use crate::sstp::{QueryAnswer, SstpNotifyOutcome, SstpQueryOutcome, SstpSendOutcome};
use crate::translate::TranslateSeams;

use super::{FirstReply, SstpReply, answer};

/// ハングを失敗に変えるための受け取りの上限。
const LIMIT: Duration = Duration::from_secs(10);
/// 問い合わせるイベント。
const ASKED: &str = "OnAsked";
/// `ASKED` へ返す台本（翻訳の前）。
const RETURNED: &str = r"\h\s[0]答える台本\e";
/// `OnTranslate` の答え（翻訳の前と字を変えて見分ける）。
const TRANSLATED: &str = r"\h\s[0]翻訳した台本\e";

type Pairs = Vec<(String, String)>;
type Reply = Result<CarriedReply, RequestError>;
/// 名前ごとの答え（`None` なら既定）。
type Respond = Box<dyn Fn(&str) -> Option<Reply> + Send>;

fn pairs(list: &[(&str, &str)]) -> Pairs {
    list.iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// エラーでない応答（`script` が `None` なら台本なし）。
fn answered(status: u16, script: Option<&str>, headers: &[(&str, &str)]) -> Reply {
    Ok(CarriedReply {
        status,
        pass_thru: pairs(headers),
        result: Ok(script.map(|value| ValueReply {
            value: value.to_owned(),
            security_level: None,
        })),
    })
}

/// 偽の SHIORI が受けた要求 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    method: &'static str,
    id: String,
    references: Vec<String>,
    status: Option<String>,
    sender: String,
    sender_type: String,
    security_level: String,
    extra: Pairs,
}

/// 名前ごとに答えを選ぶ偽の SHIORI。`OnTranslate` へは `TRANSLATED` を、ほかの既定は 204 を返す。
struct FakeShiori {
    respond: Respond,
    sent: Sender<Sent>,
}

impl FakeShiori {
    fn record(
        &self,
        method: &'static str,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) {
        let _ = self.sent.send(Sent {
            method,
            id: id.to_owned(),
            references: references.to_vec(),
            status: status.map(str::to_owned),
            sender: headers.sender.to_owned(),
            sender_type: headers.sender_type.to_owned(),
            security_level: headers.security_level.to_owned(),
            extra: headers.extra.to_vec(),
        });
    }
}

impl ShioriBackend for FakeShiori {
    fn get(
        &mut self,
        id: &str,
        _: &[String],
        _: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        panic!("見出しの無い GET は使わないはず: {id}")
    }
    fn notify(&mut self, id: &str, _: &[String], _: Option<&str>) -> Result<(), RequestError> {
        panic!("見出しの無い NOTIFY は使わないはず: {id}")
    }
    fn get_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        self.get_carrying(id, references, status, headers)?.result
    }
    fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Reply {
        self.record("GET", id, references, status, headers);
        (self.respond)(id).unwrap_or_else(|| match id {
            "OnTranslate" => answered(200, Some(TRANSLATED), &[]),
            _ => answered(204, None, &[]),
        })
    }
    fn notify_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.record("NOTIFY", id, references, status, headers);
        Ok(())
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

/// 同じ置き場でつないだ殻と回り役、その外側の受信端。
struct Rig {
    kanade: Sender<KanadeMsg>,
    handle: ActorHandle,
    sent: Receiver<Sent>,
    talks: Receiver<TalkCommand>,
    notices: Receiver<KanadeNotice>,
}

/// 本物の殻と回り役を起こす（起動の合図はまだ送らない）。
fn spawn(respond: impl Fn(&str) -> Option<Reply> + Send + 'static) -> Rig {
    spawn_with_slot(respond, |workers| workers)
}

/// 殻へ渡す置き場を、回り役の置き場から `slot` で選ぶ [`spawn`]。
fn spawn_with_slot(
    respond: impl Fn(&str) -> Option<Reply> + Send + 'static,
    slot: fn(ShioriProbe) -> ShioriProbe,
) -> Rig {
    let (sent_tx, sent) = mpsc::channel();
    let (talk_tx, talks) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    // 死活の知らせはこの檻では使わない（失敗は往復の結果で届く）。
    let (on_down, _) = mpsc::channel();
    let (shiori, _, probe) = spawn_shiori_actor(
        move || {
            Ok(Box::new(FakeShiori {
                respond: Box::new(respond),
                sent: sent_tx,
            }) as Box<dyn ShioriBackend>)
        },
        on_down,
    );
    let (kanade, handle) = spawn_kanade_translating(
        config(),
        shiori,
        talk_tx,
        Box::new(|_, _| {}),
        Some(notice_tx),
        TranslateSeams::passthrough(),
        slot(probe),
    );
    Rig {
        kanade,
        handle,
        sent,
        talks,
        notices,
    }
}

/// 定常まで進め、起動の要求の記録と通知を読み捨てる。
fn boot_to_steady(rig: &Rig) {
    rig.kanade.send(KanadeMsg::Boot).expect("kanade に届く");
    while !matches!(
        rig.notices.recv_timeout(LIMIT).expect("定常の通知が届く"),
        KanadeNotice::Steady
    ) {}
    // 状態の答えは、定常の通知を出した一括の処理が済んでから返る。
    let (reply, status) = reply_channel();
    rig.kanade
        .send(KanadeMsg::StatusQuery { reply })
        .expect("kanade に届く");
    status.recv_timeout(LIMIT).expect("状態の答えが届く");
    while rig.sent.try_recv().is_ok() {}
    while rig.notices.try_recv().is_ok() {}
}

/// `ASKED` へ `answer` を返す、定常まで進んだ組。
fn steady_rig(answer: impl Fn() -> Reply + Send + 'static) -> Rig {
    let rig = spawn(move |id| (id == ASKED).then(&answer));
    boot_to_steady(&rig);
    rig
}

fn query_msg(
    event: &str,
    passing: &[(&str, &str)],
) -> (KanadeMsg, ReplyReceiver<SstpQueryOutcome>) {
    let (reply, rx) = reply_channel();
    let msg = KanadeMsg::SstpQuery(SstpQuery {
        event: event.to_owned(),
        references: vec!["r0".into(), "r1".into()],
        pass_thru: PassThru::mcp(pairs(passing)).expect("使える組"),
        reply,
    });
    (msg, rx)
}

fn query(rig: &Rig, event: &str, passing: &[(&str, &str)]) -> SstpQueryOutcome {
    let (msg, rx) = query_msg(event, passing);
    rig.kanade.send(msg).expect("kanade に届く");
    rx.recv_timeout(LIMIT).expect("返事がちょうど 1 回届く")
}

/// 同じ引数の `raise_event`。
fn raise(rig: &Rig, event: &str) -> SstpNotifyOutcome {
    let (reply, rx) = reply_channel();
    rig.kanade
        .send(KanadeMsg::SstpNotify {
            event: event.to_owned(),
            references: vec!["r0".into(), "r1".into()],
            strict: None,
            reply,
        })
        .expect("kanade に届く");
    rx.recv_timeout(LIMIT).expect("返事が届く")
}

/// 状態 200 の、台本つきの答え。
fn played(headers: &[(&str, &str)]) -> SstpQueryOutcome {
    SstpQueryOutcome::Answered(QueryAnswer {
        status: 200,
        headers: pairs(headers),
        is_error: false,
        script: Some(RETURNED.to_owned()),
    })
}

/// 今までに始まった再生の台本（待たない）。
fn started(rig: &Rig) -> Vec<String> {
    rig.talks
        .try_iter()
        .map(|command| match command {
            TalkCommand::Start(start) => start.script,
            other => panic!("再生の開始のほかは届かないはず: {other:?}"),
        })
        .collect()
}

fn close(rig: Rig) {
    rig.kanade.send(KanadeMsg::Close).expect("kanade に届く");
    rig.handle.join().expect("kanade が止まる");
}

#[test]
fn a_script_with_headers_is_answered_with_both_and_starts_one_talk() {
    let headers = [
        ("X-MCP-PassThru-Mood", "happy"),
        ("x-mcp-passthru-mood", ""),
    ];
    let rig = steady_rig(move || answered(200, Some(RETURNED), &headers));

    assert_eq!(
        query(&rig, ASKED, &[("Command", "status")]),
        SstpQueryOutcome::Answered(QueryAnswer {
            status: 200,
            headers: pairs(&headers),
            is_error: false,
            script: Some(RETURNED.to_owned()),
        }),
        "返る台本は翻訳の前"
    );

    assert_eq!(started(&rig), [TRANSLATED], "再生の開始は 1 つ");
    let sent: Vec<Sent> = rig.sent.try_iter().collect();
    assert_eq!(
        sent[0],
        Sent {
            method: "GET",
            id: ASKED.to_owned(),
            references: vec!["r0".to_owned(), "r1".to_owned()],
            status: None,
            sender: "MCP".to_owned(),
            sender_type: "external,sstp".to_owned(),
            security_level: "local".to_owned(),
            extra: pairs(&[("X-MCP-PassThru-Command", "status")]),
        }
    );
    close(rig);
}

#[test]
fn headers_without_a_script_start_no_talk() {
    let headers = [("X-MCP-PassThru-Mood", "happy")];
    for (status, script) in [(204, None), (200, Some(""))] {
        let rig = steady_rig(move || answered(status, script, &headers));

        assert_eq!(
            query(&rig, ASKED, &[]),
            SstpQueryOutcome::Answered(QueryAnswer {
                status: i32::from(status),
                headers: pairs(&headers),
                is_error: false,
                script: None,
            })
        );

        assert!(started(&rig).is_empty(), "{status}: 再生を始めない");
        let ids: Vec<String> = rig.sent.try_iter().map(|sent| sent.id).collect();
        assert_eq!(ids, [ASKED], "{status}: 翻訳を頼まない");
        close(rig);
    }
}

/// 送出とトークの記録は道具の名前で見分けられ、組は数だけが載る。
#[test]
fn records_name_the_tool_that_asked() {
    let carried = PassThru::mcp(pairs(&[("Command", "secret-value")])).expect("使える組");
    for (ask, tool, count) in [
        (SstpAsk::mcp_notify(None), "raise_event", "0"),
        (SstpAsk::mcp_query(carried), "query_shiori", "1"),
    ] {
        let events = capture(|| {
            let cfg = config();
            let notify = Input::SstpNotify {
                event: ASKED.to_owned(),
                references: Vec::new(),
                ask,
            };
            let (state, _) = step(steady(None), notify, &cfg);
            let reply = Input::ShioriReply {
                outcome: ShioriOutcome::Value(RETURNED.to_owned(), SecurityLevel::Local),
                origin: NOTIFY_ORIGIN,
            };
            step(state, reply, &cfg);
        });

        let sent = logged_once(&events, Level::DEBUG, "sstp_notify_sent");
        let talk = logged_once(&events, Level::INFO, "sstp_notify_talk");
        assert_eq!(sent.fields["tool"], tool);
        assert_eq!(talk.fields["tool"], tool);
        assert_eq!(sent.fields["pass_thru"], count);
        assert!(!format!("{events:?}").contains("secret-value"));
    }
}

/// 組のほかは同じ引数の `raise_event` と等しい要求が 1 回だけ届く（トークの前と、トークの最中の `Status`）。
#[test]
fn the_request_equals_that_of_raise_event_except_for_the_pairs() {
    let rig = steady_rig(|| answered(204, None, &[]));
    for talking in [false, true] {
        if talking {
            let (reply, rx) = reply_channel();
            rig.kanade
                .send(KanadeMsg::SstpSend {
                    script: RETURNED.to_owned(),
                    strict: None,
                    reply,
                })
                .expect("kanade に届く");
            let accepted = rx.recv_timeout(LIMIT).expect("返事が届く");
            assert_eq!(accepted, SstpSendOutcome::Accepted);
            while rig.sent.try_recv().is_ok() {}
        }

        assert_eq!(raise(&rig, ASKED), SstpNotifyOutcome::NoScript);
        query(&rig, ASKED, &[]);
        query(&rig, ASKED, &[("Command", "status")]);

        let sent: Vec<Sent> = rig.sent.try_iter().collect();
        let [raised, bare, carrying] = sent.as_slice() else {
            panic!("頼み 1 つにつき要求は 1 つ: {sent:#?}")
        };
        assert_eq!(raised.references, ["r0", "r1"]);
        assert_eq!(raised.status.is_some(), talking, "{raised:?}");
        assert_eq!(bare, raised, "組が空なら全部等しい");
        assert_eq!(
            carrying,
            &Sent {
                extra: pairs(&[("X-MCP-PassThru-Command", "status")]),
                ..raised.clone()
            }
        );
    }
    close(rig);
}

#[test]
fn the_event_is_sent_once_and_its_translation_carries_no_pairs() {
    let rig = steady_rig(|| answered(200, Some(RETURNED), &[]));

    assert_eq!(query(&rig, ASKED, &[("Command", "status")]), played(&[]));

    let sent: Vec<(&str, String, Pairs)> = rig
        .sent
        .try_iter()
        .map(|sent| (sent.method, sent.id, sent.extra))
        .collect();
    assert_eq!(
        sent,
        [
            (
                "GET",
                ASKED.to_owned(),
                pairs(&[("X-MCP-PassThru-Command", "status")])
            ),
            ("GET", "OnTranslate".to_owned(), Pairs::new()),
        ]
    );
    close(rig);
}

#[test]
fn an_answer_to_a_resource_name_is_played_too() {
    let rig = spawn(|id| (id == "username").then(|| answered(200, Some(RETURNED), &[])));
    boot_to_steady(&rig);
    assert!(started(&rig).is_empty(), "起動の照会の答えは再生しない");

    assert_eq!(query(&rig, "username", &[]), played(&[]));

    assert_eq!(started(&rig), [TRANSLATED]);
    close(rig);
}

/// 同じ応答でも、`raise_event` の要求に組は付かず、返事は台本だけになる。
#[test]
fn raise_event_after_a_query_neither_sends_pairs_nor_answers_headers() {
    let headers = [("X-MCP-PassThru-Mood", "happy")];
    let rig = steady_rig(move || answered(200, Some(RETURNED), &headers));
    assert_eq!(
        query(&rig, ASKED, &[("Command", "status")]),
        played(&headers)
    );
    while rig.sent.try_recv().is_ok() {}

    assert_eq!(
        raise(&rig, ASKED),
        SstpNotifyOutcome::Script(RETURNED.to_owned())
    );

    let sent: Vec<Sent> = rig.sent.try_iter().collect();
    assert!(sent.iter().all(|sent| sent.extra.is_empty()), "{sent:#?}");
    assert_eq!(started(&rig), [TRANSLATED, TRANSLATED]);
    close(rig);
}

#[test]
fn a_second_query_does_not_answer_the_headers_of_the_first() {
    const NEXT: &str = "OnAskedNext";
    let first = [("X-MCP-PassThru-Mood", "happy")];
    let second = [("X-MCP-PassThru-Weather", "rain")];
    let rig = spawn(move |id| match id {
        ASKED => Some(answered(200, Some(RETURNED), &first)),
        NEXT => Some(answered(200, Some(RETURNED), &second)),
        _ => None,
    });
    boot_to_steady(&rig);

    assert_eq!(query(&rig, ASKED, &[]), played(&first));
    assert_eq!(query(&rig, NEXT, &[]), played(&second));
    close(rig);
}

/// エラー応答は状態と見出しを返し、読めない応答は `Unreadable` になる。どちらも喋らず、kanade は止まらない。
#[test]
fn error_and_unreadable_answers_start_no_talk_and_keep_running() {
    let headers = [("X-MCP-PassThru-Reason", "busy")];
    let refused = move || {
        Ok(CarriedReply {
            status: 500,
            pass_thru: pairs(&headers),
            result: Err(ShioriError::Status {
                status: 500,
                error_level: None,
                error_description: None,
            }
            .into()),
        })
    };
    let error = |status, headers| {
        SstpQueryOutcome::Answered(QueryAnswer {
            status,
            headers,
            is_error: true,
            script: None,
        })
    };
    let scenes: [(Box<dyn Fn() -> Reply + Send>, SstpQueryOutcome); 3] = [
        (Box::new(refused), error(500, pairs(&headers))),
        (
            Box::new(|| Err(ShioriError::Abi { status: -3 }.into())),
            error(-3, Pairs::new()),
        ),
        (
            Box::new(|| Err(ShioriError::Parse.into())),
            SstpQueryOutcome::Unreadable,
        ),
    ];
    for (reply, expected) in scenes {
        let rig = steady_rig(reply);
        assert_eq!(query(&rig, ASKED, &[]), expected);
        assert_eq!(query(&rig, ASKED, &[]), expected, "次の問いにも答える");
        assert!(started(&rig).is_empty(), "{expected:?}: 再生を始めない");
        close(rig);
    }
}

#[test]
fn before_boot_a_query_is_not_accepted_and_sends_nothing() {
    let rig = spawn(|_| Some(answered(200, Some(RETURNED), &[])));

    assert_eq!(query(&rig, ASKED, &[]), SstpQueryOutcome::NotAccepted);

    assert_eq!(rig.sent.try_iter().count(), 0, "SHIORI へ送らない");
    assert!(started(&rig).is_empty(), "再生を始めない");
    close(rig);
}

/// 問い合わせでも、返った台本の翻訳でも、通信が切れれば `Failed` を返してから停止へ進む。
#[test]
fn a_lost_connection_is_failed_and_stops_the_ghost() {
    for lost in [ASKED, "OnTranslate"] {
        let rig = spawn(move |id| match id {
            _ if id == lost => Some(Err(RequestError::Timeout)),
            ASKED => Some(answered(
                200,
                Some(RETURNED),
                &[("X-MCP-PassThru-Mood", "happy")],
            )),
            _ => None,
        });
        boot_to_steady(&rig);

        assert_eq!(
            query(&rig, ASKED, &[]),
            SstpQueryOutcome::Failed,
            "{lost} で切れる"
        );

        assert!(started(&rig).is_empty(), "{lost}: 再生を始めない");
        match rig.notices.recv_timeout(LIMIT).expect("停止の通知が届く") {
            KanadeNotice::Stopped(KanadeStopped {
                cause: KanadeStopCause::Fault(_),
                ..
            }) => {}
            other => panic!("{lost}: 停止の通知（Fault）のはず: {other:?}"),
        }
        rig.handle.join().expect("kanade は自分で止まる");
    }
}

#[test]
fn a_dropped_reply_receiver_still_plays_and_keeps_running() {
    let rig = steady_rig(|| answered(200, Some(RETURNED), &[]));

    let (msg, rx) = query_msg(ASKED, &[]);
    drop(rx);
    rig.kanade.send(msg).expect("kanade に届く");

    // 受信は順に 1 件ずつなので、後の返事が届けば前の依頼の処理は済んでいる。
    assert_eq!(query(&rig, ASKED, &[]), played(&[]), "次の問いに答える");
    assert_eq!(
        started(&rig),
        [TRANSLATED, TRANSLATED],
        "受け手の居ない依頼の台本も再生する"
    );
    close(rig);
}

#[test]
fn a_shell_without_the_shared_slot_answers_unreadable_and_still_plays() {
    let rig = spawn_with_slot(
        |id| (id == ASKED).then(|| answered(200, Some(RETURNED), &[])),
        |_| ShioriProbe::default(),
    );
    boot_to_steady(&rig);

    assert_eq!(query(&rig, ASKED, &[]), SstpQueryOutcome::Unreadable);

    assert_eq!(started(&rig), [TRANSLATED]);
    close(rig);
}

/// 返事の決め方の順と、残す警告。どの道でも置き場は空になる（記録を見るため、呼んだスレッドで返事を組む）。
#[test]
fn every_way_of_answering_empties_the_slot_and_warns_only_on_defects() {
    let facts = || {
        Some(AnswerFacts::Answered {
            status: 200,
            headers: Pairs::new(),
            is_error: false,
        })
    };
    let script = || Some(FirstReply::Script(RETURNED.to_owned()));
    let failed = || Some(FirstReply::Failed);
    let unreadable = Some(AnswerFacts::Unreadable);
    use SstpQueryOutcome::{Failed, NotAccepted, Unreadable};
    for (stopped, accepted, first, facts, expected, warning) in [
        (true, false, script(), facts(), Failed, None),
        (false, false, script(), facts(), NotAccepted, None),
        (
            false,
            true,
            None,
            facts(),
            NotAccepted,
            Some("sstp_notify_no_round_trip"),
        ),
        (false, true, failed(), facts(), Failed, None),
        (false, true, script(), unreadable, Unreadable, None),
        (false, true, script(), facts(), played(&[]), None),
        (
            false,
            true,
            script(),
            None,
            Unreadable,
            Some("sstp_query_no_facts"),
        ),
    ] {
        let scene = format!("{stopped} {accepted} {first:?} {facts:?}");
        let probe = ShioriProbe::default();
        probe.set_answer(facts);
        let (reply, rx) = reply_channel();
        let pending = SstpReply::Query {
            reply,
            accepted,
            probe: probe.clone(),
        };

        let events = capture(|| answer(pending, stopped, first));

        let outcome = rx.recv_timeout(LIMIT).expect("返事が届く");
        assert_eq!(outcome, expected, "{scene}");
        assert_eq!(probe.take_answer(), None, "{scene}");
        let warned: Vec<&str> = events
            .iter()
            .filter(|event| event.level <= Level::WARN)
            .filter_map(|event| event.event.as_deref())
            .collect();
        assert_eq!(warned, Vec::from_iter(warning), "{scene}");
    }
}
