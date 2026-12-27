//! 組を添えて外から頼まれたイベント（`KanadeMsg::SstpQuery`）の往復と返事の檻。
//!
//! 本物の殻と本物の shiori の回り役を同じ置き場でつなぎ、SHIORI だけを偽物にする。返事は一括の
//! 処理の後に送られるので、返事を受けた時点で要求の記録と再生の開始は出そろっている。

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use areka_actor::{ActorHandle, ReplyReceiver, reply_channel};
use areka_shiori_client::{
    CarriedReply, ExitKind, HelperStatus, RequestError, RequestHeaders, ShutdownError, ValueReply,
};
use areka_talk::{SecurityLevel, TalkCommand};
use tracing::Level;

use crate::actor::spawn_kanade_translating;
use crate::change::KanadeNotice;
use crate::msg::{KanadeMsg, ShioriOutcome, SstpQuery};
use crate::pass_thru::PassThru;
use crate::schedule::log_capture::{capture, logged_once};
use crate::schedule::sstp::{NOTIFY_ORIGIN, SstpAsk};
use crate::schedule::translate_test_support::{config, steady};
use crate::schedule::{Input, step};
use crate::shiori::{ShioriBackend, spawn_shiori_actor};
use crate::sstp::{QueryAnswer, SstpQueryOutcome};
use crate::translate::TranslateSeams;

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
        probe,
    );
    Rig {
        kanade,
        handle,
        sent,
        talks,
        notices,
    }
}

/// 定常まで進め、起動の要求の記録を読み捨てる。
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
}

/// `ASKED` へ `answer` を返す、定常まで進んだ組。
fn steady_rig(answer: impl Fn() -> Reply + Send + 'static) -> Rig {
    let rig = spawn(move |id| (id == ASKED).then(&answer));
    boot_to_steady(&rig);
    rig
}

fn send_query(rig: &Rig, event: &str, passing: &[(&str, &str)]) -> ReplyReceiver<SstpQueryOutcome> {
    let (reply, rx) = reply_channel();
    rig.kanade
        .send(KanadeMsg::SstpQuery(SstpQuery {
            event: event.to_owned(),
            references: vec!["r0".into(), "r1".into()],
            pass_thru: PassThru::mcp(pairs(passing)).expect("使える組"),
            reply,
        }))
        .expect("kanade に届く");
    rx
}

fn query(rig: &Rig, event: &str, passing: &[(&str, &str)]) -> SstpQueryOutcome {
    send_query(rig, event, passing)
        .recv_timeout(LIMIT)
        .expect("返事がちょうど 1 回届く")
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
