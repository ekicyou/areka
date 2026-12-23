//! 再生の置き場の檻。主のトークと流れの合図の順と発火時刻を、与えた時刻だけで確かめる。

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use areka_talk::TalkId;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::contract::{ActorKey, ChoiceCarry, CueCommand, PendingChoice, TalkCue};
use crate::strict::{DetectionPoint, RECORD_TARGET, StrictJudges};

pub(super) enum Notice {
    Done(TalkDone),
    Choice(ChoiceWaiting),
}

impl From<TalkDone> for Notice {
    fn from(done: TalkDone) -> Self {
        Self::Done(done)
    }
}

impl From<ChoiceWaiting> for Notice {
    fn from(waiting: ChoiceWaiting) -> Self {
        Self::Choice(waiting)
    }
}

/// 起きた順の 1 本の列。受け手に届いた合図・受け手が落ちた時・完了の知らせを同じ列へ並べる。
struct Journal {
    events: Vec<String>,
    notices: Receiver<Notice>,
}

impl Journal {
    /// 主のトークの完了の口に届いている知らせを、今の位置へ写す。
    fn push(&mut self, event: String) {
        for notice in self.notices.try_iter() {
            self.events.push(match notice {
                Notice::Done(done) => format!("talk{} done {:?}", done.talk_id.0, done.reason),
                Notice::Choice(waiting) => format!("talk{} choice", waiting.talk_id.0),
            });
        }
        if !event.is_empty() {
            self.events.push(event);
        }
    }
}

type Log = Arc<Mutex<Journal>>;

/// サーフェスと字の合図だけを、流れの名前と発火時刻（ミリ秒）つきで列へ書く受け手。
struct Tagged {
    tag: String,
    log: Log,
}

impl CueSink for Tagged {
    fn emit(&mut self, cue: TalkCue) {
        let label = match &cue.command {
            CueCommand::Emote { key } => format!("s{key}"),
            CueCommand::Text(text) => text.clone(),
            _ => return,
        };
        let ms = cue.fire_time.as_ticks() / at_ms(1).as_ticks();
        let event = format!("{} {label}@{ms}", self.tag);
        self.log.lock().unwrap().push(event);
    }

    fn choice_wait_kept(&mut self) {
        let event = format!("{} kept", self.tag);
        self.log.lock().unwrap().push(event);
    }
}

impl Drop for Tagged {
    fn drop(&mut self) {
        let event = format!("{} dropped", self.tag);
        self.log.lock().unwrap().push(event);
    }
}

fn tagged(tag: impl Into<String>, log: &Log) -> Vec<Box<dyn CueSink + Send>> {
    vec![Box::new(Tagged {
        tag: tag.into(),
        log: Arc::clone(log),
    })]
}

struct Judges;

impl StrictJudges for Judges {
    fn command_handled(&self, _name: &str, _first: Option<&str>) -> bool {
        true
    }
    fn font(&self, _args: &[String]) -> Option<DetectionPoint> {
        None
    }
}

fn hooks() -> Option<StrictHooks> {
    Some(StrictHooks {
        ghost: "さくら".into(),
        judges: Arc::new(Judges),
    })
}

pub(super) struct Rig {
    pub(super) playback: Playback<Notice>,
    log: Log,
}

impl Rig {
    pub(super) fn new() -> Self {
        let (done, notices) = mpsc::channel();
        let log = Arc::new(Mutex::new(Journal {
            events: Vec::new(),
            notices,
        }));
        let journal = Arc::clone(&log);
        let parallel_done = Box::new(move |done: ParallelDone| {
            let event = format!("p{} done {:?}", done.talk_id.0, done.reason);
            journal.lock().unwrap().push(event);
        });
        Self {
            playback: Playback::new(done, parallel_done),
            log,
        }
    }

    /// 主のトーク `talk{id}` を始める。受け手の名前は `main`、区間の流れは `sec{n}`。
    pub(super) fn main(&mut self, id: u64, script: &str) {
        self.main_with(StartTalk::new(TalkId(id), script), None);
    }

