//! パラレルの流れ 1 本の駆動の檻。時刻は全部注入し、実時間を待たない。

use std::sync::Mutex;

use areka_talk::TalkId;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::compile::{compile, compile_parallel, compile_parallel_strict, compile_strict};
use crate::contract::SystemVarSnapshot;
use crate::drive::test_support::RecordingSink;
use crate::strict::{DetectionPoint, RECORD_TARGET, StrictJudges};
use areka_parsers::sakura::{parse, parse_noted};
use dola::cue::TalkCue;

const SCRIPT_ID: ParallelId = ParallelId::Script(TalkId(7));
const SECTION_ID: ParallelId = ParallelId::Section {
    talk: TalkId(3),
    index: 1,
};

struct Judges;

impl StrictJudges for Judges {
    fn command_handled(&self, _name: &str, _first: Option<&str>) -> bool {
        true
    }
    fn font(&self, _args: &[String]) -> Option<DetectionPoint> {
        None
    }
}

type Records = Arc<Mutex<Vec<TalkCue>>>;

fn recorder() -> (Vec<Box<dyn CueSink + Send>>, Records) {
    let sink = RecordingSink::new();
    let records = sink.records();
    (vec![Box::new(sink)], records)
}

fn times(records: &Records) -> Vec<TimePoint> {
    let records = records.lock().unwrap();
    records.iter().map(|cue| cue.fire_time).collect()
}

fn armed(script: &str) -> (ParallelFlow, Records) {
    let (sinks, records) = recorder();
    let sheet = compile_parallel(&parse(script));
    (ParallelFlow::armed(SCRIPT_ID, sheet, sinks, None), records)
}

fn armed_strict(script: &str) -> (ParallelFlow, Records) {
    let (sinks, records) = recorder();
    let (sheet, trace) = compile_parallel_strict(&parse_noted(script), &Judges);
    let strict = FlowStrict {
        ghost: "さくら".into(),
        script,
        trace,
    };
    let flow = ParallelFlow::armed(SCRIPT_ID, sheet, sinks, Some(strict));
    (flow, records)
}

/// `now` までに来た項目を全部進める。
fn run(flow: &mut ParallelFlow, now: TimePoint) {
    while flow.next_due().is_some_and(|due| due <= now) {
        if flow.step(now) == StepOutcome::Idle {
            break;
        }
    }
}

/// strict の記録の本文。
fn strict_records(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|ev| ev.target == RECORD_TARGET)
        .map(|ev| {
            assert_eq!(ev.field_str("ghost"), Some("さくら"));
            ev.message().to_string()
        })
        .collect()
}

/// 起点を押すまで何も配らず、押した時刻から待ちを書いた長さのまま数える（刻みの長さへ丸めない）。
#[test]
fn waits_count_as_written_from_the_armed_time() {
    let (mut flow, records) = armed(r"\![parallel]\s[1]\_w[137]\s[2]\_w[3]\s[3]\_w[61]");
    assert_eq!(flow.id(), SCRIPT_ID);
    assert_eq!(flow.next_due(), None);
    assert_eq!(flow.step(at_ms(5000)), StepOutcome::Idle);
    assert!(times(&records).is_empty());

    flow.arm(at_ms(1001)).unwrap();
    assert!(times(&records).is_empty(), "起点を押すだけでは配らない");
    assert_eq!(flow.next_due(), Some(at_ms(1001)));

    assert_eq!(flow.step(at_ms(1050)), StepOutcome::Delivered);
    assert_eq!(times(&records), [at_ms(1001)]);
    run(&mut flow, at_ms(1201));
    let surfaces: Vec<_> = records
        .lock()
        .unwrap()
        .iter()
        .filter(|cue| matches!(cue.command, dola::cue::CueCommand::Emote { .. }))
        .map(|cue| cue.fire_time)
        .collect();
    assert_eq!(surfaces, [at_ms(1001), at_ms(1138), at_ms(1141)]);

    assert!(!flow.is_completed(), "末尾の待ちが終わるまでは完了でない");
    assert_eq!(flow.next_due(), Some(at_ms(1202)));
    assert_eq!(flow.step(at_ms(1202)), StepOutcome::Completed);
    assert!(flow.is_completed());
    assert_eq!(flow.next_due(), None);
}

/// 2 度目の起点は、走っている流れを置き直さない。
#[test]
fn arming_a_driving_flow_changes_nothing() {
    let (mut flow, _records) = armed(r"\![parallel]\s[1]");
    flow.arm(at_ms(100)).unwrap();
    flow.arm(at_ms(900)).unwrap();
    assert_eq!(flow.next_due(), Some(at_ms(100)));
}

/// 区間の流れは、渡した起点から再生中で始まる。
#[test]
fn section_flow_is_born_driving_at_the_given_origin() {
    let talk = compile(
        &parse(r"\![parallel,1]\s[1]\_w[20]\s[2]\![parallel,0]"),
        &SystemVarSnapshot::default(),
    );
    let (sinks, records) = recorder();
    let sheet = talk.sections[0].clone();
    let mut flow = ParallelFlow::driving(SECTION_ID, sheet, at_ms(333), sinks, None).unwrap();
    assert_eq!(flow.next_due(), Some(at_ms(333)));
    run(&mut flow, at_ms(400));
    let times = times(&records);
    assert_eq!(times.first(), Some(&at_ms(333)));
    assert_eq!(times.last(), Some(&at_ms(353)));
    assert!(flow.is_completed());
}

