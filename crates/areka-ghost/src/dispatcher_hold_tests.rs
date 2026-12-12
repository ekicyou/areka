//! 開始の門の答えに従う、持つ・放す・捨てる・入れ替え・停止の檻。

use super::choice_tests::{StateFixture, close_and_join, state_fixture};
use super::*;
use crate::talk_gate::Admission;
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::test_system_vars;
use dola::time::testing::at_ms;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// 答えを外から変えられ、届いた「終わった」を控える偽の門。
#[derive(Clone)]
struct FakeGate {
    answer: Arc<Mutex<Admission>>,
    ended: mpsc::Sender<TalkId>,
}

impl TalkGate for FakeGate {
    fn admit(&self, _start: &StartTalk) -> Admission {
        *self.answer.lock().expect("answer mutex poisoned")
    }
    fn ended(&self, talk_id: TalkId) {
        let _ = self.ended.send(talk_id);
    }
}

fn fake_gate(answer: Admission) -> (FakeGate, mpsc::Receiver<TalkId>) {
    let (ended, ended_rx) = mpsc::channel();
    let answer = Arc::new(Mutex::new(answer));
    (FakeGate { answer, ended }, ended_rx)
}

/// 門つきの dispatcher の状態と、観測の口。
struct Fixture {
    fx: StateFixture,
    gate: FakeGate,
    ended_rx: mpsc::Receiver<TalkId>,
    /// システム変数の写しを取った回数（再生の起動ごとに 1 回）。
    snapshots: Arc<AtomicUsize>,
}

fn fixture(answer: Admission) -> Fixture {
    let mut fx = state_fixture();
    let (gate, ended_rx) = fake_gate(answer);
    fx.state.hold = TalkHold::new(Some(Box::new(gate.clone())));
    let snapshots = Arc::new(AtomicUsize::new(0));
    let (count, vars) = (Arc::clone(&snapshots), test_system_vars());
    fx.state.system_vars = Box::new(move |script: &str| {
        count.fetch_add(1, Ordering::SeqCst);
        vars(script)
    });
    Fixture {
        fx,
        gate,
        ended_rx,
        snapshots,
    }
}

impl Fixture {
    fn answer(&self, answer: Admission) {
        *self.gate.answer.lock().expect("answer mutex poisoned") = answer;
    }

    /// 1 メッセージを処理し、その間の「持つ」まわりの記録を（語・番号・ゴースト・理由）で返す。
    fn feed(&mut self, msg: DispatcherMsg) -> Vec<(String, String, String, String)> {
        records(|| self.fx.feed(msg))
    }

    fn started(&self) -> usize {
        self.snapshots.load(Ordering::SeqCst)
    }

    fn kanade_done(&self) -> Option<TalkDone> {
        match self.fx.kanade_rx.try_recv() {
            Ok(KanadeMsg::TalkDone(done)) => Some(done),
            Ok(_) => panic!("kanade へ流れるのは TalkDone だけ"),
            Err(_) => None,
        }
    }

    /// 再生中のトークが自分で送った完了を 1 件受ける。
    fn own_done(&self) -> TalkDone {
        match self.fx._self_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(DispatcherMsg::Done(done)) => done,
            _ => panic!("トークの完了が dispatcher の inbox へ届くべき"),
        }
    }

    /// 再生中のトークを刻みで最後まで進め、完了を配る。
    fn finish_active(&mut self) {
        self.feed(DispatcherMsg::Tick { now: at_ms(1_000) });
        self.feed(DispatcherMsg::Tick { now: at_ms(9_000) });
        let done = self.own_done();
        assert_eq!(done.reason, TalkEndReason::Ended);
        self.feed(DispatcherMsg::Done(done));
    }
}

fn records(f: impl FnOnce()) -> Vec<(String, String, String, String)> {
    capture_events(f)
        .iter()
        .filter_map(|e| {
            let event = label_of(e, "event")?;
            if !event.starts_with("talk_held_") && event != "talk_start_held" {
                return None;
            }
            let field = |name: &str| label_of(e, name).unwrap_or_default();
            Some((
                event.clone(),
                field("talk_id"),
                field("ghost"),
                field("reason"),
            ))
        })
        .collect()
}

fn record(event: &str, talk_id: u64, reason: &str) -> (String, String, String, String) {
    (
        event.into(),
        talk_id.to_string(),
        "ぱすた".into(),
        reason.into(),
    )
}

fn start(talk_id: u64) -> DispatcherMsg {
    let mut start = StartTalk::new(TalkId(talk_id), r"\s[1]hi\e");
    start.meta.runner.name = "ぱすた".into();
    DispatcherMsg::Start(start)
}

fn release(talk_id: u64) -> DispatcherMsg {
    DispatcherMsg::ReleaseHeld {
        talk_id: TalkId(talk_id),
    }
}

fn drop_held(talk_id: u64) -> DispatcherMsg {
    DispatcherMsg::DropHeld {
        talk_id: TalkId(talk_id),
        reason: "close_all",
    }
}

#[test]
fn held_start_does_not_play() {
    let mut f = fixture(Admission::Hold);
    assert_eq!(f.feed(start(1)), [record("talk_start_held", 1, "gate")]);
    assert_eq!(f.fx.state.current_talk_id(), None);
    assert_eq!(f.started(), 0, "システム変数の写しは放すまで取らない");
    assert_eq!(f.kanade_done(), None);
}

