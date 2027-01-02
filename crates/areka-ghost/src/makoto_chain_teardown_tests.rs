//! 片付けに入った後の、待ちを切る期限・溜まった通知を捨てる印・降ろしのテスト。

use std::sync::mpsc::channel;

use areka_actor::CarriedLog;
use log_capture_kit::CapturedEvent;
use tracing::Level;

use super::*;
use crate::makoto_link::LinkState::{Abandoned, Ready};
use crate::makoto_peer::{LoadStage, MakotoConnector, MakotoLoadFailure};

/// もう過ぎている期限。
fn past() -> Instant {
    Instant::now()
}

/// テストの間には来ない期限。
fn far() -> Instant {
    Instant::now() + LIMIT * 10
}

/// 別のスレッドで台詞を通し始める。返した手で結果を待つ。記録は、呼んだテストの捕捉へ届く。
fn start_translating(
    host: &Arc<MakotoHost>,
    script: &'static str,
) -> impl FnOnce() -> String + use<> {
    let (host, log) = (Arc::clone(host), CarriedLog::here());
    let translating = thread::spawn(move || {
        let _log = log.enter();
        host.translate(script, "OnBoot")
    });
    move || {
        run_bounded("translate", LIMIT, move || {
            translating.join().expect("translated")
        })
    }
}

fn wait_unloaded(host: &Arc<MakotoHost>, until: Instant) {
    let (host, log) = (Arc::clone(host), CarriedLog::here());
    run_bounded("wait_unloaded", LIMIT, move || {
        let _log = log.enter();
        host.wait_unloaded(until);
    });
}

fn cells(host: &MakotoHost) -> Vec<LinkCell> {
    let sides = host.lock_sides();
    let links = sides.ghost.iter().chain(sides.shell.iter());
    links.map(|link| link.cell.clone()).collect()
}

fn see_gone(cells: &[LinkCell]) {
    for cell in cells {
        cell.wait_gone(Instant::now() + LIMIT);
        assert_eq!(cell.state(), Gone);
    }
}

/// 翻訳が始まるまで待つ。片付けに入った状態になる（期限は [`far`]）。
fn see_translation_running(host: &MakotoHost) {
    let deadline = Instant::now() + LIMIT;
    while !host.discard_backlog() {
        assert!(Instant::now() < deadline, "the translation never started");
        host.begin_teardown(far());
        thread::yield_now();
    }
}

fn wait_ready(cell: &LinkCell) {
    let deadline = Instant::now() + LIMIT;
    while cell.state() != Ready {
        assert!(Instant::now() < deadline, "never loaded");
        thread::yield_now();
    }
}

/// `info` を除く記録の「水準 語 側 DLL」。並びは、スレッドをまたぐのでそろえ直す。
fn records(events: &[CapturedEvent]) -> Vec<String> {
    let mut records: Vec<_> = events
        .iter()
        .filter(|event| event.target == "ghost-makoto" && event.level != Level::INFO)
        .map(|event| {
            let [ghost, name, side, dll] = ["ghost", "event", "side", "dll"]
                .map(|name| label_of(event, name).unwrap_or_else(|| panic!("{name}: {event:?}")));
            assert_eq!(ghost, "emo");
            format!("{} {name} {side} {dll}", event.level)
        })
        .collect();
    records.sort();
    records
}

fn field(events: &[CapturedEvent], event: &str, name: &str) -> String {
    let found = events
        .iter()
        .find(|found| label_of(found, "event").as_deref() == Some(event));
    label_of(found.expect("recorded"), name).expect("has the field")
}

#[test]
fn a_result_that_arrives_with_the_deadline_is_used_but_the_next_dll_is_not_called() {
    let [a, b] = ["A", "B"].map(appending);
    let events = capture_events(|| {
        let host = host();
        fill(&host, Ghost, 1, &[&a]);
        fill(&host, Shell, 2, &[&b]);
        let all = cells(&host);
        a.hang_at(FakeCall::Exchange);
        let translated = start_translating(&host, "x");
        a.wait_hanging();
        host.board.answer_as_the_deadline_passes(0, "xA");
        assert_eq!(translated(), "xA");
        a.release();
        host.start_unload();
        see_gone(&all);
    });
    assert_eq!(
        records(&events),
        ["DEBUG makoto_skipped_in_teardown shell 2.dll"]
    );
    assert_eq!([&a, &b].map(|dll| dll.count(FakeCall::Kill)), [0, 0]);
    assert_eq!(b.count(FakeCall::Exchange), 0);
}

