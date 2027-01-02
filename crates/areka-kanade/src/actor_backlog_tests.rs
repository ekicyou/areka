//! 溜まった通知を捨てる檻。
//!
//! 種類の判定は伝言を 1 通ずつ渡して確かめる。殻の輪への効き目と記録は、本物の殻を偽の SHIORI に
//! つないで確かめる（殻は捕捉の窓の中で起こすので、殻のスレッドの記録も窓に入る）。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use areka_actor::{ActorHandle, reply_channel};
use areka_talk::{
    ParallelDone, ParallelEndReason, SecurityLevel, TalkCommand, TalkDone, TalkEndReason, TalkId,
};
use dola::time::testing::at_ms;
use tracing::Level;

use super::*;
use crate::actor::spawn_kanade_translating;
use crate::anchor_input::AnchorInput;
use crate::change::{
    ChangeOrigin, ChangeRequest, ChangeTarget, KanadeNotice, RaiseOutcome, ShioriMethod,
};
use crate::host_post::HostPost;
use crate::msg::{
    ChoiceInput, CloseReason, KanadeConfig, MouseButton, MouseEventKind, MouseInput,
    MoveCompleteNotice, MoveFinished, MoveResult, ReferencedResourceQuery, ScriptRaise, ShioriCall,
    ShioriDownKind, ShioriMsg, ShioriOutcome, SstpQuery,
};
use crate::other_ghost::OtherGhostEvent;
use crate::pass_thru::PassThru;
use crate::schedule::log_capture::{CapturedEvent, capture, logged_once};
use crate::schedule::resource_id::ResourceId;
use crate::schedule::translate_test_support::config;
use crate::shiori::ShioriProbe;
use crate::status::ExecutionStateUpdate;

/// ハングを失敗に変えるための受け取りの上限。
const LIMIT: Duration = Duration::from_secs(10);

const GHOST: &str = "窓際のゴースト";

fn seams(discard: impl Fn() -> bool + Send + 'static) -> TranslateSeams {
    TranslateSeams {
        discard_backlog: Box::new(discard),
        ..TranslateSeams::passthrough()
    }
}

fn double_click() -> KanadeMsg {
    KanadeMsg::Mouse(MouseInput {
        scope: 0,
        x: 5,
        y: 7,
        region: None,
        kind: MouseEventKind::DoubleClick {
            button: MouseButton::Left,
        },
    })
}