#[test]
fn released_start_plays_and_its_end_reaches_gate() {
    let mut f = fixture(Admission::Hold);
    f.feed(start(1));
    assert_eq!(
        f.feed(release(1)),
        [record("talk_held_released", 1, "release")]
    );
    assert_eq!(f.fx.state.current_talk_id(), Some(TalkId(1)));
    assert_eq!(f.started(), 1);
    assert!(f.ended_rx.try_recv().is_err(), "再生中はまだ終わっていない");

    f.finish_active();
    assert_eq!(f.ended_rx.try_iter().collect::<Vec<_>>(), [TalkId(1)]);
    assert_eq!(f.kanade_done().map(|d| d.talk_id), Some(TalkId(1)));
}

#[test]
fn dropped_start_sends_interrupted_done_to_kanade() {
    let mut f = fixture(Admission::Hold);
    f.feed(start(1));
    assert_eq!(
        f.feed(drop_held(1)),
        [record("talk_held_dropped", 1, "close_all")]
    );
    assert_eq!(
        f.kanade_done(),
        Some(TalkDone {
            talk_id: TalkId(1),
            reason: TalkEndReason::Interrupted,
            quit_reserved: false,
        })
    );
    assert_eq!(f.started(), 0);
    assert!(
        f.ended_rx.try_recv().is_err(),
        "再生していない開始の終わりは伝えない"
    );
    assert_eq!(
        f.feed(release(1)),
        [record("talk_held_stale", 1, "release")]
    );
}

/// 持っている間の新しい開始は、門の答えに関わらず古い開始を落とす。落とした開始の完了は送らない
/// （kanade の枠は既に新しいトークになっている）。
#[test]
fn new_start_supersedes_held_start() {
    let mut f = fixture(Admission::Hold);
    f.feed(start(1));
    assert_eq!(
        f.feed(start(2)),
        [
            record("talk_held_superseded", 1, "new_start"),
            record("talk_start_held", 2, "gate"),
        ]
    );
    assert_eq!(
        f.feed(release(1)),
        [record("talk_held_stale", 1, "release")]
    );
    assert_eq!(f.started(), 0);

    f.answer(Admission::Pass);
    assert_eq!(
        f.feed(start(3)),
        [record("talk_held_superseded", 2, "new_start")]
    );
    assert_eq!(f.fx.state.current_talk_id(), Some(TalkId(3)));
    assert_eq!(
        f.feed(release(2)),
        [record("talk_held_stale", 2, "release")]
    );
    assert_eq!(f.fx.state.current_talk_id(), Some(TalkId(3)));
    assert_eq!(f.kanade_done(), None);
    f.finish_active();
}

#[test]
fn stale_release_and_drop_leave_held_start_untouched() {
    let mut f = fixture(Admission::Hold);
    f.feed(start(5));
    assert_eq!(
        f.feed(release(4)),
        [record("talk_held_stale", 4, "release")]
    );
    assert_eq!(
        f.feed(drop_held(4)),
        [record("talk_held_stale", 4, "close_all")]
    );
    assert_eq!(f.started(), 0);
    assert_eq!(f.kanade_done(), None);

    f.feed(release(5));
    assert_eq!(f.fx.state.current_talk_id(), Some(TalkId(5)));
    f.finish_active();
}

#[test]
fn close_lets_go_of_held_start_with_record_only() {
    let mut f = fixture(Admission::Hold);
    f.feed(start(1));
    let got = records(|| {
        assert_eq!(
            f.fx.state.handle(DispatcherMsg::Close),
            ControlFlow::Break(())
        );
    });
    assert_eq!(got, [record("talk_held_dropped", 1, "dispatcher_close")]);
    assert_eq!(f.kanade_done(), None);
    assert_eq!(f.started(), 0);
}

/// 再生中に着いた開始は、持つ答えでも先に今のトークを閉じる。閉じたトークの遅れた完了では
/// 門へ「終わった」を伝えない。
#[test]
fn start_during_play_closes_current_talk_even_when_held() {
    let mut f = fixture(Admission::Pass);
    assert_eq!(f.feed(start(1)), []);
    assert_eq!(f.fx.state.current_talk_id(), Some(TalkId(1)));

    f.answer(Admission::Hold);
    f.feed(start(2));
    assert_eq!(f.fx.state.current_talk_id(), None);
    assert_eq!(f.started(), 1);

    let late = f.own_done();
    assert_eq!(late.talk_id, TalkId(1));
    f.feed(DispatcherMsg::Done(late));
    assert!(f.ended_rx.try_recv().is_err());
    assert_eq!(f.kanade_done(), None);
}

/// 門は起動の引数からスレッドの中の状態まで届く。
#[test]
fn spawned_dispatcher_asks_the_given_gate() {
    let (kanade_tx, kanade_rx) = mpsc::channel::<KanadeMsg>();
    let (gate, ended_rx) = fake_gate(Admission::Hold);
    let (tx, handle) = spawn_dispatcher_with_gate(
        kanade_tx,
        Vec::new(),
        test_system_vars(),
        None,
        Some(Box::new(gate)),
    );
    let send = |msg| tx.send(msg).expect("dispatcher は生きている");
    send(start(1));
    send(DispatcherMsg::Tick { now: at_ms(1_000) });
    send(DispatcherMsg::Tick { now: at_ms(9_000) });
    send(drop_held(1));
    match kanade_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(KanadeMsg::TalkDone(done)) => assert_eq!(
            (done.talk_id, done.reason),
            (TalkId(1), TalkEndReason::Interrupted),
            "持っている間の刻みでは再生が進まない"
        ),
        _ => panic!("捨てた開始の完了が kanade へ届くべき"),
    }
    close_and_join(&tx, handle);
    assert!(ended_rx.try_recv().is_err());
}
