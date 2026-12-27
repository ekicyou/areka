//! 前のトークから引き継いだ選択肢の待ちと、待ちを次へ残す口の檻。
//!
//! 駆動の状態機械をテストのスレッドの上で直に回し、時刻は全部注入する。

use super::strict_tests::{hooks, records};
use super::test_support::{TalkNotice, driver, one_sink};
use super::*;
use areka_talk::ChoiceCarry;
use dola::TimeDelta;
use dola::cue::{ActorKey, CueCommand, PendingChoice, TalkCue};
use dola::time::testing::at_ms;
use log_capture_kit::count_levels;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

const DIRECTIVE: TimeDelta = TimeDelta::from_ticks(1_234_567);
/// どの台本の字も出終わっている時刻。
const LATE: i64 = 100_000;

/// 受け口に着いた事を順に並べる（字・選択待ちの知らせ・受け口が落ちたこと）。
type Log = Arc<Mutex<Vec<String>>>;

struct LogSink(Log);

impl LogSink {
    fn push(&self, what: &str) {
        self.0.lock().unwrap().push(what.to_string());
    }
}

impl CueSink for LogSink {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Text(text) = &cue.command {
            self.push(text);
        }
    }
    fn choice_wait_began(&mut self) {
        self.push("began");
    }
    fn choice_wait_kept(&mut self) {
        self.push("kept");
    }
}

impl Drop for LogSink {
    fn drop(&mut self) {
        self.push("ended");
    }
}

struct Rig {
    driver: SoleTalk<TalkNotice>,
    rx: Receiver<TalkNotice>,
    log: Log,
}

impl Rig {
    fn new(strict: bool) -> Self {
        let log = Log::default();
        let (driver, rx) = driver(one_sink(LogSink(Arc::clone(&log))), strict.then(hooks));
        Self { driver, rx, log }
    }

    /// 台本を始める（最初の刻みの前で止まる）。`carried` が `Some` なら、その選択肢を引き継ぐ。
    fn started(script: &str, carried: Option<&[&str]>, strict: bool) -> Self {
        let mut rig = Self::new(strict);
        let mut start = StartTalk {
            strict,
            ..StartTalk::new(TalkId(1), script)
        };
        start.meta.choice_carry = carried.map(|ids| {
            Box::new(ChoiceCarry {
                choices: ids.iter().map(|id| choice(id)).collect(),
                timeout_directive: Some(DIRECTIVE),
            })
        });
        assert!(rig.driver.handle(SakuraMsg::Start(start)).is_continue());
        rig
    }

    fn tick(&mut self, ms: i64) -> ControlFlow<()> {
        self.driver.handle(SakuraMsg::Tick(at_ms(ms)))
    }

    fn pick(&mut self, id: &str) -> ControlFlow<()> {
        self.driver
            .handle(SakuraMsg::ResolveChoice { id: id.to_string() })
    }

    fn keep(&mut self) -> Vec<PendingChoice> {
        self.driver.playback.keep_choices().unwrap_or_default()
    }

    fn main(&mut self) -> &mut TalkDriver<TalkNotice> {
        self.driver.playback.main_driver()
    }