    pub(super) fn main_with(&mut self, start: StartTalk, strict: Option<StrictHooks>) {
        let log = Arc::clone(&self.log);
        let talk = start.talk_id;
        self.playback.start_main(MainStart {
            start,
            sinks: tagged("main", &self.log),
            section_sinks: Box::new(move |id| match id {
                ParallelId::Section { talk: of, index } if of == talk => {
                    tagged(format!("sec{index}"), &log)
                }
                other => panic!("区間の識別が違う: {other:?}"),
            }),
            system_vars: SystemVarSnapshot::default(),
            strict,
        });
    }

    /// パラレルの 1 本 `p{id}` を届ける。
    pub(super) fn parallel(&mut self, id: u64, script: &str) {
        self.parallel_with(StartTalk::new(TalkId(id), script), None);
    }

    pub(super) fn parallel_with(&mut self, start: StartTalk, strict: Option<StrictHooks>) {
        let sinks = tagged(format!("p{}", start.talk_id.0), &self.log);
        self.playback.start_parallel(ParallelStart {
            start,
            sinks,
            strict,
        });
    }

    pub(super) fn tick(&mut self, ms: i64) {
        self.playback.tick(at_ms(ms));
    }

    /// 今までに起きた事を取り出す（次に呼ぶと、その後の分だけが返る）。
    pub(super) fn take(&mut self) -> Vec<String> {
        let mut journal = self.log.lock().unwrap();
        journal.push(String::new());
        std::mem::take(&mut journal.events)
    }
}

pub(super) fn field_events<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|ev| ev.field_str("event") == Some(name))
        .collect()
}

/// 主のトークと流れ 2 本の合図が時刻の早い順に当たり、流れの待ちはその流れだけを遅らせる。
/// どの流れも、末尾まで再生して終わる。
#[test]
fn cues_merge_by_time_across_main_and_flows() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[100]\s[2]\_w[100]\s[3]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[50]\s[12]\_w[100]\s[13]");
    rig.parallel(12, r"\![parallel]\_w[30]\s[21]\_w[150]\s[22]");
    assert_eq!(rig.playback.parallel_count(), 2);
    assert_eq!(rig.take(), Vec::<String>::new(), "刻みの前は何も当てない");

    rig.tick(0);
    rig.tick(1000);
    assert_eq!(
        rig.take(),
        [
            "main s1@0",
            "p11 s11@0",
            "p12 s21@30",
            "p11 s12@50",
            "main s2@100",
            "p11 s13@150",
            "p11 dropped",
            "p11 done Ended",
            "p12 s22@180",
            "p12 dropped",
            "p12 done Ended",
            "main s3@200",
            "main dropped",
            "talk1 done Ended",
        ]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
}

/// パラレルの 1 本は、届いた後の最初の刻みで始まり、最初の待ちより前のタグをその刻みで全部当てる。
/// 中の時刻は始めた時刻から数える。
#[test]
fn parallel_script_starts_at_the_first_tick_after_arrival() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[1000]");
    rig.tick(0);
    rig.parallel(11, r"\![parallel]\s[11]\1\s[12]\_w[100]\s[13]");
    assert_eq!(rig.take(), ["main s1@0"]);

    rig.tick(70);
    assert_eq!(rig.take(), ["p11 s11@70", "p11 s12@70"]);
    rig.tick(169);
    assert_eq!(rig.take(), Vec::<String>::new());
    rig.tick(170);
    assert_eq!(rig.take(), ["p11 s13@170", "p11 dropped", "p11 done Ended"]);
}