/// 捨ててよい 3 種類。
fn notices() -> [(&'static str, KanadeMsg); 3] {
    [
        ("Tick", KanadeMsg::Tick { now: at_ms(1_000) }),
        ("Mouse", double_click()),
        (
            "ChoiceTimeoutDue",
            KanadeMsg::ChoiceTimeoutDue { now: at_ms(1_000) },
        ),
    ]
}

/// 捨ててはならない種類の全部（返信端の受け手はここで落とす）。
fn kept() -> Vec<(&'static str, KanadeMsg)> {
    let talk_id = TalkId(1);
    vec![
        ("Boot", KanadeMsg::Boot),
        (
            "TalkDone",
            KanadeMsg::TalkDone(TalkDone {
                talk_id,
                reason: TalkEndReason::Ended,
                quit_reserved: false,
                break_position: None,
            }),
        ),
        (
            "ParallelDone",
            KanadeMsg::ParallelDone(ParallelDone {
                talk_id,
                reason: ParallelEndReason::Ended,
            }),
        ),
        (
            "CloseRequest",
            KanadeMsg::CloseRequest {
                reason: CloseReason::System,
            },
        ),
        (
            "ForceQuit",
            KanadeMsg::ForceQuit {
                reason: CloseReason::System,
            },
        ),
        (
            "ShioriDown",
            KanadeMsg::ShioriDown {
                kind: ShioriDownKind::HelperExited,
                reason: String::new(),
            },
        ),
        ("Close", KanadeMsg::Close),
        (
            "Choice",
            KanadeMsg::Choice(ChoiceInput {
                id: String::new(),
                label: String::new(),
                scope: 0,
                references: Vec::new(),
            }),
        ),
        (
            "Anchor",
            KanadeMsg::Anchor(AnchorInput {
                id: String::new(),
                text: String::new(),
                scope: 0,
                references: Vec::new(),
            }),
        ),
        (
            "ChoiceWaiting",
            KanadeMsg::ChoiceWaiting {
                talk_id,
                choice_ids: Vec::new(),
                display_end: at_ms(0),
                timeout_directive: None,
            },
        ),
        (
            "UserBreak",
            KanadeMsg::UserBreak {
                scope: 0,
                talk_id: None,
            },
        ),
        (
            "ResourceQuery",
            KanadeMsg::ResourceQuery {
                ids: Vec::new(),
                reply: reply_channel().0,
            },
        ),
        (
            "ReferencedResourceQuery",
            KanadeMsg::ReferencedResourceQuery(ReferencedResourceQuery {
                id: ResourceId::Fixed("tooltip"),
                references: Vec::new(),
                reply: reply_channel().0,
            }),
        ),
        (
            "ChangeGhost",
            KanadeMsg::ChangeGhost(ChangeRequest {
                target: ChangeTarget {
                    sakura_name: String::new(),
                    name: String::new(),
                    dir: String::new(),
                },
                origin: ChangeOrigin::Manual,
                raise_event: false,
            }),
        ),
        (
            "RaiseEvent",
            KanadeMsg::RaiseEvent {
                id: String::new(),
                references: Vec::new(),
                method: ShioriMethod::Notify,
                reply: Some(reply_channel().0),
            },
        ),
        (
            "AwaitTalkGap",
            KanadeMsg::AwaitTalkGap {
                raise: None,
                reply: reply_channel().0,
            },
        ),
        (
            "ExecutionState",
            KanadeMsg::ExecutionState(ExecutionStateUpdate::NoUserBreak(true)),
        ),
        (
            "StatusQuery",
            KanadeMsg::StatusQuery {
                reply: reply_channel().0,
            },
        ),
        ("BalloonTimeout", KanadeMsg::BalloonTimeout { talk_id }),
        (
            "SstpSend",
            KanadeMsg::SstpSend {
                script: String::new(),
                strict: None,
                reply: reply_channel().0,
            },
        ),
        (
            "SstpNotify",
            KanadeMsg::SstpNotify {
                event: String::new(),
                references: Vec::new(),
                strict: None,
                reply: reply_channel().0,
            },
        ),
        (
            "SstpQuery",
            KanadeMsg::SstpQuery(SstpQuery {
                event: String::new(),
                references: Vec::new(),
                pass_thru: PassThru::mcp(Vec::new()).expect("空の組"),
                reply: reply_channel().0,
            }),
        ),
        (
            "HostPost",
            KanadeMsg::HostPost(HostPost::Invalid {
                command: String::new(),
                tag: String::new(),
            }),
        ),
        (
            "PropertyEvent",
            KanadeMsg::PropertyEvent {
                id: String::new(),
                references: Vec::new(),
            },
        ),
        (
            "ScriptRaise",
            KanadeMsg::ScriptRaise(ScriptRaise {
                id: String::new(),
                references: Vec::new(),
                method: ShioriMethod::Notify,
                talk_id,
                level: SecurityLevel::Local,
            }),
        ),
        (
            "OtherGhostEvent",
            KanadeMsg::OtherGhostEvent(OtherGhostEvent {
                id: String::new(),
                references: Arc::new([]),
                method: ShioriMethod::Notify,
                from: None,
                level: SecurityLevel::Local,
                reply: Some(reply_channel().0),
            }),
        ),
        (
            "MoveFinished",
            KanadeMsg::MoveFinished(MoveFinished {
                flow: None,
                notice: MoveCompleteNotice {
                    id: String::new(),
                    scope: 0,
                    result: MoveResult::Complete,
                    position: None,
                    remaining: None,
                    elapsed_ms: 0,
                },
                release: None,
            }),
        ),
    ]
}

#[test]
fn only_tick_mouse_and_choice_timeout_are_discarded_while_the_seam_is_true() {
    let seams = seams(|| true);
    let mut backlog = Backlog::new(GHOST.to_string());
    for (name, msg) in notices() {
        assert!(backlog.discards(&seams, &msg), "{name} は捨てる");
    }
    for (name, msg) in kept() {
        assert!(!backlog.discards(&seams, &msg), "{name} は捨てない");
    }
}

#[test]
fn nothing_is_discarded_through_the_passthrough_seam() {
    let seams = TranslateSeams::passthrough();
    let mut backlog = Backlog::new(GHOST.to_string());
    for (name, msg) in notices().into_iter().chain(kept()) {
        assert!(!backlog.discards(&seams, &msg), "{name} は捨てない");
    }
}

/// 本物の殻と、受けた呼出の名前を記録する偽の SHIORI。
struct Rig {
    kanade: Sender<KanadeMsg>,
    handle: ActorHandle,
    calls: Receiver<String>,
    /// 捨てる口の答え。
    discard: Arc<AtomicBool>,
}

/// 定常まで進め、起動の呼出の記録を読み捨てる。
fn steady_rig() -> Rig {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (calls_tx, calls) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(msg) = shiori_rx.recv() {
            let (name, outcome, reply) = match msg {
                ShioriMsg::Request { call, reply } => match call {
                    ShioriCall::Get { id, .. } => (id, ShioriOutcome::NoContent, reply),
                    ShioriCall::Notify { id, .. } => (id, ShioriOutcome::Notified, reply),
                },
                ShioriMsg::Unload { reply } => {
                    let _ = calls_tx.send("unload".to_string());
                    let _ = reply.send(ShioriOutcome::Unloaded);
                    continue;
                }
                ShioriMsg::Close => break,
            };
            let _ = calls_tx.send(name.as_str().to_string());
            let _ = reply.send(outcome);
        }
    });
    let (talk_tx, _) = mpsc::channel::<TalkCommand>();
    let (notice_tx, notices) = mpsc::channel::<KanadeNotice>();
    let discard = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&discard);
    let (kanade, handle) = spawn_kanade_translating(
        KanadeConfig {
            ghost_name: GHOST.to_string(),
            ..config()
        },
        shiori_tx,
        talk_tx,
        Box::new(|_, _| {}),
        Some(notice_tx),
        seams(move || asked.load(Ordering::SeqCst)),
        ShioriProbe::default(),
    );
    kanade.send(KanadeMsg::Boot).expect("kanade に届く");
    while !matches!(
        notices.recv_timeout(LIMIT).expect("定常の通知が届く"),
        KanadeNotice::Steady
    ) {}
    while calls.try_recv().is_ok() {}
    Rig {
        kanade,
        handle,
        calls,
        discard,
    }
}

