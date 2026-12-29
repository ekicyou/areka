//! 書きの列の檻。
//!
//! 偽の書く口（結果を選べる・呼ばれた順を控える・止め栓で待たせられる）で、
//! 結果ごとの記録・順・積みが待たないこと・待ち合わせ・抜け方を固定する。

use super::*;
use crate::test_log_capture::{capture_events, label_of};
use areka_sakura::contract::SystemVarSnapshot;
use areka_sylphya::{
    PersistScope, ScopeRoots, SylphyaInit, WriteFailed, spawn_sylphya, store::MemBackend,
};
use log_capture_kit::CapturedEvent;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::Level;

const TARGET: &str = "areka_ghost::prop_write_queue";
const SECRET: &str = "secret-value-7f3a";

type Calls = Arc<Mutex<Vec<(String, String)>>>;

/// 呼ばれた順を控え、`outcome` を返す偽の口。
fn recording_port(outcome: WriteOutcome) -> (PropWritePort, Calls) {
    let calls: Calls = Arc::default();
    let seen = calls.clone();
    let port: PropWritePort = Box::new(move |name, value| {
        seen.lock()
            .unwrap()
            .push((name.to_string(), value.to_string()));
        outcome.clone()
    });
    (port, calls)
}

/// 呼ばれると `entered` へ知らせ、`gate` に 1 つ届くまで返らない偽の口。
fn gated_port(gate: Receiver<()>) -> (PropWritePort, Calls, Receiver<()>) {
    let calls: Calls = Arc::default();
    let seen = calls.clone();
    let (entered_tx, entered) = mpsc::channel();
    let port: PropWritePort = Box::new(move |name, value| {
        entered_tx.send(()).unwrap();
        gate.recv().unwrap();
        seen.lock()
            .unwrap()
            .push((name.to_string(), value.to_string()));
        WriteOutcome::Written
    });
    (port, calls, entered)
}

fn of_level(events: &[CapturedEvent], level: Level) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == TARGET && e.level == level)
        .collect()
}

fn count_event(events: &[CapturedEvent], level: Level, name: &str) -> usize {
    of_level(events, level)
        .into_iter()
        .filter(|e| label_of(e, "event").as_deref() == Some(name))
        .count()
}

fn assert_no_value_logged(events: &[CapturedEvent]) {
    for e in events {
        for (field, value) in &e.fields {
            assert!(
                !value.debug.contains(SECRET),
                "値が記録に載った: field={field} event={e:?}"
            );
        }
    }
}

/// 1 件書いて畳み、その間の記録を返す。
fn run_one(outcome: WriteOutcome) -> Vec<CapturedEvent> {
    capture_events(|| {
        let (port, calls) = recording_port(outcome);
        let (queue, handle) = spawn_prop_write_queue(port);
        queue.enqueue("my.flag", SECRET).unwrap();
        queue.settle().unwrap();
        drop(queue);
        handle.join().unwrap();
        assert_eq!(calls.lock().unwrap().len(), 1);
    })
}

