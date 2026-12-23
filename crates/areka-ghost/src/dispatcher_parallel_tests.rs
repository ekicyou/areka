//! パラレルの流れの開始・停止・終わりの取り次ぎの檻。
//!
//! 配送係の状態をテストのスレッドで直に回す。再生も同じスレッドで進むので、受け手の記録の順は
//! 毎回同じになる。

use super::choice_tests::{StateFixture, state_fixture};
use super::*;
use crate::sink::TalkMeta;
use crate::test_log_capture::{assert_logged_event, capture};
use areka_sakura::contract::{CueCommand, ScriptOrigin, TalkCue};
use areka_talk::{ParallelEndReason, ParallelId};
use dola::time::testing::at_ms;
use std::sync::{Arc, Mutex};
use tracing::Level;

pub(super) type Log = Arc<Mutex<Vec<String>>>;

/// 着いた事を「並びの名前 受け持ち:出来事」で並べる受け手。受け持ちの無い原本は `-`。
pub(super) struct Tap {
    line: &'static str,
    owner: Option<String>,
    log: Log,
}

impl Tap {
    pub(super) fn original(line: &'static str, log: &Log) -> Box<dyn BootCueSink> {
        Box::new(Tap {
            line,
            owner: None,
            log: Arc::clone(log),
        })
    }

    fn push(&self, what: &str) {
        let owner = self.owner.as_deref().unwrap_or("-");
        let event = format!("{} {owner}:{what}", self.line);
        self.log.lock().unwrap().push(event);
    }
}

impl CueSink for Tap {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Emote { key } = &cue.command {
            self.push(&format!("s{key}"));
        }
    }
}

impl BootCueSink for Tap {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Tap::original(self.line, &self.log)
    }

    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.owner = Some(format!("talk{}", talk_id.0));
        self.push("begin");
    }

    fn begin_flow(&mut self, flow: ParallelId, origin: ScriptOrigin, meta: &TalkMeta) {
        self.owner = Some(match flow {
            ParallelId::Script(talk) => format!("script{}", talk.0),
            ParallelId::Section { talk, index } => format!("section{}-{index}", talk.0),
        });
        let from = if origin == ScriptOrigin::MCP_SEND {
            "mcp"
        } else {
            "ghost"
        };
        self.push(&format!("begin({from},{})", meta.runner.name));
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        if self.owner.is_some() {
            self.push("end");
        }
    }
}

fn fixture() -> (StateFixture, Log) {
    let mut fx = state_fixture();
    let log = Log::default();
    fx.state.sinks = vec![Tap::original("main", &log)];
    fx.state.parallel_sinks = vec![Tap::original("flow", &log)];
    (fx, log)
}

fn start_parallel(fx: &mut StateFixture, id: u64, script: &str) {
    fx.feed(DispatcherMsg::StartParallel(StartTalk::new(
        TalkId(id),
        script,
    )));
}