#[test]
fn a_dll_that_does_not_answer_in_time_is_cut_with_one_warning_and_ends_the_chain() {
    let late_answers: [fn() -> FakeDll; 2] = [
        || appending("B"),
        || answering(Err(ExchangeFailure::TimedOut)),
    ];
    for late in late_answers {
        for kill_works in [true, false] {
            let (a, b, c) = (appending("A"), late(), appending("C"));
            if !kill_works {
                b.fail_at(FakeCall::Kill);
            }
            let events = capture_events(|| {
                let host = host();
                fill(&host, Ghost, 1, &[&a, &b]);
                fill(&host, Shell, 3, &[&c]);
                let all = cells(&host);
                b.hang_at(FakeCall::Exchange);
                let translated = start_translating(&host, "x");
                b.wait_hanging();
                let until = Instant::now() + Duration::from_millis(50);
                host.begin_teardown(until);
                assert_eq!(translated(), "xA");
                assert!(Instant::now() >= until, "cut before the deadline");
                if !kill_works {
                    b.release();
                }
                host.start_unload();
                see_gone(&all);
            });
            let mut wanted = vec![
                "DEBUG makoto_late_result ghost 2.dll",
                "WARN makoto_kill_failed ghost 2.dll",
                "WARN makoto_wait_cut ghost 2.dll",
            ];
            if kill_works {
                wanted.remove(1);
            }
            assert_eq!(records(&events), wanted);
            let cut = ["source_id", "stage"].map(|name| field(&events, "makoto_wait_cut", name));
            assert_eq!(cut, ["OnBoot", "request"]);
            let waited_ms = field(&events, "makoto_wait_cut", "waited_ms");
            assert!(waited_ms.parse::<u64>().is_ok(), "{waited_ms}");
            assert_eq!(b.count(FakeCall::Kill), 1);
            assert_eq!(c.count(FakeCall::Exchange), 0);
        }
    }
}

#[test]
fn a_dll_cut_before_its_process_was_spawned_is_ended_by_the_one_who_spawned_it() {
    for by_the_translation in [true, false] {
        let dll = appending("A");
        dll.hang_at(FakeCall::Spawn);
        let events = capture_events(|| {
            let host = host();
            fill(&host, Ghost, 1, &[&dll]);
            let all = cells(&host);
            dll.wait_hanging();
            if by_the_translation {
                let translated = start_translating(&host, "x");
                see_translation_running(&host);
                host.begin_teardown(past());
                assert_eq!(translated(), "x");
            }
            host.start_unload();
            wait_unloaded(&host, past());
            assert_eq!(all[0].state(), Abandoned);
            assert_eq!(dll.count(FakeCall::Kill), 0);
            dll.release();
            see_gone(&all);
        });
        assert_eq!(dll.count(FakeCall::Kill), 1);
        assert_eq!(dll.count(FakeCall::Exchange), 0);
        let records = records(&events);
        let warnings: Vec<_> = records
            .iter()
            .filter(|line| line.starts_with("WARN"))
            .collect();
        assert!(
            warnings.len() == 1 && warnings[0].contains("_cut "),
            "{records:?}"
        );
    }
}

