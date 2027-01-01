use super::*;
use crate::boot_guard::door::{DoorLog, serve_connection};
use crate::boot_guard::inbox::Inbox;
use crate::boot_guard::name::{guard_names, settle};
use crate::boot_guard::wire::{
    BootAsk, KIND_REQUEST, MAX_BODY, RequestId, VERSION, answer_head, encode,
};
use log_capture_kit::{capture, levels_of};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;
use temp_path_kit::TempPath;

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(60);

/// `target\` の下の置き場と、その見張りの名前。
fn fixture(label: &str) -> (TempPath, String) {
    let tmp = TempPath::under_target(label);
    let me = identity().unwrap();
    let names = guard_names(&me.sid, me.session_id, &settle(tmp.path()));
    (tmp, names.mutex)
}

#[test]
fn the_identity_agrees_with_powershell() {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = "$me = [Security.Principal.WindowsIdentity]::GetCurrent(); \
        $admin = ([Security.Principal.WindowsPrincipal]$me).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); \
        \"$($me.User.Value) $((Get-Process -Id $PID).SessionId) $admin\"";
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();

    let me = identity().unwrap();

    let elevated = if me.elevated { "True" } else { "False" };
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("{} {} {elevated}", me.sid, me.session_id)
    );
}

#[test]
fn an_unreadable_sid_is_unusable() {
    let not_a_token = OwnedHandle::from(std::fs::File::open("NUL").unwrap());

    let failure = token_sid(&not_a_token).unwrap_err();

    assert!(matches!(
        Take::from(failure),
        Take::Unusable { call: "GetTokenInformation", code } if code != 0
    ));
}

#[test]
fn the_guard_is_taken_refused_and_taken_again_after_release() {
    let (_tmp, name) = fixture("boot-guard-two-threads");
    let mut first = GuardMutex::new(&name);
    assert_eq!(first.try_take(Duration::ZERO), Take::Taken);

    let (sender, refused) = mpsc::channel();
    let second = thread::spawn(move || {
        let mut second = GuardMutex::new(&name);
        sender.send(second.try_take(Duration::ZERO)).unwrap();
        second.try_take(LONG)
    });

    assert_eq!(refused.recv_timeout(LONG), Ok(Take::Held));
    drop(first);
    assert_eq!(second.join().unwrap(), Take::Taken);
}

#[test]
fn a_held_guard_answers_after_the_given_wait() {
    let (_tmp, name) = fixture("boot-guard-held-wait");
    let mut first = GuardMutex::new(&name);
    assert_eq!(first.try_take(Duration::ZERO), Take::Taken);

    let (take, waited) = thread::spawn(move || timed_take(&name)).join().unwrap();

    assert_eq!(take, Take::Held);
    assert!(waited >= SHORT / 2, "{waited:?}");
}

#[test]
fn a_guard_left_by_a_dead_owner_is_taken() {
    let (_tmp, name) = fixture("boot-guard-abandoned");
    let owner_name = name.clone();
    thread::spawn(move || {
        let mut owner = GuardMutex::new(&owner_name);
        assert_eq!(owner.try_take(Duration::ZERO), Take::Taken);
        std::mem::forget(owner);
    })
    .join()
    .unwrap();

    assert_eq!(GuardMutex::new(&name).try_take(LONG), Take::Taken);
}

#[test]
fn a_guard_that_cannot_be_opened_is_denied_after_the_wait_and_reopened_later() {
    let (_tmp, name) = fixture("boot-guard-denied");
    let locked = mutex_nobody_may_open(&name);
    let mut guard = GuardMutex::new(&name);

    let started = Instant::now();
    assert_eq!(guard.try_take(SHORT), Take::Denied);
    assert!(started.elapsed() >= SHORT);

    drop(locked);
    assert_eq!(guard.try_take(Duration::ZERO), Take::Taken);
}

#[test]
fn a_name_the_os_refuses_is_unusable() {
    let mut guard = GuardMutex::new(r"Local\no-such-folder\areka-boot-guard");

    assert!(matches!(
        guard.try_take(Duration::ZERO),
        Take::Unusable { call: "CreateMutexW", code } if code != 0
    ));
}

#[test]
fn the_guard_stays_on_the_thread_that_took_it() {
    // `GuardMutex` が `Send` になると、2 つの実装のどちらかが決まらず、コンパイルが通らない。
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T> AmbiguousIfSend<()> for T {}
    impl<T: Send> AmbiguousIfSend<u8> for T {}

    <GuardMutex as AmbiguousIfSend<_>>::check();
}

