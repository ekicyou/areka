use std::cell::Cell;

use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::bindings::{POINT, WM_APP, WM_CLOSE};
use crate::reactor_thread::window::tests::{Hidden, primary_work_area};

const TEXT: (f64, f64) = (480.0, 320.0);
const SETTINGS: (f64, f64) = (480.0, 240.0);
const ORIGINAL_RESULT: LRESULT = 77;

const fn point(x: i32, y: i32) -> POINT {
    POINT { x, y }
}

// Larger than any minimum here, so a procedure that takes the larger of the two is caught.
const ORIGINAL_ANSWER: MINMAXINFO = MINMAXINFO {
    ptReserved: point(1, 2),
    ptMaxSize: point(3, 4),
    ptMaxPosition: point(5, 6),
    ptMinTrackSize: point(30_000, 30_001),
    ptMaxTrackSize: point(7, 8),
};

thread_local! {
    static OPEN_AT_CLOSE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// 差し替える前の窓の処理の代わり。`WM_APP` では、処理の中で同じ窓の最小を尋ね直す。
unsafe extern "system" fn original_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg as i32 {
        WM_GETMINMAXINFO => {
            // SAFETY: the tests pass a live MINMAXINFO.
            unsafe { *(lparam as *mut MINMAXINFO) = ORIGINAL_ANSWER };
            ORIGINAL_RESULT
        }
        // Not handed to DefWindowProcW, which would destroy the window.
        WM_CLOSE => {
            OPEN_AT_CLOSE.set(Some(is_open(hwnd)));
            ORIGINAL_RESULT
        }
        // SAFETY: the tests pass a live MINMAXINFO with WM_APP too.
        WM_APP => unsafe { minimum_proc(hwnd, WM_GETMINMAXINFO as UINT, wparam, lparam) },
        // SAFETY: the arguments are the ones the system passed.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn window() -> Hidden {
    let work = primary_work_area();
    let window = Hidden::at(RECT {
        left: work.left + 20,
        top: work.top + 20,
        right: work.left + 320,
        bottom: work.top + 220,
    });
    // SAFETY: the window is alive and `original_proc` lives as long as the process.
    let previous = unsafe {
        SetWindowLongPtrW(
            window.0,
            GWLP_WNDPROC,
            original_proc as *const () as usize as _,
        )
    };
    assert_ne!(previous, 0);
    window
}

fn ask(hwnd: HWND, msg: i32) -> (LRESULT, MINMAXINFO) {
    let mut info = MINMAXINFO::default();
    // SAFETY: `info` is alive and writable for the call.
    let result = unsafe { minimum_proc(hwnd, msg as UINT, 0, &raw mut info as LPARAM) };
    (result, info)
}

fn answer(hwnd: HWND) -> POINT {
    ask(hwnd, WM_GETMINMAXINFO).1.ptMinTrackSize
}

fn expected(hwnd: HWND, minimum: (f64, f64)) -> POINT {
    // SAFETY: the window is alive and the metrics are system values.
    let (dpi, border) = unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let metric = |index| GetSystemMetricsForDpi(index, dpi);
        (dpi, metric(SM_CXSIZEFRAME) + metric(SM_CXPADDEDBORDER))
    };
    let work = primary_work_area();
    let size = (work.right - work.left, work.bottom - work.top);
    let (x, y) = minimum_track(minimum, dpi, border, size);
    point(x, y)
}

fn records<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

#[test]
fn a_kept_window_answers_its_minimum_and_leaves_the_rest_to_the_original() {
    let window = window();
    assert_eq!(keep_minimum("text", window.0, TEXT), None);
    let answered = MINMAXINFO {
        ptMinTrackSize: expected(window.0, TEXT),
        ..ORIGINAL_ANSWER
    };
    assert_eq!(ask(window.0, WM_GETMINMAXINFO), (ORIGINAL_RESULT, answered));
    assert_eq!(
        ask(window.0, WM_APP),
        (ORIGINAL_RESULT, answered),
        "asked again from inside the original procedure"
    );
}

#[test]
fn a_minimum_larger_than_the_work_area_is_answered_as_the_work_area() {
    let window = window();
    assert_eq!(keep_minimum("text", window.0, (90_000.0, 90_000.0)), None);
    let work = primary_work_area();
    assert_eq!(
        answer(window.0),
        point(work.right - work.left, work.bottom - work.top)
    );
}

