//! 台詞 1 つの往復の、結果・DLL の状態・記録・文字コードのテスト。

use std::sync::Mutex;

use areka_actor::CarriedLog;

use super::*;

type Requests = Arc<Mutex<Vec<Vec<u8>>>>;

/// 受けた要求を覚え、`replies` を順に返す DLL。尽きた後の往復は失敗させる。
fn scripted(
    replies: impl IntoIterator<Item = Result<Vec<u8>, ExchangeFailure>>,
) -> (FakeDll, Requests) {
    let requests = Requests::default();
    let seen = Arc::clone(&requests);
    let mut replies = replies.into_iter().collect::<Vec<_>>().into_iter();
    let dll = FakeDll::new(move |request| {
        seen.lock().unwrap().push(request.to_vec());
        replies
            .next()
            .unwrap_or_else(|| Err(ExchangeFailure::Broken("called too often".to_owned())))
    });
    (dll, requests)
}

fn start_in(board: &Arc<LinkBoard>, dll: &FakeDll, charset: Charset, forced: bool) -> Link {
    let negotiator = CharsetNegotiator::new(charset, forced);
    spawn_link(board, plan(negotiator, dll.connector()), LIMIT * 2)
}

fn execute(link: &Link, seq: u64, script: &str, source_id: &str) {
    let job = LinkJob {
        seq,
        script: script.to_owned(),
        source_id: source_id.to_owned(),
    };
    link.jobs.send(job).expect("link thread");
}

/// 番号 `seq` の結果と、それが見えた時の DLL の状態。
fn result_of(cell: &LinkCell, seq: u64) -> (String, LinkState) {
    let mut links = cell.board.lock();
    loop {
        if let Some(script) = links.take_result(seq) {
            return (script, links.state(cell.id));
        }
        let (relocked, timeout) = cell.board.changed.wait_timeout(links, LIMIT).expect("wait");
        links = relocked;
        assert!(!timeout.timed_out(), "no result for {seq}");
    }
}

fn translate(link: &Link, seq: u64, script: &str) -> (String, LinkState) {
    execute(link, seq, script, "OnBoot");
    result_of(&link.cell, seq)
}

fn unload(link: Link) {
    let cell = link.cell.clone();
    drop(link);
    wait_for(&cell, Gone);
}

fn utf_8_request(line: &str) -> Vec<u8> {
    format!("EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString: {line}\r\nCharset: UTF-8\r\n\r\n")
        .into_bytes()
}

#[test]
fn every_kind_of_reply_decides_the_script_and_keeps_the_dll() {
    const SCRIPT: &str = "a\r\nb\0";
    let unusable = Some((Level::WARN, "makoto_reply_unusable"));
    let cases: [(&[u8], &str, Option<(Level, &str)>, [Option<&str>; 2]); 7] = [
        (
            b"MAKOTO/2.0 200 OK\r\nString: a!\r\n\r\n",
            "a!",
            None,
            [None; 2],
        ),
        (
            b"MAKOTO/2.0 200 OK\r\nString: \r\n\r\n",
            "",
            None,
            [None; 2],
        ),
        (
            b"MAKOTO/2.0 204 No Content\r\n\r\n",
            SCRIPT,
            Some((Level::DEBUG, "makoto_no_content")),
            [None; 2],
        ),
        (
            b"MAKOTO/2.0 500 Error\r\nString: x\r\n\r\n",
            SCRIPT,
            unusable,
            [Some("status"), Some("500")],
        ),
        (
            b"MAKOTO/2.0 200 OK\r\n\r\n",
            SCRIPT,
            unusable,
            [Some("no_string"), None],
        ),
        (
            b"SHIORI/3.0 500 Error\r\n\r\n",
            SCRIPT,
            unusable,
            [Some("not_makoto"), None],
        ),
        (b"", SCRIPT, unusable, [Some("not_makoto"), None]),
    ];
    for (reply, wanted, recorded, why) in cases {
        for (source_id, written_id) in [("OnBoot", "OnBoot"), ("", "none")] {
            let (dll, requests) = scripted([Ok(reply.to_vec())]);
            let events = capture_events(|| {
                let link = start_in(&Arc::default(), &dll, Charset::UTF_8, false);
                execute(&link, 7, SCRIPT, source_id);
                assert_eq!(result_of(&link.cell, 7), (wanted.to_owned(), Ready));
                unload(link);
            });
            assert_eq!(*requests.lock().unwrap(), [utf_8_request("ab")]);
            let mut names = vec![
                (Level::INFO, "makoto_loaded"),
                (Level::DEBUG, "makoto_script_sanitized"),
            ];
            names.extend(recorded);
            names.push((Level::INFO, "makoto_unloaded"));
            let names: Vec<_> = names.iter().map(|(l, n)| (*l, (*n).to_owned())).collect();
            assert_eq!(records(&events), names);
            assert_eq!(field(&events, "makoto_script_sanitized", "removed"), "3");
            if let Some((_, name)) = recorded {
                assert_eq!(field(&events, name, "source_id"), written_id);
                let event = events
                    .iter()
                    .find(|event| label_of(event, "event").as_deref() == Some(name))
                    .expect("recorded");
                let got = ["reason", "status"].map(|name| label_of(event, name));
                assert_eq!(got, why.map(|value| value.map(str::to_owned)));
            }
        }
    }
}

