use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::thread;

use log_capture_kit::{CapturedEvent, capture, events_named, levels_of, warn_or_worse};
use temp_path_kit::TempPath;
use tracing::Level;

use super::enter::{GaveUpWhy, RefusedWhy, SilentWhy};
use super::wire::{GhostPoint, MAX_BODY, RequestId};
use super::*;

const PLAIN: GuardWords = GuardWords {
    boot_unlock: false,
    standalone: false,
};
const BOOT_UNLOCK: GuardWords = GuardWords {
    boot_unlock: true,
    standalone: false,
};
const STANDALONE: GuardWords = GuardWords {
    boot_unlock: false,
    standalone: true,
};
/// 止まったテストを赤にするための上限。
const LONG: Duration = Duration::from_secs(10);
const TAKEN: &[&str] = &["taken"];

fn bare(n: u32) -> BootAsk {
    BootAsk {
        id: RequestId::new(n, Duration::ZERO),
        ghost: None,
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

fn named(n: u32, ghost: &str) -> BootAsk {
    BootAsk {
        ghost: Some(GhostPoint::Name(ghost.into())),
        ..bare(n)
    }
}

/// 見張りを取り、受け口を開ける。
fn first(profile: &Path) -> BootGuard {
    let (verdict, guard) = enter(false, PLAIN, profile, &bare(0));
    assert_eq!(verdict, Verdict::Guarded);
    let mut guard = guard.unwrap();
    guard.open_door();
    guard
}

/// 2 つ目の areka の代わりに、別のスレッドで起動の入口を通る。取れた見張りはすぐ放す。
fn second(words: GuardWords, profile: &Path, ask: &BootAsk) -> (Verdict, Vec<CapturedEvent>) {
    thread::scope(|scope| {
        scope
            .spawn(|| {
                capture(|| {
                    let (verdict, guard) = enter(false, words, profile, ask);
                    assert_eq!(guard.is_some(), verdict == Verdict::Guarded);
                    assert!(guard.is_none_or(|guard| guard.release().is_empty()));
                    verdict
                })
            })
            .join()
            .unwrap()
    })
}

fn names_of(profile: &Path) -> name::GuardNames {
    let me = win32::identity().unwrap();
    name::guard_names(&me.sid, me.session_id, &name::settle(profile))
}

fn results(events: &[CapturedEvent]) -> Vec<&str> {
    events_named(events, "boot_guard_checked")
        .into_iter()
        .map(|event| {
            assert_eq!(event.level, Level::INFO);
            event.field_str("result").unwrap()
        })
        .collect()
}

#[test]
fn a_second_areka_hands_over_its_ask_and_the_guard_is_free_after_release() {
    let profile = TempPath::under_target("boot-guard-round-trip");
    let (guard, events) = capture(|| first(profile.path()));
    assert_eq!(results(&events), TAKEN);
    assert_eq!(
        events_named(&events, "boot_guard_checked")[0].field("profile"),
        Some(&*profile.path().display().to_string())
    );
    assert!(warn_or_worse(&events).is_empty());

    let ask = named(1, "emo2");
    let (verdict, events) = second(PLAIN, profile.path(), &ask);
    assert_eq!(verdict, Verdict::HandedOver);
    assert_eq!(results(&events), ["running"]);
    assert!(warn_or_worse(&events).is_empty());
    assert_eq!(guard.inbox().take_all(), [ask]);

    assert!(guard.release().is_empty());
    let (verdict, events) = second(PLAIN, profile.path(), &bare(2));
    assert_eq!(verdict, Verdict::Guarded);
    assert_eq!(results(&events), TAKEN);
    assert!(events_named(&events, "boot_guard_waited").is_empty());
}

#[test]
fn a_client_that_dies_halfway_does_not_stop_the_door() {
    let profile = TempPath::under_target("boot-guard-dies-halfway");
    let guard = first(profile.path());
    let pipe = names_of(profile.path()).pipe;
    let give_up = Instant::now() + LONG;
    let mut client = loop {
        match OpenOptions::new().read(true).write(true).open(&pipe) {
            Ok(client) => break client,
            Err(error) => assert!(Instant::now() < give_up, "{error}"),
        }
        thread::sleep(Duration::from_millis(1));
    };
    client.write_all(b"ARK").unwrap();
    drop(client);

    let ask = named(1, "emo2");
    let (verdict, _) = second(PLAIN, profile.path(), &ask);
    assert_eq!(verdict, Verdict::HandedOver);
    assert_eq!(guard.inbox().take_all(), [ask]);
}

#[test]
fn a_second_areka_waits_for_the_ending_one_and_boots_itself() {
    let profile = TempPath::under_target("boot-guard-waits");
    let guard = first(profile.path());
    assert!(guard.inbox().set_closing(true).is_empty());
    let (verdict, events) = thread::scope(|scope| {
        let waiting = scope.spawn(|| second(PLAIN, profile.path(), &named(1, "emo2")));
        thread::sleep(Duration::from_millis(400));
        assert!(!waiting.is_finished());
        assert!(guard.release().is_empty());
        waiting.join().unwrap()
    });

    assert_eq!(verdict, Verdict::Guarded);
    assert_eq!(results(&events), ["running"]);
    assert_eq!(levels_of(&events, "boot_guard_waited"), [Level::INFO]);
    assert!(warn_or_worse(&events).is_empty());
}

#[test]
fn release_closes_the_door_before_the_guard_is_free() {
    let profile = TempPath::under_target("boot-guard-release-order");
    let names = names_of(profile.path());
    let me = win32::identity().unwrap();
    for round in 0..20 {
        let guard = first(profile.path());
        thread::scope(|scope| {
            let (holding, held) = mpsc::channel();
            let (names, me) = (&names, &me);
            let next = scope.spawn(move || {
                let mut mutex = GuardMutex::new(&names.mutex);
                assert_eq!(mutex.try_take(Duration::ZERO), Take::Held);
                holding.send(()).unwrap();
                assert_eq!(mutex.try_take(LONG), Take::Taken);
                PipeEnd::open_door(&names.pipe, me, StopSignal::new().unwrap()).map(drop)
            });
            held.recv().unwrap();
            if round % 2 == 0 {
                assert!(guard.release().is_empty());
            } else {
                drop(guard);
            }
            assert_eq!(next.join().unwrap(), Ok(()), "空いた時には口も空いている");
        });
    }
}

#[test]
fn release_returns_the_waiting_ask_and_does_not_wait_for_its_pickup() {
    let profile = TempPath::under_target("boot-guard-release-left");
    let ((left, inbox), events) = capture(|| {
        let guard = first(profile.path());
        let inbox = guard.inbox().clone();
        assert!(inbox.take_all().is_empty());
        let ask = named(1, "emo2");
        let left = thread::scope(|scope| {
            scope.spawn(|| second(PLAIN, profile.path(), &ask));
            // 送り終えて、取り出しを待っている間。
            thread::sleep(Duration::from_millis(500));
            guard.release()
        });
        (left, inbox)
    });

    assert_eq!(left, [named(1, "emo2")]);
    assert!(inbox.is_closing());
    assert!(
        warn_or_worse(&events).is_empty(),
        "受け口の終わりを待ちきれた: {events:?}"
    );
}

#[test]
fn options_that_do_not_ask_boot_beside_the_first_with_one_warning() {
    let profile = TempPath::under_target("boot-guard-beside");
    let guard = first(profile.path());
    let flags_only = BootAsk {
        call_ghost: true,
        delete_source: true,
        ..bare(1)
    };
    for (words, ask) in [
        (STANDALONE, named(2, "emo2")),
        (BOOT_UNLOCK, bare(3)),
        (BOOT_UNLOCK, flags_only),
    ] {
        let (verdict, events) = second(words, profile.path(), &ask);
        assert_eq!(verdict, Verdict::Unguarded(UnguardedWhy::AskedByOption));
        assert_eq!(results(&events), ["running"]);
        assert_eq!(
            levels_of(&events, "boot_guard_shared_profile"),
            [Level::WARN]
        );
        let event = events_named(&events, "boot_guard_shared_profile")[0];
        assert_eq!(event.field_str("reason"), Some("AskedByOption"));
        assert_eq!(event.field("maybe_accepted"), Some("false"));
        assert_eq!(warn_or_worse(&events).len(), 1);
    }
    let asks = [
        named(4, "emo2"),
        BootAsk {
            archives: vec![PathBuf::from("C:/nar/a.nar")],
            ..bare(5)
        },
    ];
    for ask in &asks {
        let (verdict, _) = second(BOOT_UNLOCK, profile.path(), ask);
        assert_eq!(verdict, Verdict::HandedOver);
    }
    assert_eq!(
        guard.inbox().take_all(),
        asks,
        "送ったのは、頼みの在る 2 件だけ"
    );

    drop(guard);
    for words in [STANDALONE, BOOT_UNLOCK] {
        let (verdict, events) = second(words, profile.path(), &bare(6));
        assert_eq!(verdict, Verdict::Guarded, "空いていれば取る");
        assert!(warn_or_worse(&events).is_empty());
    }
}

#[test]
fn an_ask_nobody_takes_warns_only_when_areka_boots_itself() {
    let profile = TempPath::under_target("boot-guard-unanswered");
    let _guard = first(profile.path());
    let ask = named(1, &"x".repeat(MAX_BODY));
    let too_long = |why| matches!(why, GaveUpWhy::Refused(RefusedWhy::TooLong { .. }));

    let (verdict, events) = second(BOOT_UNLOCK, profile.path(), &ask);
    assert!(matches!(
        verdict,
        Verdict::Unguarded(UnguardedWhy::Unanswered { why, maybe_accepted: false }) if too_long(why)
    ));
    let event = events_named(&events, "boot_guard_shared_profile")[0];
    assert!(
        event
            .field_str("reason")
            .unwrap()
            .starts_with("Refused(TooLong")
    );
    assert_eq!(warn_or_worse(&events).len(), 1);

    let (verdict, events) = second(PLAIN, profile.path(), &ask);
    assert!(matches!(verdict, Verdict::GaveUp { why, .. } if too_long(why)));
    assert!(warn_or_worse(&events).is_empty(), "{events:?}");
}

#[test]
fn the_shared_profile_warning_tells_what_is_unknown() {
    let why = UnguardedWhy::Unanswered {
        why: GaveUpWhy::Silent(SilentWhy::TimedOut),
        maybe_accepted: true,
    };
    let ((), events) = capture(|| shared_profile(why, Path::new("C:/profile")));
    assert_eq!(
        events[0].field_str("reason"),
        Some("Silent(TimedOut)"),
        "{events:?}"
    );
    assert_eq!(events[0].field("maybe_accepted"), Some("true"));
    assert_eq!(events[0].field("profile"), Some("C:/profile"));
}

#[test]
fn a_readonly_boot_neither_looks_nor_warns() {
    let profile = TempPath::under_target("boot-guard-readonly");
    for running in [false, true] {
        let guard = running.then(|| first(profile.path()));
        let ((verdict, none), events) =
            capture(|| enter(true, STANDALONE, profile.path(), &named(1, "emo2")));
        assert_eq!(verdict, Verdict::Unguarded(UnguardedWhy::ReadOnly));
        assert!(none.is_none());
        assert_eq!(results(&events), ["skipped"]);
        assert!(warn_or_worse(&events).is_empty());
        assert!(guard.is_none_or(|guard| guard.release().is_empty()));
    }
}

#[test]
fn an_unreadable_user_boots_without_the_guard_and_leaves_one_error() {
    let profile = TempPath::under_target("boot-guard-no-identity");
    let failure = OsFailure {
        call: "OpenProcessToken",
        code: 5,
    };
    let plan = Plan::TakeOrAsk {
        boot_when_unanswered: false,
    };
    let ((verdict, guard), events) =
        capture(|| enter_as(Err(failure), plan, profile.path(), &bare(1)));

    assert_eq!(verdict, Verdict::Unguarded(UnguardedWhy::Unusable));
    assert!(guard.is_none());
    assert_eq!(results(&events), ["unusable"]);
    assert_eq!(levels_of(&events, "boot_guard_unusable"), [Level::ERROR]);
    let event = events_named(&events, "boot_guard_unusable")[0];
    assert_eq!(event.field_str("call"), Some("OpenProcessToken"));
    assert_eq!(event.field("code"), Some("5"));
    assert_eq!(
        levels_of(&events, "boot_guard_shared_profile"),
        [Level::WARN]
    );
}

#[test]
fn an_unusable_mutex_is_recorded_at_the_first_look_and_later() {
    for (looked_before, expected) in [(false, &["unusable"][..]), (true, &[])] {
        let mut ports = OsPorts {
            mutex: GuardMutex::new(r"Local\no-such-folder\areka-boot-guard"),
            pipe: "",
            profile_dir: Path::new("C:/profile"),
            checked: looked_before,
        };
        let (take, events) = capture(|| ports.try_take(Duration::ZERO));
        assert!(matches!(take, Take::Unusable { .. }));
        assert_eq!(results(&events), expected);
        assert_eq!(levels_of(&events, "boot_guard_unusable"), [Level::ERROR]);
    }
}

#[test]
fn a_door_that_cannot_open_is_retried_then_recorded_while_the_guard_stays() {
    let profile = TempPath::under_target("boot-guard-door-taken");
    let names = names_of(profile.path());
    let me = win32::identity().unwrap();
    let occupy = || PipeEnd::open_door(&names.pipe, &me, StopSignal::new().unwrap()).unwrap();

    // 前の持ち主が、少し遅れて閉じる。
    let occupied = occupy();
    let (guard, events) = capture(|| {
        let guard = first(profile.path());
        thread::sleep(Duration::from_millis(300));
        drop(occupied);
        let (verdict, _) = second(PLAIN, profile.path(), &bare(1));
        assert_eq!(verdict, Verdict::HandedOver);
        guard
    });
    assert!(warn_or_worse(&events).is_empty());
    assert_eq!(guard.inbox().take_all(), [bare(1)]);
    drop(guard);

    // 止めれば、作り直しの途中でも記録を残さずに終わる。
    let _occupied = occupy();
    let (left, events) = capture(|| first(profile.path()).release());
    assert!(left.is_empty());
    assert!(warn_or_worse(&events).is_empty());

    let (guard, events) = capture(|| {
        let started = Instant::now();
        let guard = first(profile.path());
        let ended = &guard.door.as_ref().unwrap().ended;
        assert_eq!(
            ended.recv_timeout(LONG),
            Err(RecvTimeoutError::Disconnected)
        );
        assert!(started.elapsed() >= Duration::from_secs(2));
        guard
    });
    assert_eq!(levels_of(&events, "boot_door_unavailable"), [Level::ERROR]);
    assert_eq!(warn_or_worse(&events).len(), 1);
    thread::scope(|scope| {
        let take = scope.spawn(|| GuardMutex::new(&names.mutex).try_take(Duration::ZERO));
        assert_eq!(take.join().unwrap(), Take::Held);
    });
    assert!(guard.release().is_empty());
}

#[test]
fn the_guard_stays_on_the_thread_that_took_it() {
    // `BootGuard` が `Send` になると、2 つの実装のどちらかが決まらず、コンパイルが通らない。
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T> AmbiguousIfSend<()> for T {}
    impl<T: Send> AmbiguousIfSend<u8> for T {}

    <BootGuard as AmbiguousIfSend<_>>::check();
}
