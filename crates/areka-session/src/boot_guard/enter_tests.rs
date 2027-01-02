use std::path::PathBuf;

use log_capture_kit::{capture, events_named, warn_or_worse};
use tracing::Level;

use super::*;
use crate::boot_guard::policy::{CLOSING_LIMIT, SILENT_LIMIT};
use crate::boot_guard::wire::{MAX_BODY, RequestId};

const ASK: Plan = Plan::TakeOrAsk {
    boot_when_unanswered: false,
};
const ASK_THEN_BOOT: Plan = Plan::TakeOrAsk {
    boot_when_unanswered: true,
};
const NOT_PICKED: Exchange = Exchange::Silent {
    sent: true,
    why: SilentWhy::NotPicked,
};
const NO_DOOR: Exchange = Exchange::Silent {
    sent: false,
    why: SilentWhy::NoDoor,
};
/// 送り終えたが、答えを読めない。
const UNREAD: Exchange = Exchange::Silent {
    sent: true,
    why: SilentWhy::TimedOut,
};
const TICK: Duration = Duration::from_millis(1);
/// 空回りを赤にするための、見張りを見る回数の上限（40 秒を 200 ミリ秒ごとに見て約 200 回）。
const MAX_TAKES: usize = 250;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// 見張りの待ちが、頼んだ長さからずれる形。
#[derive(Clone, Copy)]
enum WaitEnd {
    Exact,
    /// ミリ秒に切り捨てて待つ。
    WholeMillis,
    /// 1 ミリ秒より長い待ちが、1 ミリ秒早く戻る。
    Early,
}

/// 偽の口と時計。時刻は `start` からの長さで持つ。
struct FakePorts<F> {
    start: Instant,
    at: Duration,
    /// 見張りが空く時刻。
    free_at: Option<Duration>,
    unusable_at: Option<Duration>,
    /// 空いていないときの答え。
    blocked: Take,
    wait_end: WaitEnd,
    /// 送り始めの時刻から、かかる時間と答えを決める。
    answer: F,
    takes: usize,
    asked_at: Vec<Duration>,
    frames: Vec<Vec<u8>>,
    yields: Vec<bool>,
}

impl<F: FnMut(Duration) -> (Duration, Exchange)> FakePorts<F> {
    fn new(answer: F) -> Self {
        Self {
            start: Instant::now(),
            at: Duration::ZERO,
            free_at: None,
            unusable_at: None,
            blocked: Take::Held,
            wait_end: WaitEnd::Exact,
            answer,
            takes: 0,
            asked_at: Vec::new(),
            frames: Vec::new(),
            yields: Vec::new(),
        }
    }

    fn run(&mut self, plan: Plan) -> Verdict {
        self.run_with(plan, &ask_of(Vec::new()))
    }

    fn run_with(&mut self, plan: Plan, ask: &BootAsk) -> Verdict {
        let verdict = run(plan, ask, self);
        assert!(self.at <= CLOSING_LIMIT, "合計 {:?}", self.at);
        verdict
    }
}

impl<F: FnMut(Duration) -> (Duration, Exchange)> EntryPorts for FakePorts<F> {
    fn now(&self) -> Instant {
        self.start + self.at
    }

    fn try_take(&mut self, wait: Duration) -> Take {
        self.takes += 1;
        assert!(self.takes <= MAX_TAKES, "空回り: {:?}", self.at);
        let wait = match self.wait_end {
            WaitEnd::Exact => wait,
            WaitEnd::WholeMillis => ms(wait.as_millis() as u64),
            WaitEnd::Early if wait > TICK => wait - TICK,
            WaitEnd::Early => wait,
        };
        let end = self.at + wait;
        let unusable = Take::Unusable {
            call: "WaitForSingleObject",
            code: 6,
        };
        for (since, take) in [(self.free_at, Take::Taken), (self.unusable_at, unusable)] {
            if let Some(since) = since.filter(|since| *since <= end) {
                self.at = self.at.max(since);
                return take;
            }
        }
        self.at = end;
        self.blocked
    }

    fn exchange(&mut self, frame: &[u8], yield_foreground: bool, deadline: Instant) -> Exchange {
        assert_eq!(deadline, self.now() + EXCHANGE_LIMIT);
        self.asked_at.push(self.at);
        self.frames.push(frame.to_vec());
        self.yields.push(yield_foreground);
        let (cost, answer) = (self.answer)(self.at);
        self.at += cost;
        answer
    }
}