#[test]
fn a_script_the_charset_cannot_carry_is_kept_without_calling_the_dll() {
    let (dll, requests) = scripted([Ok(b"MAKOTO/2.0 200 OK\r\nString: b\r\n\r\n".to_vec())]);
    let events = capture_events(|| {
        let link = start_in(&Arc::default(), &dll, Charset::SHIFT_JIS, false);
        let kept = translate(&link, 1, "a\r\n\u{1F600}");
        assert_eq!(kept, ("a\r\n\u{1F600}".to_owned(), Ready));
        assert!(requests.lock().unwrap().is_empty());
        assert_eq!(translate(&link, 2, "a"), ("b".to_owned(), Ready));
        unload(link);
    });
    let mut wanted = loaded_then(Level::WARN, "makoto_unencodable");
    wanted.push((Level::INFO, "makoto_unloaded".to_owned()));
    assert_eq!(records(&events), wanted);
    let why =
        ["source_id", "charset", "count"].map(|name| field(&events, "makoto_unencodable", name));
    assert_eq!(why, ["OnBoot", "Shift_JIS", "1"]);
}

/// `String: 表` を Shift_JIS で書いた 200 の応答。
const SHIFT_JIS_REPLY: &[u8] =
    b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: \x95\x5C\r\n\r\n";
const SHIFT_JIS_REQUEST: &[u8] =
    b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString: \x95\x5C\r\nCharset: Shift_JIS\r\n\r\n";

#[test]
fn a_reply_charset_is_used_from_the_next_request_of_that_dll_only() {
    let board = Arc::default();
    let (switching, switched) = scripted(vec![Ok(SHIFT_JIS_REPLY.to_vec()); 2]);
    let plain = "MAKOTO/2.0 200 OK\r\nString: 表\r\n\r\n".as_bytes();
    let (staying, stayed) = scripted(vec![Ok(plain.to_vec()); 2]);
    let a = start_in(&board, &switching, Charset::UTF_8, false);
    let b = start_in(&board, &staying, Charset::UTF_8, false);
    for (seq, link) in [&a, &b, &a, &b].into_iter().enumerate() {
        assert_eq!(translate(link, seq as u64, "表"), ("表".to_owned(), Ready));
    }
    let utf_8 = utf_8_request("表");
    assert_eq!(
        *switched.lock().unwrap(),
        [utf_8.clone(), SHIFT_JIS_REQUEST.to_vec()]
    );
    assert_eq!(*stayed.lock().unwrap(), [utf_8.clone(), utf_8]);
}

#[test]
fn a_reply_without_a_usable_script_still_switches_the_charset() {
    for status in ["204 No Content", "500 Error", "200 OK"] {
        let reply = format!("MAKOTO/2.0 {status}\r\nCharset: Shift_JIS\r\n\r\n");
        let (dll, requests) = scripted(vec![Ok(reply.into_bytes()); 2]);
        let link = start_in(&Arc::default(), &dll, Charset::UTF_8, false);
        translate(&link, 1, "表");
        translate(&link, 2, "表");
        let last = requests.lock().unwrap().last().cloned();
        assert_eq!(last.as_deref(), Some(SHIFT_JIS_REQUEST), "{status}");
    }
}

