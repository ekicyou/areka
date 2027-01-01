//! 見張りと MCP の待受を放す順の試験（1 つのプロセスの中で、本物の見張りと待受を使う）。

use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use areka_interface::seat_closing::SeatClosing;
use areka_session::boot_guard::enter::{UnguardedWhy, Verdict};
use areka_session::boot_guard::inbox::Inbox;
use areka_session::boot_guard::policy::GuardWords;
use areka_session::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use areka_session::boot_guard::{self, BootGuard};
use log_capture_kit::{CapturedEvent, capture, events_named, warn_or_worse};
use temp_path_kit::TempPath;
use tracing::{Event, Level};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry::Registry;

use super::*;

const PLAIN: GuardWords = GuardWords {
    boot_unlock: false,
    standalone: false,
};
/// 見張りが空いていなければ、待たずに答える。
const STANDALONE: GuardWords = GuardWords {
    boot_unlock: false,
    standalone: true,
};

fn ask(ghost: Option<&str>) -> BootAsk {
    BootAsk {
        id: RequestId::new(1, Duration::ZERO),
        ghost: ghost.map(|name| GhostPoint::Name(name.into())),
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

/// 2 つ目の areka の代わりに、別のスレッドで起動の入口を通る。
fn second(words: GuardWords, profile: &Path, ask: &BootAsk) -> Verdict {
    std::thread::scope(|scope| {
        scope
            .spawn(|| boot_guard::enter(false, words, profile, ask).0)
            .join()
            .unwrap()
    })
}

#[track_caller]
fn assert_free(profile: &Path) {
    assert_eq!(second(STANDALONE, profile, &ask(None)), Verdict::Guarded);
}

#[track_caller]
fn assert_held(profile: &Path) {
    assert_eq!(
        second(STANDALONE, profile, &ask(None)),
        Verdict::Unguarded(UnguardedWhy::AskedByOption)
    );
}

fn guard(profile: &Path) -> BootGuard {
    let (verdict, guard) = boot_guard::enter(false, PLAIN, profile, &ask(None));
    assert_eq!(verdict, Verdict::Guarded);
    guard.unwrap()
}

fn mcp() -> (McpServer, SocketAddr) {
    let mcp = areka_mcp::start(&[0], Default::default(), None);
    let addr = mcp.local_addr().unwrap();
    (mcp, addr)
}

fn port_is_free(addr: SocketAddr) -> bool {
    TcpListener::bind(addr).is_ok()
}

/// 見張り・受け口・MCP の待受を持ち、2 つ目からの頼みが 1 件残っている。
struct Full {
    hold: ProcessHold,
    inbox: Arc<Inbox>,
    addr: SocketAddr,
}

fn full(profile: &Path) -> Full {
    let mut hold = ProcessHold::new(Some(guard(profile)));
    hold.open_door();
    let (mcp, addr) = mcp();
    hold.keep_mcp(Some(mcp));
    let BootDoor(inbox) = hold.door().expect("見張りを持てば箱が在る");
    assert_eq!(
        second(PLAIN, profile, &ask(Some("emo2"))),
        Verdict::HandedOver
    );
    assert_eq!(Arc::strong_count(&inbox), HOLDERS);
    Full { hold, inbox, addr }
}

/// 箱の持ち手: 見張り・受け口のスレッド・テスト。
const HOLDERS: usize = 3;

#[track_caller]
fn assert_one_dropped(events: &[CapturedEvent]) {
    let dropped = events_named(events, "boot_request_dropped");
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].level, Level::WARN);
    assert_eq!(dropped[0].field_str("reason"), Some("closing"));
    assert_eq!(dropped[0].field_str("progress"), Some("not_taken"));
    assert!(dropped[0].field("ask").unwrap().contains("emo2"));
    assert_eq!(warn_or_worse(events).len(), 1, "{events:?}");
}

/// 記録が出た時点の様子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment {
    level: Level,
    inbox_closed: bool,
    mcp_closed: bool,
    /// 見張りと受け口がまだ在るか。
    guarded: bool,
}

struct Watch {
    inbox: Arc<Inbox>,
    addr: SocketAddr,
    moments: Arc<Mutex<Vec<Moment>>>,
}

impl Layer<Registry> for Watch {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, Registry>) {
        self.moments.lock().unwrap().push(Moment {
            level: *event.metadata().level(),
            inbox_closed: self.inbox.is_closing(),
            mcp_closed: port_is_free(self.addr),
            guarded: Arc::strong_count(&self.inbox) == HOLDERS + 1,
        });
    }
}

/// `f` が呼んだスレッドで記録を出すたびの様子。
fn moments(inbox: &Arc<Inbox>, addr: SocketAddr, f: impl FnOnce()) -> Vec<Moment> {
    let moments = Arc::default();
    let watch = Watch {
        inbox: inbox.clone(),
        addr,
        moments: Arc::clone(&moments),
    };
    log_capture_kit::ensure_interest_probes();
    tracing::subscriber::with_default(Registry::default().with(watch), || {
        tracing::callsite::rebuild_interest_cache();
        f();
    });
    moments.lock().unwrap().clone()
}