fn ask_of(archives: Vec<PathBuf>) -> BootAsk {
    BootAsk {
        id: RequestId::new(7, Duration::from_secs(1)),
        ghost: None,
        archives,
        call_ghost: false,
        delete_source: false,
    }
}

fn gave_up(why: GaveUpWhy, maybe_accepted: bool) -> Verdict {
    Verdict::GaveUp {
        why,
        maybe_accepted,
    }
}

fn boots_unanswered(why: GaveUpWhy, maybe_accepted: bool) -> Verdict {
    Verdict::Unguarded(UnguardedWhy::Unanswered {
        why,
        maybe_accepted,
    })
}

fn never_asked(_: Duration) -> (Duration, Exchange) {
    panic!("頼みを送った");
}

#[test]
fn readonly_boots_without_looking() {
    let mut ports = FakePorts::new(never_asked);
    assert_eq!(
        ports.run(Plan::Skip),
        Verdict::Unguarded(UnguardedWhy::ReadOnly)
    );
    assert_eq!(ports.takes, 0);
}

#[test]
fn free_guard_is_taken_at_once_by_every_other_plan() {
    for plan in [Plan::TakeOrBoot, ASK, ASK_THEN_BOOT] {
        let mut ports = FakePorts::new(never_asked);
        ports.free_at = Some(Duration::ZERO);
        let (verdict, events) = capture(|| ports.run(plan));
        assert_eq!(verdict, Verdict::Guarded);
        assert_eq!(ports.at, Duration::ZERO);
        assert!(events_named(&events, "boot_guard_waited").is_empty());
    }
}

#[test]
fn unusable_guard_boots_without_it() {
    for plan in [Plan::TakeOrBoot, ASK, ASK_THEN_BOOT] {
        let mut ports = FakePorts::new(never_asked);
        ports.unusable_at = Some(Duration::ZERO);
        assert_eq!(ports.run(plan), Verdict::Unguarded(UnguardedWhy::Unusable));
    }
}

#[test]
fn guard_that_becomes_unusable_while_waiting_boots_without_it() {
    let mut ports = FakePorts::new(|_| (Duration::ZERO, NO_DOOR));
    ports.unusable_at = Some(ms(3_100));
    assert_eq!(ports.run(ASK), Verdict::Unguarded(UnguardedWhy::Unusable));
    assert_eq!(ports.at, ms(3_100));
}

#[test]
fn held_or_denied_guard_boots_without_asking_when_the_option_says_so() {
    for blocked in [Take::Held, Take::Denied] {
        let mut ports = FakePorts::new(never_asked);
        ports.blocked = blocked;
        assert_eq!(
            ports.run(Plan::TakeOrBoot),
            Verdict::Unguarded(UnguardedWhy::AskedByOption)
        );
        assert_eq!(ports.at, Duration::ZERO);
    }
}

#[test]
fn held_or_denied_guard_hands_the_ask_over() {
    for blocked in [Take::Held, Take::Denied] {
        for plan in [ASK, ASK_THEN_BOOT] {
            let mut ports = FakePorts::new(|_| (ms(5), Exchange::Accepted));
            ports.blocked = blocked;
            assert_eq!(ports.run(plan), Verdict::HandedOver);
            assert_eq!(ports.at, ms(5));
        }
    }
}

#[test]
fn foreground_is_yielded_only_with_archives() {
    for (archives, expected) in [(vec![], false), (vec![PathBuf::from("C:/a.nar")], true)] {
        let mut ports = FakePorts::new(|_| (Duration::ZERO, Exchange::Accepted));
        let ask = ask_of(archives);
        ports.run_with(ASK, &ask);
        assert_eq!(ports.yields, [expected]);
        assert_eq!(ports.frames, [encode(&ask).unwrap()]);
    }
}

#[test]
fn guard_freed_after_closing_is_taken() {
    let mut ports = FakePorts::new(|_| (Duration::ZERO, Exchange::Closing));
    ports.free_at = Some(ms(12_050));
    let (verdict, events) = capture(|| ports.run(ASK));
    assert_eq!(verdict, Verdict::Guarded);
    assert_eq!(ports.at, ms(12_050));

    let [waited] = events_named(&events, "boot_guard_waited")[..] else {
        panic!("待った記録は 1 件: {events:?}");
    };
    assert_eq!(waited.level, Level::INFO);
    assert_eq!(waited.field("ms"), Some("12050"));
    assert_eq!(waited.field("closing_answers"), Some("61"));
    assert!(warn_or_worse(&events).is_empty());
}