#[test]
fn a_forced_charset_ignores_the_reply_charset() {
    let (dll, requests) = scripted(vec![Ok(SHIFT_JIS_REPLY.to_vec()); 2]);
    let link = start_in(&Arc::default(), &dll, Charset::UTF_8, true);
    for seq in [1, 2] {
        let wanted = String::from_utf8_lossy(b"\x95\x5C").into_owned();
        assert_eq!(translate(&link, seq, "表"), (wanted, Ready));
    }
    assert_eq!(*requests.lock().unwrap(), vec![utf_8_request("表"); 2]);
}

#[test]
fn a_bad_charset_and_bad_bytes_are_warned_once_for_each_dll() {
    let reply = b"MAKOTO/2.0 200 OK\r\nCharset: nope\r\nString: \xFF\r\n\r\n".to_vec();
    let events = capture_events(|| {
        let board = Arc::default();
        for first in [1, 3] {
            let (dll, requests) = scripted(vec![Ok(reply.clone()); 2]);
            let link = start_in(&board, &dll, Charset::UTF_8, false);
            for seq in [first, first + 1] {
                assert_eq!(translate(&link, seq, "a"), ("\u{FFFD}".to_owned(), Ready));
            }
            assert_eq!(*requests.lock().unwrap(), vec![utf_8_request("a"); 2]);
            unload(link);
        }
    });
    for name in ["charset_label_unresolved", "charset_invalid_bytes_replaced"] {
        let levels: Vec<Level> = events
            .iter()
            .filter(|event| label_of(event, "event").as_deref() == Some(name))
            .map(|event| event.level)
            .collect();
        let each = [Level::WARN, Level::DEBUG];
        assert_eq!(levels, [each, each].concat(), "{name}");
    }
}

#[test]
fn a_failed_round_trip_takes_the_dll_out_and_ends_a_live_process() {
    let broken = || ExchangeFailure::Broken("window is gone".to_owned());
    for (failure, reason, detail, kills) in [
        (ExchangeFailure::Exited, "exited", None, 0),
        (ExchangeFailure::TimedOut, "timeout", None, 1),
        (broken(), "transport", Some("window is gone"), 1),
    ] {
        let (dll, _) = scripted([Err(failure)]);
        dll.hang_at(FakeCall::Drop);
        let events = capture_events(|| {
            let link = start_in(&Arc::default(), &dll, Charset::UTF_8, false);
            execute(&link, 1, "a\r\nb", "OnBoot");
            execute(&link, 2, "c", "OnBoot");
            dll.wait_hanging();
            assert_eq!(dll.count(FakeCall::Kill), kills, "{reason}");
            assert_eq!(result_of(&link.cell, 1), ("a\r\nb".to_owned(), Disabled));
            dll.release();
            wait_for(&link.cell, Gone);
            assert_eq!(link.cell.board.lock().take_result(2), None);
        });
        let calls = [FakeCall::Exchange, FakeCall::Unload].map(|call| dll.count(call));
        assert_eq!(calls, [1, 0], "{reason}");
        let mut wanted = loaded_then(Level::DEBUG, "makoto_script_sanitized");
        wanted.push((Level::ERROR, "makoto_dll_disabled".to_owned()));
        assert_eq!(records(&events), wanted);
        assert_eq!(field(&events, "makoto_dll_disabled", "reason"), reason);
        if let Some(detail) = detail {
            assert_eq!(field(&events, "makoto_dll_disabled", "detail"), detail);
        }
    }
}

#[test]
fn an_exit_while_the_dll_is_called_is_not_recorded_as_a_timeout() {
    let dll = echo();
    dll.hang_at(FakeCall::Exchange);
    let events = capture_events(|| {
        let link = start(&Arc::default(), &dll);
        execute(&link, 1, "a", "");
        dll.wait_hanging();
        assert_eq!(link.cell.state(), Calling);
        dll.exit();
        assert_eq!(result_of(&link.cell, 1).0, "a");
        wait_for(&link.cell, Gone);
    });
    assert_eq!(
        records(&events),
        loaded_then(Level::ERROR, "makoto_dll_disabled")
    );
    assert_eq!(field(&events, "makoto_dll_disabled", "reason"), "exited");
}