impl Rig {
    fn send(&self, msg: KanadeMsg) {
        self.kanade.send(msg).expect("kanade に届く");
    }

    /// 送信端を落として止まるのを待ち、定常の後に SHIORI が受けた呼出を返す。
    fn join(self) -> Vec<String> {
        drop(self.kanade);
        self.handle.join().expect("kanade が止まる");
        self.calls.iter().collect()
    }
}

fn discard_records(events: &[CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| e.event.as_deref() == Some("backlog_discarded"))
        .count()
}

fn assert_record(events: &[CapturedEvent], count: &str) {
    let record = logged_once(events, Level::DEBUG, "backlog_discarded");
    assert_eq!(record.fields.get("count").map(String::as_str), Some(count));
    assert_eq!(record.fields.get("ghost").map(String::as_str), Some(GHOST));
}

/// 通知 3 種類・返事を待つ依頼・強制終了の順に送り、SHIORI が受けた呼出と記録を返す。
fn run_backlog(discard: bool) -> (Vec<String>, Vec<CapturedEvent>) {
    let mut received = Vec::new();
    let events = capture(|| {
        let rig = steady_rig();
        rig.discard.store(discard, Ordering::SeqCst);
        for (_, msg) in notices() {
            rig.send(msg);
        }
        let (reply, answer) = reply_channel::<RaiseOutcome>();
        rig.send(KanadeMsg::RaiseEvent {
            id: "OnInstallCompleteEx".to_string(),
            references: Vec::new(),
            method: ShioriMethod::Notify,
            reply: Some(reply),
        });
        answer.recv_timeout(LIMIT).expect("依頼の返事が届く");
        rig.send(KanadeMsg::ForceQuit {
            reason: CloseReason::System,
        });
        received = rig.join();
    });
    (received, events)
}

#[test]
fn discarded_notices_make_no_shiori_round_trip_and_the_rest_is_processed() {
    let (received, events) = run_backlog(true);
    assert_eq!(received, ["OnInstallCompleteEx", "OnClose", "unload"]);
    assert_record(&events, "3");
}

#[test]
fn notices_reach_shiori_and_nothing_is_recorded_while_the_seam_is_false() {
    let (received, events) = run_backlog(false);
    assert_eq!(
        received,
        [
            "OnSecondChange",
            "OnMouseDoubleClick",
            "OnInstallCompleteEx",
            "OnClose",
            "unload"
        ]
    );
    assert_eq!(discard_records(&events), 0);
}

#[test]
fn the_count_is_recorded_once_when_stopped_by_close_or_by_disconnection() {
    for stop in [Some(KanadeMsg::Close), None] {
        let events = capture(|| {
            let rig = steady_rig();
            rig.discard.store(true, Ordering::SeqCst);
            rig.send(double_click());
            if let Some(msg) = stop {
                rig.send(msg);
            }
            rig.join();
        });
        assert_record(&events, "1");
    }
}

#[test]
fn nothing_is_recorded_when_the_seam_is_true_but_no_notice_arrived() {
    let events = capture(|| {
        let rig = steady_rig();
        rig.discard.store(true, Ordering::SeqCst);
        rig.join();
    });
    assert_eq!(discard_records(&events), 0);
}