/// 終わらせる手が効いた後も、握手の輪を抜けるまで戻らない相手。
#[test]
fn a_handshake_that_goes_on_after_the_process_ended_holds_nobody() {
    let (kill_tx, kills) = channel();
    let (looping_tx, looping) = channel();
    let (leave, left) = channel::<()>();
    let connect: MakotoConnector = Box::new(move |slot| {
        let kill = Arc::new(move || kill_tx.send(()).map_err(|error| error.to_string()));
        slot.install(kill).expect("still loading");
        looping_tx.send(()).expect("test is alive");
        left.recv_timeout(LIMIT).expect("told to leave");
        Err(MakotoLoadFailure {
            stage: LoadStage::Handshake,
            detail: "gave up".to_owned(),
        })
    });
    let events = capture_events(|| {
        let host = host();
        host.swap(Shell, vec![plan(Shell, 1, connect)])
            .expect("not torn down");
        let all = cells(&host);
        looping.recv_timeout(LIMIT).expect("started");
        let translated = start_translating(&host, "x");
        see_translation_running(&host);
        host.begin_teardown(past());
        assert_eq!(translated(), "x");
        host.start_unload();
        let until = Instant::now() + Duration::from_millis(50);
        wait_unloaded(&host, until);
        assert!(Instant::now() >= until, "stopped waiting too early");
        assert_eq!(all[0].state(), Abandoned);
        leave.send(()).expect("still looping");
        see_gone(&all);
    });
    assert_eq!(kills.try_iter().count(), 1);
    // 翻訳が DLL を呼ぶ直前に期限が来たときは、翻訳は飛ばすだけで、`wait_unloaded` が切る。
    let (cuts, rest): (Vec<_>, Vec<_>) = records(&events)
        .into_iter()
        .partition(|line| line.starts_with("WARN makoto_") && line.contains("_cut "));
    assert_eq!(cuts.len(), 1, "{cuts:?}");
    assert_eq!(
        rest.iter()
            .filter(|line| !line.contains("skipped"))
            .collect::<Vec<_>>(),
        ["DEBUG makoto_late_result shell 1.dll"]
    );
}

#[test]
fn a_script_that_comes_within_the_grace_is_still_translated() {
    let [a, b] = ["A", "B"].map(appending);
    a.hang_at(FakeCall::Load);
    let host = host();
    fill(&host, Ghost, 1, &[&a]);
    fill(&host, Shell, 2, &[&b]);
    host.begin_teardown(far());
    a.wait_hanging();
    let translated = start_translating(&host, "x");
    see_translation_running(&host);
    a.release();
    assert_eq!(translated(), "xAB");
    assert_eq!(translate(&host, "y"), "yAB");
}

#[test]
fn after_the_deadline_every_script_passes_without_calling_a_dll() {
    const SCRIPTS: usize = 200;
    let [a, b] = ["A", "B"].map(appending);
    let events = capture_events(|| {
        let host = host();
        fill(&host, Ghost, 1, &[&a]);
        fill(&host, Shell, 2, &[&b]);
        let all = cells(&host);
        host.begin_teardown(past());
        for _ in 0..SCRIPTS {
            assert_eq!(host.translate("x", ""), "x");
        }
        assert_eq!(host.translate("", ""), "");
        host.start_unload();
        see_gone(&all);
    });
    assert_eq!(
        records(&events),
        ["DEBUG makoto_skipped_in_teardown ghost 1.dll"; SCRIPTS]
    );
    assert_eq!(
        field(&events, "makoto_skipped_in_teardown", "source_id"),
        "none"
    );
    for dll in [a, b] {
        assert_eq!(dll.count(FakeCall::Exchange), 0);
        assert_eq!(dll.count(FakeCall::Unload), 1);
        assert_eq!(dll.count(FakeCall::Kill), 0);
    }
}

#[test]
fn every_ghost_that_shares_a_deadline_already_past_is_cut_at_once() {
    let until = past();
    for _ in 0..3 {
        let dll = appending("A");
        let host = host();
        fill(&host, Ghost, 1, &[&dll]);
        dll.hang_at(FakeCall::Exchange);
        let translated = start_translating(&host, "x");
        dll.wait_hanging();
        host.begin_teardown(until);
        assert_eq!(translated(), "x");
        assert_eq!(dll.count(FakeCall::Kill), 1);
    }
}

#[test]
fn a_dll_that_exits_during_the_grace_is_recorded_as_exited_and_the_chain_goes_on() {
    let [a, b] = ["A", "B"].map(appending);
    let events = capture_events(|| {
        let host = host();
        fill(&host, Ghost, 1, &[&a]);
        fill(&host, Shell, 2, &[&b]);
        let all = cells(&host);
        a.hang_at(FakeCall::Exchange);
        let translated = start_translating(&host, "x");
        a.wait_hanging();
        host.begin_teardown(far());
        a.exit();
        assert_eq!(translated(), "xB");
        host.start_unload();
        see_gone(&all);
    });
    assert_eq!(records(&events), ["ERROR makoto_dll_disabled ghost 1.dll"]);
    assert_eq!(field(&events, "makoto_dll_disabled", "reason"), "exited");
    assert_eq!(a.count(FakeCall::Kill), 0);
}

