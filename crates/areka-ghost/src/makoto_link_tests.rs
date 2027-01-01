//! DLL 1 本の状態（先に書いた側が決める）・終わらせる手の置き場・偽の相手のテスト。

use std::sync::mpsc::channel;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use super::LinkState::*;
use super::{AlreadyAbandoned, KillPeer, LinkBoard, LinkCell, LinkState};
use crate::makoto_peer::{ExchangeFailure, LoadStage};
use crate::makoto_test_support::{FakeCall, FakeDll};
use crate::test_support::run_bounded;

const LIMIT: Duration = Duration::from_secs(40);

fn cell() -> LinkCell {
    Arc::new(LinkBoard::default()).add()
}

fn no_op_kill() -> KillPeer {
    Arc::new(|| Ok(()))
}

fn echo() -> FakeDll {
    FakeDll::new(|request| Ok(request.to_vec()))
}

#[test]
fn a_kill_handle_is_refused_after_the_link_was_cut() {
    let cell = cell();
    let cut = cell.write(Abandoned).expect("nobody wrote before");
    assert_eq!(cut.from, Loading);
    assert!(cut.kill.is_none());

    assert_eq!(
        cell.kill_slot().install(no_op_kill()),
        Err(AlreadyAbandoned)
    );
    let gone = cell.write(Gone).expect("a cut link still ends");
    assert!(gone.kill.is_none(), "a refused handle must not be kept");
}

#[test]
fn the_one_who_cuts_receives_the_installed_kill_handle() {
    let cell = cell();
    let kill = no_op_kill();
    cell.kill_slot()
        .install(Arc::clone(&kill))
        .expect("still loading");
    let cut = cell.write(Abandoned).expect("nobody wrote before");
    assert!(Arc::ptr_eq(&cut.kill.expect("installed"), &kill));
}

#[test]
fn the_kill_handle_is_let_go_when_the_link_is_gone() {
    let cell = cell();
    let kill = no_op_kill();
    cell.kill_slot()
        .install(Arc::clone(&kill))
        .expect("still loading");
    drop(cell.write(Gone).expect("a panicked thread also ends"));
    assert_eq!(Arc::strong_count(&kill), 1);
}

#[test]
fn only_the_first_of_two_writers_wins() {
    for (first, second) in [(Disabled, Abandoned), (Abandoned, Disabled)] {
        let cell = cell();
        assert!(cell.write(first).is_ok());
        assert_eq!(cell.write(second).err(), Some(first));
        assert_eq!(cell.state(), first);
    }
}

#[test]
fn only_one_of_two_racing_threads_wins() {
    let cell = cell();
    let start = Arc::new(Barrier::new(2));
    let writers = [Disabled, Abandoned].map(|to| {
        let (cell, start) = (cell.clone(), Arc::clone(&start));
        thread::spawn(move || {
            start.wait();
            cell.write(to).is_ok().then_some(to)
        })
    });
    let winners: Vec<LinkState> = writers
        .into_iter()
        .filter_map(|writer| writer.join().expect("writer"))
        .collect();
    assert_eq!(winners, [cell.state()]);
}

#[test]
fn each_state_moves_only_to_the_states_that_may_follow() {
    let path_to = |state| -> &[LinkState] {
        match state {
            Loading => &[],
            Ready => &[Ready],
            Calling => &[Ready, Calling],
            Unloading => &[Ready, Unloading],
            Disabled => &[Disabled],
            Abandoned => &[Abandoned],
            Gone => &[Gone],
        }
    };
    let next_of = |state| -> &[LinkState] {
        match state {
            Loading => &[Ready, Disabled, Abandoned, Gone],
            Ready => &[Calling, Unloading, Disabled, Abandoned, Gone],
            Calling => &[Ready, Disabled, Abandoned, Gone],
            Unloading => &[Abandoned, Gone],
            Disabled | Abandoned => &[Gone],
            Gone => &[],
        }
    };
    let all = [
        Loading, Ready, Calling, Unloading, Disabled, Abandoned, Gone,
    ];
    for from in all {
        for to in all {
            let cell = cell();
            for step in path_to(from) {
                assert!(cell.write(*step).is_ok(), "on the way to {from:?}");
            }
            let allowed = next_of(from).contains(&to);
            assert_eq!(cell.write(to).is_ok(), allowed, "{from:?} -> {to:?}");
            assert_eq!(cell.state(), if allowed { to } else { from });
        }
    }
}

#[test]
fn links_on_one_board_keep_their_own_state() {
    let board = Arc::new(LinkBoard::default());
    let (a, b) = (board.add(), board.add());
    assert!(a.write(Disabled).is_ok());
    assert_eq!((a.state(), b.state()), (Disabled, Loading));
}

#[test]
fn a_gone_link_is_forgotten_and_its_old_cells_still_answer() {
    let board = Arc::new(LinkBoard::default());
    let (gone, kept) = (board.add(), board.add());
    let old = gone.clone();
    assert!(gone.write(Gone).is_ok());
    assert_eq!(board.lock().records.len(), 1);

    assert_eq!(old.state(), Gone);
    assert_eq!(old.write(Ready).err(), Some(Gone));
    assert_eq!(old.write(Gone).err(), Some(Gone));
    assert_eq!(old.kill_slot().install(no_op_kill()), Err(AlreadyAbandoned));
    assert_eq!((kept.state(), board.add().state()), (Loading, Loading));
    assert_eq!(old.state(), Gone, "a new link must not reuse the place");
}

