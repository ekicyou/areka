//! 余白で広げた窓でも、立つ矩形とその画面を答えることのテスト（窓は見せない）。
//!
//! 立つ矩形の表はプロセスで 1 つなので、偽の取っ手はテストごとに別の値にする。

use std::cell::Cell;
use std::sync::Mutex;

use areka_sylphya::parse_dotted;
use bevy_ecs::system::RunSystemOnce;
use wintf::ecs::window::{
    WindowInsets, apply_window_insets, drain_window_pos_commands, insets_double,
};
use wintf::ecs::{InsetsPx, Point, SizeI, Window, WindowPos};

use super::*;
use crate::ghost_session::ghost_session_scope_monitor::{
    MonitorPart, MonitorReading, ScopeMonitorSource,
};

const STANDING: ScreenRect = ScreenRect {
    left: 100,
    top: 200,
    right: 400,
    bottom: 700,
};
const INSETS: InsetsPx = InsetsPx {
    left: 11,
    top: 22,
    right: 33,
    bottom: 44,
};
const WIDENED: ScreenRect = ScreenRect {
    left: 89,
    top: 178,
    right: 433,
    bottom: 744,
};

/// `STANDING` に立つ窓へ余白を当て、本番と同じ流しを OS 抜きで通す。
fn widen(key: WindowKey) {
    let mut world = World::new();
    world.spawn((
        Window::default(),
        WindowHandle::from_raw(key.0 as *mut _),
        WindowPos {
            position: Some(Point::new(STANDING.left, STANDING.top)),
            size: Some(SizeI::new(
                STANDING.right - STANDING.left,
                STANDING.bottom - STANDING.top,
            )),
            ..Default::default()
        },
        WindowInsets(INSETS),
    ));
    world.run_system_once(apply_window_insets).unwrap();
    let flushed = insets_double::flush_without_os(&drain_window_pos_commands());
    let os = flushed.last().expect("余白の指令が流れた").expanded;
    assert_eq!(
        (os.left, os.top, os.right, os.bottom),
        (WIDENED.left, WIDENED.top, WIDENED.right, WIDENED.bottom)
    );
}

/// 余白のある窓は、別のスレッドから読んでも OS に聞かずに立つ矩形を答える。
#[test]
fn a_widened_window_answers_its_standing_rect_from_another_thread() {
    let key = WindowKey(0x52a0_0010);
    widen(key);
    let answer =
        std::thread::spawn(move || window_rect(key, |_| panic!("立つ矩形があるのに OS に聞いた")))
            .join();
    insets_double::clear_tables();
    assert_eq!(answer.unwrap(), Some(STANDING));
}

/// 立つ矩形が無いと見てから OS を読むまでに初めての余白が当たっても、広げた矩形を答えない。
#[test]
fn the_first_insets_landing_between_the_two_reads_do_not_leak_the_widened_rect() {
    let key = WindowKey(0x52a0_0020);
    let answer = window_rect(key, |key| {
        widen(key);
        Some(WIDENED)
    });
    insets_double::clear_tables();
    assert_eq!(answer, Some(STANDING));
}

/// 余白の無い窓は OS の答えのままで、OS に聞くのは 1 回だけ。読めない窓は値なし。
#[test]
fn a_window_without_insets_answers_what_the_os_says_from_one_read() {
    let key = WindowKey(0x52a0_0030);
    for os in [Some(WIDENED), None] {
        let reads = Cell::new(0);
        let answer = window_rect(key, |_| {
            reads.set(reads.get() + 1);
            os
        });
        assert_eq!((answer, reads.get()), (os, 1));
    }
}

