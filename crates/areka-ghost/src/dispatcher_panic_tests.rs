//! 再生の中の panic が配送係を止めず、終わりの知らせが 1 回ずつ出て、次の再生が始まることの檻。

use super::choice_tests::{MENU_SCRIPT, StateFixture, close_and_join, state_fixture};
use super::parallel_tests::{Log, Tap};
use super::*;
use crate::sink::TalkMeta;
use crate::talk_gate::Admission;
use crate::test_log_capture::{assert_logged_event, capture};
use crate::test_support::test_system_vars;
use areka_sakura::contract::{ChoiceCarry, CueCommand, TalkCue};
use areka_sakura::strict::{DetectionPoint, StrictJudges};
use dola::time::testing::at_ms;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tracing::Level;

/// 受け手が panic する所。`\s[9]` を受けた時は、どれでも panic する。
#[derive(Clone, Copy, PartialEq)]
enum At {
    Emit,
    Drop,
    Preview,
    Kept,
}

/// 決めた所で panic する受け手。登録された原本は落ちても panic しない。
struct Bomb {
    at: At,
    owned: bool,
}

impl CueSink for Bomb {
    fn emit(&mut self, cue: TalkCue) {
        if matches!(&cue.command, CueCommand::Emote { key } if key == "9") {
            panic!("受け手の中の panic");
        }
    }
    fn preview(&mut self, _upcoming: &[TalkCue]) {
        assert!(self.at != At::Preview, "始まりの中の panic");
    }
    fn choice_wait_kept(&mut self) {
        assert!(self.at != At::Kept, "待ちを残す中の panic");
    }
}

impl BootCueSink for Bomb {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Bomb {
            at: self.at,
            owned: false,
        })
    }
    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.owned = true;
    }
    fn begin_flow(&mut self, _flow: ParallelId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.owned = true;
    }
}

impl Drop for Bomb {
    fn drop(&mut self) {
        assert!(!(self.owned && self.at == At::Drop), "片づけの中の panic");
    }
}

fn bomb(at: At) -> Box<dyn BootCueSink> {
    Box::new(Bomb { at, owned: false })
}

/// 主のトークの受け手が `main`、流れの受け手が `flow` の所で panic する状態。
fn fixture(main: At, flow: At) -> (StateFixture, Log) {
    let mut fx = state_fixture();
    let log = Log::default();
    fx.state.sinks = vec![Tap::original("main", &log), bomb(main)];
    fx.state.parallel_sinks = vec![Tap::original("flow", &log), bomb(flow)];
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

/// `f` の中で出た panic の記録の数。
fn panics(f: impl FnOnce()) -> usize {
    capture(f)
        .iter()
        .filter(|e| e.level == Level::ERROR && e.event.as_deref() == Some("playback_panicked"))
        .count()
}

/// 受け箱に入った伝言を全部扱わせ、kanade へ着いた終わりを着いた順に返す。
fn ends(fx: &mut StateFixture) -> Vec<String> {
    while let Ok(msg) = fx._self_rx.try_recv() {
        fx.feed(msg);
    }
    fx.kanade_rx
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::TalkDone(done) => Some(format!("talk{} {:?}", done.talk_id.0, done.reason)),
            KanadeMsg::ParallelDone(done) => {
                Some(format!("script{} {:?}", done.talk_id.0, done.reason))
            }
            _ => None,
        })
        .collect()
}

/// 次の主のトーク 90 と次の流れ 91 が、始まって終わる。
fn assert_next_plays(fx: &mut StateFixture, log: &Log) {
    take(log);
    fx.start(TalkId(90), r"\s[1]\_w[100]\s[2]\e");
    start_parallel(fx, 91, r"\![parallel]\s[31]\_w[50]\s[32]\e");
    tick(fx, 10_000);
    tick(fx, 10_200);
    assert_eq!(
        take(log),
        [
            "main talk90:begin",
            "flow script91:begin(ghost,)",
            "main talk90:s1",
            "flow script91:s31",
            "flow script91:s32",
            "flow script91:end",
            "main talk90:s2",
            "main talk90:end",
        ]
    );
    assert_eq!(ends(fx), ["script91 Ended", "talk90 Ended"]);
    assert_eq!(fx.state.active, None);
    assert!(fx.state.running.is_empty());
}

