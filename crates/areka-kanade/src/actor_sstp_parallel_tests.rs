//! 外からの台本と頼まれたイベントの返事がパラレルの 1 本でも、頼んだ者への答えは印の無い台本と同じ。

use super::raise_reply_tests::{LIMIT, Rig, boot_to_steady, close, drain, spawn_with};
use super::*;
use crate::sstp::{SstpNotifyOutcome, SstpSendOutcome};

const PARALLEL: &str = r"\![parallel]\0\s[5]\e";
const OUTSIDE: &str = "UserDefinedX";

fn send(rig: &Rig) -> SstpSendOutcome {
    let (reply, rx) = areka_actor::reply_channel();
    rig.kanade
        .send(KanadeMsg::SstpSend {
            script: PARALLEL.into(),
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