#[test]
fn another_waiter_that_took_the_guard_receives_the_ask() {
    let mut ports = FakePorts::new(|at| match at < ms(3_000) {
        true => (Duration::ZERO, Exchange::Closing),
        false => (Duration::ZERO, Exchange::Accepted),
    });
    assert_eq!(ports.run(ASK), Verdict::HandedOver);
    assert_eq!(ports.at, ms(3_000));
}

#[test]
fn immediate_answers_are_asked_again_every_slice() {
    for why in [SilentWhy::NoDoor, SilentWhy::Busy, SilentWhy::Denied] {
        for blocked in [Take::Held, Take::Denied] {
            let mut ports =
                FakePorts::new(|_| (Duration::ZERO, Exchange::Silent { sent: false, why }));
            ports.blocked = blocked;
            assert_eq!(ports.run(ASK), gave_up(GaveUpWhy::Silent(why), false));
            assert_eq!(ports.at, SILENT_LIMIT);
            let expected: Vec<_> = (0..=40).map(|n| RETRY_SLICE * n).collect();
            assert_eq!(ports.asked_at, expected);
            assert!(ports.frames.iter().all(|frame| *frame == ports.frames[0]));
        }
    }
}

#[test]
fn silence_after_closing_is_waited_from_the_last_answer() {
    let mut ports = FakePorts::new(|at| match at <= ms(5_000) {
        true => (Duration::ZERO, Exchange::Closing),
        false => (Duration::ZERO, NO_DOOR),
    });
    assert_eq!(
        ports.run(ASK),
        gave_up(GaveUpWhy::Silent(SilentWhy::NoDoor), false)
    );
    assert_eq!(ports.at, ms(5_000) + SILENT_LIMIT);
}

#[test]
fn closing_time_is_when_the_answer_arrived() {
    let mut ports = FakePorts::new(|at| match at.is_zero() {
        true => (ms(1_000), Exchange::Closing),
        false => (Duration::ZERO, NO_DOOR),
    });
    ports.run(ASK);
    assert_eq!(ports.at, ms(1_000) + SILENT_LIMIT);
}

#[test]
fn endless_closing_ends_at_forty_seconds() {
    let mut ports = FakePorts::new(|_| (Duration::ZERO, Exchange::Closing));
    assert_eq!(ports.run(ASK), gave_up(GaveUpWhy::StillClosing, false));
    assert_eq!(ports.at, CLOSING_LIMIT);
    assert_eq!(
        ports.asked_at.last(),
        Some(&(CLOSING_LIMIT - EXCHANGE_LIMIT))
    );
}

#[test]
fn guard_freed_at_the_deadline_is_taken() {
    let mut ports = FakePorts::new(|_| (Duration::ZERO, Exchange::Closing));
    ports.free_at = Some(CLOSING_LIMIT);
    assert_eq!(ports.run(ASK), Verdict::Guarded);
}

#[test]
fn not_picked_asks_end_at_ten_seconds_and_are_not_maybe_accepted() {
    for (plan, expected) in [
        (ASK, gave_up as fn(_, _) -> _),
        (ASK_THEN_BOOT, boots_unanswered),
    ] {
        let mut ports = FakePorts::new(|_| (ms(1_500), NOT_PICKED));
        assert_eq!(
            ports.run(plan),
            expected(GaveUpWhy::Silent(SilentWhy::NotPicked), false)
        );
        assert_eq!(ports.at, SILENT_LIMIT);
        assert_eq!(
            ports.asked_at,
            [0, 1_700, 3_400, 5_100, 6_800].map(ms),
            "残りが 2 秒より短ければ送らない"
        );
    }
}

#[test]
fn unread_answer_is_asked_again_with_the_same_id_and_accepted() {
    let mut ports = FakePorts::new(|at| match at.is_zero() {
        true => (EXCHANGE_LIMIT, UNREAD),
        false => (Duration::ZERO, Exchange::Accepted),
    });
    assert_eq!(ports.run(ASK_THEN_BOOT), Verdict::HandedOver);
    assert_eq!(ports.at, EXCHANGE_LIMIT + RETRY_SLICE);
    assert_eq!(ports.frames[0], ports.frames[1]);
}

