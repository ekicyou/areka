//! 完了の控えを抱えたまま SHIORI が応えなくなっても、終了が見張りの 1 回の打ち切りで終わることの檻。
//!
//! 本物の殻と本物の shiori のアクターを、黙ることのできる偽の backend でつなぐ。見張りは手動の口
//! （`cut_now`）で起こすので、結果は時刻に依らない。

use super::*;
use crate::change::KanadeNotice;
use crate::host_post::{HostPost, PostOptions};
use crate::msg::{CloseReason, KanadeConfig, KanadeStopCause, KanadeStopped};
use crate::shiori::probe::{ShioriCut, WaitBudget};
use crate::talk::TalkCommand;
use std::sync::mpsc;
use std::sync::{Condvar, Mutex};
use std::time::Instant;

/// ハングを失敗に変えるための受け取りの上限。
const LIMIT: Duration = Duration::from_secs(10);
/// 列で待たせる `Tag` 付きの SEND の数（流れているトークの 1 つと合わせて完了の控えになる）。
const QUEUED: usize = 4;

#[derive(Default, Clone, Copy, PartialEq)]
enum Stall {
    #[default]
    Answering,
    Silent,
    Cut,
}

#[derive(Default)]
struct Gate {
    stall: Mutex<Stall>,
    wake: Condvar,
}

/// 黙れば解く手が呼ばれるまで答えず、解かれた後は補助プロセスを終わらせた往復と同じ期限切れで答える。
struct SilencingBackend {
    gate: Arc<Gate>,
    calls: Sender<String>,
    holding: Sender<()>,
}

impl SilencingBackend {
    fn answer(&self, id: &str) -> Result<(), RequestError> {
        let _ = self.calls.send(id.to_string());
        let mut stall = self.gate.stall.lock().expect("gate poisoned");
        if *stall == Stall::Silent {
            let _ = self.holding.send(());
        }
        while *stall == Stall::Silent {
            stall = self.gate.wake.wait(stall).expect("gate poisoned");
        }
        match *stall {
            Stall::Cut => Err(RequestError::Timeout),
            _ => Ok(()),
        }
    }
}

impl ShioriBackend for SilencingBackend {
    fn get(
        &mut self,
        id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.answer(id).map(|()| None)
    }

    fn notify(
        &mut self,
        id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        self.answer(id)
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        let _ = self.calls.send("Unload".to_string());
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }

    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        let gate = Arc::clone(&self.gate);
        Some(Arc::new(move || {
            *gate.stall.lock().expect("gate poisoned") = Stall::Cut;
            gate.wake.notify_all();
            Ok(())
        }))
    }
}

fn post(tag: String, nobreak: bool) -> KanadeMsg {
    KanadeMsg::HostPost(HostPost::Send {
        script: r"\h\s[0]頼まれた台本\e".into(),
        options: PostOptions {
            nobreak,
            notranslate: true,
            strict: false,
        },
        tag: Some(tag),
    })
}

/// 流れているトーク 1 つと列の `QUEUED` 本の完了を控えたまま強制終了し、最初の `OnHostComplete` で
/// SHIORI が黙る。見張りが 1 回切れば、残りの完了・`OnClose`・降ろす往復は待たずに済み、殻は止まる。
#[test]
fn force_quit_with_held_completions_ends_after_the_single_watchdog_cut() {
    let gate = Arc::new(Gate::default());
    let (calls_tx, calls) = mpsc::channel::<String>();
    let (holding_tx, holding) = mpsc::channel::<()>();
    let backend_gate = Arc::clone(&gate);
    let (on_down, _down) = mpsc::channel::<KanadeMsg>();
    let (shiori, shiori_handle, probe) = spawn_shiori_actor(
        move || {
            Ok(Box::new(SilencingBackend {
                gate: backend_gate,
                calls: calls_tx,
                holding: holding_tx,
            }) as Box<dyn ShioriBackend>)
        },
        on_down,
    );
    let (talk_tx, talks) = mpsc::channel::<TalkCommand>();
    let (notice_tx, notices) = mpsc::channel::<KanadeNotice>();
    let (kanade, kanade_handle) = crate::spawn_kanade_with_stop_sink(
        KanadeConfig::new("master", "1.0.0"),
        shiori,
        talk_tx,
        Box::new(|_, _| {}),
        Some(notice_tx),
    );

    kanade.send(KanadeMsg::Boot).expect("kanade に届く");
    match notices.recv_timeout(LIMIT).expect("既定位置の通知が届く") {
        KanadeNotice::DefaultPositions { .. } => {}
        other => panic!("定常の前に既定位置の通知のはず: {other:?}"),
    }
    match notices.recv_timeout(LIMIT).expect("定常の通知が届く") {
        KanadeNotice::Steady => {}
        other => panic!("定常の前に想定外の通知: {other:?}"),
    }
    match notices
        .recv_timeout(LIMIT)
        .expect("起動の台詞の終わりの通知が届く")
    {
        KanadeNotice::BootTalkEnded { script: None } => {}
        other => panic!("起動の台詞の無い起動の終わりの通知のはず: {other:?}"),
    }
    kanade
        .send(post("t0".into(), false))
        .expect("kanade に届く");
    match talks.recv_timeout(LIMIT).expect("t0 の再生の開始が届く") {
        TalkCommand::Start(_) => {}
        other => panic!("再生の開始のはず: {other:?}"),
    }
    for index in 1..=QUEUED {
        kanade
            .send(post(format!("t{index}"), true))
            .expect("kanade に届く");
    }
    let (status_reply, status) = areka_actor::reply_channel::<crate::StatusQueryReply>();
    kanade
        .send(KanadeMsg::StatusQuery {
            reply: status_reply,
        })
        .expect("kanade に届く");
    status
        .recv_timeout(LIMIT)
        .expect("列へ入れ終えた後に状態の答えが届く");
    while calls.try_recv().is_ok() {}

    *gate.stall.lock().expect("gate poisoned") = Stall::Silent;
    let guard = probe.arm(WaitBudget {
        started: Instant::now(),
        limit: Duration::from_secs(3600),
    });
    kanade
        .send(KanadeMsg::ForceQuit {
            reason: CloseReason::System,
        })
        .expect("kanade に届く");
    holding
        .recv_timeout(LIMIT)
        .expect("最初の OnHostComplete で SHIORI が黙る");
    probe.cut_now();

    match notices.recv_timeout(LIMIT).expect("停止の通知が届く") {
        KanadeNotice::Stopped(KanadeStopped {
            cause: KanadeStopCause::Forced,
            ..
        }) => {}
        other => panic!("強制終了の停止の通知のはず: {other:?}"),
    }
    kanade_handle.join().expect("kanade が止まる");
    shiori_handle.join().expect("shiori のアクターが止まる");
    assert_eq!(
        guard.finish(),
        Some(ShioriCut {
            stage: "in_flight_request",
            unblocked: true,
        }),
        "切ったのは黙った OnHostComplete の 1 回だけ"
    );
    let mut expected = vec!["OnHostComplete".to_string(); QUEUED + 1];
    expected.extend(["OnClose".to_string(), "Unload".to_string()]);
    assert_eq!(calls.try_iter().collect::<Vec<_>>(), expected);
}