#[test]
fn each_window_keeps_its_own_minimum_until_it_is_destroyed() {
    let (text, settings) = (window(), window());
    assert_eq!(keep_minimum("text", text.0, TEXT), None);
    assert_eq!(keep_minimum("settings", settings.0, SETTINGS), None);
    assert_ne!(expected(text.0, TEXT), expected(settings.0, SETTINGS));
    assert_eq!(answer(text.0), expected(text.0, TEXT));
    assert_eq!(answer(settings.0), expected(settings.0, SETTINGS));

    let gone = text.0;
    let (_, events) = capture(|| drop(text));
    let released = records(&events, "reactor_window_minimum_released");
    assert_eq!(released.len(), 1, "{events:?}");
    assert_eq!(released[0].level, tracing::Level::DEBUG);
    assert_eq!(released[0].field_str("kind"), Some("text"));
    let left = with_kept(|kept| kept.keys().copied().collect::<Vec<_>>());
    assert_eq!(left, Some(vec![settings.0]));
    assert_eq!(answer(gone), point(0, 0), "no record, no answer");
    assert_eq!(answer(settings.0), expected(settings.0, SETTINGS));
}

#[test]
fn keeping_the_same_window_again_replaces_only_the_minimum() {
    let window = window();
    assert_eq!(keep_minimum("text", window.0, TEXT), None);
    assert_eq!(keep_minimum("text", window.0, SETTINGS), None);
    assert_eq!(
        ask(window.0, WM_GETMINMAXINFO),
        (
            ORIGINAL_RESULT,
            MINMAXINFO {
                ptMinTrackSize: expected(window.0, SETTINGS),
                ..ORIGINAL_ANSWER
            }
        )
    );
}

#[test]
fn a_destroyed_window_gives_the_minimum_back_and_is_recorded() {
    let window = window();
    let gone = window.0;
    drop(window);
    let (minimum, events) = capture(|| keep_minimum("settings", gone, SETTINGS));
    assert_eq!(minimum, Some(SETTINGS));
    let failed = records(&events, "reactor_window_minimum_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, tracing::Level::WARN);
    assert_eq!(failed[0].field_str("kind"), Some("settings"));
    assert_eq!(failed[0].field_str("step"), Some("install"));
    assert!(failed[0].field_str("error").is_some(), "{events:?}");
    assert_eq!(with_kept(|kept| kept.len()), Some(0));
}

#[test]
fn an_unreadable_scale_leaves_the_original_answer_and_is_recorded_once() {
    let window = window();
    let gone = window.0;
    drop(window);
    with_kept(|kept| {
        kept.insert(
            gone,
            Kept {
                kind: "text",
                minimum: TEXT,
                original: Some(original_proc),
                answer_failed: false,
                closing: false,
            },
        )
    });
    let (answers, events) = capture(|| [ask(gone, WM_GETMINMAXINFO), ask(gone, WM_GETMINMAXINFO)]);
    assert_eq!(answers, [(ORIGINAL_RESULT, ORIGINAL_ANSWER); 2]);
    let failed = records(&events, "reactor_window_minimum_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, tracing::Level::WARN);
    assert_eq!(failed[0].field_str("kind"), Some("text"));
    assert_eq!(failed[0].field_str("step"), Some("answer"));
    assert!(failed[0].field_str("error").is_some(), "{events:?}");
    with_kept(|kept| kept.clear());
}

#[test]
fn a_window_is_no_longer_open_by_the_time_the_original_hears_of_the_close() {
    let (closed, other, unkept) = (window(), window(), window());
    assert_eq!(keep_minimum("text", closed.0, TEXT), None);
    assert_eq!(keep_minimum("text", other.0, TEXT), None);
    assert!(is_open(closed.0));
    assert!(!is_open(unkept.0), "no record");

    assert_eq!(ask(closed.0, WM_CLOSE).0, ORIGINAL_RESULT);
    assert_eq!(OPEN_AT_CLOSE.get(), Some(false));
    assert!(!is_open(closed.0));
    assert!(is_open(other.0));
    assert!(!is_open(unkept.0));
}

#[test]
fn the_minimum_is_given_upstream_only_when_there_is_one() {
    let sized = WindowVisuals::new().client_size(720.0, 640.0);
    assert_eq!(window_visuals((720.0, 640.0), None), sized);
    assert_eq!(
        window_visuals((720.0, 640.0), Some(TEXT)),
        sized.constraints(WindowConstraints {
            min_width: Some(480.0),
            min_height: Some(320.0),
            max_width: None,
            max_height: None,
        })
    );
}
