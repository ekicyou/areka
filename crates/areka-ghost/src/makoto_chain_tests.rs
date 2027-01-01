//! 鎖の順序・途中の失敗・空の台詞・0 本・読み込みを待つこと・入れ替え・鎖を落としたときのテスト。

use std::thread;
use std::time::Duration;

use areka_shiori_client::{Charset, CharsetNegotiator};

use super::*;
use crate::makoto_link::LinkState::{Gone, Loading, Unloading};
use crate::makoto_peer::{ExchangeFailure, MakotoConnector};
use crate::makoto_test_support::{FakeCall, FakeDll};
use crate::makoto_wiring::MakotoSide::{Ghost, Shell};
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::run_bounded;

const LIMIT: Duration = Duration::from_secs(40);

fn host() -> Arc<MakotoHost> {
    MakotoHost::new(MakotoLimits {
        request_timeout: LIMIT,
        teardown_grace: LIMIT,
        unload_limit: LIMIT,
    })
}

/// 届いた台詞を `change` で変えて返す DLL。
fn changing(change: impl Fn(&str) -> String + Send + 'static) -> FakeDll {
    FakeDll::new(move |request| {
        let request = str::from_utf8(request).expect("UTF-8 request");
        let script = request
            .lines()
            .find_map(|line| line.strip_prefix("String: "))
            .expect("the request carries a script");
        Ok(format!("MAKOTO/2.0 200 OK\r\nString: {}\r\n\r\n", change(script)).into_bytes())
    })
}

fn appending(tail: &'static str) -> FakeDll {
    changing(move |script| format!("{script}{tail}"))
}

fn answering(reply: Result<&'static str, ExchangeFailure>) -> FakeDll {
    FakeDll::new(move |_| reply.clone().map(|text| text.as_bytes().to_vec()))
}

fn plan(side: MakotoSide, order: usize, connect: MakotoConnector) -> LinkPlan {
    LinkPlan {
        ghost: "emo".to_owned(),
        side,
        order,
        dll: format!("{order}.dll"),
        dll_path: format!("{order}.dll").into(),
        negotiator: CharsetNegotiator::new(Charset::UTF_8, false),
        charset_source: "default",
        connect,
    }
}

fn fill(
    host: &Arc<MakotoHost>,
    side: MakotoSide,
    first_order: usize,
    dlls: &[&FakeDll],
) -> RetiredLinks {
    let plans = (first_order..)
        .zip(dlls)
        .map(|(order, dll)| plan(side, order, dll.connector()))
        .collect();
    host.swap(side, plans).expect("not torn down")
}

fn translate(host: &Arc<MakotoHost>, script: &'static str) -> String {
    let host = Arc::clone(host);
    run_bounded("translate", LIMIT, move || host.translate(script, "OnBoot"))
}

/// 鎖を落とし、`dlls` がどれも降ろされるのを見届ける。
fn drop_and_see_unloaded(host: Arc<MakotoHost>, dlls: &[&FakeDll]) {
    for dll in dlls {
        dll.hang_at(FakeCall::Unload);
    }
    drop(host);
    for dll in dlls {
        dll.wait_hanging();
        dll.release();
    }
}

#[test]
fn a_script_goes_through_the_ghost_side_and_then_the_shell_side() {
    let [a, b, c, d] = ["A", "B", "C", "D"].map(appending);
    let host = host();
    fill(&host, Shell, 3, &[&c, &d]);
    fill(&host, Ghost, 1, &[&a, &b]);
    assert_eq!(translate(&host, "x"), "xABCD");
    assert_eq!(translate(&host, "y"), "yABCD");
}

#[test]
fn a_dll_that_cannot_translate_passes_the_script_on_to_the_next_one() {
    let failing = |call| {
        let dll = appending("!");
        dll.fail_at(call);
        dll
    };
    let panicking = |call| {
        let dll = appending("!");
        dll.panic_at(call);
        dll
    };
    let cases = [
        ("204", answering(Ok("MAKOTO/2.0 204 No Content\r\n\r\n")), 2),
        ("500", answering(Ok("MAKOTO/2.0 500 Error\r\n\r\n")), 2),
        ("exited", answering(Err(ExchangeFailure::Exited)), 1),
        ("timeout", answering(Err(ExchangeFailure::TimedOut)), 1),
        ("load failed", failing(FakeCall::Load), 0),
        ("load panicked", panicking(FakeCall::Load), 0),
        ("call panicked", panicking(FakeCall::Exchange), 1),
    ];
    for (what, broken, calls) in cases {
        let (before, after, last) = (appending("A"), appending("B"), appending("C"));
        let host = host();
        fill(&host, Ghost, 1, &[&before, &broken, &after]);
        fill(&host, Shell, 4, &[&last]);
        for _ in 0..2 {
            assert_eq!(translate(&host, "x"), "xABC", "{what}");
        }
        assert_eq!(broken.count(FakeCall::Exchange), calls, "{what}");
    }
}

#[test]
fn an_empty_script_is_returned_without_calling_the_rest() {
    let emptying = changing(|_| String::new());
    let (next, last) = (appending("B"), appending("C"));
    let host = host();
    fill(&host, Ghost, 1, &[&emptying, &next]);
    fill(&host, Shell, 3, &[&last]);
    assert_eq!(translate(&host, "x"), "");
    assert_eq!(emptying.count(FakeCall::Exchange), 1);
    assert_eq!(translate(&host, ""), "");
    assert_eq!(emptying.count(FakeCall::Exchange), 1);
    drop_and_see_unloaded(host, &[&next, &last]);
    for dll in [next, last] {
        assert_eq!(dll.count(FakeCall::Exchange), 0);
    }
}