/// 途中で落とすと、受け手も一緒に落ち、残りの合図は配られない。配った分は残る。
#[test]
fn dropping_midway_delivers_nothing_more() {
    let (mut flow, records) = armed(r"\![parallel]\s[1]\_w[100]\s[2]");
    flow.arm(at_ms(0)).unwrap();
    assert_eq!(flow.step(at_ms(500)), StepOutcome::Delivered);
    drop(flow);
    assert_eq!(times(&records), [at_ms(0)]);
    assert_eq!(Arc::strong_count(&records), 1, "受け手の複製が残っていない");
}

/// 区切りで止まり、解いた時刻から続きを配る。
#[test]
fn release_resumes_from_the_released_time() {
    let (mut flow, records) = armed(r"\![parallel]\![move,--X=10,--time=300,--event=OnX]\s[1]");
    flow.arm(at_ms(0)).unwrap();
    run(&mut flow, at_ms(299));
    let before = times(&records).len();
    assert_eq!(flow.step(at_ms(1000)), StepOutcome::Barrier);
    assert_eq!(flow.next_due(), None);
    assert!(!flow.is_completed());

    flow.release(at_ms(1000));
    assert_eq!(times(&records).len(), before, "解くだけでは配らない");
    run(&mut flow, at_ms(1000));
    assert_eq!(times(&records)[before..], [at_ms(1000)]);
    assert!(flow.is_completed());
}

/// 起点の前に届いた解きは、流れを始めず、記録して捨てる。
#[test]
fn release_before_the_origin_is_logged_and_ignored() {
    let (mut flow, records) = armed(r"\![parallel]\s[1]");
    let ((), events) = capture(|| flow.release(at_ms(10)));
    assert_eq!(flow.next_due(), None);
    assert!(times(&records).is_empty());
    assert!(events.iter().any(|ev| ev.level == tracing::Level::WARN
        && ev.field_str("event") == Some("release_wait_before_start")));
}

const STRICT_SCRIPT: &str = r"\![parallel]字\s[1]\_w[100]\s[2]尾";

/// strict の控えは合図の順に記録し、最後の合図より後ろの残りは完了した時に 1 度だけ記録する。
#[test]
fn strict_rest_is_recorded_on_completion() {
    let (mut flow, _records) = armed_strict(STRICT_SCRIPT);
    let ((), events) = capture(|| {
        flow.arm(at_ms(0)).unwrap();
        flow.step(at_ms(0));
    });
    let head = strict_records(&events);
    assert_eq!(head.len(), 1, "{head:?}");
    assert!(head[0].ends_with(": 字"), "{head:?}");

    let ((), events) = capture(|| {
        run(&mut flow, at_ms(100));
        assert!(flow.is_completed());
        flow.step(at_ms(200));
    });
    let tail = strict_records(&events);
    assert_eq!(tail.len(), 1, "{tail:?}");
    assert!(tail[0].ends_with(": 尾"), "{tail:?}");
}

/// 最後の合図まで配っていても、完了の前に落とした流れの残りは記録しない。始まる前に落とした流れも同じ。
#[test]
fn strict_rest_is_not_recorded_when_dropped() {
    let script = r"\![parallel]\s[1]\_w[100]尾";
    let ((), events) = capture(|| {
        let (mut flow, records) = armed_strict(script);
        flow.arm(at_ms(0)).unwrap();
        run(&mut flow, at_ms(99));
        assert_eq!(times(&records).len(), 2, "合図は待ちまで全部配り終えている");
        drop(flow);
        drop(armed_strict(script));
    });
    assert_eq!(strict_records(&events), Vec::<String>::new());
}

/// 区間ごとに自分の控えを持ち、ほかの区間と主のトークの誤りを記録しない。
#[test]
fn section_flows_record_only_their_own_notes() {
    let script = r"\![parallel,1]甲\s[1]\![parallel,0]\![parallel,1]\s[2]乙\![parallel,0]\x";
    let (talk, _main, traces) = compile_strict(
        &parse_noted(script),
        &SystemVarSnapshot::default(),
        &Judges,
        None,
    );
    let ((), events) = capture(|| {
        let (sheet, trace) = (talk.sections[1].clone(), traces[1].clone());
        let strict = FlowStrict {
            ghost: "さくら".into(),
            script,
            trace,
        };
        let (sinks, _records) = recorder();
        let mut flow =
            ParallelFlow::driving(SECTION_ID, sheet, at_ms(0), sinks, Some(strict)).unwrap();
        run(&mut flow, at_ms(0));
        assert!(flow.is_completed());
    });
    let records = strict_records(&events);
    assert_eq!(records.len(), 1, "{records:?}");
    assert!(records[0].ends_with(": 乙"), "{records:?}");
}

/// 再生機を作れない時は `error!` を 1 件残し、誤りを返す。
#[test]
fn unbuildable_player_is_logged_and_returned() {
    let unstamped = compile_parallel(&parse(r"\![parallel]\s[1]"));
    let (built, events) = capture(|| build_player(SCRIPT_ID, &unstamped));
    assert_eq!(built.err(), Some(CueError::OriginNotStamped));
    let errors: Vec<_> = events
        .iter()
        .filter(|ev| ev.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(
        errors[0].field_str("event"),
        Some("parallel_flow_not_built")
    );
}