const LEFT_LOGGED_THEN_MCP_CLOSED: [Moment; 2] = [
    Moment {
        level: Level::WARN,
        inbox_closed: true,
        mcp_closed: false,
        guarded: true,
    },
    Moment {
        level: Level::INFO,
        inbox_closed: true,
        mcp_closed: true,
        guarded: true,
    },
];

#[test]
fn letting_go_logs_the_left_ask_then_closes_mcp_then_frees_the_guard() {
    let profile = TempPath::under_target("boot-hold-order");
    let Full {
        mut hold,
        inbox,
        addr,
    } = full(profile.path());
    assert_held(profile.path());

    let moments = moments(&inbox, addr, || hold.let_go());
    assert_eq!(moments, LEFT_LOGGED_THEN_MCP_CLOSED);
    assert_eq!(Arc::strong_count(&inbox), 1, "受け口も止まっている");
    assert_free(profile.path());
}

#[test]
fn only_the_first_letting_go_does_anything() {
    let profile = TempPath::under_target("boot-hold-twice");
    let Full { mut hold, .. } = full(profile.path());
    let ((), events) = capture(|| hold.let_go());
    assert_one_dropped(&events);
    assert!(hold.door().is_none());

    // 次の areka が取った見張りに触らない。
    let next = guard(profile.path());
    let ((), events) = capture(|| {
        hold.let_go();
        hold.keep_until_exit();
        drop(hold);
    });
    assert!(events.is_empty(), "{events:?}");
    assert_held(profile.path());
    assert!(next.release().is_empty());
}

#[test]
fn dropping_lets_go_in_the_same_order() {
    let profile = TempPath::under_target("boot-hold-drop");
    let Full { hold, inbox, addr } = full(profile.path());
    let moments = moments(&inbox, addr, || drop(hold));
    assert_eq!(moments, LEFT_LOGGED_THEN_MCP_CLOSED);
    assert_eq!(Arc::strong_count(&inbox), 1);
    assert_free(profile.path());
}

#[test]
fn a_panic_lets_go_too() {
    let profile = TempPath::under_target("boot-hold-panic");
    let Full { hold, addr, .. } = full(profile.path());
    let (result, events) = capture(|| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _hold = hold;
            panic!("起動の途中の失敗の代わり");
        }))
    });
    assert!(result.is_err());
    assert_eq!(events_named(&events, "boot_request_dropped").len(), 1);
    assert!(port_is_free(addr));
    assert_free(profile.path());
}

#[test]
fn keeping_until_exit_closes_mcp_but_never_frees_the_guard() {
    let profile = TempPath::under_target("boot-hold-keep");
    let Full {
        mut hold,
        inbox,
        addr,
    } = full(profile.path());
    let ((), events) = capture(|| hold.keep_until_exit());
    assert_one_dropped(&events);
    assert!(port_is_free(addr));

    let ((), events) = capture(|| {
        hold.keep_until_exit();
        hold.let_go();
        drop(hold);
    });
    assert!(events.is_empty(), "{events:?}");
    assert!(inbox.is_closing());
    assert_eq!(
        Arc::strong_count(&inbox),
        HOLDERS,
        "受け口は「終わる途中」と答え続ける"
    );
    assert_held(profile.path());
}

#[test]
fn an_areka_without_a_guard_only_closes_mcp() {
    type End = fn(ProcessHold);
    let ends: [End; 3] = [
        |mut hold| hold.let_go(),
        |mut hold| hold.keep_until_exit(),
        drop,
    ];
    for end in ends {
        let mut hold = ProcessHold::new(None);
        hold.open_door();
        assert!(hold.door().is_none());
        let (mcp, addr) = mcp();
        hold.keep_mcp(Some(mcp));
        let ((), events) = capture(|| end(hold));
        assert!(port_is_free(addr));
        assert!(warn_or_worse(&events).is_empty(), "{events:?}");
    }
}

/// 降ろし中の席の待ちの打ち切り・OS のセッションの終了・背景の書き込みの待ちの、全部の組み合わせ。
#[test]
fn the_end_frees_the_guard_only_when_no_memory_can_still_be_written() {
    for bits in 0..8 {
        let [cut, session_ended, unwritten] = [1, 2, 4].map(|bit| bits & bit != 0);
        let mut world = World::new();
        world.init_resource::<SeatClosing>();
        if cut {
            world.resource_mut::<SeatClosing>().note_reaping_cut();
        }
        if session_ended {
            world.insert_resource(SessionEnded);
        }

        let profile = TempPath::under_target(&format!("boot-hold-end-{bits}"));
        let Full { mut hold, addr, .. } = full(profile.path());
        let ((), events) = capture(|| hold.end(seats_written(&world), !unwritten));
        assert_one_dropped(&events);
        assert!(port_is_free(addr));
        // `main` の取っ手が後から落ちても、答えは変わらない。
        drop(hold);
        if bits == 0 {
            assert_free(profile.path());
        } else {
            assert_held(profile.path());
        }
    }
}

#[test]
fn a_world_where_no_seat_ever_closed_has_written_its_seats() {
    assert!(seats_written(&World::new()));
}
