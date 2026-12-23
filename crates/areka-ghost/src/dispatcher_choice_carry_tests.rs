//! 選択肢の待ちを次のトークへ引き継ぐ取り次ぎと、始まらずに終わった待ちの知らせの檻。
//!
//! 配送係の状態をテストのスレッドで直に回す。再生も同じスレッドで進むので、受け口の記録の順は
//! 毎回同じになる。

use super::choice_tests::{StateFixture, state_fixture};
use super::parallel_tests::Tap;
use super::strict_tests::hooks;
use super::*;
use crate::sink::TalkMeta;
use crate::talk_gate::Admission;
use crate::test_log_capture::{CapturedEvent, capture};
use areka_sakura::contract::{ChoiceCarry, CueCommand, ScriptOrigin, TalkCue};
use dola::TimeDelta;
use dola::time::testing::at_ms;
use std::sync::{Arc, Mutex};
use tracing::Level;

const DIRECTIVE: TimeDelta = TimeDelta::from_ticks(1_234_567);
/// どの台本の字も出終わっている時刻。
const LATE: i64 = 100_000;
/// 選択肢 2 つを待つ台本。
const MENU: &str = r"XX\q[a,a]\q[b,b]\e";

type Log = Arc<Mutex<Vec<String>>>;

/// 着いた事を「トークの番号:出来事」で並べる受け口。登録された原本の番号は `-`。
struct Recorder {
    talk_id: Option<TalkId>,
    log: Log,
}

impl Recorder {
    fn push(&self, what: &str) {
        let who = self.talk_id.map_or("-".to_string(), |id| id.0.to_string());
        self.log.lock().unwrap().push(format!("{who}:{what}"));
    }
}

impl CueSink for Recorder {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Text(text) = &cue.command {
            self.push(text);
        }
    }
    fn preview(&mut self, _upcoming: &[TalkCue]) {
        self.push("upcoming");
    }
    fn choice_wait_began(&mut self) {
        self.push("began");
    }
    fn choice_wait_kept(&mut self) {
        self.push("kept");
    }
    fn choice_wait_dropped(&mut self) {
        self.push("dropped");
    }
}

impl BootCueSink for Recorder {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Recorder {
            talk_id: None,
            log: Arc::clone(&self.log),
        })
    }

    /// 始まりの記録に、引き継いだ選択肢の ID を載せる。
    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.talk_id = Some(talk_id);
        match &meta.choice_carry {
            None => self.push("begin"),
            Some(carry) => {
                let ids: Vec<&str> = carry.choices.iter().map(|c| c.id.as_str()).collect();
                self.push(&format!("begin[{}]", ids.join(",")));
            }
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if self.talk_id.is_some() {
            self.push("ended");
        }
    }
}

/// 答えを外から変えられる門。
struct Gate(Arc<Mutex<Admission>>);

impl TalkGate for Gate {
    fn admit(&self, _start: &StartTalk) -> Admission {
        *self.0.lock().unwrap()
    }
    fn ended(&self, _talk_id: TalkId) {}
}

struct Rig {
    fx: StateFixture,
    log: Log,
    gate: Arc<Mutex<Admission>>,
    strict: bool,
}

impl Rig {
    fn new(strict: bool) -> Self {
        let log = Log::default();
        let gate = Arc::new(Mutex::new(Admission::Pass));
        let mut fx = state_fixture();
        fx.state.sinks = vec![Box::new(Recorder {
            talk_id: None,
            log: Arc::clone(&log),
        })];
        fx.state.hold = TalkHold::new(Some(Box::new(Gate(Arc::clone(&gate)))));
        fx.state.strict = strict.then(hooks);
        Self {
            fx,
            log,
            gate,
            strict,
        }
    }

    /// トーク 1 が選択肢 `a`・`b` を待っているところまで進め、そこまでの記録を捨てる。
    fn waiting() -> Self {
        let mut rig = Self::new(false);
        rig.start(1, MENU);
        rig.play_out();
        rig.waiting_of(1);
        rig.take_log();
        rig
    }

    /// [`waiting`](Self::waiting) の待ちを引き継いだトーク 2 が、最初の刻みを待つところまで進める。
    fn carried(script: &str) -> Self {
        let mut rig = Self::waiting();
        rig.append(2, script);
        assert_eq!(rig.take_log(), ["1:kept", "1:ended", "2:begin[a,b]"]);
        rig
    }