#[test]
fn the_door_serves_one_client_after_another() {
    let (_tmp, name, me) = pipe_fixture("boot-door-round-trip");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    for turn in 0..3u8 {
        // パイプの控えより長い頼みは、何回かに分かれて届く。
        let request = vec![turn; 4 * PIPE_BUFFER as usize + 1];
        let (path, sent) = (name.clone(), request.clone());
        let client = thread::spawn(move || {
            let mut client = connect(&path);
            client.write_all(&sent[..5]).unwrap();
            thread::sleep(SHORT);
            client.write_all(&sent[5..]).unwrap();
            let mut answer = [0; 3];
            client.read_exact(&mut answer).unwrap();
            thread::sleep(SHORT);
            answer
        });

        door.wait_client(soon(LONG)).unwrap();
        let mut received = vec![0xff; request.len()];
        assert_eq!(door.read_exact(&mut received, in_(LONG)), Ok(()));
        assert!(received == request);
        assert!(door.peer_connected());
        assert_eq!(door.write_all(&[turn, 1, 2], in_(LONG)), Ok(()));
        // 待たずに切ると、読まれていない答えが捨てられる。
        let ended = door.wait_peer_close(in_(LONG));
        assert!(matches!(ended, ConnError::Broken(_)), "{ended:?}");
        assert!(!door.peer_connected());
        door.disconnect().unwrap();

        assert_eq!(client.join().unwrap(), [turn, 1, 2]);
    }
}

#[test]
fn every_wait_ends_at_its_deadline() {
    let (_tmp, name, me) = pipe_fixture("boot-door-deadline");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    assert_eq!(door.wait_client(soon(SHORT)), Err(ConnError::TimedOut));

    let mut client = connect(&name);
    door.wait_client(soon(LONG)).unwrap();
    let mut buf = [0; 4];
    let started = Instant::now();
    assert_eq!(
        door.read_exact(&mut buf, started + SHORT),
        Err(ConnError::TimedOut)
    );
    assert!(started.elapsed() >= SHORT / 2);
    let started = Instant::now();
    assert_eq!(door.wait_peer_close(started + SHORT), ConnError::TimedOut);
    assert!(started.elapsed() >= SHORT / 2);

    // 打ち切った読みが残っていれば、後から届いた頼みの頭を取ってしまう。
    client.write_all(b"late").unwrap();
    assert_eq!(door.read_exact(&mut buf, in_(LONG)), Ok(()));
    assert_eq!(&buf, b"late");

    // 相手が読まないので、控えに収まらない書きは終わらない。
    assert_eq!(
        door.write_all(&unread_answer(), in_(SHORT)),
        Err(ConnError::TimedOut)
    );

    // 止まった相手を切った後も、次の相手とつながる。
    door.disconnect().unwrap();
    let next = name.clone();
    let next = thread::spawn(move || connect(&next).write_all(b"next").unwrap());
    door.wait_client(soon(LONG)).unwrap();
    assert_eq!(door.read_exact(&mut buf, in_(LONG)), Ok(()));
    assert_eq!(&buf, b"next");
    next.join().unwrap();
}

#[test]
fn the_stop_signal_ends_every_wait_within_a_second() {
    type Wait = fn(&mut PipeEnd) -> Result<(), ConnError>;
    let waits: [(&str, Wait); 4] = [
        ("connect", |door| door.wait_client(None)),
        ("read", |door| door.read_exact(&mut [0; 4], in_(LONG))),
        ("write", |door| door.write_all(&unread_answer(), in_(LONG))),
        ("close", |door| Err(door.wait_peer_close(in_(LONG)))),
    ];
    for (label, wait) in waits {
        let (_tmp, name, me) = pipe_fixture("boot-door-stop");
        let stop = StopSignal::new().unwrap();
        let mut door = PipeEnd::open_door(&name, &me, stop.clone()).unwrap();
        let client = (label != "connect").then(|| {
            let client = connect(&name);
            door.wait_client(soon(LONG)).unwrap();
            client
        });

        let (sender, waiting) = mpsc::channel();
        let thread = thread::spawn(move || {
            sender.send(()).unwrap();
            let ended = wait(&mut door);
            drop(door);
            ended
        });
        waiting.recv().unwrap();
        thread::sleep(SHORT);
        assert!(!thread.is_finished(), "{label}");
        let raised = Instant::now();
        stop.raise();
        let ended = thread.join().unwrap();

        assert_eq!(ended, Err(ConnError::Stopped), "{label}");
        assert!(raised.elapsed() < Duration::from_secs(1), "{label}");
        drop(client);
    }
}

