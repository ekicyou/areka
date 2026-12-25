//! 余白を流した後の OS の答えと、立つ矩形・ほかの窓の枠の読みを、自分の窓で確かめる。
//!
//! 枠は `WS_VISIBLE` の窓でだけ読まれるので、枠を読むテストだけが窓を出す。

use super::insets_double::clear_tables;
use super::*;
use crate::api::with_test_window;
use crate::bindings::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOWMINNOACTIVE, ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};
use crate::ecs::types::SizeI;
use crate::ecs::window::{
    LookRequest, OtherWindows, WindowFacts, WindowId, flush_window_pos_commands,
};
use crate::ecs::world::{EcsWorld, UISetup};

const EX: u32 = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as u32;
const INSETS: InsetsPx = InsetsPx {
    left: 1,
    top: 20,
    right: 30,
    bottom: 40,
};

/// `insets` を付けた窓 1 枚の世界を作り、窓の段と流しを 1 回ずつ回す。
fn land(hwnd: HWND, standing: RectI, insets: InsetsPx) {
    // 見た目の枠は物理 px、窓の矩形はプロセスの DPI の扱いに従うので、先にそろえる。
    crate::runtime::ensure_process_dpi_awareness();
    let mut ecs = EcsWorld::new();
    ecs.world_mut().spawn((
        Window::default(),
        WindowPos::new()
            .with_position(Point::new(standing.left, standing.top))
            .with_size(SizeI::new(
                standing.right - standing.left,
                standing.bottom - standing.top,
            )),
        WindowHandle::new(hwnd),
        WindowInsets(insets),
    ));
    ecs.world_mut().run_schedule(UISetup);
    flush_window_pos_commands();
}

fn facts(hwnd: HWND) -> WindowFacts {
    let id = WindowId(hwnd as isize);
    OtherWindows::win32()
        .look(LookRequest {
            ids: &[id],
            titles: false,
            needs_exe: |_| false,
        })
        .windows
        .into_iter()
        .find(|facts| facts.id == id)
        .expect("頼んだ窓の行が在るはず")
}

/// 仮想画面の矩形。
fn virtual_screen() -> RectI {
    // SAFETY: Win32 境界。決まった番号の値を読むだけ。
    let read = |index| unsafe { GetSystemMetrics(index) };
    rect_at(
        read(SM_XVIRTUALSCREEN),
        read(SM_YVIRTUALSCREEN),
        read(SM_CXVIRTUALSCREEN),
        read(SM_CYVIRTUALSCREEN),
    )
}

/// 流した後の OS の矩形が立つ矩形 ＋ 余白で、立つ矩形は動かず、出していない窓に枠は無いか。
fn check(standing: RectI, insets: InsetsPx) {
    with_test_window(EX, WS_POPUP, None, |hwnd| {
        land(hwnd, standing, insets);
        let os = read_back_window_rect(hwnd).expect("自分の窓の矩形は読める");
        assert_eq!(
            os,
            RectI {
                left: standing.left - insets.left,
                top: standing.top - insets.top,
                right: standing.right + insets.right,
                bottom: standing.bottom + insets.bottom,
            }
        );
        let window = WindowHandle::new(hwnd);
        assert_eq!(standing_rect(window), Some(standing));
        assert_eq!(facts(hwnd).frame, None);

        receive(
            hwnd,
            &WINDOWPOS {
                x: os.left,
                y: os.top,
                cx: os.right - os.left,
                cy: os.bottom - os.top,
                ..Default::default()
            },
        );
        assert_eq!(standing_rect(window), Some(standing));
        clear_tables();
    });
}

#[test]
fn the_os_holds_the_widened_rect_and_the_table_keeps_the_standing_rect() {
    check(rect_at(100, 200, 60, 80), INSETS);
}

#[test]
fn insets_reaching_outside_the_screens_do_not_move_the_standing_rect() {
    crate::runtime::ensure_process_dpi_awareness();
    let screen = virtual_screen();
    let insets = InsetsPx {
        left: 301,
        top: 402,
        right: 503,
        bottom: 604,
    };
    check(rect_at(screen.left, screen.top, 60, 80), insets);
    check(
        rect_at(screen.right - 60, screen.bottom - 80, 60, 80),
        insets,
    );
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_the_frame_of_a_shown_window_is_its_standing_rect_and_minimizing_takes_it_away() {
    with_test_window(EX, WS_POPUP | WS_VISIBLE as u32, None, |hwnd| {
        let standing = rect_at(100, 200, 60, 80);
        land(hwnd, standing, INSETS);
        assert_eq!(facts(hwnd).frame, Some(standing));

        // SAFETY: Win32 境界。自分で作った窓を最小化するだけ。
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWMINNOACTIVE) };
        let minimized = facts(hwnd);
        assert!(minimized.visible && minimized.minimized, "{minimized:?}");
        assert_eq!(minimized.frame, None);
        clear_tables();
    });
}
