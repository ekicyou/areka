//! 外からの台本と頼まれたイベントの返事がパラレルの 1 本でも、頼んだ者への答えは印の無い台本と同じ。NOTIFY の返事は読まない。

use super::raise_reply_tests::{LIMIT, Rig, boot_to_steady, close, drain, spawn_with};
use super::*;
use crate::schedule::translate_test_support::config;
use crate::shiori::{ShioriBackend, spawn_shiori_actor};
use crate::sstp::{SstpNotifyOutcome, SstpSendOutcome};
use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};
use dola::time::testing::at_ms;
use std::sync::mpsc;

const PARALLEL: &str = r"\![parallel]\0\s[5]\e";
const OUTSIDE: &str = "UserDefinedX";
const PUMP: &str = "OnSecondChange";

fn send(rig: &Rig) -> SstpSendOutcome {
    send_script(rig, PARALLEL)
}

fn send_script(rig: &Rig, script: &str) -> SstpSendOutcome {
    let (reply, rx) = areka_actor::reply_channel();
    rig.kanade
        .send(KanadeMsg::SstpSend {
            script: script.into(),
            strict: Some(true),
            reply,
        })
        .expect("kanade に届く");
    rx.recv_timeout(LIMIT).expect("返事が届く")
}

fn notify(rig: &Rig) -> SstpNotifyOutcome {
    let (reply, rx) = areka_actor::reply_channel();
    rig.kanade
        .send(KanadeMsg::SstpNotify {
            event: OUTSIDE.into(),
            references: Vec::new(),
            strict: Some(true),
            reply,
        })
        .expect("kanade に届く");
    rx.recv_timeout(LIMIT).expect("返事が届く")
}

fn started_one_parallel(rig: &Rig) {
    match rig.talks.try_iter().collect::<Vec<_>>().as_slice() {
        [TalkCommand::StartParallel(start)] => {
            assert_eq!((start.script.as_str(), start.strict), (PARALLEL, true));
        }
        other => panic!("パラレルの開始 1 つのはず: {other:?}"),
    }
}

#[test]
fn a_parallel_gives_the_asker_the_same_answers() {
    let rig = spawn_with(Box::new(|id| {
        (id == OUTSIDE)
            .then(|| ShioriOutcome::Value(PARALLEL.into(), areka_talk::SecurityLevel::Local))
    }));
    assert_eq!(send(&rig), SstpSendOutcome::NotAccepted, "起動の前");
    assert_eq!(notify(&rig), SstpNotifyOutcome::NotAccepted, "起動の前");
    boot_to_steady(&rig);
    while rig.talks.try_recv().is_ok() {}

    assert_eq!(send(&rig), SstpSendOutcome::Accepted);
    assert!(drain(&rig.calls).is_empty(), "OnTranslate を送らない");
    started_one_parallel(&rig);

    assert_eq!(notify(&rig), SstpNotifyOutcome::Script(PARALLEL.into()));
    assert_eq!(drain(&rig.calls), [format!("GET {OUTSIDE}")]);
    started_one_parallel(&rig);
    close(rig);
}

/// 毎秒のイベントに、GET でも NOTIFY でもパラレルの 1 本を返す偽の SHIORI。NOTIFY の返事は本物と同じく型に載らない。
struct PumpShiori(mpsc::Sender<String>);

impl PumpShiori {
    fn answer(&self, method: &str, id: &str) -> Option<String> {
        let _ = self.0.send(format!("{method} {id}"));
        (id == PUMP).then(|| PARALLEL.to_string())
    }
}

impl ShioriBackend for PumpShiori {
    fn get(
        &mut self,
        id: &str,
        _: &[String],
        _: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        Ok(self.answer("GET", id))
    }

    fn notify(&mut self, id: &str, _: &[String], _: Option<&str>) -> Result<(), RequestError> {
        self.answer("NOTIFY", id);
        Ok(())
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

/// トークの最中の毎秒のイベントは NOTIFY なので、返事がパラレルの 1 本でも何も始めない。話していなければ始める。
#[test]
fn a_parallel_answered_to_a_notify_starts_nothing() {
    let (calls_tx, calls) = mpsc::channel();
    let (on_down, _down) = mpsc::channel();
    let (shiori, _handle, _) =
        spawn_shiori_actor(move || Ok(Box::new(PumpShiori(calls_tx))), on_down);
    let (talk_tx, talks) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let sink = Box::new(|_, _| {});
    let (kanade, handle) =
        spawn_kanade_with_stop_sink(config(), shiori, talk_tx, sink, Some(notice_tx));
    let rig = Rig {
        kanade,
        handle,
        calls,
        talks,
        notices,
    };
    boot_to_steady(&rig);
    while rig.talks.try_recv().is_ok() {}
    let tick = |ms| {
        let now = at_ms(ms);
        rig.kanade
            .send(KanadeMsg::Tick { now })
            .expect("kanade に届く");
        let (reply, rx) = areka_actor::reply_channel();
        rig.kanade
            .send(KanadeMsg::StatusQuery { reply })
            .expect("kanade に届く");
        rx.recv_timeout(LIMIT).expect("刻みを処理し終えた");
    };

    tick(1_000);
    assert_eq!(drain(&rig.calls), [format!("GET {PUMP}")]);
    assert_eq!(
        rig.talks.try_iter().count(),
        1,
        "前提: GET の返事なら始まる"
    );

    assert_eq!(send_script(&rig, r"\0主\e"), SstpSendOutcome::Accepted);
    assert!(matches!(rig.talks.try_recv(), Ok(TalkCommand::Start(_))));
    drain(&rig.calls);
    tick(2_000);
    assert_eq!(drain(&rig.calls), [format!("NOTIFY {PUMP}")]);
    assert!(rig.talks.try_recv().is_err(), "トークの指示は出ない");
    close(rig);
}