#[test]
fn nothing_starts_after_the_deadline_or_the_stop_signal() {
    let (_tmp, name, me) = pipe_fixture("boot-door-already-stopped");
    let stop = StopSignal::new().unwrap();
    let mut door = PipeEnd::open_door(&name, &me, stop.clone()).unwrap();
    let mut client = connect(&name);
    door.wait_client(soon(LONG)).unwrap();
    client.write_all(b"herehere").unwrap();
    let mut buf = [0; 4];

    assert_eq!(
        door.read_exact(&mut buf, Instant::now()),
        Err(ConnError::TimedOut)
    );
    assert_eq!(door.read_exact(&mut buf, in_(LONG)), Ok(()));
    assert_eq!(&buf, b"here");

    assert!(!stop.wait(Duration::ZERO));
    stop.raise();
    assert!(stop.wait(Duration::ZERO));
    assert_eq!(
        door.read_exact(&mut buf, in_(LONG)),
        Err(ConnError::Stopped)
    );
}

#[test]
fn a_client_that_only_sends_empty_writes_is_cut_off() {
    let (_tmp, name, me) = pipe_fixture("boot-door-empty-writes");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();
    let mut client = connect(&name);
    door.wait_client(soon(LONG)).unwrap();
    let flood = thread::spawn(move || while client.write(&[]).is_ok() {});

    let ended = door.read_exact(&mut [0; 4], in_(SHORT));
    door.disconnect().unwrap();

    assert_eq!(ended, Err(ConnError::TimedOut));
    flood.join().unwrap();
}

#[test]
fn a_client_that_never_closes_after_the_answer_is_recorded_once() {
    let (_tmp, name, me) = pipe_fixture("boot-door-never-closes");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();
    let mut client = connect(&name);
    door.wait_client(soon(LONG)).unwrap();
    let ask = BootAsk {
        id: RequestId::new(1, Duration::ZERO),
        ghost: None,
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    };
    client.write_all(&encode(&ask).unwrap()).unwrap();

    let inbox = Inbox::default();
    let ((), events) = capture(|| {
        serve_connection(&mut door, &inbox, &mut DoorLog::default(), Instant::now());
    });

    let mut answer = [0; HEAD_LEN];
    client.read_exact(&mut answer).unwrap();
    assert_eq!(answer, answer_head(AnswerWord::Accepted));
    assert_eq!(inbox.take_all(), [ask]);
    assert_eq!(
        levels_of(&events, "boot_request_abandoned"),
        [tracing::Level::WARN],
        "{events:?}"
    );
}

#[test]
fn a_client_that_wrote_and_left_is_not_connected_once_its_bytes_are_read() {
    let (_tmp, name, me) = pipe_fixture("boot-door-left");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    for left_before_the_wait in [true, false] {
        let path = name.clone();
        let client = thread::spawn(move || connect(&path).write_all(b"gone").unwrap());
        if left_before_the_wait {
            client.join().unwrap();
            door.wait_client(soon(LONG)).unwrap();
        } else {
            door.wait_client(soon(LONG)).unwrap();
            client.join().unwrap();
        }

        let mut buf = [0; 2];
        assert_eq!(door.read_exact(&mut buf, in_(LONG)), Ok(()));
        assert_eq!(&buf, b"go");
        // 読み残しがある間は、閉じた相手もつながっているように見える。
        assert!(door.peer_connected());
        assert_eq!(door.read_exact(&mut buf, in_(LONG)), Ok(()));
        assert_eq!(&buf, b"ne");
        assert!(!door.peer_connected());
        assert_eq!(
            door.read_exact(&mut buf, in_(LONG)),
            Err(ConnError::Broken(ERROR_BROKEN_PIPE as u32))
        );
        door.disconnect().unwrap();
    }
}