/// 最小化した窓は、余白の有無によらず OS の答え（画面の外の小さい矩形）のまま。
#[test]
fn a_minimized_window_answers_the_os_rect_even_with_insets() {
    use crate::bindings::{
        CreateWindowExW, DestroyWindow, GWL_STYLE, GetWindowLongPtrW, HWND_MESSAGE, IsIconic,
        SetWindowLongPtrW, WS_MINIMIZE,
    };
    use std::ptr::null_mut;
    use windows_core::w;

    let tiny = ScreenRect {
        left: -32000,
        top: -32000,
        right: -31840,
        bottom: -31972,
    };
    // SAFETY: Win32 境界。画面に出ないメッセージ専用の窓を、このスレッドで作る。
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            w!("Static"),
            w!("scope-rect-minimized"),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    assert!(!hwnd.is_null(), "CreateWindowExW");
    let key = WindowKey(hwnd as isize);
    widen(key);
    let before = window_rect(key, |_| Some(tiny));
    // SAFETY: Win32 境界。このテストが作った窓の印を書き換えて読み、壊す。窓は見せない。
    let iconic = unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_MINIMIZE as isize);
        IsIconic(hwnd)
    };
    let minimized = window_rect(key, |_| Some(tiny));
    insets_double::clear_tables();
    // SAFETY: 同じ窓を、作ったスレッドで壊す。
    let _ = unsafe { DestroyWindow(hwnd) };
    assert!(iconic.as_bool(), "最小化の印が付いた");
    assert_eq!((before, minimized), (Some(STANDING), Some(tiny)));
}

/// 矩形と属するモニタの答えが、余白の有無で同じ文字列になる。
#[test]
fn rect_and_monitor_answers_are_the_same_with_and_without_insets() {
    let (plain, widened) = (WindowKey(0x52a0_0040), WindowKey(0x52a0_0050));
    let table = Arc::new(RwLock::new(ScopeWindowTable(
        [plain, widened]
            .into_iter()
            .enumerate()
            .map(|(scope, key)| {
                let keys = ScopeWindowKeys {
                    character: Some(key),
                    balloon: Some(key),
                };
                (scope, keys)
            })
            .collect(),
    )));
    let read_rect: WindowRectFn = Arc::new(move |key| {
        window_rect(key, |key| {
            Some(if key == widened { WIDENED } else { STANDING })
        })
    });
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    // 広げた矩形だけが届く隣のモニタを持つ偽の画面。
    let read_monitor: crate::ghost_session::ghost_session_scope_monitor::MonitorOfRectFn =
        Arc::new(move |rect| {
            log.lock().unwrap().push(rect);
            let neighbour = rect.left < STANDING.left;
            let screen = ScreenRect {
                left: if neighbour { -1900 } else { 100 },
                top: 0,
                right: if neighbour { 100 } else { 2000 },
                bottom: 1000,
            };
            Some(MonitorReading {
                rect: screen,
                work: screen,
                primary: !neighbour,
                bpp: Some(if neighbour { 16 } else { 32 }),
            })
        });
    let mut sources: Vec<(String, Box<dyn PullSource>)> = Vec::new();
    for (name, target, part) in [
        ("scope(*).rect", RectTarget::Character, RectPart::Whole),
        (
            "balloon.scope(*).rect",
            RectTarget::Balloon,
            RectPart::Whole,
        ),
        ("balloon.scope(*).x", RectTarget::Balloon, RectPart::Left),
        ("balloon.scope(*).y", RectTarget::Balloon, RectPart::Top),
    ] {
        let source = ScopeRectSource::new(target, part, table.clone(), read_rect.clone());
        sources.push((name.to_string(), Box::new(source)));
    }
    for (leaf, part) in [
        ("rect", MonitorPart::Rect),
        ("work", MonitorPart::Work),
        ("primary", MonitorPart::Primary),
        ("bpp", MonitorPart::Bpp),
    ] {
        let source =
            ScopeMonitorSource::new(part, table.clone(), read_rect.clone(), read_monitor.clone());
        sources.push((format!("scope(*).currentmonitor.{leaf}"), Box::new(source)));
    }

    widen(widened);
    let answers: Vec<_> = sources
        .iter()
        .map(|(name, source)| {
            [0, 1].map(|scope| {
                let name = format!("currentghost.{name}").replace('*', &scope.to_string());
                source.read(&parse_dotted(&name).unwrap())
            })
        })
        .collect();
    insets_double::clear_tables();

    for ((name, _), [without, with]) in sources.iter().zip(&answers) {
        assert!(without.is_some(), "{name}");
        assert_eq!(with, without, "{name}");
    }
    assert_eq!(answers[0][1].as_deref(), Some("100,200,400,700"));
    assert_eq!(*asked.lock().unwrap(), [STANDING; 8]);
}