    fn start(&mut self, id: u64, script: &str) {
        self.fx.feed(DispatcherMsg::Start(StartTalk {
            strict: self.strict,
            ..StartTalk::new(TalkId(id), script)
        }));
    }

    /// 引き継ぎつきの開始（選択肢の列は kanade と同じく空で渡す）。
    fn append(&mut self, id: u64, script: &str) {
        let mut start = StartTalk {
            strict: self.strict,
            ..StartTalk::new(TalkId(id), script)
        };
        start.meta.choice_carry = Some(Box::new(ChoiceCarry {
            choices: Vec::new(),
            timeout_directive: Some(DIRECTIVE),
        }));
        self.fx.feed(DispatcherMsg::Start(start));
    }

    fn tick(&mut self, ms: i64) {
        self.fx.feed(DispatcherMsg::Tick { now: at_ms(ms) });
    }

    /// 字の終わりまで刻む。
    fn play_out(&mut self) {
        self.tick(0);
        self.tick(LATE);
    }

    fn answer(&self, answer: Admission) {
        *self.gate.lock().unwrap() = answer;
    }

    fn release_held(&mut self, id: u64) {
        self.fx.feed(DispatcherMsg::ReleaseHeld {
            talk_id: TalkId(id),
        });
    }

    fn next_notice(&self) -> DispatcherMsg {
        self.fx
            ._self_rx
            .try_recv()
            .expect("トークの知らせが届くべき")
    }

    /// トーク `id` の選択待ちの知らせを受ける（前のトークの遅れた完了は配送係へ渡す）。
    fn waiting_of(&mut self, id: u64) -> ChoiceWaiting {
        loop {
            match self.next_notice() {
                DispatcherMsg::ChoiceWaiting(w) => {
                    assert_eq!(w.talk_id, TalkId(id));
                    return w;
                }
                DispatcherMsg::Done(done) if done.talk_id != TalkId(id) => {
                    self.fx.feed(DispatcherMsg::Done(done));
                }
                _ => panic!("トーク {id} の選択待ちだけを待っている"),
            }
        }
    }

    /// トーク `id` の完了を受ける（前のトークの遅れた知らせは配送係へ渡す）。
    fn done_of(&mut self, id: u64) -> TalkDone {
        loop {
            match self.next_notice() {
                DispatcherMsg::Done(done) if done.talk_id == TalkId(id) => return done,
                msg => self.fx.feed(msg),
            }
        }
    }

    fn close(&mut self) {
        assert_eq!(
            self.fx.state.handle(DispatcherMsg::Close),
            ControlFlow::Break(())
        );
    }

    fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

fn lines(events: &[CapturedEvent], level: Level, event: &str) -> usize {
    events
        .iter()
        .filter(|e| e.level == level && e.event.as_deref() == Some(event))
        .count()
}

fn missing_lines(events: &[CapturedEvent]) -> usize {
    lines(events, Level::DEBUG, "choice_wait_already_ended")
}

fn pick(id: u64, choice: &str) -> DispatcherMsg {
    DispatcherMsg::ResolveChoice {
        talk_id: TalkId(id),
        id: choice.to_string(),
    }
}

fn cancel(id: u64) -> DispatcherMsg {
    DispatcherMsg::CancelChoice {
        talk_id: TalkId(id),
    }
}

/// 待ちを残す知らせは、古いトークの残りの知らせの後・トークの終わりの前に、古いトークの受け口から着く。
/// 次のトークは残っている選択肢を受けて始まり、前の指令のまま両方の選択肢を待つ。strict の台本でも同じ。
#[test]
fn kept_arrives_between_the_remaining_notices_and_the_talk_end() {
    for strict in [false, true] {
        let mut rig = Rig::new(strict);
        rig.start(1, MENU);
        rig.play_out();
        let events = capture(|| rig.append(2, r"\CYY\q[own,own]\e"));
        assert_eq!(missing_lines(&events), 0);
        assert_eq!(
            rig.take_log(),
            [
                "1:begin",
                "1:upcoming",
                "1:XX",
                "1:began",
                "1:kept",
                "1:ended",
                "2:begin[a,b]"
            ],
            "strict={strict}"
        );

        rig.play_out();
        assert_eq!(rig.waiting_of(1).choice_ids, ["a", "b"]);
        let waiting = rig.waiting_of(2);
        assert_eq!(waiting.choice_ids, ["a", "b", "own"]);
        assert_eq!(waiting.timeout_directive, Some(DIRECTIVE));

        rig.close();
        assert_eq!(
            rig.take_log(),
            ["2:upcoming", "2:YY", "2:began", "2:ended", "-:dropped"],
            "strict={strict}"
        );
    }
}

/// 引き継がない開始では、待ちを残す知らせも、始まらずに終わった知らせも出ない。
#[test]
fn start_without_carry_neither_keeps_nor_drops_the_wait() {
    let mut rig = Rig::waiting();
    rig.start(2, r"YY\e");
    rig.close();
    assert_eq!(rig.take_log(), ["1:ended", "2:begin", "2:ended"]);
}

/// 引き継いだトークが最初の刻みの前に閉じたら、トークの終わりの後に 1 回だけ知らせる。
/// 前のトークの遅れた完了では知らせない。
#[test]
fn carried_talk_closed_before_its_first_tick_drops_the_wait() {
    let mut rig = Rig::carried(r"\CYY\e");
    let late = rig.done_of(1);
    rig.fx.feed(DispatcherMsg::Done(late));
    assert_eq!(rig.take_log(), [""; 0]);

    rig.fx.feed(cancel(2));
    let done = rig.done_of(2);
    assert_eq!(done.reason, TalkEndReason::Interrupted);
    rig.fx.feed(DispatcherMsg::Done(done));
    assert_eq!(rig.take_log(), ["2:ended", "-:dropped"]);

    rig.close();
    assert_eq!(rig.take_log(), [""; 0]);
}

/// 引き継いだトークが再生できずに自分で終わった（打ち切りを受ける前に消えた）時も知らせる。
#[test]
fn carried_talk_that_could_not_play_drops_the_wait() {
    let mut rig = Rig::carried(r"\CYY\e");
    rig.fx.state.playback.close_main();
    let done = rig.done_of(2);
    rig.fx.feed(DispatcherMsg::Done(done));
    assert_eq!(rig.take_log(), ["2:ended", "-:dropped"]);
}

/// 門が持った引き継ぎ先を捨てたら知らせる。番号の違う古い指示では知らせない。
#[test]
fn discarding_a_held_carried_start_drops_the_wait() {
    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    let drop_held = |id| DispatcherMsg::DropHeld {
        talk_id: TalkId(id),
        reason: "close_all",
    };
    rig.fx.feed(drop_held(1));
    assert_eq!(rig.take_log(), ["1:kept", "1:ended"]);

    rig.fx.feed(drop_held(2));
    assert_eq!(rig.take_log(), ["-:dropped"]);

    rig.close();
    assert_eq!(rig.take_log(), [""; 0]);
}

/// 引き継ぎ先が始まる前に引き継がない開始が続いたら、次のトークが始まる前に知らせる。
/// 引き継ぎ先が最初の刻みを待っていても、門に持たれていても同じ。
#[test]
fn next_start_without_carry_drops_the_wait_before_it_begins() {
    let mut rig = Rig::carried(r"\CYY\e");
    rig.start(3, r"ZZ\e");
    assert_eq!(rig.take_log(), ["2:ended", "-:dropped", "3:begin"]);
    rig.close();
    assert_eq!(rig.take_log(), ["3:ended"]);

    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.answer(Admission::Pass);
    rig.start(3, r"ZZ\e");
    assert_eq!(
        rig.take_log(),
        ["1:kept", "1:ended", "-:dropped", "3:begin"]
    );
    rig.close();
}

/// 引き継ぎ先が始まる前に配送係が止まる時も知らせる。
#[test]
fn closing_the_dispatcher_drops_the_wait() {
    let mut rig = Rig::carried(r"\CYY\e");
    rig.close();
    assert_eq!(rig.take_log(), ["2:ended", "-:dropped"]);

    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.close();
    assert_eq!(rig.take_log(), ["1:kept", "1:ended", "-:dropped"]);
}

/// 次の追記の開始が、引き継いだトークの最初の刻みや区切りに着く刻みと重なっても、待ちは続く。
/// 渡す選択肢は、その時に引き継いだトークへ残っていた物になる。
#[test]
fn another_append_keeps_the_wait_whatever_tick_it_meets() {
    const APPEND: &str = r"\CYY\q[own,own]\e";
    type Case<'a> = (&'a [i64], &'a [&'a str], &'a str);
    let cases: [Case; 3] = [
        (&[], &[], "3:begin[a,b]"),
        (&[0], &["2:upcoming", "2:YY"], "3:begin[a,b]"),
        (
            &[0, LATE],
            &["2:upcoming", "2:YY", "2:began"],
            "3:begin[a,b,own]",
        ),
    ];
    for (ticks, played, begin) in cases {
        let mut rig = Rig::carried(APPEND);
        for ms in ticks {
            rig.tick(*ms);
        }
        rig.append(3, r"\CZZ\e");
        let mut want = played.to_vec();
        want.extend(["2:kept", "2:ended", begin]);
        assert_eq!(rig.take_log(), want, "ticks={ticks:?}");

        // 古いトークの遅れた知らせでは待ちを終えない。
        let late = rig.done_of(2);
        rig.fx.feed(DispatcherMsg::Done(late));
        assert_eq!(rig.take_log(), [""; 0]);
        rig.play_out();
        rig.waiting_of(3);
        rig.close();
        assert_eq!(
            rig.take_log(),
            ["3:upcoming", "3:ZZ", "3:began", "3:ended", "-:dropped"]
        );
    }
}

