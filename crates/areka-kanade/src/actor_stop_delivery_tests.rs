//! 通知を届けたら配送の知らせを 1 度出す（受け手の刻みを起こすのは統合側）。

use std::cell::Cell;
use std::sync::mpsc;

use super::{notify_stop, send_notice};
use crate::change::{CancelReason, KanadeNotice};
use crate::msg::KanadeStopCause;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    CALLS.with(|c| c.set(c.get() + 1));
}

fn deliveries_during(f: impl FnOnce()) -> usize {
    let _ = areka_actor::install_delivery_hook(count);
    let before = CALLS.with(Cell::get);
    f();
    CALLS.with(Cell::get) - before
}

#[test]
fn a_delivered_stop_notice_reports_the_delivery() {
    let (tx, _rx) = mpsc::channel::<KanadeNotice>();
    let n = deliveries_during(|| notify_stop(Some(&tx), Some(KanadeStopCause::Quit), None, None));
    assert_eq!(n, 1);
}

#[test]
fn a_delivered_notice_reports_the_delivery() {
    let (tx, _rx) = mpsc::channel::<KanadeNotice>();
    let notice = KanadeNotice::ChangeCancelled {
        reason: CancelReason::UserBreak,
    };
    assert_eq!(deliveries_during(|| send_notice(Some(&tx), notice)), 1);
}

#[test]
fn an_undelivered_notice_reports_nothing() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    drop(rx);
    let notice = KanadeNotice::ChangeCancelled {
        reason: CancelReason::UserBreak,
    };
    assert_eq!(deliveries_during(|| send_notice(Some(&tx), notice)), 0);
}
