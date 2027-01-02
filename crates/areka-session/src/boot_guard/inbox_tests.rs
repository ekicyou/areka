use std::sync::Barrier;
use std::thread;

use super::*;

/// 合図が届けば待ち切らない長さ。
const LONG: Duration = Duration::from_secs(30);
/// 相手のスレッドが待ちに入るまでの目安。短すぎても赤にはならない。
const SETTLE: Duration = Duration::from_millis(20);

fn id(n: u32) -> RequestId {
    RequestId::new(n, Duration::ZERO)
}

fn ask(n: u32) -> BootAsk {
    BootAsk {
        id: id(n),
        ghost: None,
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

fn ids(asks: Vec<BootAsk>) -> Vec<RequestId> {
    asks.into_iter().map(|ask| ask.id).collect()
}

/// UI が 1 度取り出しに来た後の箱。
fn started() -> Inbox {
    let inbox = Inbox::default();
    assert!(inbox.take_all().is_empty());
    inbox
}

#[test]
fn asks_come_out_in_arrival_order_and_only_once() {
    let inbox = Inbox::default();
    for n in [3, 1, 2] {
        assert_eq!(inbox.offer(ask(n)), Offer::Queued);
    }
    assert_eq!(ids(inbox.take_all()), [id(3), id(1), id(2)]);
    assert!(inbox.take_all().is_empty());
}

#[test]
fn same_id_enters_the_queue_once() {
    let inbox = Inbox::default();
    assert_eq!(inbox.offer(ask(1)), Offer::Queued);
    assert_eq!(inbox.offer(ask(1)), Offer::AlreadyQueued);
    assert_eq!(ids(inbox.take_all()), [id(1)]);

    assert_eq!(inbox.offer(ask(1)), Offer::AlreadyQueued);
    assert_eq!(inbox.wait_picked(id(1), Duration::ZERO), Pickup::Picked);
    assert!(inbox.take_all().is_empty());
}

#[test]
fn closed_inbox_takes_no_new_ask() {
    let inbox = started();
    assert!(!inbox.is_closing());
    assert!(inbox.set_closing(true).is_empty());
    assert!(inbox.is_closing());
    assert_eq!(inbox.offer(ask(1)), Offer::Closing);
    assert!(inbox.take_all().is_empty());

    assert!(inbox.set_closing(false).is_empty());
    assert!(!inbox.is_closing());
    assert_eq!(inbox.offer(ask(1)), Offer::Queued);
}

#[test]
fn reopening_an_open_inbox_keeps_the_queue() {
    let inbox = Inbox::default();
    inbox.offer(ask(1));
    assert!(inbox.set_closing(false).is_empty());
    assert_eq!(ids(inbox.take_all()), [id(1)]);
}

#[test]
fn closing_hands_back_what_was_not_taken_and_forgets_it() {
    let closers: [fn(&Inbox) -> Vec<BootAsk>; 2] = [|i| i.set_closing(true), |i| i.shut()];
    for close in closers {
        // 1 度も取り出していない間に閉じても、外した頼みを受け取ったと答えない。
        for inbox in [Inbox::default(), started()] {
            inbox.offer(ask(1));
            inbox.offer(ask(2));
            assert_eq!(ids(close(&inbox)), [id(1), id(2)]);
            assert!(close(&inbox).is_empty());
            assert!(inbox.take_all().is_empty());
            assert_eq!(inbox.wait_picked(id(1), LONG), Pickup::Closing);
            assert_eq!(inbox.offer(ask(1)), Offer::Closing);
        }
    }
}

#[test]
fn taken_ask_stays_accepted_after_closing_until_forgotten() {
    let inbox = Inbox::default();
    inbox.offer(ask(1));
    inbox.take_all();
    assert!(inbox.set_closing(true).is_empty());
    assert_eq!(inbox.offer(ask(1)), Offer::AlreadyQueued);
    assert_eq!(inbox.wait_picked(id(1), Duration::ZERO), Pickup::Picked);

    inbox.forget(id(1));
    assert_eq!(inbox.wait_picked(id(1), Duration::ZERO), Pickup::Closing);
    assert_eq!(inbox.offer(ask(1)), Offer::Closing);
}

#[test]
fn shut_inbox_never_opens_again() {
    let inbox = Inbox::default();
    assert!(inbox.shut().is_empty());
    assert!(inbox.set_closing(false).is_empty());
    assert!(inbox.is_closing());
    assert!(inbox.set_closing(true).is_empty());
    assert!(inbox.set_closing(false).is_empty());
    assert!(inbox.is_closing());
    assert_eq!(inbox.offer(ask(1)), Offer::Closing);
}

#[test]
fn only_the_newest_ids_are_remembered() {
    let inbox = Inbox::default();
    for n in 0..=REMEMBERED as u32 {
        inbox.offer(ask(n));
    }
    inbox.take_all();
    assert_eq!(inbox.offer(ask(1)), Offer::AlreadyQueued);
    assert_eq!(inbox.offer(ask(0)), Offer::Queued);
}

#[test]
fn resend_of_a_queued_ask_older_than_the_remembered_ids_is_still_one_ask() {
    let inbox = Inbox::default();
    let count = REMEMBERED as u32 + 1;
    for n in 0..count {
        inbox.offer(ask(n));
    }
    assert_eq!(inbox.offer(ask(0)), Offer::AlreadyQueued);
    assert_eq!(inbox.wait_picked(id(0), Duration::ZERO), Pickup::Picked);
    assert_eq!(inbox.take_all().len(), count as usize);
    assert_eq!(inbox.wait_picked(id(0), Duration::ZERO), Pickup::Picked);
}

#[test]
fn before_the_ui_starts_the_door_does_not_wait() {
    let inbox = Inbox::default();
    inbox.offer(ask(1));
    let begun = Instant::now();
    assert_eq!(inbox.wait_picked(id(1), LONG), Pickup::Picked);
    assert!(begun.elapsed() < LONG / 2);
    assert_eq!(ids(inbox.take_all()), [id(1)]);
}

#[test]
fn ask_the_ui_leaves_is_removed_and_its_resend_is_a_new_ask() {
    let inbox = started();
    inbox.offer(ask(1));
    inbox.offer(ask(2));
    assert_eq!(inbox.wait_picked(id(1), Duration::ZERO), Pickup::NotPicked);
    assert_eq!(ids(inbox.take_all()), [id(2)]);

    assert_eq!(inbox.offer(ask(1)), Offer::Queued);
    assert_eq!(inbox.offer(ask(1)), Offer::AlreadyQueued);
    assert_eq!(inbox.wait_picked(id(1), Duration::ZERO), Pickup::NotPicked);
    assert!(inbox.take_all().is_empty());
}

/// 列の頼み 1 を待つスレッドを起こし、`act` の後の答えを返す。答えが上限まで遅れたら落ちる。
fn answer_while_waiting(act: impl FnOnce(&Inbox)) -> Pickup {
    let inbox = started();
    inbox.offer(ask(1));
    thread::scope(|scope| {
        let begun = Instant::now();
        let waiter = scope.spawn(|| inbox.wait_picked(id(1), LONG));
        thread::sleep(SETTLE);
        inbox.left.notify_all();
        thread::sleep(SETTLE);
        assert!(!waiter.is_finished(), "列に残っているのに答えた");
        act(&inbox);
        let answer = waiter.join().unwrap();
        assert!(begun.elapsed() < LONG, "合図で起きなかった");
        answer
    })
}

#[test]
fn waiting_door_wakes_when_taken_or_closed() {
    let taken = answer_while_waiting(|i| assert_eq!(i.take_all().len(), 1));
    assert_eq!(taken, Pickup::Picked);
    let closed = answer_while_waiting(|i| assert_eq!(i.set_closing(true).len(), 1));
    assert_eq!(closed, Pickup::Closing);
    let shut = answer_while_waiting(|i| assert_eq!(i.shut().len(), 1));
    assert_eq!(shut, Pickup::Closing);
}

#[test]
fn false_wakeups_do_not_stretch_the_limit() {
    let inbox = started();
    inbox.offer(ask(1));
    thread::scope(|scope| {
        let waiter = scope.spawn(|| inbox.wait_picked(id(1), Duration::from_millis(50)));
        let begun = Instant::now();
        while !waiter.is_finished() && begun.elapsed() < Duration::from_secs(10) {
            inbox.left.notify_all();
            thread::sleep(Duration::from_millis(1));
        }
        // 待ちが延びていれば、ここで取り出して `Picked` で終わらせる。
        inbox.take_all();
        assert_eq!(waiter.join().unwrap(), Pickup::NotPicked);
    });
}

#[test]
fn racing_offers_and_closing_lose_no_ask() {
    for _ in 0..300 {
        let inbox = Inbox::default();
        let barrier = Barrier::new(2);
        let (queued, handed_out) = thread::scope(|scope| {
            let door = scope.spawn(|| {
                barrier.wait();
                (0..100)
                    .filter(|n| inbox.offer(ask(*n)) == Offer::Queued)
                    .count()
            });
            barrier.wait();
            let mut handed_out = 0;
            for _ in 0..10 {
                handed_out += inbox.take_all().len();
                handed_out += inbox.set_closing(true).len();
                thread::yield_now();
                assert!(inbox.take_all().is_empty(), "閉じた後に列へ入った");
                assert!(inbox.set_closing(false).is_empty());
            }
            handed_out += inbox.shut().len();
            (door.join().unwrap(), handed_out)
        });
        assert!(inbox.take_all().is_empty(), "閉じ切った後に列へ入った");
        assert_eq!(queued, handed_out);
    }
}

#[test]
fn racing_time_limit_answers_match_where_the_ask_went() {
    let inbox = started();
    let (picked, closed, taken, dropped) = thread::scope(|scope| {
        let door = scope.spawn(|| {
            let (mut picked, mut closed) = (Vec::new(), Vec::new());
            for n in 0..20_000 {
                if inbox.offer(ask(n)) != Offer::Queued {
                    continue;
                }
                match inbox.wait_picked(id(n), Duration::from_micros(u64::from(n % 3))) {
                    Pickup::Picked => picked.push(id(n)),
                    Pickup::Closing => closed.push(id(n)),
                    Pickup::NotPicked => {}
                }
            }
            (picked, closed)
        });
        let (mut taken, mut dropped) = (Vec::new(), Vec::new());
        while !door.is_finished() {
            taken.extend(ids(inbox.take_all()));
            dropped.extend(ids(inbox.set_closing(true)));
            assert!(inbox.set_closing(false).is_empty());
        }
        let (picked, closed) = door.join().unwrap();
        (picked, closed, taken, dropped)
    });
    assert!(inbox.take_all().is_empty());
    assert_eq!(picked, taken);
    assert_eq!(closed, dropped);
}

#[test]
fn inbox_keeps_working_after_a_thread_dies_with_the_lock() {
    let inbox = started();
    inbox.offer(ask(1));
    thread::scope(|scope| {
        let dead = scope.spawn(|| {
            let _state = inbox.state.lock().unwrap();
            panic!("錠を持ったまま倒れる");
        });
        assert!(dead.join().is_err());
    });
    assert_eq!(inbox.offer(ask(2)), Offer::Queued);
    assert_eq!(
        inbox.wait_picked(id(2), Duration::from_millis(1)),
        Pickup::NotPicked
    );
    assert_eq!(ids(inbox.take_all()), [id(1)]);
    assert!(inbox.shut().is_empty());
    assert!(inbox.is_closing());
}