/// 門に持たれた引き継ぎ先は、放された時に残っていた選択肢を受けて始まる。持たれたまま次の追記に
/// 置き換わったら、次の追記が同じ選択肢を受ける。
#[test]
fn held_carried_start_hands_the_choices_to_whichever_talk_begins() {
    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.release_held(2);
    assert_eq!(rig.take_log(), ["1:kept", "1:ended", "2:begin[a,b]"]);
    rig.close();

    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.answer(Admission::Pass);
    let events = capture(|| rig.append(3, r"\CZZ\e"));
    assert_eq!(missing_lines(&events), 0);
    assert_eq!(rig.take_log(), ["1:kept", "1:ended", "3:begin[a,b]"]);
    rig.close();
    assert_eq!(rig.take_log(), ["3:ended", "-:dropped"]);
}

/// 古いトークが自分で終わった後、その完了を配送係が扱う前に次の追記の開始が着いたら、
/// 前に覚えた選択肢も渡さず、空の列で始めて debug を 1 行残す。
#[test]
fn append_overtaking_the_end_of_the_old_talk_begins_with_no_choices() {
    let mut rig = Rig::carried(r"\C\cYY\e");
    rig.play_out();
    let done = rig.done_of(2);
    assert_eq!(done.reason, TalkEndReason::Ended);

    let events = capture(|| rig.append(3, r"\CZZ\e"));
    assert_eq!(missing_lines(&events), 1, "{events:?}");
    assert_eq!(
        rig.take_log(),
        ["2:upcoming", "2:YY", "2:ended", "3:begin[]"]
    );

    rig.fx.feed(DispatcherMsg::Done(done));
    rig.play_out();
    let done = rig.done_of(3);
    assert_eq!(
        done.reason,
        TalkEndReason::Ended,
        "空の列では待たずに終わる"
    );
    rig.fx.feed(DispatcherMsg::Done(done));
    assert_eq!(
        rig.take_log(),
        ["3:upcoming", "3:ZZ", "3:ended", "-:dropped"]
    );
}

/// 引き継いだトークの完了を先に扱った後に次の追記の開始が着いたら、空の列で始めて debug を 1 行残す。
/// 待ちの終わりは完了の時に知らせ済みなので、もう知らせない。
#[test]
fn append_after_the_end_of_the_carried_talk_does_not_drop_twice() {
    let mut rig = Rig::carried(r"\C\cYY\e");
    rig.play_out();
    let done = rig.done_of(2);
    rig.fx.feed(DispatcherMsg::Done(done));
    assert_eq!(
        rig.take_log(),
        ["2:upcoming", "2:YY", "2:ended", "-:dropped"]
    );

    let events = capture(|| rig.append(3, r"\CZZ\e"));
    assert_eq!(missing_lines(&events), 1, "{events:?}");
    rig.close();
    assert_eq!(rig.take_log(), ["3:begin[]", "3:ended"]);
}

/// 引き継ぎ先が門に持たれている間に選ばれたら、放された後に字を最後まで流し、待たずに終わる。
#[test]
fn choice_picked_while_the_carried_start_is_held_ends_the_talk_without_waiting() {
    for picked in ["b", "own"] {
        let mut rig = Rig::waiting();
        rig.answer(Admission::Hold);
        rig.append(2, r"\CYY\q[own,own]\e");
        let events = capture(|| rig.fx.feed(pick(2, picked)));
        assert_eq!(lines(&events, Level::INFO, "resolve_choice_stale"), 0);
        rig.release_held(2);
        rig.play_out();
        let done = rig.done_of(2);
        assert_eq!(done.reason, TalkEndReason::Ended);
        assert_eq!(
            rig.take_log(),
            [
                "1:kept",
                "1:ended",
                "2:begin[a,b]",
                "2:upcoming",
                "2:YY",
                "2:ended"
            ],
            "{picked}"
        );
    }
}

