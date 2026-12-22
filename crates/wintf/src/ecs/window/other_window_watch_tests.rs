//! 知らせの絞り込みと登録の差分は実の窓なしで、登録と印はテストが自分で作った窓で確かめる。
//!
//! 全部のスレッドを受ける登録は外の窓の知らせも拾うので、印が立たないことは主張しない。

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::super::other_window::OtherWindows;
use super::*;
use crate::api::with_test_window;
use crate::bindings::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use crate::ecs::world::tick_waker::testing;

const DESKTOP: WindowId = WindowId(1);
const WATCHED: WindowId = WindowId(10);
const OTHER: WindowId = WindowId(20);

const OBJID_CARET: i32 = -8;
const OBJID_CURSOR: i32 = -9;

const LISTED: [i32; 5] = [
    EVENT_OBJECT_SHOW,
    EVENT_OBJECT_HIDE,
    EVENT_OBJECT_NAMECHANGE,
    EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_UNCLOAKED,
];
const WATCHED_ONLY: [i32; 4] = [
    EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MINIMIZEEND,
];

fn plan(foreground: bool, any_window: bool, windows: &[WindowId]) -> WatchPlan {
    WatchPlan {
        foreground,
        any_window,
        windows: windows.to_vec(),
    }
}

/// 窓そのものの知らせ。
fn window_event(event: i32, hwnd: WindowId, is_top_level: bool, plan: &WatchPlan) -> bool {
    is_relevant(
        event as u32,
        hwnd,
        OBJID_WINDOW,
        CHILDID_SELF,
        is_top_level,
        DESKTOP,
        plan,
    )
}

fn reg(event_min: i32, event_max: i32, thread: u32) -> Registration {
    Registration {
        event_min: event_min as u32,
        event_max: event_max as u32,
        thread,
    }
}

fn on_thread(thread: u32) -> [Registration; 4] {
    [
        reg(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, thread),
        reg(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, thread),
        reg(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            thread,
        ),
        reg(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, thread),
    ]
}

#[test]
fn caret_pointer_and_child_parts_are_dropped() {
    let plan = plan(true, true, &[WATCHED]);
    for event in LISTED.into_iter().chain(WATCHED_ONLY) {
        assert!(window_event(event, WATCHED, true, &plan), "0x{event:X}");
        for (object, child) in [
            (OBJID_CARET, CHILDID_SELF),
            (OBJID_CURSOR, CHILDID_SELF),
            (OBJID_CLIENT, CHILDID_SELF),
            (OBJID_WINDOW, 1),
        ] {
            assert!(
                !is_relevant(event as u32, WATCHED, object, child, true, DESKTOP, &plan),
                "0x{event:X} object={object} child={child}"
            );
        }
    }
}

#[test]
fn foreground_change_passes_for_any_window() {
    assert!(window_event(
        EVENT_SYSTEM_FOREGROUND,
        OTHER,
        false,
        &plan(true, false, &[WATCHED])
    ));
}

#[test]
fn move_destroy_and_minimize_pass_only_for_watched_windows() {
    for any_window in [false, true] {
        let plan = plan(true, any_window, &[WATCHED]);
        for event in WATCHED_ONLY {
            assert!(window_event(event, WATCHED, true, &plan), "0x{event:X}");
            assert!(!window_event(event, OTHER, true, &plan), "0x{event:X}");
        }
    }
}

#[test]
fn window_list_events_pass_for_watched_windows_and_for_top_level_windows_while_listing() {
    let listing = plan(true, true, &[WATCHED]);
    let watching = plan(true, false, &[WATCHED]);
    for event in LISTED {
        assert!(window_event(event, OTHER, true, &listing), "0x{event:X}");
        assert!(!window_event(event, OTHER, false, &listing), "0x{event:X}");
        assert!(!window_event(event, OTHER, true, &watching), "0x{event:X}");
        assert!(window_event(event, WATCHED, true, &watching), "0x{event:X}");
        assert!(window_event(event, WATCHED, false, &listing), "0x{event:X}");
    }
}