/// 区間は主のトークが開く印に着くまで始まらない。着いたら、開く印より前の主のタグ・区間の頭・
/// 閉じる印の後ろの主のタグの順に、開く印の時刻で当てる。区間の時刻は開く印の時刻から数え、
/// 主のトークは区間の待ちを待たない。区間の終わりは、パラレルの 1 本の終わりとして知らせない。
#[test]
fn section_head_plays_at_the_mark_between_main_cues() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\s[1]\_w[100]\s[2]\![parallel,1]\s[31]\_w[200]\s[32]\![parallel,0]\s[3]\_w[50]\s[4]",
    );
    rig.tick(0);
    assert_eq!(rig.take(), ["main s1@0"]);
    assert_eq!(rig.playback.parallel_count(), 0);

    rig.tick(130);
    assert_eq!(rig.take(), ["main s2@100", "sec1 s31@100", "main s3@100"]);
    assert_eq!(rig.playback.parallel_count(), 1);

    rig.tick(1000);
    assert_eq!(
        rig.take(),
        [
            "main s4@150",
            "main dropped",
            "talk1 done Ended",
            "sec1 s32@300",
            "sec1 dropped",
        ]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
}

/// 同じ時刻のタグは、主のトークが先。同じ刻みで始まった 1 本どうしは、届いた順。
#[test]
fn same_time_cues_go_main_first_then_flows_in_arrival_order() {
    let mut rig = Rig::new();
    rig.parallel(22, r"\![parallel]\_w[100]\s[21]");
    rig.parallel(11, r"\![parallel]\_w[100]\s[11]");
    rig.main(1, r"\s[1]\_w[100]\s[2]\_w[900]");
    rig.tick(0);
    rig.take();
    rig.tick(100);
    assert_eq!(
        rig.take(),
        [
            "main s2@100",
            "p22 s21@100",
            "p22 dropped",
            "p22 done Ended",
            "p11 s11@100",
            "p11 dropped",
            "p11 done Ended",
        ]
    );
}

/// 流れどうしは、先に始まった流れが先。先に届いていても、後の時刻に始まった 1 本は、
/// それより前の時刻に始まった区間の後になる。
#[test]
fn same_time_cues_of_flows_go_in_start_order() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\_w[40]\![parallel,1]\_w[160]\s[31]\![parallel,0]\_w[900]",
    );
    rig.tick(0);
    rig.parallel(11, r"\![parallel]\_w[100]\s[11]");
    rig.tick(100);
    assert_eq!(rig.playback.parallel_count(), 2);
    rig.tick(200);
    assert_eq!(
        rig.take(),
        [
            "sec1 s31@200",
            "sec1 dropped",
            "p11 s11@200",
            "p11 dropped",
            "p11 done Ended"
        ]
    );
}

/// 印が同じ時刻に並ぶ 2 つの区間は、書いた順に始まり、それぞれ自分の台本を当てる。
#[test]
fn sections_marked_at_the_same_time_start_in_script_order() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\_w[40]\![parallel,1]\s[31]\_w[50]\s[32]\![parallel,0]\![parallel,1]\s[41]\_w[50]\s[42]\![parallel,0]\s[1]\_w[900]",
    );
    rig.tick(0);
    rig.tick(50);
    assert_eq!(rig.take(), ["sec1 s31@40", "sec2 s41@40", "main s1@40"]);
    rig.tick(90);
    assert_eq!(
        rig.take(),
        ["sec1 s32@90", "sec1 dropped", "sec2 s42@90", "sec2 dropped"]
    );
}

/// 区間が始まってから次の合図の時刻が来るまで、その区間の物は何も当たらない。
#[test]
fn section_waits_for_its_own_later_cues() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\_w[40]\![parallel,1]\s[31]\_w[100]\s[32]\![parallel,0]\![parallel,1]\_w[100]\s[41]\![parallel,0]\_w[900]",
    );
    rig.tick(0);
    rig.tick(100);
    assert_eq!(rig.take(), ["sec1 s31@40"]);
    assert_eq!(rig.playback.parallel_count(), 2);
    rig.tick(139);
    assert_eq!(rig.take(), Vec::<String>::new());
    rig.tick(140);
    assert_eq!(
        rig.take(),
        [
            "sec1 s32@140",
            "sec1 dropped",
            "sec2 s41@140",
            "sec2 dropped"
        ]
    );
}

