//! 往復が失敗で終わった直後の手伝いの死の確かめと、置き場の旗の判定。
//!
//! 受信ループは返事を送る前に旗と死活報告を出し終えるので、返事を受け取った直後の読みは
//! 時刻に依らない。

use super::*;
use crate::msg::EventId;
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use areka_actor::reply_channel;
use areka_shiori_client::{HandshakeError, ShioriError};
use areka_shiori_host_ipc::IpcError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

const BOUND: Duration = Duration::from_secs(5);

type Failure = (&'static str, fn() -> RequestError);

/// 往復を決まった失敗で終え、`status_within` で終わりを確かめたときだけ死を見せる偽の backend。
struct FailingBackend {
    failure: fn() -> RequestError,
    exits_within_grace: bool,
    exited: bool,
    status_within_calls: Arc<AtomicUsize>,
}

impl ShioriBackend for FailingBackend {
    fn get(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        Err((self.failure)())
    }
    fn notify(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        Err((self.failure)())
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        if self.exited {
            HelperStatus::Exited(ExitKind::Abnormal(1))
        } else {
            HelperStatus::Running
        }
    }
    fn status_within(&mut self, _grace: Duration) -> HelperStatus {
        self.status_within_calls.fetch_add(1, Ordering::SeqCst);
        self.exited |= self.exits_within_grace;
        self.status()
    }
}

/// 最初から手伝いが終わっている偽の backend（往復は成功する）。
struct ExitedBackend;

impl ShioriBackend for ExitedBackend {
    fn get(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        Ok(None)
    }
    fn notify(
        &mut self,
        _id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        Ok(())
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        HelperStatus::Exited(ExitKind::Abnormal(1))
    }
}

fn status() -> ExecutionStatus {
    ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE)
}

fn calls() -> [ShioriCall; 2] {
    [
        ShioriCall::Get {
            id: EventId::Static("OnBoot"),
            references: Vec::new(),
            status: status(),
        },
        ShioriCall::Notify {
            id: EventId::Static("OnSecondChange"),
            references: Vec::new(),
            status: status(),
        },
    ]
}

struct Run {
    outcome: ShioriOutcome,
    flag: bool,
    downs: Vec<KanadeMsg>,
    status_within_calls: usize,
}

/// 1 往復だけ送り、返事を受け取った直後の旗と死活報告を読む。
fn run_once(
    backend: impl ShioriBackend + Send + 'static,
    call: ShioriCall,
    counter: Arc<AtomicUsize>,
) -> Run {
    let probe = ShioriProbe::default();
    let (tx, rx) = mpsc::channel::<ShioriMsg>();
    let (on_down_tx, on_down_rx) = mpsc::channel::<KanadeMsg>();
    let loop_probe = probe.clone();
    let handle = std::thread::spawn(move || {
        run_shiori_loop(rx, Box::new(backend), on_down_tx, loop_probe, IDLE_INTERVAL)
    });
    let (reply, receiver) = reply_channel::<ShioriOutcome>();
    tx.send(ShioriMsg::Request { call, reply })
        .expect("send Request");
    let outcome = receiver.recv_timeout(BOUND).expect("要求に応答が届く");
    let flag = probe.helper_exited();
    let downs: Vec<KanadeMsg> = on_down_rx.try_iter().collect();
    drop(tx);
    handle.join().expect("runner joins");
    Run {
        outcome,
        flag,
        downs,
        status_within_calls: counter.load(Ordering::SeqCst),
    }
}

fn failing(
    failure: fn() -> RequestError,
    exits_within_grace: bool,
) -> (FailingBackend, Arc<AtomicUsize>) {
    let counter = Arc::new(AtomicUsize::new(0));
    (
        FailingBackend {
            failure,
            exits_within_grace,
            exited: false,
            status_within_calls: Arc::clone(&counter),
        },
        counter,
    )
}

const TRANSPORT_FAILURES: [Failure; 3] = [
    ("ipc", || RequestError::Ipc(IpcError::SendFailed)),
    ("timeout", || RequestError::Timeout),
    ("handshake", || {
        RequestError::Handshake(HandshakeError::Incomplete)
    }),
];

fn is_helper_exited_down(msg: &KanadeMsg) -> bool {
    matches!(
        msg,
        KanadeMsg::ShioriDown {
            kind: ShioriDownKind::HelperExited,
            ..
        }
    )
}

#[test]
fn transport_failure_with_an_ended_helper_sets_the_flag_and_reports_before_the_reply() {
    for (name, failure) in TRANSPORT_FAILURES {
        for call in calls() {
            let (backend, counter) = failing(failure, true);
            let run = run_once(backend, call, counter);
            assert!(
                matches!(run.outcome, ShioriOutcome::Failed(_)),
                "{name}: 失敗の返事のまま"
            );
            assert!(run.flag, "{name}: 返事の時点で旗が立っている");
            assert_eq!(
                run.downs.len(),
                1,
                "{name}: 死活報告がちょうど 1 件届いている"
            );
            assert!(
                is_helper_exited_down(&run.downs[0]),
                "{name}: 手伝いの死の報告"
            );
            assert_eq!(run.status_within_calls, 1, "{name}: 終わりを 1 回確かめる");
        }
    }
}

#[test]
fn transport_failure_with_a_living_helper_leaves_no_flag_and_no_report() {
    for (name, failure) in TRANSPORT_FAILURES {
        for call in calls() {
            let (backend, counter) = failing(failure, false);
            let run = run_once(backend, call, counter);
            assert!(!run.flag, "{name}: 旗は立たない");
            assert!(run.downs.is_empty(), "{name}: 死活報告は無い");
            assert_eq!(run.status_within_calls, 1, "{name}: 終わりを 1 回確かめる");
        }
    }
}

#[test]
fn shiori_error_responses_do_not_wait_for_the_helper() {
    let failures: [Failure; 2] = [
        ("shiori", || RequestError::Shiori(ShioriError::Parse)),
        ("status", || {
            RequestError::Shiori(ShioriError::Status {
                status: 400,
                error_level: None,
                error_description: None,
            })
        }),
    ];
    for (name, failure) in failures {
        for call in calls() {
            let (backend, counter) = failing(failure, true);
            let run = run_once(backend, call, counter);
            assert_eq!(run.status_within_calls, 0, "{name}: 上限つきの口は呼ばない");
            assert!(!run.flag, "{name}: 旗は立たない");
            assert!(run.downs.is_empty(), "{name}: 死活報告は無い");
        }
    }
}

#[test]
fn the_first_observed_death_sets_the_flag_and_reports() {
    let [get, _] = calls();
    let run = run_once(ExitedBackend, get, Arc::new(AtomicUsize::new(0)));
    assert!(run.flag, "メッセージの到着で死を見たら旗が立つ");
    assert_eq!(run.downs.len(), 1);
    assert!(is_helper_exited_down(&run.downs[0]));
}
