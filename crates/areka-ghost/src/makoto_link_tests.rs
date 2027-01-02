//! DLL 1 本の状態（先に書いた側が決める）・終わらせる手の置き場・接続のスレッド・偽の相手のテスト。

use std::sync::mpsc::{TryRecvError, channel};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

use areka_shiori_client::{Charset, CharsetNegotiator};
use log_capture_kit::CapturedEvent;
use tracing::Level;

use super::LinkState::*;
use super::{
    AlreadyAbandoned, KillPeer, Link, LinkBoard, LinkCell, LinkJob, LinkLabel, LinkState,
    spawn_link,
};
use crate::makoto_peer::{ExchangeFailure, LoadStage, MakotoConnector};
use crate::makoto_test_support::{FakeCall, FakeDll};
use crate::makoto_wiring::{LinkPlan, MakotoSide};
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::run_bounded;

const LIMIT: Duration = Duration::from_secs(40);

fn label() -> Arc<LinkLabel> {
    Arc::new(LinkLabel {
        ghost: "emo".to_owned(),
        side: MakotoSide::Shell,
        dll: "tail.dll".to_owned(),
    })
}

fn cell() -> LinkCell {
    Arc::new(LinkBoard::default()).add(label())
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
    let (a, b) = (board.add(label()), board.add(label()));
    assert!(a.write(Disabled).is_ok());
    assert_eq!((a.state(), b.state()), (Disabled, Loading));
}

#[test]
fn a_gone_link_is_forgotten_and_its_old_cells_still_answer() {
    let board = Arc::new(LinkBoard::default());
    let (gone, kept) = (board.add(label()), board.add(label()));
    let old = gone.clone();
    assert!(gone.write(Gone).is_ok());
    assert_eq!(board.lock().records.len(), 1);

    assert_eq!(old.state(), Gone);
    assert_eq!(old.write(Ready).err(), Some(Gone));
    assert_eq!(old.write(Gone).err(), Some(Gone));
    assert_eq!(old.kill_slot().install(no_op_kill()), Err(AlreadyAbandoned));
    assert_eq!(
        (kept.state(), board.add(label()).state()),
        (Loading, Loading)
    );
    assert_eq!(old.state(), Gone, "a new link must not reuse the place");
}

fn poison(cell: &LinkCell) {
    let board = Arc::clone(&cell.board);
    let holder = thread::spawn(move || {
        let _held = board.links.lock().expect("first holder");
        panic!("holder dies with the lock");
    });
    assert!(holder.join().is_err());
    assert!(cell.board.links.is_poisoned());
}

#[test]
fn a_lock_poisoned_by_a_panicking_holder_stays_usable() {
    let cell = cell();
    poison(&cell);

    assert_eq!(cell.state(), Loading);
    assert!(cell.kill_slot().install(no_op_kill()).is_ok());
    assert!(cell.write(Ready).is_ok());
    assert_eq!(cell.state(), Ready);
}

