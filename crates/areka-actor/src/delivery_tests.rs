use std::cell::Cell;

use crate::{delivered, install_delivery_hook, reply_channel};

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    CALLS.with(|c| c.set(c.get() + 1));
}

fn calls_during(f: impl FnOnce()) -> usize {
    let _ = install_delivery_hook(count);
    let before = CALLS.with(Cell::get);
    f();
    CALLS.with(Cell::get) - before
}

#[test]
fn delivered_calls_the_installed_hook() {
    assert_eq!(calls_during(delivered), 1);
}

#[test]
fn a_sent_reply_calls_the_hook_once() {
    let (tx, rx) = reply_channel::<u32>();
    assert_eq!(calls_during(|| tx.send(1).unwrap()), 1);
    assert_eq!(rx.try_recv().unwrap(), Some(1));
}

#[test]
fn a_dropped_reply_sender_calls_the_hook() {
    let (tx, _rx) = reply_channel::<u32>();
    assert_eq!(calls_during(|| drop(tx)), 1);
}

#[test]
fn a_second_install_is_refused() {
    let _ = install_delivery_hook(count);
    assert!(install_delivery_hook(count).is_err());
}
