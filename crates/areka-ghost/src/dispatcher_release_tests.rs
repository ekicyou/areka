//! 区切りを解く指示（`ReleaseWait`）が、名指されたトークの区切りだけを解く檻。

use super::choice_tests::{StateFixture, close_and_join, state_fixture};
use super::*;
use crate::test_log_capture::{assert_logged_event, capture};
use crate::test_support::{RecordingSink, test_system_vars};
use areka_sakura::contract::{CueCommand, ScriptOrigin, TalkCue, TalkEndReason};
use areka_talk::{FlowId, ParallelEndReason, ParallelId, ReleaseLine, TalkMeta};
use dola::time::testing::at_ms;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tracing::Level;

/// 移動の知らせの処理を待つ区切りの後ろに字の在る台本。
const MOVE_THEN_TEXT: &str = r"\![move,--X=1,--event=OnDone]A\e";

type Cues = Arc<Mutex<Vec<TalkCue>>>;

/// [`MOVE_THEN_TEXT`] のトークを、区切りで止まるところまで進める。
fn waiting_for_release(talk_id: TalkId) -> (StateFixture, Cues) {
    let mut fx = state_fixture();
    let sink = RecordingSink::new();
    let cues = sink.records();
    fx.state.sinks = vec![Box::new(sink)];
    fx.start(talk_id, MOVE_THEN_TEXT);
    fx.feed(DispatcherMsg::Tick { now: at_ms(0) });
    fx.feed(DispatcherMsg::Tick { now: at_ms(1_000) });
    assert_eq!(texts(&cues), [], "前提: 区切りの後ろの字は出ていない");
    (fx, cues)
}

fn texts(cues: &Cues) -> Vec<TimePoint> {
    let cues = cues.lock().expect("records mutex poisoned");
    cues.iter()
        .filter(|cue| matches!(cue.command, CueCommand::Text(_)))
        .map(|cue| cue.fire_time)
        .collect()
}

/// 解きの指示は時刻を変えずに話しているトークへ着き、続きは次の刻みを待たずに受け手へ届く。
#[test]
fn release_wait_resumes_active_talk_at_the_given_time() {
    let talk_id = TalkId(41);
    let (mut fx, cues) = waiting_for_release(talk_id);
    fx.feed(DispatcherMsg::ReleaseWait {
        flow: FlowId::Main(talk_id),
        at: at_ms(900),
    });
    assert_eq!(texts(&cues), [at_ms(900)]);
}

/// 話しているトークが無いときの解きは捨てて `release_wait_stale` を残す。
#[test]
fn release_wait_without_active_talk_is_discarded() {
    let mut fx = state_fixture();

    let events = capture(|| {
        fx.feed(DispatcherMsg::ReleaseWait {
            flow: FlowId::Main(TalkId(42)),
            at: at_ms(0),
        });
    });

    assert_logged_event(
        &events,
        Level::DEBUG,
        "areka_ghost::dispatcher",
        "release_wait_stale",
    );
    assert!(fx.kanade_rx.try_recv().is_err());
}

/// パラレルの流れ宛ての解きは、番号が話しているトークと同じでもその区切りを解かず
/// `release_wait_stale` を残す。
#[test]
fn release_wait_for_a_parallel_flow_is_discarded() {
    let talk_id = TalkId(43);
    let (mut fx, cues) = waiting_for_release(talk_id);
    for id in [
        ParallelId::Script(talk_id),
        ParallelId::Section {
            talk: talk_id,
            index: 1,
        },
    ] {
        let events = capture(|| {
            fx.feed(DispatcherMsg::ReleaseWait {
                flow: FlowId::Parallel(id),
                at: at_ms(900),
            });
        });
        assert_eq!(texts(&cues), [], "{id:?} の解きで主のトークを続けない");
        assert_logged_event(
            &events,
            Level::DEBUG,
            "areka_sakura::playback",
            "release_wait_stale",
        );
    }
}

/// 移動の合図を受けたら、起動の時に渡された送り口で自分の流れの区切りを解く受け口。
struct ReleasingSink {
    line: Option<ReleaseLine>,
    flow: Option<FlowId>,
}

impl CueSink for ReleasingSink {
    fn emit(&mut self, cue: TalkCue) {
        let is_move = cue
            .command
            .as_command_carrier()
            .is_some_and(|(name, _)| name == "move");
        if let (true, Some(line), Some(flow)) = (is_move, &self.line, self.flow) {
            line.send(flow, cue.fire_time)
                .expect("dispatcher は動いている");
        }
    }
}

impl BootCueSink for ReleasingSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(ReleasingSink {
            line: self.line.clone(),
            flow: None,
        })
    }

    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.flow = Some(FlowId::Main(talk_id));
    }

    fn begin_flow(&mut self, flow: ParallelId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.flow = Some(FlowId::Parallel(flow));
    }

    fn bind_release_line(&mut self, line: &ReleaseLine) {
        self.line = Some(line.clone());
    }
}

/// dispatcher は起動の時に受け口へ送り口を渡し、その送り口の解く指示が受け箱を通って待っているトークに届く。
#[test]
fn bound_release_line_resumes_the_waiting_talk() {
    let (kanade_tx, kanade_rx) = mpsc::channel::<KanadeMsg>();
    let (tx, handle) = spawn_dispatcher(
        kanade_tx,
        vec![Box::new(ReleasingSink {
            line: None,
            flow: None,
        })],
        test_system_vars(),
        None,
    );
    let talk_id = TalkId(61);
    tx.send(DispatcherMsg::Start(StartTalk::new(
        talk_id,
        r"\![move,--X=1,--event=OnDone]A\e",
    )))
    .expect("send Start");

    let mut done = None;
    for step in 0..50 {
        tx.send(DispatcherMsg::Tick {
            now: at_ms(1_000 + step * 100),
        })
        .expect("send Tick");
        if let Ok(KanadeMsg::TalkDone(d)) = kanade_rx.recv_timeout(Duration::from_millis(100)) {
            done = Some(d);
            break;
        }
    }
    let done = done.expect("区切りが解けてトークが終わるべき");
    assert_eq!(done.talk_id, talk_id);
    assert_eq!(done.reason, TalkEndReason::Ended);

    close_and_join(&tx, handle);
}

/// 流れ用の受け手の原本も起動の時に送り口を受け、複製した流れの受け手が自分の流れの区切りを解ける。
#[test]
fn bound_release_line_resumes_the_waiting_parallel_flow() {
    let (kanade_tx, kanade_rx) = mpsc::channel::<KanadeMsg>();
    let (tx, handle) = spawn_dispatcher_with_gate(
        kanade_tx,
        Vec::new(),
        vec![Box::new(ReleasingSink {
            line: None,
            flow: None,
        })],
        test_system_vars(),
        None,
        None,
    );
    let send = |msg| tx.send(msg).expect("dispatcher は生きている");
    send(DispatcherMsg::StartParallel(StartTalk::new(
        TalkId(62),
        r"\![parallel]\![move,--X=1,--event=OnDone]\s[1]\e",
    )));
    send(DispatcherMsg::Tick { now: at_ms(0) });
    match kanade_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(KanadeMsg::ParallelDone(done)) => assert_eq!(
            (done.talk_id, done.reason),
            (TalkId(62), ParallelEndReason::Ended)
        ),
        _ => panic!("区切りが解けて流れの終わりが kanade へ届くべき"),
    }

    close_and_join(&tx, handle);
}