/// 刻みの間隔 `step` ミリ秒で同じ場面を流し、起きた事の列を返す。パラレルの 2 本は、どの間隔にも在る
/// 400 ミリ秒の刻みの直前に届く。
fn scene(step: i64) -> Vec<String> {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\s[1]\_w[70]\![parallel,1]\s[31]\_w[137]\s[32]\_w[123]\s[33]\![parallel,0]\s[2]\_w[260]\s[3]",
    );
    let mut now = 0;
    while now <= 1000 {
        if now == 400 {
            rig.parallel(
                11,
                r"\![parallel]\s[11]\_w[120]\s[12]\_w[10]\s[13]\_w[10]\s[14]",
            );
            rig.parallel(12, r"\![parallel]\_w[130]\s[21]");
        }
        rig.tick(now);
        now += step;
    }
    rig.take()
}

/// 同じ台本を刻み 10・50・200 ミリ秒で流しても、合図の順と発火時刻、主のトークの終わりの知らせと
/// その前後の流れの合図の順が同じである。
#[test]
fn tick_interval_changes_neither_order_nor_fire_times() {
    let fine = scene(10);
    assert_eq!(
        fine,
        [
            "main s1@0",
            "sec1 s31@70",
            "main s2@70",
            "sec1 s32@207",
            "main s3@330",
            "main dropped",
            "talk1 done Ended",
            "sec1 s33@330",
            "sec1 dropped",
            "p11 s11@400",
            "p11 s12@520",
            "p11 s13@530",
            "p12 s21@530",
            "p12 dropped",
            "p12 done Ended",
            "p11 s14@540",
            "p11 dropped",
            "p11 done Ended",
        ]
    );
    assert_eq!(scene(50), fine);
    assert_eq!(scene(200), fine);
}

/// 主のトークの終わりの知らせは、占有の終わりの時刻の 1 件として順に入る。それより前の時刻の
/// 流れの合図は前に、同じ時刻と後の時刻の合図は後ろに並ぶ。
#[test]
fn main_end_falls_in_time_order_among_flow_cues() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[330]");
    rig.parallel(11, r"\![parallel]\_w[320]\s[11]\_w[10]\s[12]\_w[10]\s[13]");
    rig.tick(0);
    rig.tick(5000);
    assert_eq!(
        rig.take(),
        [
            "main s1@0",
            "p11 s11@320",
            "main dropped",
            "talk1 done Ended",
            "p11 s12@330",
            "p11 s13@340",
            "p11 dropped",
            "p11 done Ended",
        ]
    );
}

/// 主のトークが選択肢で待つ間も、流れは進んで終わる。主のトークは待ったままである。
#[test]
fn flows_advance_while_main_waits_at_a_choice() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\q[はい,yes]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[100]\s[12]");
    rig.tick(0);
    assert_eq!(rig.take(), ["main s1@0", "talk1 choice", "p11 s11@0"]);
    rig.tick(500);
    assert_eq!(rig.take(), ["p11 s12@100", "p11 dropped", "p11 done Ended"]);
    rig.tick(900);
    assert_eq!(rig.take(), Vec::<String>::new());
}

/// 主のトークを閉じると中断の知らせを 1 回だけ送り、始まっていた区間と 1 本は、次の主のトークに
/// 置き換わった後も末尾まで流れる。
#[test]
fn flows_outlive_a_closed_and_replaced_main() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\s[1]\![parallel,1]\s[31]\_w[200]\s[32]\![parallel,0]\_w[100]\s[2]",
    );
    rig.parallel(11, r"\![parallel]\s[11]\_w[150]\s[12]");
    rig.tick(0);
    assert_eq!(rig.take(), ["main s1@0", "sec1 s31@0", "p11 s11@0"]);

    rig.playback.close_main();
    assert_eq!(rig.take(), ["main dropped", "talk1 done Interrupted"]);
    assert_eq!(rig.playback.parallel_count(), 2);
    rig.playback.close_main();
    assert_eq!(rig.take(), Vec::<String>::new(), "2 度目は何も送らない");

    rig.main(2, r"\s[5]\_w[100]\s[6]\_w[900]");
    rig.tick(100);
    assert_eq!(rig.take(), ["main s5@100"]);
    rig.tick(200);
    assert_eq!(
        rig.take(),
        [
            "p11 s12@150",
            "p11 dropped",
            "p11 done Ended",
            "main s6@200",
            "sec1 s32@200",
            "sec1 dropped",
        ]
    );
}