#[test]
fn maybe_accepted_follows_the_answers_after_an_unread_one() {
    let broken = Exchange::Silent {
        sent: true,
        why: SilentWhy::Broken(109),
    };
    let malformed = Exchange::Refused(RefusedWhy::Malformed);
    // (初めの答え, 後の答え, あきらめる理由, 受け取られたかもしれないか)
    let table = [
        (UNREAD, UNREAD, GaveUpWhy::Silent(SilentWhy::TimedOut), true),
        (broken, NO_DOOR, GaveUpWhy::Silent(SilentWhy::NoDoor), true),
        (UNREAD, Exchange::Closing, GaveUpWhy::StillClosing, false),
        (
            UNREAD,
            NOT_PICKED,
            GaveUpWhy::Silent(SilentWhy::NotPicked),
            false,
        ),
        (
            NOT_PICKED,
            broken,
            GaveUpWhy::Silent(SilentWhy::Broken(109)),
            true,
        ),
        (
            UNREAD,
            malformed,
            GaveUpWhy::Refused(RefusedWhy::Malformed),
            true,
        ),
    ];
    for (first, then, why, maybe_accepted) in table {
        for (plan, expected) in [
            (ASK, gave_up as fn(_, _) -> _),
            (ASK_THEN_BOOT, boots_unanswered),
        ] {
            let mut ports = FakePorts::new(|at| match at.is_zero() {
                true => (ms(300), first),
                false => (ms(300), then),
            });
            assert_eq!(
                ports.run(plan),
                expected(why, maybe_accepted),
                "{first:?} {then:?}"
            );
        }
    }
}

#[test]
fn refusals_end_without_waiting() {
    for refused in [
        RefusedWhy::TooLong { bytes: 9 },
        RefusedWhy::Malformed,
        RefusedWhy::Version { theirs: Some(2) },
        RefusedWhy::Version { theirs: None },
    ] {
        for (plan, expected) in [
            (ASK, gave_up as fn(_, _) -> _),
            (ASK_THEN_BOOT, boots_unanswered),
        ] {
            let mut ports = FakePorts::new(|_| (ms(5), Exchange::Refused(refused)));
            assert_eq!(
                ports.run(plan),
                expected(GaveUpWhy::Refused(refused), false)
            );
            assert_eq!(ports.at, ms(5));
        }
    }
}

#[test]
fn too_long_ask_is_never_sent() {
    let ask = ask_of(vec![PathBuf::from("a".repeat(MAX_BODY))]);
    let bytes = encode(&ask).unwrap_err();
    assert!(bytes > MAX_BODY);
    let why = GaveUpWhy::Refused(RefusedWhy::TooLong { bytes });
    for (plan, expected) in [
        (ASK, gave_up(why, false)),
        (ASK_THEN_BOOT, boots_unanswered(why, false)),
    ] {
        let mut ports = FakePorts::new(never_asked);
        assert_eq!(ports.run_with(plan, &ask), expected);
        assert_eq!(ports.at, Duration::ZERO);

        let mut ports = FakePorts::new(never_asked);
        ports.free_at = Some(Duration::ZERO);
        assert_eq!(ports.run_with(plan, &ask), Verdict::Guarded);
    }
}

#[test]
fn waits_that_end_early_neither_spin_nor_change_the_reason() {
    for wait_end in [WaitEnd::WholeMillis, WaitEnd::Early] {
        for (answer, limit, why) in [
            (Exchange::Closing, CLOSING_LIMIT, GaveUpWhy::StillClosing),
            (NO_DOOR, SILENT_LIMIT, GaveUpWhy::Silent(SilentWhy::NoDoor)),
        ] {
            let mut ports = FakePorts::new(|_| (Duration::from_micros(370), answer));
            ports.wait_end = wait_end;
            assert_eq!(ports.run(ASK), gave_up(why, false));
            assert!(ports.at > limit - TICK, "早すぎる: {:?}", ports.at);
            if matches!(wait_end, WaitEnd::WholeMillis) {
                assert!(ports.at < limit, "1 ミリ秒より短い残りが出ていない");
            }
        }
    }
}

#[test]
fn guard_freed_after_an_early_end_of_the_last_wait_is_taken() {
    for (answer, limit) in [(Exchange::Closing, CLOSING_LIMIT), (NO_DOOR, SILENT_LIMIT)] {
        let mut ports = FakePorts::new(|_| (Duration::ZERO, answer));
        ports.wait_end = WaitEnd::Early;
        ports.free_at = Some(limit - Duration::from_micros(500));
        assert_eq!(ports.run(ASK), Verdict::Guarded);
    }
}