/// 主のトークの受け手が panic しても、記録・中断の完了・1 本ごとの止まった知らせが 1 回ずつ出る。
/// 知らせより前に、受け手は全部落ちている。
#[test]
fn panic_ends_the_main_talk_and_every_flow_once() {
    let (mut fx, log) = fixture(At::Emit, At::Emit);
    fx.start(TalkId(1), r"\s[1]\_w[100]\s[9]\_w[900]\e");
    start_parallel(&mut fx, 5, r"\![parallel]\s[31]\_w[900]\s[32]\e");
    tick(&mut fx, 0);
    start_parallel(&mut fx, 6, r"\![parallel]\_w[900]\s[41]\e");
    take(&log);

    let events = capture(|| tick(&mut fx, 100));

    assert_logged_event(
        &events,
        Level::ERROR,
        "areka_ghost::dispatcher",
        "playback_panicked",
    );
    let mut dropped = take(&log);
    dropped.sort();
    assert_eq!(
        dropped,
        [
            "flow script5:end",
            "flow script6:end",
            "main talk1:end",
            "main talk1:s9"
        ]
    );
    assert_eq!(
        ends(&mut fx),
        ["talk1 Interrupted", "script5 Stopped", "script6 Stopped"]
    );
    assert_next_plays(&mut fx, &log);
}

/// panic の前に再生が入れた知らせは、その終わり方のまま届き、2 回目の終わりは出ない。
#[test]
fn ends_noticed_before_the_panic_are_kept_and_not_repeated() {
    let (mut fx, log) = fixture(At::Emit, At::Emit);
    fx.start(TalkId(1), r"\s[1]\-\e");
    start_parallel(&mut fx, 5, r"\![parallel]\s[31]\e");
    start_parallel(&mut fx, 6, r"\![parallel]\_w[100]\s[9]\e");
    tick(&mut fx, 0);
    assert_eq!(panics(|| tick(&mut fx, 100)), 1);

    let mut ended = ends(&mut fx);
    ended.sort();
    assert_eq!(ended, ["script5 Ended", "script6 Stopped", "talk1 Quit"]);
    assert_next_plays(&mut fx, &log);
}

/// 終わりの知らせを扱う前にもう 1 度 panic しても、知らせは 1 本に 1 回だけ出る。
#[test]
fn second_panic_before_the_notices_does_not_repeat_them() {
    let (mut fx, log) = fixture(At::Emit, At::Emit);
    fx.start(TalkId(1), r"\s[9]\e");
    start_parallel(&mut fx, 5, r"\![parallel]\_w[900]\s[31]\e");
    assert_eq!(panics(|| tick(&mut fx, 0)), 1);
    start_parallel(&mut fx, 6, r"\![parallel]\s[9]\e");
    assert_eq!(panics(|| tick(&mut fx, 50)), 1);

    assert_eq!(
        ends(&mut fx),
        ["talk1 Interrupted", "script5 Stopped", "script6 Stopped"]
    );
    assert_next_plays(&mut fx, &log);
}

/// 古い置き場の片づけの中でも受け手が panic したら、別の記録を残して続ける。
#[test]
fn panic_while_dropping_the_old_playback_is_contained_too() {
    let (mut fx, log) = fixture(At::Drop, At::Emit);
    fx.start(TalkId(1), r"\s[9]\e");
    start_parallel(&mut fx, 5, r"\![parallel]\_w[900]\s[31]\e");
    let events = capture(|| tick(&mut fx, 0));
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == Level::ERROR)
        .filter_map(|e| e.event.as_deref())
        .collect();
    assert_eq!(errors, ["playback_panicked", "playback_drop_panicked"]);
    assert!(take(&log).contains(&"flow script5:end".to_string()));
    assert_eq!(ends(&mut fx), ["talk1 Interrupted", "script5 Stopped"]);

    fx.state.sinks = vec![Tap::original("main", &log), bomb(At::Emit)];
    assert_next_plays(&mut fx, &log);
}

struct PanickingJudges;

impl StrictJudges for PanickingJudges {
    fn command_handled(&self, _name: &str, _first: Option<&str>) -> bool {
        panic!("台本の読みの中の panic");
    }
    fn font(&self, _args: &[String]) -> Option<DetectionPoint> {
        None
    }
}

/// 台本を読む間・起点を押す間の panic でも、始めたばかりの物の終わりが 1 回ずつ出る。
#[test]
fn panic_while_starting_ends_what_was_starting() {
    let (mut fx, log) = fixture(At::Emit, At::Emit);
    fx.state.strict = Some(StrictHooks {
        ghost: "さくら".into(),
        judges: Arc::new(PanickingJudges),
    });
    let strict = |id, script: &str| StartTalk {
        strict: true,
        ..StartTalk::new(TalkId(id), script)
    };
    let main = strict(1, r"\![unknown]\s[1]\e");
    let flow = strict(5, r"\![parallel]\![move,--X=1]\s[31]\e");
    assert_eq!(panics(|| fx.feed(DispatcherMsg::Start(main))), 1);
    assert_eq!(ends(&mut fx), ["talk1 Interrupted"]);
    assert_eq!(panics(|| fx.feed(DispatcherMsg::StartParallel(flow))), 1);
    assert_eq!(ends(&mut fx), ["script5 Stopped"]);
    assert_next_plays(&mut fx, &log);

    let (mut fx, _log) = fixture(At::Preview, At::Emit);
    fx.start(TalkId(1), r"\s[1]\e");
    assert_eq!(panics(|| tick(&mut fx, 0)), 1);
    assert_eq!(ends(&mut fx), ["talk1 Interrupted"]);
}