/// 開く印に着く前に主のトークが閉じられたら、その区間は始まらない。最初の刻みの前に閉じても同じで、
/// 中断の知らせは 1 回だけ出る。
#[test]
fn section_never_starts_when_main_closes_before_its_mark() {
    for ticked in [false, true] {
        let mut rig = Rig::new();
        rig.main(1, r"\_w[100]\![parallel,1]\s[31]\![parallel,0]\s[1]");
        if ticked {
            rig.tick(0);
            rig.tick(99);
        }
        rig.playback.close_main();
        let mut ended = rig.take();
        ended.sort();
        assert_eq!(ended, ["main dropped", "talk1 done Interrupted"]);
        rig.tick(100);
        rig.tick(5000);
        assert_eq!(rig.take(), Vec::<String>::new());
        assert_eq!(rig.playback.parallel_count(), 0);
    }
}

/// 前の主のトークが残ったまま次が来たら、`error!` を残し、前を中断で閉じてから次を始める。
#[test]
fn leftover_main_is_closed_before_the_next_starts() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[100]\s[2]");
    rig.tick(0);
    rig.take();
    let ((), events) = capture(|| rig.main(2, r"\s[5]\_w[10]"));
    assert_eq!(rig.take(), ["main dropped", "talk1 done Interrupted"]);
    let errors = field_events(&events, "main_talk_left_open");
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0].level, tracing::Level::ERROR);
    rig.tick(100);
    rig.tick(110);
    assert_eq!(
        rig.take(),
        ["main s5@100", "main dropped", "talk2 done Ended"]
    );

    let ((), events) = capture(|| rig.main(3, r"\s[7]"));
    assert!(field_events(&events, "main_talk_left_open").is_empty());
}

/// 流れを全部止めると、区間も、走っている 1 本も、最初の刻みを待つ 1 本も終わり、1 本ごとに止まった
/// 知らせを 1 回送る。その後に流れの合図は出ず、主のトークと、後から始まる流れは続く。
#[test]
fn stopping_all_flows_leaves_main_and_later_flows_alone() {
    let mut rig = Rig::new();
    rig.main(
        1,
        r"\![parallel,1]\s[31]\_w[50]\s[32]\![parallel,0]\_w[100]\s[1]\![parallel,1]\s[41]\![parallel,0]\_w[900]",
    );
    rig.parallel(11, r"\![parallel]\s[11]\_w[50]\s[12]");
    rig.tick(0);
    rig.parallel(12, r"\![parallel]\s[21]");
    assert_eq!(rig.take(), ["sec1 s31@0", "p11 s11@0"]);
    assert_eq!(rig.playback.parallel_count(), 3);

    rig.playback.stop_parallel();
    let mut stopped = rig.take();
    stopped.sort();
    assert_eq!(
        stopped,
        [
            "p11 done Stopped",
            "p11 dropped",
            "p12 done Stopped",
            "p12 dropped",
            "sec1 dropped",
        ]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
    rig.playback.stop_parallel();
    assert_eq!(rig.take(), Vec::<String>::new());

    rig.parallel(13, r"\![parallel]\_w[200]\s[51]");
    rig.tick(99);
    assert_eq!(rig.take(), Vec::<String>::new());
    rig.tick(300);
    assert_eq!(
        rig.take(),
        [
            "main s1@100",
            "sec2 s41@100",
            "sec2 dropped",
            "p13 s51@299",
            "p13 dropped",
            "p13 done Ended",
        ]
    );
}

fn choice(id: &str) -> PendingChoice {
    PendingChoice {
        id: id.to_string(),
        scope: ActorKey::new("0"),
    }
}

/// 待ちを残して閉じる口は、受け手へ待ちを残すと知らせてから閉じ、残っている選択肢を返す。流れは残る。
/// 主のトークがもう終わっていれば `None`。
#[test]
fn closing_with_the_choice_wait_kept_returns_the_choices() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\q[はい,yes]\q[いいえ,no]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[100]\s[12]");
    rig.tick(0);
    rig.take();
    assert_eq!(
        rig.playback.close_main_keeping_choices(),
        Some(vec![choice("yes"), choice("no")])
    );
    assert_eq!(
        rig.take(),
        ["main kept", "main dropped", "talk1 done Interrupted"]
    );
    assert_eq!(rig.playback.close_main_keeping_choices(), None);
    rig.tick(100);
    assert_eq!(rig.take(), ["p11 s12@100", "p11 dropped", "p11 done Ended"]);
}