#[test]
fn reorder_passes_only_as_the_client_of_the_desktop() {
    let plan = plan(true, true, &[WATCHED]);
    let reorder = |hwnd, object, child| {
        is_relevant(
            EVENT_OBJECT_REORDER as u32,
            hwnd,
            object,
            child,
            true,
            DESKTOP,
            &plan,
        )
    };
    assert!(reorder(DESKTOP, OBJID_CLIENT, CHILDID_SELF));
    assert!(reorder(DESKTOP, OBJID_CLIENT, 7));
    assert!(!reorder(DESKTOP, OBJID_WINDOW, CHILDID_SELF));
    assert!(!reorder(WATCHED, OBJID_CLIENT, CHILDID_SELF));
    assert!(!reorder(WATCHED, OBJID_WINDOW, CHILDID_SELF));
}

#[test]
fn events_outside_the_table_are_dropped() {
    const EVENT_OBJECT_FOCUS: i32 = 0x8005;
    assert!(!window_event(
        EVENT_OBJECT_FOCUS,
        WATCHED,
        true,
        &plan(true, true, &[WATCHED])
    ));
}

#[test]
fn empty_plan_needs_no_registration() {
    assert_eq!(registrations(&WatchPlan::default(), &[]), BTreeSet::new());
}

#[test]
fn each_part_of_the_plan_adds_its_own_registrations() {
    assert_eq!(
        registrations(&plan(true, false, &[]), &[]),
        BTreeSet::from([
            reg(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
            reg(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, 0),
        ])
    );
    assert_eq!(
        registrations(&plan(false, true, &[]), &[]),
        BTreeSet::from([
            reg(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, 0),
            reg(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, 0),
            reg(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, 0),
        ])
    );
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED]), &[5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn windows_on_one_thread_share_registrations() {
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED, OTHER]), &[5, 5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn a_vanished_window_is_skipped_and_never_widens_to_every_thread() {
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED, OTHER]), &[0, 5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn replacing_one_window_changes_only_its_registrations() {
    let before = registrations(&plan(true, true, &[WATCHED, OTHER]), &[5, 6]);
    let after = registrations(&plan(true, true, &[WATCHED, WindowId(30)]), &[5, 7]);
    let (added, removed) = changes(&before, &after);
    assert_eq!(BTreeSet::from_iter(added), BTreeSet::from(on_thread(7)));
    assert_eq!(BTreeSet::from_iter(removed), BTreeSet::from(on_thread(6)));
    assert_eq!(changes(&after, &after), (vec![], vec![]));
}

#[test]
fn replacing_one_window_on_a_shared_thread_keeps_that_thread() {
    let before = registrations(&plan(true, true, &[WATCHED, OTHER]), &[5, 5]);
    let after = registrations(&plan(true, true, &[WATCHED, WindowId(30)]), &[5, 7]);
    let (added, removed) = changes(&before, &after);
    assert_eq!(BTreeSet::from_iter(added), BTreeSet::from(on_thread(7)));
    assert_eq!(removed, vec![]);
}

#[test]
fn emptying_the_plan_removes_every_registration() {
    let before = registrations(&plan(true, true, &[WATCHED]), &[5]);
    assert_eq!(before.len(), 9);
    assert_eq!(
        changes(&before, &BTreeSet::new()),
        (vec![], before.iter().copied().collect())
    );
}

const EX: u32 = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as u32;
const LIMIT: Duration = Duration::from_secs(10);

const FACTS_ONLY: Notices = Notices {
    facts: true,
    order: false,
};
const ORDER_ONLY: Notices = Notices {
    facts: false,
    order: true,
};
const QUIET: Notices = Notices {
    facts: false,
    order: false,
};

/// 別のスレッドが作って持つ、見えない窓。落とすと窓を壊してスレッドを終える。
struct ForeignWindow {
    id: WindowId,
    moves: Option<Sender<()>>,
    done: Receiver<isize>,
    owner: Option<JoinHandle<()>>,
}

impl ForeignWindow {
    fn new() -> Self {
        let (moves, inbox) = channel();
        let (reply, done) = channel();
        let owner = std::thread::spawn(move || {
            let ends = AssertUnwindSafe((inbox, reply));
            with_test_window(EX, WS_POPUP, None, move |hwnd| {
                let AssertUnwindSafe((inbox, reply)) = ends;
                reply.send(hwnd as isize).expect("テストが待っている");
                for (step, ()) in inbox.iter().enumerate() {
                    move_window(hwnd, 10 * (step as i32 + 1));
                    reply.send(0).expect("テストが待っている");
                }
            });
        });
        Self {
            id: WindowId(done.recv_timeout(LIMIT).expect("窓ができるはず")),
            moves: Some(moves),
            done,
            owner: Some(owner),
        }
    }

    /// 窓を自分のスレッドで動かし、その知らせがテストのスレッドへ届き終わるまで待つ。
    fn move_and_settle(&self) {
        let marker = Marker::new(self.id);
        self.moves
            .as_ref()
            .and_then(|moves| moves.send(()).ok())
            .expect("窓のスレッドが居る");
        self.done.recv_timeout(LIMIT).expect("窓が動くはず");
        pump_until(|| MARKED.get());
        drop(marker);
    }
}

impl Drop for ForeignWindow {
    fn drop(&mut self) {
        self.moves = None;
        if let Some(owner) = self.owner.take() {
            let _ = owner.join();
        }
    }
}

fn move_window(hwnd: HWND, x: i32) {
    let flags = (SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE) as u32;
    // SAFETY: Win32 境界。自分で作った窓の位置を変えるだけ。
    unsafe { SetWindowPos(hwnd, null_mut(), x, 0, 0, 0, flags) }
        .ok()
        .expect("SetWindowPos");
}

thread_local! {
    static MARK_TARGET: Cell<isize> = const { Cell::new(0) };
    static MARKED: Cell<bool> = const { Cell::new(false) };
}

/// 窓の動きを受ける、テストの側の登録。本番の登録に届くはずの知らせが配り終わった目印にする。
struct Marker(HWINEVENTHOOK);

impl Marker {
    fn new(id: WindowId) -> Self {
        extern "system" fn mark(
            _: HWINEVENTHOOK,
            _: u32,
            hwnd: HWND,
            object: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            if object == OBJID_WINDOW && hwnd as isize == MARK_TARGET.get() {
                MARKED.set(true);
            }
        }
        MARK_TARGET.set(id.0);
        MARKED.set(false);
        let moved = EVENT_OBJECT_LOCATIONCHANGE as u32;
        // SAFETY: Win32 境界。`'static` の関数を、このスレッドの待ち行列へ届く形で登録するだけ。
        let hook = unsafe {
            SetWinEventHook(
                moved,
                moved,
                null_mut(),
                Some(mark),
                0,
                thread_of(id),
                WINEVENT_OUTOFCONTEXT as u32,
            )
        };
        assert!(!hook.is_null());
        Self(hook)
    }
}

impl Drop for Marker {
    fn drop(&mut self) {
        // SAFETY: Win32 境界。登録したスレッドで 1 回だけ解く。
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

/// `cond` が真になるまで自分のスレッドのメッセージを配り、真になった後の残りも配り切る。
fn pump_until(cond: impl Fn() -> bool) {
    let end = Instant::now() + LIMIT;
    loop {
        let met = cond();
        let mut msg = MSG::default();
        // SAFETY: Win32 境界。自分のスレッドの待ち行列から取り出して配るだけ。
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE as u32).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        if met {
            return;
        }
        assert!(Instant::now() < end, "知らせが届かない");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 今の登録と、OS が返した取っ手。
fn hooks_of(port: &Win32Windows) -> Vec<(Registration, HWINEVENTHOOK)> {
    port.hooks.iter().map(|(r, hook)| (*r, hook.0)).collect()
}

/// 窓そのものの知らせを、知らせの関数へ直に渡す。
fn deliver(event: i32, hwnd: HWND, object: i32) {
    on_event(null_mut(), event as u32, hwnd, object, CHILDID_SELF, 0, 0);
}

#[test]
fn moving_a_watched_window_raises_facts_and_wakes_the_tick() {
    let window = ForeignWindow::new();
    let mut port = OtherWindows::win32();
    assert_eq!(port.watch(&plan(false, false, &[window.id])), Ok(true));
    port.take_notice();

    let _guard = testing::lock();
    testing::clear();
    window.move_and_settle();
    assert_eq!(port.take_notice(), FACTS_ONLY);
    assert!(testing::woken());
    assert_eq!(port.take_notice(), QUIET);
}

#[test]
fn closing_a_watched_window_raises_facts() {
    let window = ForeignWindow::new();
    let mut port = Win32Windows::default();
    assert_eq!(port.watch(&plan(false, false, &[window.id])), Ok(true));
    port.take_notice();
    drop(window);
    pump_until(|| FACTS.get());

    // 相手のスレッドが終わった後でも、登録は失敗の記録なしに解ける。
    let (emptied, events) = log_capture_kit::capture(|| port.watch(&WatchPlan::default()));
    assert_eq!(emptied, Ok(false));
    assert!(hooks_of(&port).is_empty());
    assert!(
        !events
            .iter()
            .any(|e| e.field_str("event") == Some("other_window_unhook_failed")),
        "{events:?}"
    );
}

#[test]
fn the_real_port_reads_the_asked_window() {
    let window = ForeignWindow::new();
    let view = OtherWindows::win32().look(LookRequest {
        ids: &[window.id],
        titles: false,
        needs_exe: |_| false,
    });
    assert!(view.windows.iter().any(|w| w.id == window.id));
}

#[test]
fn an_empty_plan_unregisters_everything() {
    let window = ForeignWindow::new();
    let watching = plan(false, false, &[window.id]);
    let mut port = Win32Windows::default();
    assert_eq!(port.watch(&watching), Ok(true));
    assert_eq!(port.watch(&WatchPlan::default()), Ok(false));
    assert!(hooks_of(&port).is_empty());
    assert_eq!(PLAN.take(), WatchPlan::default());

    // 絞り込みを通る形に戻しても立たなければ、OS の側にも登録が無い。
    PLAN.set(watching);
    port.take_notice();
    window.move_and_settle();
    assert_eq!(port.take_notice(), QUIET);
}

#[test]
fn dropping_the_port_unregisters_everything() {
    let window = ForeignWindow::new();
    let watching = plan(false, false, &[window.id]);
    let mut port = OtherWindows::win32();
    assert_eq!(port.watch(&watching), Ok(true));
    drop(port);

    PLAN.set(watching);
    let after = Win32Windows::default();
    after.take_notice();
    window.move_and_settle();
    assert_eq!(after.take_notice(), QUIET);
}

#[test]
fn only_the_difference_is_registered_again() {
    let [kept, old, new] = [(); 3].map(|()| ForeignWindow::new());
    let mut port = Win32Windows::default();
    let first = plan(false, false, &[kept.id, old.id]);
    assert_eq!(port.watch(&first), Ok(true));
    let before = hooks_of(&port);
    assert_eq!(port.watch(&first), Ok(false));
    assert_eq!(hooks_of(&port), before);

    assert_eq!(
        port.watch(&plan(false, false, &[kept.id, new.id])),
        Ok(true)
    );
    let after = hooks_of(&port);
    let kept_only = |hooks: &[(Registration, HWINEVENTHOOK)]| {
        let mut hooks = hooks.to_vec();
        hooks.retain(|(r, _)| r.thread == thread_of(kept.id));
        hooks
    };
    assert_eq!(kept_only(&after).len(), 4);
    assert_eq!(kept_only(&after), kept_only(&before));

    port.take_notice();
    old.move_and_settle();
    assert_eq!(port.take_notice(), QUIET);
    new.move_and_settle();
    assert_eq!(port.take_notice(), FACTS_ONLY);
}

#[test]
fn a_vanished_window_is_not_a_failure_and_asks_for_a_reread() {
    let window = ForeignWindow::new();
    let mut port = Win32Windows::default();
    port.take_notice();
    assert_eq!(
        port.watch(&plan(false, false, &[WindowId(0), window.id])),
        Ok(true)
    );
    assert_eq!(port.take_notice(), FACTS_ONLY);
    assert_eq!(
        port.hooks.keys().copied().collect::<Vec<_>>(),
        BTreeSet::from(on_thread(thread_of(window.id)))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_failed_registration_undoes_only_what_it_added() {
    let [old, new] = [(); 2].map(|()| ForeignWindow::new());
    let mut port = Win32Windows::default();
    let watching = plan(false, false, &[old.id]);
    assert_eq!(port.watch(&watching), Ok(true));
    let before = hooks_of(&port);

    // 最小が最大より大きい範囲は OS が断る。並びの最後なので、新しい窓の分を足した後に失敗する。
    let refused = Registration {
        event_min: u32::MAX,
        event_max: 0,
        thread: 0,
    };
    let next = plan(false, false, &[new.id]);
    let mut wanted = registrations(&next, &[thread_of(new.id)]);
    wanted.insert(refused);
    let error = port.apply(&next, &wanted).expect_err("断られるはず");
    assert_eq!(error.event_min, refused.event_min);
    assert_ne!(error.code, 0);
    assert_eq!(hooks_of(&port), before);
    assert_eq!(PLAN.take(), watching);

    PLAN.set(plan(false, false, &[old.id, new.id]));
    port.take_notice();
    new.move_and_settle();
    assert_eq!(port.take_notice(), QUIET);
    old.move_and_settle();
    assert_eq!(port.take_notice(), FACTS_ONLY);
}

#[test]
fn moving_to_a_new_plan_keeps_both_windows_in_the_filter() {
    assert_eq!(
        either(&plan(true, false, &[WATCHED]), &plan(false, true, &[OTHER])),
        plan(true, true, &[WATCHED, OTHER])
    );
}

#[test]
fn reorder_and_the_other_notices_have_separate_flags() {
    let port = Win32Windows::default();
    port.take_notice();
    PLAN.set(plan(true, true, &[]));
    with_test_window(EX, WS_POPUP, None, |top| {
        // SAFETY: Win32 境界。引数の無い読み。
        let desktop = unsafe { GetDesktopWindow() };
        deliver(EVENT_OBJECT_REORDER, desktop, OBJID_CLIENT);
        assert_eq!(port.take_notice(), ORDER_ONLY);
        deliver(EVENT_OBJECT_REORDER, top, OBJID_CLIENT);
        assert_eq!(port.take_notice(), QUIET);
        deliver(EVENT_SYSTEM_FOREGROUND, top, OBJID_WINDOW);
        assert_eq!(port.take_notice(), FACTS_ONLY);
    });
}

#[test]
fn a_child_window_is_not_top_level() {
    let port = Win32Windows::default();
    port.take_notice();
    PLAN.set(plan(true, true, &[]));
    with_test_window(EX, WS_POPUP, None, |top| {
        with_test_window(0, WS_CHILD as u32, Some(top), |child| {
            deliver(EVENT_OBJECT_NAMECHANGE, child, OBJID_WINDOW);
            assert_eq!(port.take_notice(), QUIET);
        });
        with_test_window(EX, WS_POPUP, Some(top), |owned| {
            for hwnd in [top, owned] {
                deliver(EVENT_OBJECT_NAMECHANGE, hwnd, OBJID_WINDOW);
                assert_eq!(port.take_notice(), FACTS_ONLY);
            }
        });
    });
}

#[test]
fn a_notice_during_a_plan_change_counts_as_relevant() {
    let port = Win32Windows::default();
    port.take_notice();
    PLAN.set(WatchPlan::default());
    PLAN.with_borrow_mut(|_| deliver(EVENT_OBJECT_LOCATIONCHANGE, null_mut(), OBJID_WINDOW));
    assert_eq!(port.take_notice(), FACTS_ONLY);
    deliver(EVENT_OBJECT_LOCATIONCHANGE, null_mut(), OBJID_WINDOW);
    assert_eq!(port.take_notice(), QUIET);
}

#[test]
fn a_failed_unregistration_is_logged() {
    let ((), events) = log_capture_kit::capture(|| drop(Hook(null_mut())));
    let count = events
        .iter()
        .filter(|e| e.field_str("event") == Some("other_window_unhook_failed"))
        .count();
    assert_eq!(count, 1, "{events:?}");
}