/// 刻みのほかの指示（選択・区切りの解き・中断・流れの停止）の中の panic も閉じ込める。
#[test]
fn panic_in_every_order_to_the_playback_is_contained() {
    let choice = DispatcherMsg::ResolveChoice {
        talk_id: TalkId(1),
        id: "a".into(),
    };
    let release = DispatcherMsg::ReleaseWait {
        flow: FlowId::Main(TalkId(1)),
        at: at_ms(900),
    };
    let cancel = DispatcherMsg::CancelChoice { talk_id: TalkId(1) };
    let long = r"\s[1]\_w[9000]\e";
    for (name, main, flow, script, order) in [
        ("選択", At::Drop, At::Emit, r"\q[a,a]\e", choice),
        (
            "区切りの解き",
            At::Emit,
            At::Emit,
            r"\![move,--X=1,--event=OnDone]\s[9]\e",
            release,
        ),
        ("中断", At::Drop, At::Emit, long, cancel),
        (
            "流れの停止",
            At::Emit,
            At::Drop,
            long,
            DispatcherMsg::StopParallel,
        ),
    ] {
        let (mut fx, _log) = fixture(main, flow);
        fx.start(TalkId(1), script);
        start_parallel(&mut fx, 5, r"\![parallel]\_w[9000]\s[31]\e");
        tick(&mut fx, 0);
        tick(&mut fx, 1_000);
        assert_eq!(ends(&mut fx), [""; 0], "{name}: 前提");
        assert_eq!(panics(|| fx.feed(order)), 1, "{name}");
        assert_eq!(
            ends(&mut fx),
            ["talk1 Interrupted", "script5 Stopped"],
            "{name}"
        );
    }
}

/// 答えを外から変えられ、届いた「終わった」を控える門。
struct Gate {
    answer: Arc<Mutex<Admission>>,
    ended: Arc<Mutex<Vec<u64>>>,
}

impl TalkGate for Gate {
    fn admit(&self, _start: &StartTalk) -> Admission {
        *self.answer.lock().unwrap()
    }
    fn ended(&self, talk_id: TalkId) {
        self.ended.lock().unwrap().push(talk_id.0);
    }
}

fn carrying(id: u64, script: &str) -> DispatcherMsg {
    let mut start = StartTalk::new(TalkId(id), script);
    start.meta.choice_carry = Some(Box::new(ChoiceCarry {
        choices: Vec::new(),
        timeout_directive: None,
    }));
    DispatcherMsg::Start(start)
}

/// 門が開始を持つ間に流れが panic しても、残していた待ちと持っている開始は変わらず、放せば始まる。
/// 放したトークが panic で終わった時は、門へ終わりを 1 回伝え、残していた待ちを終える。
#[test]
fn panic_keeps_the_held_start_and_ends_the_gate_like_a_done() {
    let (mut fx, log) = fixture(At::Emit, At::Emit);
    let answer = Arc::new(Mutex::new(Admission::Pass));
    let ended = Arc::default();
    fx.state.hold = TalkHold::new(Some(Box::new(Gate {
        answer: Arc::clone(&answer),
        ended: Arc::clone(&ended),
    })));
    fx.start(TalkId(1), MENU_SCRIPT);
    tick(&mut fx, 0);
    tick(&mut fx, 5_000);
    *answer.lock().unwrap() = Admission::Hold;
    fx.feed(carrying(2, r"\s[9]\e"));
    assert_eq!(ends(&mut fx), [""; 0], "置き換えた 1 の完了は捨てる");

    start_parallel(&mut fx, 5, r"\![parallel]\s[9]\e");
    assert_eq!(panics(|| tick(&mut fx, 5_100)), 1);
    assert_eq!(ends(&mut fx), ["script5 Stopped"]);
    assert_eq!(fx.state.wait_kept.as_ref().map(Vec::len), Some(1));

    fx.feed(DispatcherMsg::ReleaseHeld { talk_id: TalkId(2) });
    assert_eq!(fx.state.active, Some(TalkId(2)));
    assert_eq!(panics(|| tick(&mut fx, 5_200)), 1);
    assert_eq!(ends(&mut fx), ["talk2 Interrupted"]);
    assert_eq!(*ended.lock().unwrap(), [2]);
    assert_eq!(fx.state.wait_kept, None);

    *answer.lock().unwrap() = Admission::Pass;
    assert_next_plays(&mut fx, &log);
}