/// 最初の刻みの前に待ちを残して閉じると、引き継いだ選択肢をそのまま返す。
#[test]
fn closing_with_the_choice_wait_kept_before_the_first_tick_returns_the_carried() {
    let mut rig = Rig::new();
    let mut start = StartTalk::new(TalkId(1), r"\C\q[own,own]");
    start.meta.choice_carry = Some(Box::new(ChoiceCarry {
        choices: vec![choice("yes")],
        timeout_directive: None,
    }));
    rig.main_with(start, None);
    assert_eq!(
        rig.playback.close_main_keeping_choices(),
        Some(vec![choice("yes")])
    );
    assert_eq!(
        rig.take(),
        ["main kept", "talk1 done Interrupted", "main dropped"]
    );
}

/// 選ぶと主のトークだけが、次の刻みを待たずに終わる。主のトークが居なければ記録して捨てる。
#[test]
fn resolving_the_choice_ends_main_without_another_tick() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\q[はい,yes]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[100]\s[12]");
    rig.tick(0);
    rig.take();
    rig.parallel(12, r"\![parallel]\s[21]");
    rig.playback.resolve_choice("yes");
    assert_eq!(rig.take(), ["main dropped", "talk1 done Ended"]);
    assert_eq!(rig.playback.parallel_count(), 2);

    let ((), events) = capture(|| rig.playback.resolve_choice("yes"));
    assert_eq!(rig.take(), Vec::<String>::new());
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::DEBUG);
    assert_eq!(events[0].field("choice_id"), Some("yes"));
}