#[test]
fn a_swap_after_the_teardown_began_is_refused_before_anything_is_spawned() {
    /// 材料が落とされたときに、鎖の鍵が空いているかを知らせる。
    struct ReportsOnDrop(Arc<MakotoHost>, std::sync::mpsc::Sender<bool>);
    impl Drop for ReportsOnDrop {
        fn drop(&mut self) {
            let _ = self.1.send(self.0.sides.try_lock().is_ok());
        }
    }

    let begins: [fn(&MakotoHost); 2] = [
        |host| host.begin_teardown(far()),
        |host| host.hurry(far(), far()),
    ];
    for begin in begins {
        let (old, new) = (appending("A"), appending("B"));
        let host = host();
        fill(&host, Ghost, 1, &[&old]);
        begin(&host);
        let (dropped_tx, dropped) = channel();
        let (held, load) = (
            ReportsOnDrop(Arc::clone(&host), dropped_tx),
            new.connector(),
        );
        let connect: MakotoConnector = Box::new(move |slot| {
            let _held = held;
            load(slot)
        });
        let refused = host.swap(Ghost, vec![plan(Ghost, 1, connect)]);
        assert_eq!(refused.err(), Some(TeardownBegun));
        assert_eq!(dropped.recv_timeout(LIMIT), Ok(true));
        assert_eq!(new.count(FakeCall::Spawn), 0);
        assert_eq!(translate(&host, "x"), "xA");
    }
}

#[test]
fn the_earlier_deadline_stays_whichever_comes_first() {
    for past_first in [true, false] {
        let in_order = |host: &MakotoHost, set: &dyn Fn(&MakotoHost, bool)| {
            set(host, past_first);
            set(host, !past_first);
        };
        let at = |is_past| if is_past { past() } else { far() };

        let replies: [&dyn Fn(&MakotoHost, bool); 2] = [
            &|host, is_past| host.begin_teardown(at(is_past)),
            &|host, is_past| host.hurry(at(is_past), far()),
        ];
        for set in replies {
            let dll = appending("A");
            let host = host();
            fill(&host, Ghost, 1, &[&dll]);
            in_order(&host, set);
            assert_eq!(translate(&host, "x"), "x", "past first: {past_first}");

            dll.hang_at(FakeCall::Unload);
            host.start_unload();
            dll.wait_hanging();
            let until = Instant::now() + Duration::from_millis(50);
            wait_unloaded(&host, until);
            assert!(Instant::now() >= until, "the reply deadline was used");
            assert_eq!(dll.count(FakeCall::Kill), 1);
        }

        let dll = appending("A");
        let host = host();
        fill(&host, Ghost, 1, &[&dll]);
        in_order(&host, &|host, is_past| host.hurry(far(), at(is_past)));
        assert_eq!(translate(&host, "x"), "xA", "the unload deadline was used");
        dll.hang_at(FakeCall::Unload);
        host.start_unload();
        dll.wait_hanging();
        wait_unloaded(&host, far());
        assert_eq!(dll.count(FakeCall::Kill), 1, "past first: {past_first}");
    }
}

#[test]
fn whatever_a_dll_is_doing_the_unload_deadline_cuts_it_with_one_warning() {
    for stuck_at in [FakeCall::Load, FakeCall::Exchange, FakeCall::Unload] {
        let (removed, kept) = (appending("A"), appending("B"));
        let events = capture_events(|| {
            let host = host();
            if stuck_at == FakeCall::Load {
                removed.hang_at(stuck_at);
            }
            fill(&host, Ghost, 1, &[&removed]);
            fill(&host, Shell, 2, &[&kept]);
            let all = cells(&host);
            wait_ready(&all[1]);
            let translated = if stuck_at == FakeCall::Load {
                None
            } else {
                wait_ready(&all[0]);
                removed.hang_at(stuck_at);
                (stuck_at == FakeCall::Exchange).then(|| start_translating(&host, "x"))
            };
            if translated.is_some() {
                removed.wait_hanging();
            }
            drop(fill(&host, Ghost, 1, &[]));
            removed.wait_hanging();

            host.begin_teardown(far());
            host.start_unload();
            if translated.is_none() {
                see_gone(&all[1..]);
            }
            wait_unloaded(&host, past());
            if let Some(translated) = translated {
                assert_eq!(translated(), "x");
            }
            see_gone(&all);
            wait_unloaded(&host, far());
            wait_unloaded(&host, past());
        });
        let mut wanted = vec![
            "DEBUG makoto_late_result ghost 1.dll",
            "WARN makoto_unload_cut ghost 1.dll",
        ];
        // 翻訳の写しが送り端を持つ間は、もう 1 本も降りない。
        if stuck_at == FakeCall::Exchange {
            wanted.insert(1, "DEBUG makoto_late_result shell 2.dll");
            wanted.push("WARN makoto_unload_cut shell 2.dll");
        }
        assert_eq!(records(&events), wanted, "{stuck_at:?}");
        assert_eq!(removed.count(FakeCall::Kill), 1);
        assert_eq!(
            kept.count(FakeCall::Kill),
            usize::from(stuck_at == FakeCall::Exchange)
        );
    }
}