/// 待ちを引き継ぐ開始 2 を、門に持たせる。
fn hold_carrying(fx: &mut StateFixture) {
    fx.state.hold = TalkHold::new(Some(Box::new(Gate {
        answer: Arc::new(Mutex::new(Admission::Hold)),
        ended: Arc::default(),
    })));
    fx.feed(carrying(2, r"\s[1]\_w[900]\e"));
}

/// 覚えていた選択を始まりに当てる間に、遅れていた流れが進んで panic しても閉じ込める。
#[test]
fn panic_in_a_remembered_choice_is_contained() {
    let (mut fx, _log) = fixture(At::Emit, At::Emit);
    hold_carrying(&mut fx);
    fx.feed(DispatcherMsg::ResolveChoice {
        talk_id: TalkId(2),
        id: "a".into(),
    });
    // 刻みの時刻が戻ると、流れの続きは選択を当てる時まで配られずに残る。
    tick(&mut fx, 1_000);
    start_parallel(&mut fx, 5, r"\![parallel]\_w[100]\s[9]\e");
    tick(&mut fx, 0);
    assert_eq!(ends(&mut fx), [""; 0], "前提");

    let release = DispatcherMsg::ReleaseHeld { talk_id: TalkId(2) };
    assert_eq!(panics(|| fx.feed(release)), 1);
    assert_eq!(ends(&mut fx), ["talk2 Interrupted", "script5 Stopped"]);
}

/// 覚えていた中断を始まりに当てる間の panic も閉じ込める。
#[test]
fn panic_in_a_remembered_cancel_is_contained() {
    let (mut fx, _log) = fixture(At::Drop, At::Emit);
    hold_carrying(&mut fx);
    fx.feed(DispatcherMsg::CancelChoice { talk_id: TalkId(2) });
    assert_eq!(ends(&mut fx), [""; 0], "前提");

    let release = DispatcherMsg::ReleaseHeld { talk_id: TalkId(2) };
    assert_eq!(panics(|| fx.feed(release)), 1);
    assert_eq!(ends(&mut fx), ["talk2 Interrupted"]);
}

/// 待ちを残す知らせの中で panic しても、次のトークは引き継ぐ選択肢なしで始まり、残した印は後で終わる。
#[test]
fn panic_while_keeping_the_choice_wait_starts_the_next_talk_without_choices() {
    let (mut fx, log) = fixture(At::Kept, At::Emit);
    fx.start(TalkId(1), MENU_SCRIPT);
    tick(&mut fx, 0);
    tick(&mut fx, 5_000);
    assert_eq!(panics(|| fx.feed(carrying(2, r"\s[2]\e"))), 1);
    assert_eq!(fx.state.active, Some(TalkId(2)));
    assert_eq!(fx.state.wait_kept.as_ref().map(Vec::len), Some(0));
    tick(&mut fx, 5_100);
    assert_eq!(ends(&mut fx), ["talk2 Ended"]);
    assert_eq!(fx.state.wait_kept, None);
    assert_next_plays(&mut fx, &log);
}

/// 閉じる間に panic しても、流れは全部落ち、停止は最後まで進む。
#[test]
fn panic_while_closing_still_stops() {
    for (main, flow) in [(At::Drop, At::Emit), (At::Emit, At::Drop)] {
        let (mut fx, log) = fixture(main, flow);
        fx.start(TalkId(1), r"\s[1]\_w[900]\e");
        start_parallel(&mut fx, 5, r"\![parallel]\_w[900]\s[31]\e");
        tick(&mut fx, 0);
        take(&log);
        let count = panics(|| {
            assert_eq!(
                fx.state.handle(DispatcherMsg::Close),
                ControlFlow::Break(())
            );
        });
        assert_eq!(count, 1);
        let mut ended = take(&log);
        ended.sort();
        assert_eq!(ended, ["flow script5:end", "main talk1:end"]);
    }
}

/// 本番の形（スレッドと受け箱）でも、panic の後の伝言を扱い続け、`Close` で止まる。
#[test]
fn dispatcher_thread_survives_a_panic_and_still_closes() {
    let (kanade_tx, kanade_rx) = mpsc::channel();
    let (tx, handle) = spawn_dispatcher(kanade_tx, vec![bomb(At::Emit)], test_system_vars(), None);
    let next_done = || loop {
        if let KanadeMsg::TalkDone(done) = kanade_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("完了が届くべき")
        {
            return (done.talk_id.0, done.reason);
        }
    };
    for (id, script, reason) in [
        (1, r"\s[9]\e", TalkEndReason::Interrupted),
        (2, r"\s[1]\e", TalkEndReason::Ended),
    ] {
        tx.send(StartTalk::new(TalkId(id), script).into()).unwrap();
        tx.send(DispatcherMsg::Tick { now: at_ms(0) }).unwrap();
        assert_eq!(next_done(), (id, reason));
    }
    close_and_join(&tx, handle);
}