#[test]
fn an_empty_chain_returns_the_same_script() {
    const SCRIPT: &str = "\\0a\r\nb\0\u{1F600}\\e";
    let host = host();
    assert_eq!(translate(&host, SCRIPT), SCRIPT);
    fill(&host, Ghost, 1, &[]);
    fill(&host, Shell, 1, &[]);
    assert_eq!(translate(&host, SCRIPT), SCRIPT);
}

#[test]
fn a_loading_dll_is_waited_for() {
    let (a, b) = (appending("A"), appending("B"));
    for dll in [&a, &b] {
        dll.hang_at(FakeCall::Load);
    }
    let host = host();
    fill(&host, Ghost, 1, &[&a]);
    fill(&host, Shell, 2, &[&b]);
    for dll in [&a, &b] {
        dll.wait_hanging();
    }
    let releasing = thread::spawn(move || {
        a.release();
        b.release();
    });
    assert_eq!(translate(&host, "x"), "xAB");
    releasing.join().expect("released");
}

#[test]
fn every_dll_is_told_the_source_and_unloads_when_the_chain_is_dropped() {
    let [a, b] = [(); 2].map(|()| answering(Ok("MAKOTO/2.0 204 No Content\r\n\r\n")));
    let events = capture_events(|| {
        let host = host();
        fill(&host, Ghost, 1, &[&a]);
        fill(&host, Shell, 2, &[&b]);
        assert_eq!(host.translate("x", "OnBoot"), "x");
        drop_and_see_unloaded(host, &[&a, &b]);
    });
    let mut told: Vec<_> = events
        .iter()
        .filter(|event| label_of(event, "event").as_deref() == Some("makoto_no_content"))
        .map(|event| ["side", "source_id"].map(|name| label_of(event, name).expect("field")))
        .collect();
    told.sort();
    assert_eq!(told, [["ghost", "OnBoot"], ["shell", "OnBoot"]]);
}

#[test]
fn a_swap_returns_at_once_and_the_next_script_uses_the_new_dlls_on_that_side_only() {
    let [a, b, c, d] = ["A", "B", "C", "D"].map(appending);
    let host = host();
    fill(&host, Ghost, 1, &[&a]);
    fill(&host, Shell, 2, &[&b]);
    assert_eq!(translate(&host, "x"), "xAB");

    a.hang_at(FakeCall::Unload);
    c.hang_at(FakeCall::Load);
    let retired = fill(&host, Ghost, 1, &[&c]);
    a.wait_hanging();
    c.wait_hanging();
    assert_ne!(retired.cells[0].state(), Gone);
    drop(retired);
    let releasing = thread::spawn(move || c.release());
    assert_eq!(translate(&host, "y"), "yCB");
    releasing.join().expect("released");
    a.release();

    fill(&host, Shell, 2, &[&d]).wait(Instant::now() + LIMIT);
    assert_eq!(translate(&host, "z"), "zCD");
    fill(&host, Ghost, 1, &[]).wait(Instant::now() + LIMIT);
    assert_eq!(translate(&host, "w"), "wD");
    for (dll, calls) in [(a, 1), (b, 2)] {
        assert_eq!(dll.count(FakeCall::Exchange), calls);
        assert_eq!(dll.count(FakeCall::Unload), 1);
    }
}

#[test]
fn a_script_in_flight_finishes_on_the_dlls_it_started_with() {
    let [a, b, c, d, e] = ["A", "B", "C", "D", "E"].map(appending);
    let host = host();
    fill(&host, Ghost, 1, &[&a, &b]);
    fill(&host, Shell, 3, &[&c]);
    a.hang_at(FakeCall::Exchange);
    let in_flight = thread::spawn({
        let host = Arc::clone(&host);
        move || translate(&host, "x")
    });
    a.wait_hanging();
    let retired = [fill(&host, Ghost, 1, &[&d]), fill(&host, Shell, 2, &[&e])];
    a.release();
    assert_eq!(in_flight.join().expect("translated"), "xABC");
    for side in retired {
        side.wait(Instant::now() + LIMIT);
    }
    for dll in [a, b, c] {
        assert_eq!(dll.count(FakeCall::Unload), 1);
    }
    assert_eq!(translate(&host, "y"), "yDE");
}

#[test]
fn waiting_for_the_removed_dlls_ends_when_all_are_gone_or_at_the_deadline() {
    for (stuck_at, left) in [(FakeCall::Load, Loading), (FakeCall::Drop, Unloading)] {
        let (quick, slow) = (appending("A"), appending("B"));
        slow.hang_at(stuck_at);
        let host = host();
        fill(&host, Ghost, 1, &[&quick, &slow]);
        let retired = fill(&host, Ghost, 1, &[]);
        let cells = retired.cells.clone();
        slow.wait_hanging();
        cells[0].wait_gone(Instant::now() + LIMIT);
        assert_eq!(cells[0].state(), Gone);

        let wait_until = |until| {
            let retired = RetiredLinks {
                cells: cells.clone(),
            };
            run_bounded("wait", LIMIT / 2, move || retired.wait(until));
        };
        wait_until(Instant::now());
        let until = Instant::now() + Duration::from_millis(50);
        wait_until(until);
        assert!(Instant::now() >= until, "did not wait for {retired:?}");
        assert_eq!(cells[1].state(), left);
        assert_eq!(slow.count(FakeCall::Kill), 0);

        slow.release();
        retired.wait(Instant::now() + LIMIT);
        assert!(cells.iter().all(|cell| cell.state() == Gone));
    }
}

#[path = "makoto_chain_teardown_tests.rs"]
mod teardown_tests;