/// 印の無い台本は今までどおり流れ、完了を 1 回だけ知らせる。流れの記録は 1 件も出ない。
#[test]
fn unmarked_script_reports_done_exactly_once() {
    let mut rig = Rig::new();
    let ((), events) = capture(|| {
        rig.main(1, r"\s[1]こん\_w[100]\s[2]");
        rig.tick(0);
        rig.tick(199);
    });
    assert_eq!(rig.take(), ["main s1@0", "main こん@0"]);
    let ((), more) = capture(|| {
        rig.tick(200);
        rig.tick(300);
        rig.tick(9000);
    });
    assert_eq!(
        rig.take(),
        ["main s2@200", "main dropped", "talk1 done Ended"]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
    let named: Vec<_> = events
        .iter()
        .chain(&more)
        .filter(|ev| ev.field_str("event").is_some())
        .collect();
    assert!(named.is_empty(), "{named:?}");
}

/// 合図の無い主の台本は、刻みを待たずに完了を 1 回知らせる。
#[test]
fn empty_main_script_reports_done_at_once() {
    let mut rig = Rig::new();
    rig.main(1, "");
    assert_eq!(rig.take(), ["talk1 done Ended", "main dropped"]);
    rig.tick(0);
    assert_eq!(rig.take(), Vec::<String>::new());
}

/// 印の後ろに当てる物の無い 1 本は、何も配らずに終わりを 1 回知らせる。
#[test]
fn parallel_script_with_nothing_to_apply_ends_at_once() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[100]");
    rig.tick(0);
    rig.take();
    rig.parallel(11, r"\![parallel]");
    rig.parallel(12, r"\![parallel]字だけ");
    assert_eq!(
        rig.take(),
        [
            "p11 dropped",
            "p11 done Ended",
            "p12 dropped",
            "p12 done Ended"
        ]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
    rig.tick(50);
    assert_eq!(rig.take(), Vec::<String>::new(), "主のトークに触らない");
}

/// 流れの数に上限は無い。
#[test]
fn flow_count_is_not_capped() {
    let mut rig = Rig::new();
    for id in 0..500 {
        rig.parallel(id, r"\![parallel]\s[1]\_w[10]\s[2]");
    }
    assert_eq!(rig.playback.parallel_count(), 500);
    rig.tick(0);
    assert_eq!(rig.take().len(), 500);
    rig.tick(10);
    let events = rig.take();
    assert_eq!(events.len(), 1500);
    assert_eq!(
        events[..6],
        [
            "p0 s2@10",
            "p0 dropped",
            "p0 done Ended",
            "p1 s2@10",
            "p1 dropped",
            "p1 done Ended"
        ]
    );
    assert_eq!(rig.playback.parallel_count(), 0);
}

/// 印で始まらない台本がパラレルの 1 本として届いたら、再生せずに `error!` を残し、止まった知らせを 1 回送る。
#[test]
fn script_without_the_head_mark_is_refused_as_stopped() {
    let mut rig = Rig::new();
    let ((), events) = capture(|| {
        rig.parallel(11, r"\s[1]\![parallel]\s[2]");
        rig.tick(0);
        rig.tick(100);
    });
    assert_eq!(rig.take(), ["p11 dropped", "p11 done Stopped"]);
    assert_eq!(rig.playback.parallel_count(), 0);
    let errors = field_events(&events, "parallel_head_missing");
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0].level, tracing::Level::ERROR);
}

/// 流れの再生機を作れなかったら、`error!` を残してその 1 本だけを終え、止まった知らせを 1 回送る。
#[test]
fn unbuildable_flow_is_dropped_as_stopped() {
    let mut rig = Rig::new();
    rig.parallel(11, r"\![parallel]\s[11]");
    rig.parallel(12, r"\![parallel]\s[21]\_w[100]");
    rig.playback.flows[0].flow.unbuildable = true;
    let ((), events) = capture(|| rig.tick(0));
    assert_eq!(rig.take(), ["p11 dropped", "p11 done Stopped", "p12 s21@0"]);
    assert_eq!(rig.playback.parallel_count(), 1);
    let errors = field_events(&events, "parallel_flow_not_built");
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0].level, tracing::Level::ERROR);

    rig.tick(100);
    assert_eq!(rig.take(), ["p12 dropped", "p12 done Ended"]);
}

/// 次の時刻が来ているのに何も配らない物（時刻の範囲の端）は、その刻みの候補から外れ、刻みは返る。
#[test]
fn item_that_is_due_but_delivers_nothing_is_left_out_of_the_tick() {
    let mut rig = Rig::new();
    rig.main(1, r"\s[1]\_w[100]\s[2]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[100]\s[12]");
    rig.playback.tick(TimePoint::MAX);
    rig.playback.tick(TimePoint::MAX);
    let ms = TimePoint::MAX.as_ticks() / at_ms(1).as_ticks();
    assert_eq!(
        rig.take(),
        [format!("main s1@{ms}"), format!("p11 s11@{ms}")]
    );
    assert_eq!(rig.playback.parallel_count(), 1);
}

