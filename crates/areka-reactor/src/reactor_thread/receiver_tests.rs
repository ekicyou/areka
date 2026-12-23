use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};

use log_capture_kit::capture;
use windows_core::{PCWSTR, w};

use super::*;
use crate::api::{HiddenWindow, Notice, NotifyIconSource, PictureSource, TraySource};
use crate::bindings::{
    CreateWindowExW, DestroyWindow, GetModuleHandleW, IsWindow, NIN_KEYSELECT, NIN_SELECT, WM_APP,
    WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE,
    WM_TIMER, WS_EX_TOOLWINDOW, WS_POPUP,
};
use crate::bridge::Event;
use crate::reactor_thread::tray::{self, RETRY_TIMER, TrayInput};
use crate::reactor_thread::{BODY, Body, EventSender};

const ICON_MESSAGE: u32 = WM_APP as u32 + 7;
const TASKBAR_CREATED: u32 = 0xC123;
const ORIGINAL_ANSWER: LRESULT = 77;
const WM_LBUTTONDOWN: i32 = 0x0201;
const WM_LBUTTONUP: i32 = 0x0202;
const WM_LBUTTONDBLCLK: i32 = 0x0203;
const WM_RBUTTONUP: i32 = 0x0205;
const WM_NCDESTROY: u32 = 0x0082;
const WM_USER: u32 = 0x0400;

thread_local! {
    static JOURNAL: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn note(line: String) {
    JOURNAL.with_borrow_mut(|j| j.push(line));
}

fn journal() -> Vec<String> {
    JOURNAL.take()
}

fn anchor(x: i16, y: i16) -> WPARAM {
    ((y as u16 as usize) << 16) | x as u16 as usize
}

/// 版 4 の `lParam`（下位が知らせ・上位がアイコンの番号）。
fn event(code: i32, uid: u16) -> LPARAM {
    ((uid as isize) << 16) | code as u16 as isize
}

unsafe extern "system" fn original(_: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    note(format!("original {msg} {wparam} {lparam}"));
    ORIGINAL_ANSWER
}

/// 元の処理と列の汲み先を代役にして、差し替えた後の形にする。
fn adopted_with_doubles() {
    ADOPTED.set(Some(Adopted {
        original: Some(original),
        taskbar_created: TASKBAR_CREATED,
    }));
    tray::install(|input| note(format!("{input:?}")));
}

fn send(msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the doubles never touch the window handle, and no handled path reads it.
    unsafe { receiver_proc(null_mut(), msg, wparam, lparam) }
}

fn callback(click: Click) -> String {
    format!(
        "{:?}",
        TrayInput::Callback {
            message: ICON_MESSAGE,
            click
        }
    )
}

fn install_body() -> mpsc::Receiver<Event> {
    let (_jobs_tx, jobs) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    BODY.set(Some(Body {
        jobs,
        events: EventSender(tx),
        stop: Arc::new(AtomicBool::new(false)),
        waker: Arc::new(OnceLock::new()),
        icon: NotifyIconSource {
            ico_bytes: &[],
            ico_path: Default::default(),
            tooltip: String::new(),
        },
        tray: TraySource {
            standard_icon: 0,
            decode: |_| Err(String::new()),
        },
        menu_pictures: PictureSource {
            resolve: |dir, file| Ok(dir.join(file)),
            decode: |_| Err(String::new()),
        },
        startup: None,
        ready: false,
        exiting: false,
        failure: None,
    }));
    rx
}

/// 上流の受ける窓と同じ題の、見えない窓。
struct Hidden(HWND);

impl Hidden {
    fn titled(title: PCWSTR) -> Self {
        // SAFETY: "STATIC" is a system class and every pointer is null or a static
        // NUL-terminated string; the window is never shown.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW as u32,
                w!("STATIC"),
                title,
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(PCWSTR::null()),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        Self(hwnd)
    }

    fn alive(&self) -> bool {
        // SAFETY: IsWindow accepts any handle value.
        unsafe { IsWindow(self.0) }.as_bool()
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // SAFETY: the window was created by this thread; destroying it twice only fails.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn missing_records(
    events: &[log_capture_kit::CapturedEvent],
) -> Vec<&log_capture_kit::CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("tray_receiver_missing"))
        .collect()
}

#[test]
fn a_left_click_reads_as_activate() {
    assert_eq!(
        read_click(anchor(100, 200), event(NIN_SELECT, 2)),
        Some(Click::Activate)
    );
}

#[test]
fn enter_and_space_read_as_activate() {
    assert_eq!(
        read_click(anchor(0, 0), event(NIN_KEYSELECT, 3)),
        Some(Click::Activate)
    );
}

#[test]
fn a_right_click_reads_as_menu_at_the_anchor() {
    assert_eq!(
        read_click(anchor(1800, 1060), event(WM_CONTEXTMENU, 2)),
        Some(Click::Menu(ScreenPoint { x: 1800, y: 1060 }))
    );
}

