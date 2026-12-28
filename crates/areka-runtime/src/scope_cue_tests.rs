use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use super::*;
use crate::consumer_ledger::test_support::actor_carrier_cue;
use crate::frame::test_support::{capture_logs, count_level, tick_wake_lock};
use areka_sakura::contract::SCOPE_TAG_CARRIER;
use areka_talk::ParallelId;
use wintf::ecs::world::tick_waker::testing;

fn line() -> (ScopeNamingTx, Receiver<ScopeNamed>, Arc<AtomicU64>) {
    let (tx, rx) = channel();
    let generation = Arc::default();
    (
        ScopeNamingTx::new(tx, Arc::clone(&generation)),
        rx,
        generation,
    )
}

fn named_sink() -> (Box<dyn BootCueSink>, Receiver<ScopeNamed>) {
    let (tx, rx, _) = line();
    (ScopeCueSink::new(tx).clone_box(), rx)
}

fn talk(sink: &mut dyn BootCueSink, ghost: &str) {
    let mut meta = TalkMeta::default();
    meta.runner.name = ghost.to_owned();
    sink.begin_talk(TalkId(1), ScriptOrigin::GHOST, &meta);
}

fn flow(sink: &mut dyn BootCueSink, ghost: &str) {
    let mut meta = TalkMeta::default();
    meta.runner.name = ghost.to_owned();
    sink.begin_flow(ParallelId::Script(TalkId(1)), ScriptOrigin::MCP_SEND, &meta);
}

fn cue(actor: &str) -> TalkCue {
    actor_carrier_cue(actor, SCOPE_TAG_CARRIER, &[])
}

fn named(rx: &Receiver<ScopeNamed>) -> Vec<u32> {
    rx.try_iter().map(|n| n.scope).collect()
}

const OVER: &str = "2147483648";

#[test]
fn each_scope_is_named_once_per_script() {
    let (mut sink, rx) = named_sink();
    for actor in ["2", "5", "2", "5", "3", "5"] {
        sink.emit(cue(actor));
    }
    assert_eq!(named(&rx), vec![2, 5, 3]);
}

#[test]
fn the_next_script_names_the_same_scope_again() {
    let (tx, rx, _) = line();
    let registered = ScopeCueSink::new(tx);
    for _ in 0..2 {
        let mut sink = registered.clone_box();
        sink.emit(cue("4"));
        sink.emit(cue("4"));
    }
    assert_eq!(named(&rx), vec![4, 4]);
}

#[test]
fn scopes_zero_and_one_and_non_numbers_are_not_named() {
    let (mut sink, rx) = named_sink();
    for actor in ["0", "1", "kero", "", "-2"] {
        sink.emit(cue(actor));
    }
    assert_eq!(named(&rx), Vec::<u32>::new());
}

#[test]
fn a_switch_commit_makes_the_running_script_name_its_scopes_again() {
    let (tx, rx, generation) = line();
    let mut sink = ScopeCueSink::new(tx).clone_box();
    sink.emit(cue("2"));
    sink.emit(cue("3"));
    generation.fetch_add(1, Ordering::Relaxed);
    for actor in ["2", "2", OVER, "3"] {
        sink.emit(cue(actor));
    }
    assert_eq!(named(&rx), vec![2, 3, 2, 3]);
}

#[test]
fn naming_raises_the_present_wake_flag() {
    let _wake = tick_wake_lock();
    let (mut sink, _rx) = named_sink();
    testing::clear();
    sink.emit(cue("2"));
    assert!(testing::woken());
}

#[test]
fn over_cap_warns_once_per_script_with_number_and_ghost() {
    let (tx, rx, _) = line();
    let registered = ScopeCueSink::new(tx);
    for _ in 0..2 {
        let mut sink = registered.clone_box();
        talk(sink.as_mut(), "ぱすたさん");
        let logs = capture_logs(|| {
            sink.emit(cue(OVER));
            sink.emit(cue(OVER));
            sink.emit(cue("99999999999999"));
        });
        assert_eq!(count_level(&logs, "WARN"), 2, "{logs:?}");
        assert!(
            logs.iter().any(|l| l.contains("scope_over_cap")
                && l.contains(OVER)
                && l.contains("ぱすたさん")),
            "{logs:?}"
        );
    }
    assert_eq!(named(&rx), Vec::<u32>::new());
}

#[test]
fn a_closed_line_warns_and_does_not_panic() {
    let (mut sink, rx) = named_sink();
    drop(rx);
    let logs = capture_logs(|| sink.emit(cue("2")));
    assert_eq!(count_level(&logs, "WARN"), 1, "{logs:?}");
}

// ---------------------------------------------------------------- ScopeGate

#[derive(Default)]
struct Calls {
    emitted: Vec<String>,
    with_probe: Vec<String>,
    previewed: Vec<String>,
    choice_waits: usize,
    choice_kept: usize,
    choice_dropped: usize,
    origins: usize,
    talks: Vec<String>,
    flows: Vec<(ParallelId, ScriptOrigin, String)>,
}

struct Recorder(Arc<Mutex<Calls>>);