/// 流れの始まりと終わりを、流れの識別・理由・残りの本数つきで記録する。
#[test]
fn flow_start_and_end_are_recorded() {
    let mut rig = Rig::new();
    rig.main(1, r"\![parallel,1]\s[31]\_w[50]\![parallel,0]\_w[300]");
    rig.parallel(11, r"\![parallel]\s[11]\_w[100]");
    let ((), events) = capture(|| {
        rig.tick(0);
        rig.tick(200);
    });
    let lines = |name: &str| -> Vec<String> {
        field_events(&events, name)
            .iter()
            .map(|ev| {
                assert_eq!(ev.level, tracing::Level::DEBUG);
                let reason = ev.field("reason").unwrap_or("-");
                let flow = ev.field("flow").expect("流れの識別");
                let remaining = ev.field("remaining").expect("残りの本数");
                format!("{flow} {reason} {remaining}")
            })
            .collect()
    };
    assert_eq!(
        lines("parallel_started"),
        [
            "Script(TalkId(11)) - 1",
            "Section { talk: TalkId(1), index: 1 } - 2"
        ]
    );
    assert_eq!(
        lines("parallel_ended"),
        [
            "Section { talk: TalkId(1), index: 1 } Ended 1",
            "Script(TalkId(11)) Ended 0"
        ]
    );
}

/// 台本の読みと組み立てが 50 ミリ秒以上かかった時だけ、所要と合図の数を記録する。
#[test]
fn slow_compile_is_recorded_from_50_ms() {
    let ((), events) = capture(|| note_compile(Duration::from_micros(49_999), 3));
    assert!(field_events(&events, "talk_compile_slow").is_empty());

    let ((), events) = capture(|| note_compile(Duration::from_millis(50), 3));
    let slow = field_events(&events, "talk_compile_slow");
    assert_eq!(slow.len(), 1, "{events:?}");
    assert_eq!(slow[0].level, tracing::Level::INFO);
    assert_eq!(slow[0].field("elapsed_ms"), Some("50"));
    assert_eq!(slow[0].field("cues"), Some("3"));
}

fn strict_records(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|ev| ev.target == RECORD_TARGET)
        .map(|ev| ev.message().to_string())
        .collect()
}

fn strict(id: u64, script: &str) -> StartTalk {
    StartTalk {
        strict: true,
        ..StartTalk::new(TalkId(id), script)
    }
}

/// strict の主のトークが始めた区間は、自分の控えを自分の合図の順に記録する。
#[test]
fn strict_section_flow_records_its_own_notes() {
    let mut rig = Rig::new();
    rig.main_with(
        strict(
            1,
            r"\s[1]\![parallel,1]甲\s[31]\_w[50]乙\![parallel,0]\_w[20]",
        ),
        hooks(),
    );
    let ((), events) = capture(|| rig.tick(0));
    let head = strict_records(&events);
    assert_eq!(head.len(), 1, "{head:?}");
    assert!(head[0].ends_with(": 甲"), "{head:?}");

    let ((), events) = capture(|| rig.tick(50));
    let tail = strict_records(&events);
    assert_eq!(tail.len(), 1, "{tail:?}");
    assert!(tail[0].ends_with(": 乙"), "{tail:?}");
}

/// 当てる物の無い strict の 1 本は、控えを記録してから終わりを知らせる。
#[test]
fn strict_parallel_script_with_nothing_to_apply_records_its_notes() {
    let mut rig = Rig::new();
    let ((), events) = capture(|| {
        rig.parallel_with(strict(11, r"\![parallel]字"), hooks());
    });
    let records = strict_records(&events);
    assert_eq!(records.len(), 1, "{records:?}");
    assert!(records[0].ends_with(": 字"), "{records:?}");
    assert_eq!(rig.take(), ["p11 dropped", "p11 done Ended"]);
}

/// strict の 1 本は、読み捨ての控えを合図の順に記録する。
#[test]
fn strict_parallel_script_records_notes_in_cue_order() {
    let mut rig = Rig::new();
    rig.parallel_with(strict(11, r"\![parallel]字\s[11]\_w[100]尾"), hooks());
    let ((), events) = capture(|| rig.tick(0));
    let head = strict_records(&events);
    assert_eq!(head.len(), 1, "{head:?}");
    assert!(head[0].ends_with(": 字"), "{head:?}");
    let ((), events) = capture(|| rig.tick(100));
    let tail = strict_records(&events);
    assert_eq!(tail.len(), 1, "{tail:?}");
    assert!(tail[0].ends_with(": 尾"), "{tail:?}");
}