#[test]
fn waiting_on_a_poisoned_lock_ends_only_at_the_deadline_or_when_gone() {
    let cell = cell();
    poison(&cell);
    let other = cell.board.add(label());
    let ending = cell.clone();
    let (stop, stopped) = channel::<()>();
    let waker = thread::spawn(move || {
        while stopped.try_recv() == Err(TryRecvError::Empty) {
            let _ = other.write(Ready).or_else(|_| other.write(Calling));
            thread::yield_now();
        }
        assert!(ending.write(Gone).is_ok());
    });

    let until = Instant::now() + Duration::from_millis(50);
    cell.wait_gone(until);
    assert!(
        Instant::now() >= until,
        "another link's write ended the wait"
    );
    assert_eq!(cell.state(), Loading);

    drop(stop);
    let until = Instant::now() + LIMIT;
    cell.wait_gone(until);
    assert_eq!(cell.state(), Gone);
    assert!(Instant::now() < until, "the end did not end the wait");
    waker.join().expect("waker");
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
    dll.hang_at(FakeCall::Idle);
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

fn start(board: &Arc<LinkBoard>, dll: &FakeDll) -> Link {
    start_with_idle(board, dll, Duration::from_millis(1))
}

fn start_with_idle(board: &Arc<LinkBoard>, dll: &FakeDll, idle_interval: Duration) -> Link {
    let negotiator = CharsetNegotiator::new(Charset::SHIFT_JIS, false);
    spawn_link(board, plan(negotiator, dll.connector()), idle_interval)
}

fn plan(negotiator: CharsetNegotiator, connect: MakotoConnector) -> LinkPlan {
    LinkPlan {
        ghost: "emo".to_owned(),
        side: MakotoSide::Shell,
        order: 2,
        dll: "tail.dll".to_owned(),
        dll_path: ["home", "tail.dll"].iter().collect(),
        negotiator,
        charset_source: "charset",
        connect,
    }
}

fn wait_for(cell: &LinkCell, wanted: LinkState) {
    let (links, _) = cell
        .board
        .changed
        .wait_timeout_while(cell.board.lock(), LIMIT, |links| {
            links.state(cell.id) != wanted
        })
        .expect("wait");
    let state = links.state(cell.id);
    drop(links);
    assert_eq!(state, wanted);
}

/// 接続のスレッドの記録の（水準, 語）。どの記録もゴースト・側・DLL を持つことも確かめる。
fn records(events: &[CapturedEvent]) -> Vec<(Level, String)> {
    events
        .iter()
        .filter(|event| event.target == "ghost-makoto")
        .map(|event| {
            let names = ["ghost", "side", "dll"].map(|name| label_of(event, name));
            let wanted = ["emo", "shell", "tail.dll"].map(|name| Some(name.to_owned()));
            assert_eq!(names, wanted, "{event:?}");
            (event.level, label_of(event, "event").expect("named"))
        })
        .collect()
}

fn loaded_then(level: Level, event: &str) -> Vec<(Level, String)> {
    vec![
        (Level::INFO, "makoto_loaded".to_owned()),
        (level, event.to_owned()),
    ]
}

fn field(events: &[CapturedEvent], event: &str, name: &str) -> String {
    let found = events
        .iter()
        .find(|found| label_of(found, "event").as_deref() == Some(event));
    label_of(found.expect("recorded"), name).expect("has the field")
}

#[test]
fn a_link_unloads_when_every_sender_is_gone() {
    let dll = echo();
    let events = capture_events(|| {
        let link = start(&Arc::default(), &dll);
        let cell = link.cell.clone();
        wait_for(&cell, Ready);
        dll.hang_at(FakeCall::Drop);
        drop(link);
        dll.wait_hanging();
        assert_eq!(cell.state(), Unloading, "gone before the peer was let go");
        dll.release();
        wait_for(&cell, Gone);
    });
    assert_eq!(
        records(&events),
        loaded_then(Level::INFO, "makoto_unloaded")
    );
    let loaded =
        ["order", "charset", "charset_source"].map(|name| field(&events, "makoto_loaded", name));
    assert_eq!(loaded, ["2", "Shift_JIS", "charset"]);
    let calls = [FakeCall::Unload, FakeCall::Drop, FakeCall::Kill].map(|call| dll.count(call));
    assert_eq!(calls, [1, 1, 0]);
}

#[test]
fn a_failed_load_is_one_error_and_leaves_the_other_links_alone() {
    let (bad, good) = (echo(), echo());
    bad.fail_at(FakeCall::Load);
    let events = capture_events(|| {
        let board = Arc::default();
        let failed = start(&board, &bad);
        wait_for(&failed.cell, Gone);
        let other = start(&board, &good);
        wait_for(&other.cell, Ready);
        let cell = other.cell.clone();
        drop(other);
        wait_for(&cell, Gone);
    });
    let mut wanted = vec![(Level::ERROR, "makoto_load_failed".to_owned())];
    wanted.extend(loaded_then(Level::INFO, "makoto_unloaded"));
    assert_eq!(records(&events), wanted);
    let failure =
        ["path", "stage", "detail"].map(|name| field(&events, "makoto_load_failed", name));
    let path = std::path::Path::new("home").join("tail.dll");
    assert_eq!(
        failure,
        [
            path.display().to_string().as_str(),
            "load_refused",
            "refused to load"
        ]
    );
}

#[test]
fn an_exit_seen_while_idle_takes_the_dll_out_without_waiting_for_a_job() {
    let dll = echo();
    let events = capture_events(|| {
        let link = start(&Arc::default(), &dll);
        wait_for(&link.cell, Ready);
        dll.hang_at(FakeCall::Drop);
        dll.exit();
        dll.wait_hanging();
        assert_eq!(link.cell.state(), Disabled);
        dll.release();
        wait_for(&link.cell, Gone);
    });
    assert_eq!(
        records(&events),
        loaded_then(Level::ERROR, "makoto_dll_disabled")
    );
    assert_eq!(field(&events, "makoto_dll_disabled", "reason"), "exited");
    assert!(dll.count(FakeCall::Idle) > 0);
    assert_eq!(dll.count(FakeCall::Unload), 0);
}

#[test]
fn a_failed_unload_is_one_warning_and_the_link_still_ends() {
    let dll = echo();
    dll.fail_at(FakeCall::Unload);
    let events = capture_events(|| {
        let link = start(&Arc::default(), &dll);
        let cell = link.cell.clone();
        wait_for(&cell, Ready);
        drop(link);
        wait_for(&cell, Gone);
    });
    assert_eq!(
        records(&events),
        loaded_then(Level::WARN, "makoto_unload_failed")
    );
    assert_eq!(
        field(&events, "makoto_unload_failed", "reason"),
        "refused to unload"
    );
}

#[test]
fn a_panicking_link_lets_its_peer_go_and_then_ends() {
    let dll = echo();
    dll.panic_at(FakeCall::Load);
    wait_for(&start(&Arc::default(), &dll).cell, Gone);

    let dll = echo();
    dll.panic_at(FakeCall::Idle);
    dll.hang_at(FakeCall::Drop);
    let link = start(&Arc::default(), &dll);
    dll.wait_hanging();
    assert_eq!(link.cell.state(), Ready, "gone before the peer was let go");
    dll.release();
    wait_for(&link.cell, Gone);
}

#[test]
fn a_link_cut_at_any_stage_ends_without_a_second_warning_or_error() {
    for stage in [FakeCall::Load, FakeCall::Idle, FakeCall::Unload] {
        for killed in [true, false] {
            let dll = echo();
            dll.hang_at(stage);
            let events = capture_events(|| {
                let Link { cell, jobs, .. } = start(&Arc::default(), &dll);
                if stage == FakeCall::Unload {
                    drop(jobs);
                }
                dll.wait_hanging();
                let cut = cell.write(Abandoned).expect("nobody else writes");
                if killed {
                    (cut.kill.expect("installed"))().expect("the fake kill never fails");
                } else {
                    dll.release();
                }
                wait_for(&cell, Gone);
            });
            let mut wanted = loaded_then(Level::DEBUG, "makoto_late_result");
            if stage == FakeCall::Load {
                wanted.remove(0);
            }
            assert_eq!(records(&events), wanted, "{stage:?}, killed: {killed}");
            let late = match stage {
                FakeCall::Load => "loading",
                FakeCall::Unload => "unloading",
                _ => "idle",
            };
            assert_eq!(field(&events, "makoto_late_result", "stage"), late);
        }
    }
}

#[test]
fn a_link_cut_before_it_starts_to_unload_does_not_call_the_dll() {
    let dll = echo();
    let events = capture_events(|| {
        let link = start_with_idle(&Arc::default(), &dll, LIMIT * 2);
        let cell = link.cell.clone();
        wait_for(&cell, Ready);
        assert!(cell.write(Abandoned).is_ok());
        drop(link);
        wait_for(&cell, Gone);
    });
    assert_eq!(
        records(&events),
        loaded_then(Level::DEBUG, "makoto_late_result")
    );
    assert_eq!(dll.count(FakeCall::Unload), 0);
}

impl LinkBoard {
    /// 番号 `seq` の結果が届くのと、応答の期限が過ぎるのを、待つ側からは同時に見えるように起こす。
    pub(crate) fn answer_as_the_deadline_passes(&self, seq: u64, script: &str) {
        let mut links = self.lock();
        links.result = Some((seq, script.to_owned()));
        links.reply_until = Some(Instant::now());
        self.changed.notify_all();
    }
}

#[test]
fn a_waiter_follows_a_deadline_set_or_shortened_while_it_waits() {
    for set_before in [false, true] {
        let cell = cell();
        let board = Arc::clone(&cell.board);
        let far = Instant::now() + LIMIT * 2;
        if set_before {
            board.begin_teardown(far, Some(far));
        }
        run_bounded("both waits", LIMIT, move || {
            // 鍵は待ちに入るまで放さないので、期限は必ず待っている間に替わる。
            let waiting = board.lock();
            let shortening = thread::spawn({
                let board = Arc::clone(&board);
                move || board.begin_teardown(Instant::now(), None)
            });
            let cut = cell.wait_result(waiting, 1).err().expect("cut");
            assert_eq!(cut.from, Loading);
            shortening.join().expect("shortened");

            let other = board.add(label());
            let waiting = board.lock();
            let shortening = thread::spawn({
                let board = Arc::clone(&board);
                move || board.begin_teardown(far, Some(Instant::now()))
            });
            let cuts = board.wait_all_gone(waiting, far);
            assert_eq!(cuts.len(), 1, "a DLL that was cut before is not cut again");
            assert_eq!([&cell, &other].map(LinkCell::state), [Abandoned; 2]);
            shortening.join().expect("shortened");
        });
    }
}

#[path = "makoto_link_execute_tests.rs"]
mod execute_tests;