#[test]
fn a_process_that_cannot_be_ended_is_one_more_warning() {
    for installed in [true, false] {
        let (dll, _) = scripted([Err(ExchangeFailure::TimedOut)]);
        dll.fail_at(FakeCall::Kill);
        let connect = dll.connector();
        let connect: MakotoConnector = Box::new(move |slot| {
            let elsewhere = cell().kill_slot();
            connect(if installed { slot } else { &elsewhere })
        });
        let events = capture_events(|| {
            let negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
            let link = spawn_link(&Arc::default(), plan(negotiator, connect), LIMIT * 2);
            execute(&link, 1, "a", "");
            wait_for(&link.cell, Gone);
            assert_eq!(result_of(&link.cell, 1), ("a".to_owned(), Gone));
        });
        let mut wanted = loaded_then(Level::ERROR, "makoto_dll_disabled");
        wanted.push((Level::WARN, "makoto_kill_failed".to_owned()));
        assert_eq!(records(&events), wanted);
        let detail = ["no kill handle", "refused to end"][usize::from(installed)];
        assert_eq!(field(&events, "makoto_kill_failed", "detail"), detail);
    }
}

#[test]
fn a_result_or_failure_after_the_cut_is_thrown_away() {
    let odd = b"MAKOTO/2.0 500 Error\r\nCharset: nope\r\n\r\n".to_vec();
    for reply in [Ok(odd), Err(ExchangeFailure::TimedOut)] {
        for killed in [true, false] {
            let (dll, _) = scripted([reply.clone()]);
            dll.hang_at(FakeCall::Exchange);
            let events = capture_events(|| {
                let link = start_in(&Arc::default(), &dll, Charset::UTF_8, false);
                execute(&link, 1, "a", "");
                dll.wait_hanging();
                let cut = link.cell.write(Abandoned).expect("nobody else writes");
                assert_eq!(cut.from, Calling);
                if killed {
                    (cut.kill.expect("installed"))().expect("the fake kill never fails");
                } else {
                    dll.release();
                }
                wait_for(&link.cell, Gone);
                assert_eq!(link.cell.board.lock().take_result(1), None);
            });
            let wanted = loaded_then(Level::DEBUG, "makoto_late_result");
            assert_eq!(records(&events), wanted, "{reply:?}, killed: {killed}");
            assert_eq!(field(&events, "makoto_late_result", "stage"), "request");
            let loud = events.iter().filter(|event| event.level <= Level::WARN);
            assert_eq!(loud.count(), 0);
            assert_eq!(dll.count(FakeCall::Kill), usize::from(killed));
        }
    }
}

#[test]
fn a_link_cut_before_it_takes_the_script_does_not_call_the_dll() {
    let dll = echo();
    let link = start_with_idle(&Arc::default(), &dll, LIMIT * 2);
    wait_for(&link.cell, Ready);
    assert!(link.cell.write(Abandoned).is_ok());
    execute(&link, 1, "a", "");
    wait_for(&link.cell, Gone);
    assert_eq!(dll.count(FakeCall::Exchange), 0);
}

#[test]
fn a_result_nobody_took_is_replaced_by_the_next_one() {
    let (dll, _) = scripted(vec![Ok(b"MAKOTO/2.0 204 No Content\r\n\r\n".to_vec()); 2]);
    let link = start_in(&Arc::default(), &dll, Charset::UTF_8, false);
    execute(&link, 1, "a", "");
    execute(&link, 2, "b", "");
    assert_eq!(result_of(&link.cell, 2), ("b".to_owned(), Ready));
    assert_eq!(link.cell.board.lock().take_result(1), None);
}

