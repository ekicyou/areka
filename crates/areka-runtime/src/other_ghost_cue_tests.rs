use super::*;
use crate::consumer_ledger::test_support::carrier_cue;
use areka_kanade::talk::{SpokenKinds, SstpKind};
use log_capture_kit::{LineFormat, capture_lines};
use std::sync::mpsc::{Receiver, channel};

const TALK: TalkId = TalkId(7);

fn spoken() -> Arc<SpokenTalk> {
    Arc::new(SpokenTalk::new(
        Arc::from("\\0hello\\e"),
        None,
        SpokenKinds::default(),
    ))
}

fn meta_with(spoken: Option<Arc<SpokenTalk>>) -> TalkMeta {
    TalkMeta {
        spoken,
        ..Default::default()
    }
}

/// 配送と同じ手順（複製の直後に `begin_talk`）で 1 トーク分の受け口を作る。
fn talk_sink(
    origin: ScriptOrigin,
    spoken: Option<Arc<SpokenTalk>>,
) -> (Box<dyn BootCueSink>, Receiver<OtherGhostCue>) {
    let (tx, rx) = channel();
    let mut talk = OtherGhostCueSink::new(tx).clone_box();
    talk.begin_talk(TALK, origin, &meta_with(spoken));
    (talk, rx)
}

/// 喋った中身の無いトークで 1 つの命令を流し、届いた値と記録を返す。
fn run_one(name: &str, args: &[&str]) -> (Vec<OtherGhostCue>, Vec<String>) {
    let (mut talk, rx) = talk_sink(ScriptOrigin::GHOST, None);
    let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
        talk.emit(carrier_cue(name, args));
        drop(talk);
    });
    (rx.try_iter().collect(), logs)
}

fn sent(cues: &[OtherGhostCue]) -> &OtherGhostSend {
    match cues {
        [OtherGhostCue::Send(send)] => send,
        other => panic!("頼みが 1 つだけ届くはず: {other:?}"),
    }
}

#[test]
fn raiseother_splits_targets_event_and_references() {
    let (cues, _) = run_one("raiseother", &["A\u{1}B", "OnHello", "r0", "r1"]);
    let send = sent(&cues);
    assert_eq!(send.verb, OtherGhostVerb::Raise);
    assert_eq!(send.targets, "A\u{1}B");
    assert_eq!(send.event, "OnHello");
    assert_eq!(
        send.references.iter().map(|r| &**r).collect::<Vec<_>>(),
        ["r0", "r1"]
    );
    assert_eq!(send.level, SecurityLevel::Local);
    assert_eq!(send.talk_id, TALK);
}

#[test]
fn notifyother_without_references_sends_empty_references() {
    let (cues, _) = run_one("notifyother", &["__SYSTEM_ALL_GHOST__", "OnNotice"]);
    let send = sent(&cues);
    assert_eq!(send.verb, OtherGhostVerb::Notify);
    assert_eq!(send.event, "OnNotice");
    assert!(send.references.is_empty());
}

#[test]
fn tag_without_event_name_is_not_sent_and_warns() {
    for args in [&["A"][..], &["A", ""][..], &[][..]] {
        let (cues, logs) = run_one("raiseother", args);
        assert!(cues.is_empty(), "{args:?} は送らない: {cues:?}");
        let warns: Vec<_> = logs
            .iter()
            .filter(|l| l.contains("level=WARN") && l.contains("other_ghost_cue_no_event"))
            .collect();
        assert_eq!(warns.len(), 1, "{logs:?}");
        assert!(warns[0].contains("raiseother"), "{}", warns[0]);
        assert!(warns[0].contains("talk_id=7"), "{}", warns[0]);
    }
}

#[test]
fn notice_values_are_read_in_lowercase_only() {
    for (value, mode) in [
        ("true", TalkNoticeMode::After),
        ("after", TalkNoticeMode::After),
        ("before", TalkNoticeMode::Before),
        ("false", TalkNoticeMode::Off),
    ] {
        let (cues, _) = run_one("set", &["otherghosttalk", value]);
        assert_eq!(cues, vec![OtherGhostCue::SetTalkNotice(mode)], "{value}");
    }
}

#[test]
fn unreadable_notice_value_is_not_sent_and_warns() {
    for args in [
        &["otherghosttalk", "sometimes"][..],
        &["otherghosttalk", "TRUE"][..],
        &["otherghosttalk"][..],
    ] {
        let (cues, logs) = run_one("set", args);
        assert!(cues.is_empty(), "{args:?} は送らない: {cues:?}");
        assert_eq!(
            logs.iter()
                .filter(
                    |l| l.contains("level=WARN") && l.contains("other_ghost_cue_bad_notice_mode")
                )
                .count(),
            1,
            "{logs:?}"
        );
    }
}

#[test]
fn external_treated_script_sends_external_level() {
    let lowered = ScriptOrigin {
        level: SecurityLevel::External,
        ..ScriptOrigin::GHOST
    };
    let not_owned = ScriptOrigin {
        sstp: SstpKind::NotOwned,
        ..ScriptOrigin::MCP_NOTIFY
    };
    for origin in [lowered, not_owned] {
        let (mut talk, rx) = talk_sink(origin, None);
        talk.emit(carrier_cue("raiseother", &["A", "OnHello"]));
        drop(talk);
        let cues: Vec<_> = rx.try_iter().collect();
        assert_eq!(sent(&cues).level, SecurityLevel::External, "{origin:?}");
    }
}

#[test]
fn began_then_ended_wrap_the_talk() {
    let spoken = spoken();
    let (mut talk, rx) = talk_sink(ScriptOrigin::GHOST, Some(spoken.clone()));
    talk.emit(carrier_cue("set", &["otherghosttalk", "before"]));
    drop(talk);
    let cues: Vec<_> = rx.try_iter().collect();
    assert_eq!(
        cues,
        vec![
            OtherGhostCue::Began(spoken.clone()),
            OtherGhostCue::SetTalkNotice(TalkNoticeMode::Before),
            OtherGhostCue::Ended(spoken),
        ]
    );
}

#[test]
fn unstarted_clone_and_registered_sink_send_nothing_on_drop() {
    let (tx, rx) = channel();
    let registered = OtherGhostCueSink::new(tx);
    drop(registered.clone_box());
    drop(registered);
    assert!(rx.try_iter().next().is_none());
}

#[test]
fn start_without_spoken_sends_no_began_and_logs_unsealed() {
    let (tx, rx) = channel();
    let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
        let mut talk = OtherGhostCueSink::new(tx).clone_box();
        talk.begin_talk(TALK, ScriptOrigin::GHOST, &meta_with(None));
        drop(talk);
    });
    assert!(rx.try_iter().next().is_none());
    assert!(
        logs.iter()
            .any(|l| l.contains("level=DEBUG") && l.contains("other_ghost_talk_unsealed")),
        "{logs:?}"
    );
}

#[test]
fn other_commands_send_nothing() {
    for (name, args) in [
        ("set", &["windowstate", "stayontop"][..]),
        ("raise", &["OnX"][..]),
        ("notify", &["OnX"][..]),
        ("enter", &["nouserbreakmode"][..]),
    ] {
        let (cues, _) = run_one(name, args);
        assert!(cues.is_empty(), "{name} は担当外: {cues:?}");
    }
}