impl CueSink for Recorder {
    fn emit(&mut self, cue: TalkCue) {
        self.0
            .lock()
            .unwrap()
            .emitted
            .push(cue.actor.as_str().to_owned());
    }
    fn emit_with(&mut self, cue: TalkCue, _probe: &CueProbe) {
        self.0
            .lock()
            .unwrap()
            .with_probe
            .push(cue.actor.as_str().to_owned());
    }
    fn preview(&mut self, upcoming: &[TalkCue]) {
        self.0
            .lock()
            .unwrap()
            .previewed
            .extend(upcoming.iter().map(|c| c.actor.as_str().to_owned()));
    }
    fn choice_wait_began(&mut self) {
        self.0.lock().unwrap().choice_waits += 1;
    }
    fn choice_wait_kept(&mut self) {
        self.0.lock().unwrap().choice_kept += 1;
    }
    fn choice_wait_dropped(&mut self) {
        self.0.lock().unwrap().choice_dropped += 1;
    }
    fn origin_set(&mut self, _notice: OriginNotice) {
        self.0.lock().unwrap().origins += 1;
    }
}

impl BootCueSink for Recorder {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Recorder(Arc::clone(&self.0)))
    }
    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.0.lock().unwrap().talks.push(meta.runner.name.clone());
    }
    fn begin_flow(&mut self, flow: ParallelId, origin: ScriptOrigin, meta: &TalkMeta) {
        let name = meta.runner.name.clone();
        self.0.lock().unwrap().flows.push((flow, origin, name));
    }
}

#[test]
fn the_gate_hands_the_start_of_a_flow_to_the_wrapped_sink() {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let mut gate = ScopeGate::new(Recorder(Arc::clone(&calls))).clone_box();
    flow(gate.as_mut(), "emo2");
    let calls = calls.lock().unwrap();
    assert_eq!(
        calls.flows,
        vec![(
            ParallelId::Script(TalkId(1)),
            ScriptOrigin::MCP_SEND,
            "emo2".to_owned()
        )]
    );
    assert!(calls.talks.is_empty());
}

#[test]
fn a_flow_start_gives_the_scope_sink_the_runner_name() {
    let (mut sink, _rx) = named_sink();
    flow(sink.as_mut(), "emo2");
    let logs = capture_logs(|| sink.emit(cue(OVER)));
    assert!(logs.iter().any(|l| l.contains("emo2")), "{logs:?}");
}

#[test]
fn the_gate_drops_only_over_cap_cues() {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let mut gate = ScopeGate::new(Recorder(Arc::clone(&calls))).clone_box();
    let probe = CueProbe::new(|_| {});
    let logs = capture_logs(|| {
        for actor in ["0", "1", "7", OVER, "kero"] {
            gate.emit(cue(actor));
            gate.emit_with(cue(actor), &probe);
        }
    });
    let calls = calls.lock().unwrap();
    let passed = vec!["0", "1", "7", "kero"];
    assert_eq!(calls.emitted, passed);
    assert_eq!(calls.with_probe, passed);
    assert_eq!(count_level(&logs, "WARN"), 0, "{logs:?}");
    assert_eq!(count_level(&logs, "DEBUG"), 2, "{logs:?}");
}

#[test]
fn the_gate_logs_a_dropped_cue_without_its_words() {
    let mut gate = ScopeGate::new(Recorder(Arc::default()));
    let text = TalkCue {
        command: dola::cue::CueCommand::Text("目印の文".into()),
        ..cue(OVER)
    };
    let logs = capture_logs(|| gate.emit(text));
    assert_eq!(count_level(&logs, "DEBUG"), 1, "{logs:?}");
    assert!(!logs.concat().contains("目印の文"), "{logs:?}");
}

#[test]
fn the_gate_passes_the_other_entry_points_through_and_previews_what_it_delivers() {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let mut gate = ScopeGate::new(Recorder(Arc::clone(&calls))).clone_box();
    talk(gate.as_mut(), "emo2");
    gate.preview(&[cue("0"), cue(OVER)]);
    gate.choice_wait_began();
    gate.choice_wait_kept();
    gate.choice_wait_dropped();
    gate.origin_set(OriginNotice::first(dola::TimePoint::ZERO));
    let calls = calls.lock().unwrap();
    assert_eq!(calls.talks, vec!["emo2"]);
    assert_eq!(calls.previewed, vec!["0"]);
    assert_eq!(calls.choice_waits, 1);
    assert_eq!(calls.choice_kept, 1);
    assert_eq!(calls.choice_dropped, 1);
    assert_eq!(calls.origins, 1);
}

#[test]
fn the_gate_previews_exactly_the_cues_it_delivers() {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let mut gate = ScopeGate::new(Recorder(Arc::clone(&calls))).clone_box();
    let script: Vec<TalkCue> = ["0", OVER, "1", OVER, "2"].map(cue).into();
    gate.preview(&script);
    for c in script {
        gate.emit(c);
    }
    let calls = calls.lock().unwrap();
    assert_eq!(calls.previewed, calls.emitted);
    assert_eq!(calls.emitted, vec!["0", "1", "2"]);
}