#[test]
fn unloading_starts_at_once_on_every_dll_and_the_wait_ends_when_all_are_gone() {
    let [a, b, c] = ["A", "B", "C"].map(appending);
    let events = capture_events(|| {
        let host = host();
        fill(&host, Ghost, 1, &[&a, &b]);
        fill(&host, Shell, 3, &[&c]);
        let all = cells(&host);
        for dll in [&a, &b, &c] {
            dll.hang_at(FakeCall::Unload);
        }
        host.start_unload();
        for dll in [&a, &b, &c] {
            dll.wait_hanging();
            dll.release();
        }
        wait_unloaded(&host, far());
        assert!(all.iter().all(|cell| cell.state() == Gone));
        host.start_unload();
        assert_eq!(host.translate("x", ""), "x");
    });
    assert_eq!(records(&events), [""; 0]);
    for dll in [a, b, c] {
        assert_eq!(
            [FakeCall::Unload, FakeCall::Kill].map(|call| dll.count(call)),
            [1, 0]
        );
    }
}

#[test]
fn dropping_the_host_without_a_teardown_unloads_every_dll() {
    let [loading, ready, removed] = ["A", "B", "C"].map(appending);
    loading.hang_at(FakeCall::Load);
    let host = host();
    fill(&host, Shell, 2, &[&removed]);
    fill(&host, Ghost, 1, &[&loading]);
    let mut all = cells(&host);
    removed.hang_at(FakeCall::Unload);
    fill(&host, Shell, 2, &[&ready]);
    all.extend(cells(&host));
    loading.wait_hanging();
    removed.wait_hanging();
    drop(host);
    loading.release();
    removed.release();
    see_gone(&all);
    for dll in [loading, ready, removed] {
        assert_eq!(
            [FakeCall::Unload, FakeCall::Kill].map(|call| dll.count(call)),
            [1, 0]
        );
    }
}

#[test]
fn the_backlog_is_discarded_only_if_a_script_was_being_translated_at_the_teardown() {
    let dll = appending("A");
    let host = host();
    fill(&host, Ghost, 1, &[&dll]);
    assert_eq!(translate(&host, "x"), "xA");
    host.begin_teardown(far());
    assert!(!host.discard_backlog());
    assert_eq!(translate(&host, "x"), "xA");
    assert!(!host.discard_backlog());

    let empty = self::host();
    assert_eq!(translate(&empty, "x"), "x");
    empty.begin_teardown(far());
    assert!(!empty.discard_backlog());

    let dll = appending("A");
    let host = self::host();
    fill(&host, Ghost, 1, &[&dll]);
    dll.hang_at(FakeCall::Exchange);
    let translated = start_translating(&host, "x");
    dll.wait_hanging();
    assert!(!host.discard_backlog());
    host.begin_teardown(far());
    assert!(host.discard_backlog());
    dll.release();
    assert_eq!(translated(), "xA");
    host.begin_teardown(far());
    assert!(host.discard_backlog(), "the mark was taken back");
}

#[test]
fn beginning_the_teardown_and_asking_about_the_backlog_do_not_wait_for_a_swap() {
    let host = host();
    let swapping = host.lock_sides();
    let asked = Arc::clone(&host);
    let discards = run_bounded("teardown", LIMIT, move || {
        asked.begin_teardown(far());
        asked.hurry(far(), far());
        asked.discard_backlog()
    });
    drop(swapping);
    assert!(!discards);
}