#[test]
fn the_door_is_the_only_one_and_opens_again_right_after_it_closes() {
    let (_tmp, name, me) = pipe_fixture("boot-door-again");
    let open = || PipeEnd::open_door(&name, &me, StopSignal::new().unwrap());
    let mut door = open().unwrap();

    assert!(open().is_err());

    for _ in 0..20 {
        let client = connect(&name);
        door.wait_client(soon(LONG)).unwrap();
        drop(door);
        // 相手がまだ閉じていなくても作り直せる。
        door = open().unwrap();
        drop(client);
    }
}

#[test]
fn a_door_is_not_opened_beside_one_made_by_another_program() {
    let (_tmp, name, me) = pipe_fixture("boot-door-squatted");
    let wide = HSTRING::from(&name);
    // SAFETY: `wide` は呼び出しの間生きている、NUL で終わる文字列。作れた取っ手の持ち主はここだけ。
    let _squatter = unsafe {
        let pipe = CreateNamedPipeW(
            PCWSTR(wide.as_ptr()),
            PIPE_ACCESS_DUPLEX as u32,
            PIPE_TYPE_BYTE as u32,
            2,
            0,
            0,
            0,
            std::ptr::null_mut(),
        );
        assert_ne!(pipe, INVALID_HANDLE_VALUE);
        OwnedHandle::from_raw_handle(pipe)
    };

    assert_eq!(
        PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).err(),
        Some(OsFailure {
            call: "CreateNamedPipeW",
            code: ERROR_ACCESS_DENIED as u32
        })
    );
}

#[test]
fn only_the_named_user_may_connect() {
    let (_tmp, name, me) = pipe_fixture("boot-door-other-user");
    let anonymous = Identity {
        sid: "S-1-5-7".into(),
        ..me
    };
    let _door = PipeEnd::open_door(&name, &anonymous, StopSignal::new().unwrap()).unwrap();

    assert_eq!(
        open_client(&name).unwrap_err().raw_os_error(),
        Some(ERROR_ACCESS_DENIED)
    );
}

#[test]
fn a_door_that_cannot_be_restricted_is_not_opened() {
    let (_tmp, name, me) = pipe_fixture("boot-door-strict");
    let broken = Identity {
        sid: "S-1-broken".into(),
        ..me.clone()
    };
    let failure = PipeEnd::open_door(&name, &broken, StopSignal::new().unwrap()).err();
    assert_eq!(
        failure.map(|failure| failure.call),
        Some("ConvertStringSecurityDescriptorToSecurityDescriptorW")
    );

    // 高い権限の行は、管理者でなければ付けられない。付けずに開いてはいけない。
    let high = Identity {
        elevated: true,
        ..me.clone()
    };
    let door = PipeEnd::open_door(&name, &high, StopSignal::new().unwrap());
    assert_eq!(door.is_ok(), me.elevated);
    assert!(door.is_ok() || open_client(&name).is_err());
}

#[test]
fn an_elevated_door_refuses_writes_from_ordinary_programs() {
    let me = Identity {
        sid: "S-1-5-21-1".into(),
        session_id: 1,
        elevated: false,
    };
    assert_eq!(door_descriptor(&me), "D:P(A;;GA;;;S-1-5-21-1)");
    let me = Identity {
        elevated: true,
        ..me
    };
    assert_eq!(
        door_descriptor(&me),
        "D:P(A;;GA;;;S-1-5-21-1)S:(ML;;NW;;;HI)"
    );
}