    fn notices(&self) -> Vec<TalkNotice> {
        self.rx.try_iter().collect()
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

fn choice(id: &str) -> PendingChoice {
    PendingChoice {
        id: id.to_string(),
        scope: ActorKey::new("0"),
    }
}

fn done(reason: TalkEndReason) -> TalkNotice {
    TalkNotice::Done(TalkDone::new(TalkId(1), reason, false))
}

fn interrupted_at(position: usize) -> TalkNotice {
    TalkNotice::Done(TalkDone {
        break_position: Some(position),
        ..TalkDone::new(TalkId(1), TalkEndReason::Interrupted, false)
    })
}

/// 届いた 1 通が選択待ちの知らせであることを確かめ、候補の ID と待ち時間の指令を返す。
fn waiting(notices: Vec<TalkNotice>) -> (Vec<String>, Option<TimeDelta>) {
    match <[TalkNotice; 1]>::try_from(notices) {
        Ok([TalkNotice::ChoiceWaiting(w)]) => (w.choice_ids, w.timeout_directive),
        other => panic!("選択待ちの知らせ 1 通だけのはず: {other:?}"),
    }
}

/// 選ばずに書き足しの字が終わると、引き継いだ選択肢と自分の選択肢の両方を引き継いだ指令で待つ。
#[test]
fn carried_and_own_choices_wait_together_after_the_text() {
    for picked in ["a", "own"] {
        let mut rig = Rig::started(r"\CXX\q[own,own]", Some(&["a", "b"]), false);
        assert!(rig.tick(0).is_continue());
        assert!(rig.tick(LATE).is_continue());
        let (ids, directive) = waiting(rig.notices());
        assert_eq!(ids, ["a", "b", "own"]);
        assert_eq!(directive, Some(DIRECTIVE));
        assert_eq!(rig.log(), ["XX", "began"]);

        assert!(rig.pick(picked).is_break());
        assert_eq!(rig.notices(), [done(TalkEndReason::Ended)]);
    }
}

/// 区切りより先に着いた選択は、字を最後まで流してから、待ちを知らせずにトークを終える。
/// 最初の刻みの前でも、再生中でも、strict の台本でも同じ。
#[test]
fn early_pick_plays_the_text_out_and_ends_without_waiting() {
    for strict in [false, true] {
        for before_first_tick in [false, true] {
            for picked in ["b", "own"] {
                let mut rig =
                    Rig::started(r"\CXX\_w[1000]YY\q[own,own]", Some(&["a", "b"]), strict);
                let ((), counts) = count_levels(|| {
                    if !before_first_tick {
                        assert!(rig.tick(0).is_continue());
                    }
                    assert!(rig.pick(picked).is_continue());
                    assert!(rig.tick(0).is_continue());
                    assert!(rig.tick(500).is_continue());
                    assert_eq!(rig.notices(), []);
                    assert_eq!(rig.log(), ["XX"]);
                    assert!(rig.tick(LATE).is_break());
                });
                assert_eq!(rig.notices(), [done(TalkEndReason::Ended)]);
                assert_eq!(rig.log(), ["XX", "YY", "ended"]);
                assert_eq!((counts.error, counts.warn), (0, 0));
            }
        }
    }
}

/// 覚えた選択が列に無ければ、error を 1 行残し、列の先頭で解いて終わる。
/// 選んだ後に台本の `\c` が消した場合も、区切りで待ち始めた後に着いた場合も同じ。
#[test]
fn pick_missing_from_the_list_is_an_error_and_still_ends() {
    for (script, pick_at_barrier) in [
        (r"\CXX", false),
        (r"\CXX\c\q[own,own]", false),
        (r"\CXX\c\q[own,own]", true),
    ] {
        let mut rig = Rig::started(script, Some(&["a"]), false);
        let id = if script.contains(r"\c") {
            "a"
        } else {
            "nosuch"
        };
        let ((), counts) = count_levels(|| {
            if pick_at_barrier {
                assert!(rig.tick(0).is_continue());
                assert!(rig.tick(LATE).is_continue());
                assert_eq!(waiting(rig.notices()).0, ["own"]);
                assert!(rig.pick(id).is_break());
            } else {
                assert!(rig.pick(id).is_continue());
                assert!(rig.tick(0).is_continue());
                assert!(rig.tick(LATE).is_break());
            }
        });
        assert_eq!(rig.notices(), [done(TalkEndReason::Ended)], "{script}");
        assert_eq!(counts.error, 1, "{script}");
    }
}

/// `\c` が選択肢を全部消したら、選択の有る無しによらず、待たずに終わる。
#[test]
fn cleared_choices_are_not_waited_for() {
    for (script, carried, picked) in [
        (r"XX\q[own,own]\c", None, None),
        (r"\C\cXX", Some(&["a"][..]), None),
        (r"\C\cXX", Some(&["a"][..]), Some("a")),
    ] {
        let mut rig = Rig::started(script, carried, false);
        let ((), counts) = count_levels(|| {
            if let Some(id) = picked {
                assert!(rig.pick(id).is_continue());
            }
            assert!(rig.tick(0).is_continue());
            assert!(rig.tick(LATE).is_break());
        });
        assert_eq!(rig.notices(), [done(TalkEndReason::Ended)], "{script}");
        assert_eq!(rig.log(), ["XX", "ended"], "{script}");
        assert_eq!(counts.error, 0, "{script}");
    }
}

/// `\-` で終わる書き足しは引き継ぎなしで始まり、自分の選択肢だけを待ってから終了する。
#[test]
fn append_script_ending_with_quit_quits_after_its_text() {
    let mut rig = Rig::started(r"\CXX\-", None, false);
    assert!(rig.tick(0).is_continue());
    assert!(rig.tick(LATE).is_break());
    assert_eq!(rig.notices(), [done(TalkEndReason::Quit)]);

    let mut rig = Rig::started(r"\CXX\q[own,own]\-", None, false);
    assert!(rig.tick(0).is_continue());
    assert!(rig.tick(LATE).is_continue());
    assert_eq!(waiting(rig.notices()), (vec!["own".to_string()], None));
    assert!(rig.pick("own").is_break());
    assert_eq!(rig.notices(), [done(TalkEndReason::Quit)]);
}

/// 早い選択を覚えた後の打ち切りも、最初の刻みの前と再生中のどちらでもトークを終える。
#[test]
fn close_after_an_early_pick_ends_the_talk() {
    for before_first_tick in [false, true] {
        let mut rig = Rig::started(r"\CXX", Some(&["a"]), false);
        if !before_first_tick {
            assert!(rig.tick(0).is_continue());
        }
        assert!(rig.pick("a").is_continue());
        assert!(rig.driver.handle(SakuraMsg::Close).is_break());
        let position = if before_first_tick { 0 } else { 3 };
        assert_eq!(rig.notices(), [interrupted_at(position)]);
    }
}

/// 引き継ぎの無いトークでは、区切りより早い選択は今までどおり warn だけで捨て、選択を待つ。
#[test]
fn early_pick_without_carry_is_still_ignored() {
    let mut rig = Rig::started(r"XX\q[own,own]", None, false);
    let ((), counts) = count_levels(|| {
        assert!(rig.pick("own").is_continue());
        assert!(rig.tick(0).is_continue());
        assert!(rig.pick("own").is_continue());
    });
    assert_eq!((counts.error, counts.warn), (0, 2));
    assert!(rig.tick(LATE).is_continue());
    assert_eq!(waiting(rig.notices()).0, ["own"]);
}

/// 待ちを残す口は、開始の前は空、最初の刻みの前は引き継いだ列、再生の始まった後は今残っている列を
/// 返す。受け口へは、始まっていれば 1 回知らせる。待ちの状態は変えない。
#[test]
fn keep_request_is_answered_in_every_phase() {
    for strict in [false, true] {
        let mut rig = Rig::new(strict);
        assert_eq!(rig.keep(), []);
        assert_eq!(rig.log(), [""; 0]);

        let mut rig = Rig::started(r"\C\q[own,own]XX", Some(&["a"]), strict);
        assert_eq!(rig.keep(), [choice("a")]);
        assert_eq!(rig.log(), ["kept"]);

        assert!(rig.tick(0).is_continue());
        assert_eq!(rig.keep(), [choice("a"), choice("own")]);
        assert_eq!(rig.log(), ["kept", "XX", "kept"]);

        assert!(rig.tick(LATE).is_continue());
        assert_eq!(waiting(rig.notices()).0, ["a", "own"]);
        assert_eq!(rig.keep(), [choice("a"), choice("own")]);
        assert_eq!(rig.log(), ["kept", "XX", "kept", "began", "kept"]);

        assert!(rig.tick(LATE + 1).is_continue());
        assert_eq!(rig.notices(), []);
        assert!(rig.pick("a").is_break());
        assert_eq!(rig.notices(), [done(TalkEndReason::Ended)]);
    }
}

/// 待ちを残した後の打ち切りでは、待ちを残す知らせが、受け口が落ちるより先に着く。
/// 引き継ぎの無い、ふつうの選択待ちのトークでも答える。
#[test]
fn kept_reaches_the_sink_before_the_talk_ends() {
    let mut rig = Rig::started(r"XX\q[own,own]", None, false);
    assert!(rig.tick(0).is_continue());
    assert!(rig.tick(LATE).is_continue());
    assert_eq!(waiting(rig.notices()).0, ["own"]);
    assert_eq!(rig.keep(), [choice("own")]);
    assert!(rig.driver.handle(SakuraMsg::Close).is_break());
    assert_eq!(rig.log(), ["XX", "began", "kept", "ended"]);
    assert_eq!(rig.notices(), [interrupted_at(13)]);
}

/// strict の台本は、引き継ぎがあって早い選択で終わる時も、最後の合図より後ろの誤りまで記録する。
#[test]
fn strict_findings_are_recorded_when_an_early_pick_ends_the_talk() {
    let mut rig = Rig::started(r"\C\![nosuch]XX\x", Some(&["a"]), true);
    let ((), events) = log_capture_kit::capture(|| {
        assert!(rig.pick("a").is_continue());
        assert!(rig.tick(0).is_continue());
        assert!(rig.tick(LATE).is_break());
    });
    let points: Vec<String> = records(&events).into_iter().map(|(p, _)| p).collect();
    assert_eq!(points, ["CommandUnhandled", "ReadUnknownTag"]);
}

/// 始める手は何も配らず、進める手は 1 件ずつ配り、完了は後始末をするまで知らせない。
/// 覚えた選択で区切りを解いた後始末は、続きを自分で進めず呼び手へ戻す。
#[test]
fn settling_an_early_pick_leaves_the_rest_to_the_caller() {
    let mut rig = Rig::started(r"\CXX", Some(&["a"]), false);
    assert!(rig.pick("a").is_continue());
    assert_eq!(rig.main().next_due(), None);

    assert!(rig.main().begin(at_ms(0)).is_continue());
    assert_eq!(rig.main().next_due(), Some(at_ms(0)));
    assert_eq!(rig.log(), [""; 0]);

    let late = at_ms(LATE);
    while rig.main().step(late) == StepOutcome::Delivered {}
    assert_eq!(rig.log(), ["XX"]);
    assert_eq!(rig.main().next_due(), None);

    assert!(rig.main().settle().is_continue());
    assert!(rig.main().next_due().is_some_and(|due| due <= late));
    assert_eq!(rig.notices(), []);

    assert_eq!(rig.main().step(late), StepOutcome::Completed);
    assert_eq!(rig.notices(), []);
    assert_eq!(rig.log(), ["XX"]);

    assert!(rig.main().settle().is_break());
    assert_eq!(rig.notices(), [done(TalkEndReason::Ended)]);
    assert_eq!(rig.log(), ["XX", "ended"]);
    assert_eq!(rig.main().next_due(), None);
}

/// 待ちを残す関数は、最初の刻みの前は引き継いだ列、始まった後は今残っている列を返す。
#[test]
fn keep_choices_returns_the_remaining_choices() {
    let mut rig = Rig::started(r"\C\q[own,own]XX", Some(&["a"]), false);
    assert_eq!(rig.main().keep_choices(), [choice("a")]);
    assert!(rig.tick(0).is_continue());
    assert_eq!(rig.main().keep_choices(), [choice("a"), choice("own")]);
    assert_eq!(rig.log(), ["kept", "XX", "kept"]);
}