#[test]
fn a_lock_poisoned_by_a_panicking_holder_stays_usable() {
    let cell = cell();
    let board = Arc::clone(&cell.board);
    let holder = thread::spawn(move || {
        let _held = board.links.lock().expect("first holder");
        panic!("holder dies with the lock");
    });
    assert!(holder.join().is_err());
    assert!(cell.board.links.is_poisoned());

    assert_eq!(cell.state(), Loading);
    assert!(cell.kill_slot().install(no_op_kill()).is_ok());
    assert!(cell.write(Ready).is_ok());
    assert_eq!(cell.state(), Ready);
}

#[test]
fn every_state_write_wakes_a_waiter() {
    let cell = cell();
    for to in [Ready, Calling, Ready, Unloading, Abandoned, Gone] {
        let (holding_tx, holding_rx) = channel();
        let (woken_tx, woken_rx) = channel();
        let waiting = cell.clone();
        thread::spawn(move || {
            let links = waiting.board.links.lock().expect("lock");
            holding_tx.send(()).expect("test is alive");
            let links = waiting
                .board
                .changed
                .wait_while(links, |links| links.state(waiting.id) != to)
                .expect("wait");
            drop(links);
            let _ = woken_tx.send(());
        });
        // 待つ側が鍵を持ってから書くので、書けた時には必ず待ちに入っている。
        holding_rx.recv_timeout(LIMIT).expect("waiter started");
        assert!(cell.write(to).is_ok());
        woken_rx
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("writing {to:?} did not wake the waiter"));
    }
}

#[test]
fn the_fake_hangs_until_released() {
    let dll = echo();
    let mut peer = (dll.connector())(&cell().kill_slot()).expect("loads");
    dll.hang_at(FakeCall::Exchange);
    let releaser = dll.clone();
    let helper = thread::spawn(move || {
        releaser.wait_hanging();
        releaser.release();
    });
    assert_eq!(peer.exchange(b"a"), Ok(b"a".to_vec()));
    helper.join().expect("it really hung");

    assert_eq!(peer.exchange(b"b"), Ok(b"b".to_vec()));
    peer.on_idle();
    assert!(!peer.exited());
    assert_eq!(peer.unload(), Ok(()));
    let counts = [
        FakeCall::Spawn,
        FakeCall::Load,
        FakeCall::Exchange,
        FakeCall::Idle,
        FakeCall::Unload,
        FakeCall::Kill,
    ]
    .map(|call| dll.count(call));
    assert_eq!(counts, [1, 1, 2, 1, 1, 0]);
}

#[test]
fn waiting_for_a_hang_never_returns_on_the_one_released_before() {
    for round in 0..300 {
        let dll = echo();
        dll.hang_at(FakeCall::Load);
        let (connect, slot) = (dll.connector(), cell().kill_slot());
        let (job_tx, job_rx) = channel();
        let link = thread::spawn(move || {
            let mut peer = connect(&slot).expect("loads");
            for () in job_rx {
                peer.exchange(b"a").expect("replies");
            }
        });
        dll.wait_hanging();
        for exchanges in 1..=2 {
            dll.release();
            dll.hang_at(FakeCall::Exchange);
            job_tx.send(()).expect("the link thread is alive");
            dll.wait_hanging();
            assert_eq!(dll.count(FakeCall::Exchange), exchanges, "round {round}");
        }
        dll.release();
        drop(job_tx);
        link.join().expect("link thread");
    }
}

#[test]
fn the_installed_handle_ends_a_hanging_fake() {
    let dll = echo();
    let cell = cell();
    let mut peer = (dll.connector())(&cell.kill_slot()).expect("loads");
    assert!(cell.write(Ready).is_ok() && cell.write(Calling).is_ok());
    dll.hang_at(FakeCall::Exchange);
    let (cutter, hung) = (cell.clone(), dll.clone());
    let helper = thread::spawn(move || {
        hung.wait_hanging();
        let cut = cutter.write(Abandoned).expect("nobody else writes");
        assert_eq!(cut.from, Calling);
        (cut.kill.expect("installed"))()
    });
    assert_eq!(peer.exchange(b"a"), Err(ExchangeFailure::Exited));
    assert_eq!(helper.join().expect("cutter"), Ok(()));
    assert!(peer.exited());
    assert!(peer.unload().is_err());
    assert_eq!(dll.count(FakeCall::Kill), 1);
}

#[test]
fn a_fake_cut_before_it_was_spawned_is_ended_at_once() {
    let dll = echo();
    dll.hang_at(FakeCall::Spawn);
    let cell = cell();
    let (connect, slot) = (dll.connector(), cell.kill_slot());
    let loading = thread::spawn(move || connect(&slot).err().map(|failure| failure.stage));
    dll.wait_hanging();
    assert!(cell.write(Abandoned).expect("loading").kill.is_none());
    dll.release();
    let stage = run_bounded("load", LIMIT, move || loading.join().expect("loader"));
    assert_eq!(stage, Some(LoadStage::Handshake));
    assert_eq!(dll.count(FakeCall::Kill), 1);
}