#[test]
fn an_arrived_result_is_used_even_when_the_dll_is_no_longer_usable() {
    for path in [
        &[Disabled][..],
        &[Unloading],
        &[Abandoned],
        &[Disabled, Gone],
    ] {
        let cell = cell();
        for step in [Ready, Calling] {
            assert!(cell.write(step).is_ok());
        }
        let arrived = Some((1, "a!".to_owned()));
        assert!(cell.write_with(Ready, arrived).is_ok());
        for step in path {
            assert!(cell.write(*step).is_ok());
        }
        let results = run_bounded("wait_result", LIMIT, move || {
            [1, 2].map(|seq| {
                let result = cell.wait_result(cell.board.lock(), seq);
                result.unwrap_or_else(|_| panic!("cut without a deadline"))
            })
        });
        assert_eq!(results, [Some("a!".to_owned()), None], "{path:?}");
    }
}

#[test]
fn a_dll_that_is_still_loading_is_waited_for() {
    for ending in [Ready, Disabled, Gone] {
        let cell = cell();
        let (holding_tx, holding_rx) = channel();
        let waiting = cell.clone();
        let waiter = thread::spawn(move || {
            let links = waiting.board.lock();
            holding_tx.send(()).expect("test is alive");
            let result = waiting.wait_result(links, 1);
            result.unwrap_or_else(|_| panic!("cut without a deadline"))
        });
        // 待つ側が鍵を持ってから書くので、待つ側が最初に見る状態は必ず `Loading` になる。
        holding_rx.recv_timeout(LIMIT).expect("waiter started");
        let arrived = (ending == Ready).then(|| (1, "a!".to_owned()));
        assert!(cell.write_with(ending, arrived.clone()).is_ok());
        let result = run_bounded("wait_result", LIMIT, || waiter.join().expect("waiter"));
        assert_eq!(result, arrived.map(|(_, script)| script), "{ending:?}");
    }
}

#[test]
fn a_cut_dll_is_killed_without_the_lock_and_the_stage_it_was_in_is_recorded() {
    // (据えてある手が在るか, 切られる前の状態, 記録の段, 終わらせられない記録が出るか)
    let cases = [
        (true, Loading, "loading", false),
        (false, Loading, "loading", false),
        (true, Ready, "request", false),
        (false, Ready, "request", true),
    ];
    for (installed, from, stage, kill_fails) in cases {
        for while_unloading in [false, true] {
            let board = Arc::new(LinkBoard::default());
            let cell = board.add(label());
            let (killed_tx, killed) = channel();
            if installed {
                let board = Arc::clone(&board);
                let kill = Arc::new(move || {
                    let _ = killed_tx.send(board.links.try_lock().is_ok());
                    Ok(())
                });
                cell.kill_slot().install(kill).expect("still loading");
            }
            if from == Ready {
                assert!(cell.write(Ready).is_ok());
            }
            let events = capture_events(|| {
                if while_unloading {
                    // 2 回目は、もう切られた DLL に何もしない。
                    board.wait_unloaded(Instant::now());
                    board.wait_unloaded(Instant::now());
                    return;
                }
                let (jobs, taken) = channel();
                let link = Link {
                    cell: cell.clone(),
                    label: label(),
                    jobs,
                };
                let begins = Arc::clone(&board);
                let cutter = thread::spawn(move || {
                    let job = taken.recv_timeout(LIMIT).expect("a job");
                    begins.begin_teardown(Instant::now(), None);
                    job.script
                });
                let log = CarriedLog::here();
                let cut = run_bounded("execute", LIMIT, move || {
                    let _log = log.enter();
                    link.execute(1, "x", "").is_err()
                });
                assert!(cut);
                assert_eq!(cutter.join().expect("cutter"), "x");
                board.wait_unloaded(Instant::now());
            });
            assert_eq!(cell.state(), Abandoned);
            assert_eq!(
                killed.try_iter().collect::<Vec<_>>(),
                vec![true; usize::from(installed)]
            );
            let cut = if while_unloading {
                "makoto_unload_cut"
            } else {
                "makoto_wait_cut"
            };
            let mut wanted = vec![(Level::WARN, cut.to_owned())];
            if kill_fails {
                wanted.insert(0, (Level::WARN, "makoto_kill_failed".to_owned()));
            }
            assert_eq!(records(&events), wanted);
            if !while_unloading {
                let fields = ["source_id", "stage"].map(|name| field(&events, cut, name));
                assert_eq!(fields, ["none", stage]);
            }
        }
    }
}