#[test]
fn anchors_on_monitors_left_of_or_above_the_primary_are_negative() {
    assert_eq!(
        read_click(anchor(-10, -20), event(WM_CONTEXTMENU, 2)),
        Some(Click::Menu(ScreenPoint { x: -10, y: -20 }))
    );
}

#[test]
fn a_double_click_and_the_raw_mouse_messages_are_dropped() {
    for code in [
        WM_LBUTTONDBLCLK,
        WM_LBUTTONDOWN,
        WM_LBUTTONUP,
        WM_RBUTTONUP,
        0,
    ] {
        assert_eq!(read_click(anchor(5, 5), event(code, 2)), None, "{code:#x}");
    }
}

#[test]
fn the_anchor_ends_inside_the_work_area_wherever_the_taskbar_is() {
    let cases = [
        ("bottom", (0, 0, 1920, 1032), (1800, 1060), (1800, 1031)),
        ("top", (0, 48, 1920, 1080), (1800, 20), (1800, 48)),
        ("left", (48, 0, 1920, 1080), (20, 1000), (48, 1000)),
        ("right", (0, 0, 1872, 1080), (1900, 1000), (1871, 1000)),
        ("corner", (0, 0, 1872, 1032), (1900, 1079), (1871, 1031)),
        (
            "left monitor",
            (-1920, 0, 0, 1032),
            (-100, 1060),
            (-100, 1031),
        ),
        ("inside", (0, 0, 1920, 1032), (640, 480), (640, 480)),
    ];
    for (name, (left, top, right, bottom), at, expected) in cases {
        let got = clamp_to_work_area(
            ScreenPoint { x: at.0, y: at.1 },
            RECT {
                left,
                top,
                right,
                bottom,
            },
        );
        assert_eq!((got.x, got.y), expected, "{name}");
        assert!(
            (left..right).contains(&got.x) && (top..bottom).contains(&got.y),
            "{name}"
        );
    }
}

#[test]
fn icon_callbacks_are_queued_in_order_and_never_reach_the_original() {
    adopted_with_doubles();
    let answers = [
        send(ICON_MESSAGE, anchor(1, 1), event(NIN_SELECT, 2)),
        // A shell that sends Enter twice gets both taken.
        send(ICON_MESSAGE, 0, event(NIN_KEYSELECT, 2)),
        send(ICON_MESSAGE, 0, event(NIN_KEYSELECT, 2)),
        send(ICON_MESSAGE, anchor(1, 1), event(WM_LBUTTONDBLCLK, 2)),
    ];
    assert_eq!(answers, [0; 4]);
    assert_eq!(journal(), vec![callback(Click::Activate); 3]);
}

#[test]
fn a_right_click_is_queued_with_a_point_inside_a_work_area() {
    adopted_with_doubles();
    send(
        ICON_MESSAGE,
        anchor(30_000, 30_000),
        event(WM_CONTEXTMENU, 2),
    );
    let raw = ScreenPoint {
        x: 30_000,
        y: 30_000,
    };
    let expected = work_area_at(raw).map_or(raw, |work| clamp_to_work_area(raw, work));
    assert_eq!(journal(), [callback(Click::Menu(expected))]);
    if let Some(work) = work_area_at(raw) {
        assert_ne!(expected, raw);
        assert!((work.left..work.right).contains(&expected.x));
        assert!((work.top..work.bottom).contains(&expected.y));
    }
}

#[test]
fn a_shell_restart_is_queued_and_kept_from_the_original() {
    adopted_with_doubles();
    assert_eq!(send(TASKBAR_CREATED, 0, 0), 0);
    assert_eq!(journal(), [format!("{:?}", TrayInput::ShellRestarted)]);
}

#[test]
fn display_messages_queue_a_rescale_and_still_reach_the_original() {
    adopted_with_doubles();
    for (msg, why) in [
        (WM_DISPLAYCHANGE, "display_change"),
        (WM_DPICHANGED, "dpi_changed"),
        (WM_SETTINGCHANGE, "setting_change"),
    ] {
        assert_eq!(send(msg as u32, 5, 6), ORIGINAL_ANSWER);
        assert_eq!(
            journal(),
            [
                format!("{:?}", TrayInput::Rescale { why }),
                format!("original {msg} 5 6"),
            ]
        );
    }
}

#[test]
fn only_the_retry_timer_is_taken() {
    adopted_with_doubles();
    assert_eq!(send(WM_TIMER as u32, RETRY_TIMER, 0), 0);
    assert_eq!(send(WM_TIMER as u32, RETRY_TIMER + 1, 0), ORIGINAL_ANSWER);
    assert_eq!(
        journal(),
        [
            format!("{:?}", TrayInput::RetryDue),
            format!("original {} {} 0", WM_TIMER, RETRY_TIMER + 1),
        ]
    );
}