#[test]
fn a_client_through_the_network_is_refused() {
    let (_tmp, name, me) = pipe_fixture("boot-door-remote");
    let _door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    assert!(open_client(&name.replacen(r"\\.\", r"\\localhost\", 1)).is_err());
    assert!(open_client(&name).is_ok());
}

#[test]
fn an_exchange_hands_over_the_frame_and_reads_every_answer() {
    let (_tmp, name, me) = pipe_fixture("boot-ask-answers");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();
    let not_picked = Exchange::Silent {
        sent: true,
        why: SilentWhy::NotPicked,
    };
    let version = |theirs| Exchange::Refused(RefusedWhy::Version { theirs });
    let mut newer = answer_head(AnswerWord::VersionMismatch);
    newer[4] = 7;
    let mut unknown_kind = answer_head(AnswerWord::Accepted);
    unknown_kind[6] = 0x7f;
    let mut wrong_mark = answer_head(AnswerWord::Accepted);
    wrong_mark[0] = b'X';
    // パイプの控えより長い頼みも、全部届く。
    let frame = request(4 * PIPE_BUFFER as usize + 1);

    for (answer, expected) in [
        (answer_head(AnswerWord::Accepted), Exchange::Accepted),
        (answer_head(AnswerWord::Closing), Exchange::Closing),
        (answer_head(AnswerWord::NotPicked), not_picked),
        (
            answer_head(AnswerWord::Malformed),
            Exchange::Refused(RefusedWhy::Malformed),
        ),
        (newer, version(Some(7))),
        (unknown_kind, version(Some(VERSION))),
        (wrong_mark, version(None)),
    ] {
        for yield_foreground in [false, true] {
            let asked = ask(&name, &frame, yield_foreground);
            door.wait_client(soon(LONG)).unwrap();
            let mut received = vec![0xff; frame.len()];
            door.read_exact(&mut received, in_(LONG)).unwrap();
            assert!(received == frame);
            door.write_all(&answer, in_(LONG)).unwrap();
            door.wait_peer_close(in_(LONG));
            door.disconnect().unwrap();

            assert_eq!(asked.join().unwrap(), expected);
        }
    }
}

#[test]
fn a_request_refused_by_its_head_alone_still_hears_the_answer() {
    let (_tmp, name, me) = pipe_fixture("boot-ask-too-long");
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    let asked = ask(&name, &request(MAX_BODY + 1), false);
    door.wait_client(soon(LONG)).unwrap();
    door.read_exact(&mut [0; HEAD_LEN], in_(LONG)).unwrap();
    door.write_all(&answer_head(AnswerWord::TooLong), in_(LONG))
        .unwrap();
    door.wait_peer_close(in_(LONG));

    assert_eq!(
        asked.join().unwrap(),
        Exchange::Refused(RefusedWhy::TooLong {
            bytes: MAX_BODY + 1
        })
    );
}

#[test]
fn a_door_that_cannot_be_reached_is_told_apart() {
    let unsent = |why| Exchange::Silent { sent: false, why };
    let frame = request(0);
    let (_tmp, name, me) = pipe_fixture("boot-ask-unreached");
    assert_eq!(
        exchange(&name, &frame, false, in_(LONG)),
        unsent(SilentWhy::NoDoor)
    );

    let door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();
    let first = connect(&name);
    assert_eq!(
        exchange(&name, &frame, false, in_(LONG)),
        unsent(SilentWhy::Busy)
    );
    drop((first, door));

    let anonymous = Identity {
        sid: "S-1-5-7".into(),
        ..me
    };
    let _door = PipeEnd::open_door(&name, &anonymous, StopSignal::new().unwrap()).unwrap();
    assert_eq!(
        exchange(&name, &frame, false, in_(LONG)),
        unsent(SilentWhy::Denied)
    );
}

#[test]
fn a_silent_door_ends_the_exchange_at_the_deadline() {
    let small = request(0);
    let large = request(4 * PIPE_BUFFER as usize);
    for (frame, sent) in [(small, true), (large, false)] {
        let (_tmp, name, me) = pipe_fixture("boot-ask-silent");
        let _door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

        let started = Instant::now();
        let heard = exchange(&name, &frame, false, started + SHORT);

        assert_eq!(
            heard,
            Exchange::Silent {
                sent,
                why: SilentWhy::TimedOut
            }
        );
        assert!(started.elapsed() >= SHORT / 2);
    }
}

#[test]
fn a_door_that_goes_away_breaks_the_exchange() {
    let frame = request(4 * PIPE_BUFFER as usize);
    for (read, sent) in [(frame.len(), true), (HEAD_LEN, false)] {
        let (_tmp, name, me) = pipe_fixture("boot-ask-broken");
        let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

        let asked = ask(&name, &frame, false);
        door.wait_client(soon(LONG)).unwrap();
        door.read_exact(&mut vec![0; read], in_(LONG)).unwrap();
        drop(door);

        let heard = asked.join().unwrap();
        assert!(
            matches!(heard, Exchange::Silent { sent: s, why: SilentWhy::Broken(code) } if s == sent && code != 0),
            "{heard:?}"
        );
    }
}

#[test]
fn the_door_cannot_act_as_the_one_who_asks() {
    let (tmp, name, me) = pipe_fixture("boot-ask-identity");
    let file = tmp.path().join("mine.txt");
    std::fs::write(&file, "mine").unwrap();
    let mut door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    // 相手の権限はスレッドに付くので、スレッドごと捨てる。
    let door = thread::spawn(move || {
        door.wait_client(soon(LONG)).unwrap();
        door.read_exact(&mut [0; HEAD_LEN], in_(LONG)).unwrap();
        // SAFETY: 取っ手は `door` が持っていて開いている。
        let borrowed = unsafe { ImpersonateNamedPipeClient(door.pipe.as_raw_handle()) };
        (borrowed.as_bool(), File::open(&file).map(drop))
    });
    exchange(&name, &request(0), false, in_(LONG));

    let (borrowed, opened) = door.join().unwrap();
    assert!(borrowed);
    assert_eq!(
        opened.unwrap_err().raw_os_error(),
        Some(ERROR_BAD_IMPERSONATION_LEVEL)
    );
}

#[test]
fn the_foreground_goes_to_the_process_that_holds_the_door() {
    let (_tmp, name, me) = pipe_fixture("boot-ask-server");
    let _door = PipeEnd::open_door(&name, &me, StopSignal::new().unwrap()).unwrap();

    let client = PipeEnd::connect(&name).unwrap();

    assert_eq!(client.server_process(), Ok(std::process::id()));
}

/// 本文が `body_len` バイトの頼み。
fn request(body_len: usize) -> Vec<u8> {
    let mut frame = answer_head(AnswerWord::Accepted).to_vec();
    frame[6..8].copy_from_slice(&KIND_REQUEST.to_le_bytes());
    frame[8..].copy_from_slice(&(body_len as u32).to_le_bytes());
    frame.extend((0..body_len).map(|at| at as u8));
    frame
}

/// 別のスレッドから頼む。受け口が次の相手を待ち始めるまで、頼み直す。
fn ask(pipe: &str, frame: &[u8], yield_foreground: bool) -> thread::JoinHandle<Exchange> {
    let (pipe, frame) = (pipe.to_owned(), frame.to_vec());
    let deadline = in_(LONG);
    thread::spawn(move || {
        loop {
            match exchange(&pipe, &frame, yield_foreground, deadline) {
                Exchange::Silent {
                    why: SilentWhy::Busy,
                    ..
                } if Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
                heard => return heard,
            }
        }
    })
}

/// `target\` の下の置き場と、その受け口の名前と、自分。
fn pipe_fixture(label: &str) -> (TempPath, String, Identity) {
    let tmp = TempPath::under_target(label);
    let me = identity().unwrap();
    let names = guard_names(&me.sid, me.session_id, &settle(tmp.path()));
    (tmp, names.pipe, me)
}

fn open_client(pipe: &str) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open(pipe)
}

/// 受け口が次の相手を待ち始めるまで、つなぎ直す。
fn connect(pipe: &str) -> File {
    let deadline = in_(LONG);
    loop {
        match open_client(pipe) {
            Err(error)
                if error.raw_os_error() == Some(ERROR_PIPE_BUSY) && Instant::now() < deadline =>
            {
                thread::sleep(Duration::from_millis(1));
            }
            opened => return opened.unwrap(),
        }
    }
}

fn in_(wait: Duration) -> Instant {
    Instant::now() + wait
}

fn soon(wait: Duration) -> Option<Instant> {
    Some(in_(wait))
}

/// 相手が読まなければ書き終わらない長さの答え。
fn unread_answer() -> Vec<u8> {
    vec![0; 4 * PIPE_BUFFER as usize]
}

fn timed_take(name: &str) -> (Take, Duration) {
    let started = Instant::now();
    let take = GuardMutex::new(name).try_take(SHORT);
    (take, started.elapsed())
}

/// だれにも開くことを許さないミューテックス。
fn mutex_nobody_may_open(name: &str) -> OwnedHandle {
    let name = HSTRING::from(name);
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: 文字列は NUL で終わる定数で、受け取る先は生きている変数。
    let made = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            windows_core::w!("D:P"),
            SDDL_REVISION_1 as u32,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    };
    assert!(made.as_bool());
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: false.into(),
    };
    // SAFETY: `attributes` と `name` は呼び出しの間生きている。記述子は作った後に 1 回だけ放す。
    let handle = unsafe {
        let handle = CreateMutexW(&mut attributes, false.into(), PCWSTR(name.as_ptr()));
        LocalFree(descriptor);
        handle
    };
    assert!(!handle.is_null());
    // SAFETY: 今作った取っ手で、ほかに持ち主はいない。
    unsafe { OwnedHandle::from_raw_handle(handle) }
}