/// 門が開始を持っている間もパラレルの 1 本は始まり、残していた待ち・持っている開始・覚えた選択は変わらない。
#[test]
fn parallel_script_starts_while_the_carried_start_is_held_and_touches_none_of_it() {
    let mut rig = Rig::waiting();
    let flows = Log::default();
    rig.fx.state.parallel_sinks = vec![Tap::original("flow", &flows)];
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.fx.feed(pick(2, "b"));
    assert_eq!(rig.take_log(), ["1:kept", "1:ended"]);

    rig.fx.feed(DispatcherMsg::StartParallel(StartTalk::new(
        TalkId(3),
        r"\![parallel]\s[31]\e",
    )));
    rig.tick(LATE);
    assert_eq!(
        *flows.lock().unwrap(),
        [
            "flow script3:begin(ghost,)",
            "flow script3:s31",
            "flow script3:end"
        ]
    );
    assert_eq!(rig.take_log(), Vec::<String>::new());

    rig.release_held(2);
    rig.tick(LATE);
    rig.tick(LATE * 2);
    assert_eq!(rig.done_of(2).reason, TalkEndReason::Ended);
    assert_eq!(
        rig.take_log(),
        ["2:begin[a,b]", "2:upcoming", "2:YY", "2:ended"]
    );
}

/// 持たれている間に覚えた選択は、その開始が捨てられるか置き換わったら消え、次のトークへ届かない。
#[test]
fn picked_choice_goes_away_with_the_held_start() {
    for discarded in [true, false] {
        let mut rig = Rig::waiting();
        rig.answer(Admission::Hold);
        rig.append(2, r"\CYY\q[own,own]\e");
        rig.fx.feed(pick(2, "own"));
        if discarded {
            rig.fx.feed(DispatcherMsg::DropHeld {
                talk_id: TalkId(2),
                reason: "close_all",
            });
        }
        rig.append(3, r"\CZZ\q[own,own]\e");
        rig.release_held(3);
        rig.play_out();
        let waiting = rig.waiting_of(3);
        assert!(waiting.choice_ids.contains(&"own".to_string()));
        rig.close();
    }
}

/// 番号の違う指示と、引き継ぎの無い開始への指示は、持たれている間でも今までどおり記録して捨てる。
#[test]
fn orders_for_other_held_starts_stay_stale() {
    for (carried, target) in [(true, 1), (false, 2)] {
        let mut rig = Rig::waiting();
        rig.answer(Admission::Hold);
        if carried {
            rig.append(2, r"\CYY\q[own,own]\e");
        } else {
            rig.start(2, r"YY\q[own,own]\e");
        }
        let events = capture(|| {
            rig.fx.feed(pick(target, "own"));
            rig.fx.feed(cancel(target));
        });
        assert_eq!(lines(&events, Level::INFO, "resolve_choice_stale"), 1);
        assert_eq!(lines(&events, Level::INFO, "cancel_choice_stale"), 1);
        assert!(!rig.take_log().contains(&"-:dropped".to_string()));

        rig.release_held(2);
        rig.play_out();
        rig.waiting_of(2);
        rig.close();
    }
}

/// 引き継ぎ先が門に持たれている間に中断されたら、その場で待ちの終わりを知らせ、放された後は字を出さずに
/// 中断で終わる。完了は放された後に届くので、門の順番も進む。
#[test]
fn cancelling_a_held_carried_start_ends_the_wait_and_never_plays_it() {
    let mut rig = Rig::waiting();
    rig.answer(Admission::Hold);
    rig.append(2, r"\CYY\e");
    rig.take_log();
    let events = capture(|| rig.fx.feed(cancel(2)));
    assert_eq!(lines(&events, Level::INFO, "cancel_choice_stale"), 0);
    assert_eq!(rig.take_log(), ["-:dropped"]);

    rig.release_held(2);
    let done = rig.done_of(2);
    assert_eq!(done.reason, TalkEndReason::Interrupted);
    rig.fx.feed(DispatcherMsg::Done(done));
    assert_eq!(rig.take_log(), ["2:begin[a,b]", "2:ended"]);
}