#[test]
fn other_messages_go_to_the_original_untouched() {
    adopted_with_doubles();
    // The upstream icon's own callback number is not one the table hands out.
    for (msg, wparam, lparam) in [(WM_USER + 1, 11, 22), (0, 0, 0), (WM_NCDESTROY, 3, -4)] {
        assert_eq!(send(msg, wparam, lparam), ORIGINAL_ANSWER);
        assert_eq!(journal(), [format!("original {msg} {wparam} {lparam}")]);
    }
}

#[test]
fn destroying_the_window_clears_the_icons_before_the_original_sees_it() {
    adopted_with_doubles();
    assert_eq!(send(WM_DESTROY as u32, 0, 0), ORIGINAL_ANSWER);
    assert_eq!(
        journal(),
        [
            format!("{:?}", TrayInput::Clear),
            format!("original {WM_DESTROY} 0 0"),
        ]
    );
}

#[test]
fn a_close_request_becomes_one_notice_and_is_kept_from_the_original() {
    adopted_with_doubles();
    let rx = install_body();
    assert_eq!(send(WM_CLOSE as u32, 0, 0), 0);
    assert_eq!(
        rx.try_recv().ok(),
        Some(Event::Notice(Notice::CloseRequested {
            window: HiddenWindow::IconReceiver
        }))
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(journal(), Vec::<String>::new());
    BODY.set(None);
}

#[test]
fn inputs_queued_while_draining_are_run_in_order_by_the_running_drain() {
    tray::install(|input| {
        note(format!("begin {input:?}"));
        if input == TrayInput::ShellRestarted {
            tray::push(TrayInput::RetryDue);
            tray::push(TrayInput::Clear);
            tray::drain();
            note("nested drain returned".into());
        }
        note(format!("end {input:?}"));
    });
    tray::push(TrayInput::ShellRestarted);
    tray::push(TrayInput::HideUpstream);
    tray::drain();
    assert_eq!(
        journal(),
        [
            "begin ShellRestarted",
            "nested drain returned",
            "end ShellRestarted",
            "begin HideUpstream",
            "end HideUpstream",
            "begin RetryDue",
            "end RetryDue",
            "begin Clear",
            "end Clear",
        ]
    );
    tray::drain();
    assert_eq!(journal(), Vec::<String>::new());
}

#[test]
fn inputs_with_no_table_are_dropped_and_do_not_come_back() {
    tray::push(TrayInput::RetryDue);
    tray::drain();
    tray::install(|input| note(format!("{input:?}")));
    tray::drain();
    assert_eq!(journal(), Vec::<String>::new());
    tray::push(TrayInput::Clear);
    tray::uninstall();
    tray::drain();
    assert_eq!(journal(), Vec::<String>::new());
}

#[test]
fn the_one_receiving_window_is_adopted_and_survives_a_close_request() {
    let window = Hidden::titled(w!("windows-notifyicon"));
    let _other = Hidden::titled(w!("something-else"));
    tray::install(|input| note(format!("{input:?}")));
    let rx = install_body();

    assert_eq!(adopt(), Ok(window.0));
    // SAFETY: `window.0` is a live window of this thread, now running `receiver_proc`.
    assert_eq!(unsafe { receiver_proc(window.0, WM_CLOSE as u32, 0, 0) }, 0);
    assert!(window.alive());
    assert_eq!(
        rx.try_recv().ok(),
        Some(Event::Notice(Notice::CloseRequested {
            window: HiddenWindow::IconReceiver
        }))
    );
    // The title is read by a message the receiver does not handle.
    assert_eq!(titled_windows().len(), 1);

    assert_eq!(
        adopt(),
        Ok(window.0),
        "adopting again keeps the first original"
    );
    assert_eq!(titled_windows().len(), 1);

    drop(window);
    assert_eq!(journal(), [format!("{:?}", TrayInput::Clear)]);
    BODY.set(None);
}

#[test]
fn no_receiving_window_is_recorded_and_returned() {
    let _other = Hidden::titled(w!("something-else"));
    let (result, events) = capture(adopt);
    assert!(result.is_err(), "{result:?}");
    let hit = missing_records(&events);
    assert_eq!(hit.len(), 1, "{events:?}");
    assert_eq!(hit[0].level, tracing::Level::ERROR);
    assert_eq!(hit[0].field("found"), Some("0"));
}

#[test]
fn two_receiving_windows_are_recorded_and_neither_is_touched() {
    let first = Hidden::titled(w!("windows-notifyicon"));
    let second = Hidden::titled(w!("windows-notifyicon"));
    let (result, events) = capture(adopt);
    assert!(result.is_err(), "{result:?}");
    let hit = missing_records(&events);
    assert_eq!(hit.len(), 1, "{events:?}");
    assert_eq!(hit[0].level, tracing::Level::ERROR);
    assert_eq!(hit[0].field("found"), Some("2"));
    // An untouched window still closes by the default handling.
    for window in [&first, &second] {
        // SAFETY: the window is alive and owned by this thread.
        unsafe { crate::bindings::DefWindowProcW(window.0, WM_CLOSE as u32, 0, 0) };
        assert!(!window.alive());
    }
}