#[test]
fn written_logs_one_debug() {
    let events = run_one(WriteOutcome::Written);
    assert_eq!(
        count_event(&events, Level::DEBUG, "property_set_written"),
        1
    );
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn refused_logs_only_debug_no_warn() {
    let events = run_one(WriteOutcome::Refused);
    assert_eq!(
        count_event(&events, Level::DEBUG, "property_set_refused"),
        1
    );
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::INFO).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn rejected_logs_only_debug_with_the_reason() {
    let events = run_one(WriteOutcome::Rejected("the region name is empty"));
    assert_eq!(
        count_event(&events, Level::DEBUG, "property_set_refused"),
        1
    );
    let debug = of_level(&events, Level::DEBUG)[0];
    assert_eq!(label_of(debug, "name").as_deref(), Some("my.flag"));
    assert_eq!(
        label_of(debug, "reason").as_deref(),
        Some("the region name is empty")
    );
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::INFO).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn withheld_logs_one_info() {
    let events = run_one(WriteOutcome::Withheld);
    assert_eq!(
        count_event(&events, Level::INFO, "property_set_withheld"),
        1
    );
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn failed_logs_one_error_with_reason() {
    let events = run_one(WriteOutcome::Failed(WriteFailed::Stopped));
    assert_eq!(count_event(&events, Level::ERROR, "property_set_failed"), 1);
    let error = of_level(&events, Level::ERROR)[0];
    assert_eq!(label_of(error, "name").as_deref(), Some("my.flag"));
    assert!(label_of(error, "reason").is_some());
    assert!(of_level(&events, Level::WARN).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn writes_in_enqueued_order() {
    let (port, calls) = recording_port(WriteOutcome::Written);
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    queue.enqueue("b", "2").unwrap();
    queue.enqueue("c", "3").unwrap();
    queue.settle().unwrap();
    assert_eq!(
        *calls.lock().unwrap(),
        vec![
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
            ("c".to_string(), "3".to_string()),
        ]
    );
    drop(queue);
    handle.join().unwrap();
}

#[test]
fn enqueue_does_not_wait_for_slow_port() {
    let (gate_tx, gate) = mpsc::channel();
    let (port, calls, entered) = gated_port(gate);
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    entered.recv().unwrap();
    queue.enqueue("b", "2").unwrap();
    queue.enqueue("c", "3").unwrap();
    assert!(calls.lock().unwrap().is_empty());
    for _ in 0..3 {
        gate_tx.send(()).unwrap();
    }
    queue.settle().unwrap();
    assert_eq!(calls.lock().unwrap().len(), 3);
    drop(queue);
    handle.join().unwrap();
}

#[test]
fn settle_waits_for_earlier_writes() {
    let (gate_tx, gate) = mpsc::channel();
    let (port, calls, entered) = gated_port(gate);
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    entered.recv().unwrap();

    let (done_tx, done) = mpsc::channel();
    let settler = queue.clone();
    let waiter = std::thread::spawn(move || {
        let result = settler.settle();
        done_tx.send(result).unwrap();
    });
    assert!(
        done.recv_timeout(Duration::from_millis(100)).is_err(),
        "前の書きが済む前に待ち合わせが返った"
    );

    gate_tx.send(()).unwrap();
    assert_eq!(done.recv().unwrap(), Ok(()));
    assert_eq!(calls.lock().unwrap().len(), 1);
    waiter.join().unwrap();
    drop(queue);
    handle.join().unwrap();
}

#[test]
fn exits_after_draining_when_all_senders_drop() {
    let (gate_tx, gate) = mpsc::channel();
    let (port, calls, entered) = gated_port(gate);
    let (queue, handle) = spawn_prop_write_queue(port);
    let other = queue.clone();
    queue.enqueue("a", "1").unwrap();
    other.enqueue("b", "2").unwrap();
    entered.recv().unwrap();
    drop(queue);
    drop(other);
    gate_tx.send(()).unwrap();
    gate_tx.send(()).unwrap();
    handle.join().unwrap();
    assert_eq!(calls.lock().unwrap().len(), 2);
}

#[test]
fn stopped_queue_returns_gone() {
    let port: PropWritePort = Box::new(|_, _| panic!("書く口の中の panic"));
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    assert_eq!(queue.settle(), Err(PropWriteQueueGone));
    assert!(handle.join().is_err());
    assert_eq!(queue.enqueue("b", "2"), Err(PropWriteQueueGone));
    assert_eq!(queue.settle(), Err(PropWriteQueueGone));
}

#[test]
fn ghost_layer_port_writes_ghost_layer_by_name() {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let asker = AskerId::new("ghost/a");
    let port = ghost_layer_port(parts.reader.clone(), asker.clone());
    assert_eq!(port("my.flag", "v"), WriteOutcome::Written);
    assert_eq!(
        parts
            .reader
            .kvs(asker)
            .get_in(PersistScope::Ghost, "my.flag"),
        Some("v".to_string())
    );
}

#[test]
fn settled_source_calls_the_source_after_earlier_writes() {
    let (gate_tx, gate) = mpsc::channel();
    let (port, calls, entered) = gated_port(gate);
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    entered.recv().unwrap();

    let seen = calls.clone();
    let (observed_tx, observed) = mpsc::channel();
    let source = settled_source(
        queue.clone(),
        Box::new(move |_script: &str| {
            observed_tx.send(seen.lock().unwrap().len()).unwrap();
            SystemVarSnapshot::default()
        }),
    );
    let caller = std::thread::spawn(move || {
        source("");
    });
    assert!(
        observed.recv_timeout(Duration::from_millis(100)).is_err(),
        "前の書きが済む前に源が呼ばれた"
    );

    gate_tx.send(()).unwrap();
    assert_eq!(observed.recv().unwrap(), 1);
    caller.join().unwrap();
    drop(queue);
    handle.join().unwrap();
}

#[test]
fn settled_source_still_reads_when_the_queue_is_gone() {
    let port: PropWritePort = Box::new(|_, _| panic!("書く口の中の panic"));
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    assert!(handle.join().is_err());

    let (called_tx, called) = mpsc::channel();
    let source = settled_source(
        queue,
        Box::new(move |_script: &str| {
            called_tx.send(()).unwrap();
            SystemVarSnapshot::default()
        }),
    );
    let events = capture_events(|| {
        source("");
    });
    assert!(called.try_recv().is_ok(), "列が止まっていても源は呼ばれる");
    assert_eq!(
        count_event(&events, Level::ERROR, "property_write_settle_failed"),
        1
    );
}