fn tick(fx: &mut StateFixture, ms: i64) {
    fx.feed(DispatcherMsg::Tick { now: at_ms(ms) });
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

/// 再生が受け箱へ入れたパラレルの 1 本の終わり。主のトークの知らせが混ざれば失敗させる。
fn parallel_dones(fx: &StateFixture) -> Vec<(u64, ParallelEndReason)> {
    fx._self_rx
        .try_iter()
        .map(|msg| match msg {
            DispatcherMsg::ParallelDone(done) => (done.talk_id.0, done.reason),
            _ => panic!("主のトークの知らせは出ない"),
        })
        .collect()
}

/// パラレルの 1 本は主のトークを閉じず、流れ用の受け手だけで、主のトークと時刻の順に進む。
#[test]
fn parallel_script_runs_beside_the_main_talk_on_the_flow_sinks_only() {
    let (mut fx, log) = fixture();
    fx.start(TalkId(1), r"\s[1]\_w[500]\s[2]\_w[900]\e");
    tick(&mut fx, 0);
    start_parallel(&mut fx, 5, r"\![parallel]\s[31]\_w[300]\s[32]\e");
    tick(&mut fx, 100);
    tick(&mut fx, 600);

    assert_eq!(
        take(&log),
        [
            "main talk1:begin",
            "main talk1:s1",
            "flow script5:begin(ghost,)",
            "flow script5:s31",
            "flow script5:s32",
            "flow script5:end",
            "main talk1:s2",
        ]
    );
    assert_eq!(fx.state.active, Some(TalkId(1)));
    assert_eq!(parallel_dones(&fx), [(5, ParallelEndReason::Ended)]);
}

/// 話していない時のパラレルの 1 本は枠を埋めない。
#[test]
fn parallel_script_without_a_main_talk_leaves_the_slot_empty() {
    let (mut fx, log) = fixture();
    start_parallel(&mut fx, 5, r"\![parallel]\s[31]\_w[300]\s[32]\e");
    tick(&mut fx, 0);
    assert_eq!(fx.state.active, None);
    tick(&mut fx, 400);
    assert_eq!(
        take(&log),
        [
            "flow script5:begin(ghost,)",
            "flow script5:s31",
            "flow script5:s32",
            "flow script5:end"
        ]
    );
}

/// 区間の流れの受け手は、区間が始まるたびに、主のトークの出どころと付帯情報を受けた新しい複製になる。
#[test]
fn each_section_gets_fresh_clones_with_the_origin_and_meta_of_the_main_talk() {
    let (mut fx, log) = fixture();
    let mut start = StartTalk {
        origin: ScriptOrigin::MCP_SEND,
        ..StartTalk::new(
            TalkId(1),
            r"\![parallel,1]\s[31]\![parallel,0]\_w[100]\![parallel,1]\s[41]\![parallel,0]\s[1]\_w[900]\e",
        )
    };
    start.meta.runner.name = "A".to_string();
    fx.feed(DispatcherMsg::Start(start));
    tick(&mut fx, 0);
    tick(&mut fx, 100);

    assert_eq!(
        take(&log),
        [
            "main talk1:begin",
            "flow section1-1:begin(mcp,A)",
            "flow section1-1:s31",
            "flow section1-1:end",
            "flow section1-2:begin(mcp,A)",
            "flow section1-2:s41",
            "flow section1-2:end",
            "main talk1:s1",
        ]
    );
    assert_eq!(parallel_dones(&fx), []);
}

/// 停止は主のトーク・パラレルの 1 本（始まる前の物も）・区間を全部止め、1 本ごとに止まった知らせを出す。
#[test]
fn close_stops_the_main_talk_and_every_flow() {
    let (mut fx, log) = fixture();
    fx.start(
        TalkId(1),
        r"\![parallel,1]\s[31]\_w[900]\s[32]\![parallel,0]\_w[900]\e",
    );
    start_parallel(&mut fx, 5, r"\![parallel]\s[41]\_w[900]\s[42]\e");
    tick(&mut fx, 0);
    start_parallel(&mut fx, 6, r"\![parallel]\s[51]\e");
    take(&log);

    assert_eq!(
        fx.state.handle(DispatcherMsg::Close),
        ControlFlow::Break(())
    );

    let mut ended = take(&log);
    ended.sort();
    assert_eq!(
        ended,
        [
            "flow script5:end",
            "flow script6:end",
            "flow section1-1:end",
            "main talk1:end",
        ]
    );
    assert_eq!(fx.state.playback.parallel_count(), 0);
    let stopped: Vec<_> = fx
        ._self_rx
        .try_iter()
        .filter_map(|msg| match msg {
            DispatcherMsg::ParallelDone(done) => Some((done.talk_id.0, done.reason)),
            _ => None,
        })
        .collect();
    assert_eq!(
        stopped,
        [
            (5, ParallelEndReason::Stopped),
            (6, ParallelEndReason::Stopped)
        ]
    );
}

/// 流れを全部止める伝言は、主のトークを止めない。
#[test]
fn stop_parallel_stops_the_flows_and_keeps_the_main_talk() {
    let (mut fx, log) = fixture();
    fx.start(TalkId(1), r"\s[1]\_w[500]\s[2]\_w[900]\e");
    start_parallel(&mut fx, 5, r"\![parallel]\s[41]\_w[400]\s[42]\e");
    tick(&mut fx, 0);
    take(&log);

    fx.feed(DispatcherMsg::StopParallel);
    tick(&mut fx, 600);

    assert_eq!(take(&log), ["flow script5:end", "main talk1:s2"]);
    assert_eq!(parallel_dones(&fx), [(5, ParallelEndReason::Stopped)]);
}

/// 主のトークの置き換え・中断は流れを止めない。
#[test]
fn replacing_or_cancelling_the_main_talk_keeps_the_flows() {
    let (mut fx, log) = fixture();
    fx.start(TalkId(1), r"\s[1]\_w[900]\e");
    start_parallel(
        &mut fx,
        5,
        r"\![parallel]\s[41]\_w[200]\s[42]\_w[200]\s[43]\e",
    );
    tick(&mut fx, 0);
    fx.start(TalkId(2), r"\s[2]\_w[900]\e");
    tick(&mut fx, 200);
    fx.feed(DispatcherMsg::CancelChoice { talk_id: TalkId(2) });
    take(&log);
    tick(&mut fx, 400);
    assert_eq!(take(&log), ["flow script5:s43", "flow script5:end"]);
}

/// パラレルの 1 本の終わりはそのまま kanade へ届き、枠は動かない。kanade の停止後は記録して続ける。
#[test]
fn parallel_done_is_forwarded_to_kanade() {
    let (mut fx, _log) = fixture();
    fx.start(TalkId(1), r"\s[1]\_w[900]\e");
    let done = ParallelDone {
        talk_id: TalkId(5),
        reason: ParallelEndReason::Stopped,
    };
    fx.state.running.insert(TalkId(5));
    fx.feed(DispatcherMsg::ParallelDone(done));
    assert!(matches!(
        fx.kanade_rx.try_recv(),
        Ok(KanadeMsg::ParallelDone(got)) if got == done
    ));
    assert_eq!(fx.state.active, Some(TalkId(1)));

    let (_tx, closed) = std::sync::mpsc::channel();
    fx.kanade_rx = closed;
    fx.state.running.insert(TalkId(5));
    let events = capture(|| fx.feed(DispatcherMsg::ParallelDone(done)));
    assert_logged_event(
        &events,
        Level::DEBUG,
        "areka_ghost::dispatcher",
        "parallel_done_forward_failed",
    );
}
