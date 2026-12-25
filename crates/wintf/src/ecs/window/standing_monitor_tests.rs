use bevy_ecs::prelude::World;
use bevy_ecs::system::RunSystemOnce;

use super::fake_desktop::{FakeDesktop, FakeMonitor};
use super::*;
use crate::api::with_test_window;
use crate::bindings::{MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, WS_POPUP};
use crate::ecs::types::{InsetsPx, Point, RectI, SizeI};
use crate::ecs::window::{
    SetWindowPosCommand, Window, WindowHandle, WindowInsets, WindowPos, apply_window_insets,
    flush_window_pos_commands, insets_double,
};
use crate::win_style::SetWindowPosFlags;

const HOME: usize = 1;
const NEIGHBOUR: usize = 2;
const NONE: InsetsPx = InsetsPx {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
};
/// 家の画面に立つ窓の面積の半分より多くを、隣の画面へ載せる余白。
const WIDE: InsetsPx = InsetsPx { right: 500, ..NONE };
const NARROW: InsetsPx = InsetsPx { right: 10, ..NONE };

/// 答えの組: 属するモニタ（無ければ 0）、[`standing_dpi`]、[`dpi_after_move`]。
type Answers = (usize, Option<u16>, Option<u16>);

/// 家（192・x が 0〜300）と隣（144・x が 300 から）の画面に、100×100 の出していない窓を x へ置いて尋ねる。
fn ask(x: i32, insets: InsetsPx, window_dpi: u32, home_dpi: Option<u32>) -> Answers {
    with_test_window(0, WS_POPUP, None, |hwnd| {
        let monitor = |handle, left, right, dpi| FakeMonitor {
            handle,
            bounds: RectI {
                left,
                top: 0,
                right,
                bottom: 1000,
            },
            dpi,
        };
        fake_desktop::set(Some(FakeDesktop {
            monitors: vec![
                monitor(HOME, 0, 300, home_dpi),
                monitor(NEIGHBOUR, 300, 2000, Some(144)),
            ],
            window_on: HOME,
            window_dpi,
        }));
        let handle = WindowHandle::new(hwnd);
        let mut world = World::new();
        world.spawn((
            Window::default(),
            handle,
            WindowPos::new()
                .with_position(Point::new(x, 100))
                .with_size(SizeI::new(100, 100)),
            WindowInsets(insets),
        ));
        world.run_system_once(apply_window_insets).unwrap();
        SetWindowPosCommand::enqueue(SetWindowPosCommand::new(
            handle,
            x,
            100,
            100,
            100,
            SetWindowPosFlags(0),
            None,
        ));
        flush_window_pos_commands();
        let answers = (
            monitor_of(hwnd, MONITOR_DEFAULTTONULL as u32) as usize,
            standing_dpi(hwnd).map(|dpi| dpi.dpi_x),
            dpi_after_move(hwnd).map(|dpi| dpi.dpi_y),
        );
        fake_desktop::set(None);
        insets_double::clear_tables();
        answers
    })
}

#[test]
fn a_window_without_insets_keeps_the_answers_of_the_os() {
    assert_eq!(ask(100, NONE, 192, Some(192)), (HOME, None, None));
    assert_eq!(ask(260, NONE, 192, Some(192)), (NEIGHBOUR, None, None));
}

#[test]
fn insets_alone_on_the_neighbour_keep_the_monitor_of_the_standing_rect() {
    let home = (HOME, Some(192), Some(192));
    assert_eq!(ask(100, WIDE, 192, Some(192)), home);
    assert_eq!(ask(100, WIDE, 144, Some(192)), home);
}

#[test]
fn on_the_same_monitor_the_window_dpi_is_taken_once_the_os_has_switched_it() {
    assert_eq!(ask(100, NARROW, 192, Some(192)), (HOME, None, Some(192)));
    assert_eq!(ask(100, NARROW, 144, Some(192)), (HOME, None, None));
    assert_eq!(ask(400, WIDE, 144, Some(192)), (NEIGHBOUR, None, Some(144)));
}

#[test]
fn an_unreadable_monitor_dpi_gives_no_answer() {
    assert_eq!(ask(100, WIDE, 144, None), (HOME, None, None));
    assert_eq!(ask(100, NARROW, 192, None), (HOME, None, None));
}

#[test]
fn a_standing_rect_off_the_screens_has_no_monitor_even_if_the_insets_reach_one() {
    assert_eq!(ask(-300, WIDE, 192, Some(192)).0, 0);
}

/// 差し替えの無い本番の読みが、見つからないモニタを失敗として答えること。
#[test]
fn the_real_reads_answer_for_the_nearest_monitor_and_fail_for_none() {
    crate::runtime::ensure_process_dpi_awareness();
    let rect = RectI {
        left: 10,
        top: 10,
        right: 20,
        bottom: 20,
    };
    let monitor = os::monitor_from_rect(rect, MONITOR_DEFAULTTONEAREST as u32);
    assert!(!monitor.is_null());
    assert!(os::monitor_dpi(monitor).is_some_and(|dpi| dpi >= 96));
    assert_eq!(os::monitor_dpi(std::ptr::null_mut()), None);
}
