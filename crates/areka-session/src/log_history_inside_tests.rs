//! `log_history` の層の中の印と、購読者を包む転送の包みの単体テスト。

use super::*;
use std::sync::mpsc;

#[test]
fn mark_is_false_by_default_true_while_held_false_after_drop() {
    assert!(!inside_layers());
    let mark = InsideMark::enter();
    assert!(inside_layers());
    drop(mark);
    assert!(!inside_layers());
}

#[test]
fn dropping_inner_mark_keeps_outer_mark() {
    let outer = InsideMark::enter();
    let inner = InsideMark::enter();
    drop(inner);
    assert!(inside_layers());
    drop(outer);
    assert!(!inside_layers());
}

#[test]
fn mark_is_released_when_unwinding() {
    let result = std::panic::catch_unwind(|| {
        let _mark = InsideMark::enter();
        assert!(inside_layers());
        panic!("unwind with mark held");
    });
    assert!(result.is_err());
    assert!(!inside_layers());
}

#[test]
fn mark_does_not_leak_to_other_threads() {
    let (held_tx, held_rx) = mpsc::channel();
    let (seen_tx, seen_rx) = mpsc::channel();
    let other = std::thread::spawn(move || {
        held_rx.recv().unwrap();
        seen_tx.send(inside_layers()).unwrap();
    });
    let mark = InsideMark::enter();
    held_tx.send(()).unwrap();
    assert!(!seen_rx.recv().unwrap());
    assert!(inside_layers());
    drop(mark);
    other.join().unwrap();
}

#[test]
fn wrapper_exposes_inner_and_itself_and_forwards_max_level_hint() {
    let inner = tracing_subscriber::registry().with(LevelFilter::WARN);
    let expected = inner.max_level_hint();
    assert_eq!(expected, Some(LevelFilter::WARN));
    let wrapped = Marked(inner);
    assert_eq!(wrapped.max_level_hint(), expected);

    fn probe<S: Subscriber + 'static>(m: &Marked<S>) -> (bool, bool) {
        let dynamic: &dyn Subscriber = m;
        (
            dynamic.downcast_ref::<Marked<S>>().is_some(),
            dynamic.downcast_ref::<S>().is_some(),
        )
    }
    assert_eq!(probe(&wrapped), (true, true));
}
