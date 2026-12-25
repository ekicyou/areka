//! テストが自分で作った窓で、ほかの窓の読みを確かめる。
//!
//! 前面の窓やほかのプロセスの窓も読みの列に入るので、主張は自分の窓の行だけに向ける。

use std::ptr::null_mut;

use bevy_ecs::world::World;
use windows_core::w;

use super::*;
use crate::api::{create_test_window, with_test_window};
use crate::bindings::{
    DWMWA_CLOAK, DestroyWindow, DwmSetWindowAttribute, GetWindowRect, HWND, RECT, SW_MINIMIZE,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WS_BORDER, WS_CAPTION,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

const EX: u32 = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as u32;
const SHOWN: u32 = WS_POPUP | WS_VISIBLE as u32;
/// `with_test_window` が付ける題名。
const TITLE: &str = "wintf-test-window";

fn id(hwnd: HWND) -> WindowId {
    WindowId(hwnd as isize)
}

fn look(ids: &[WindowId], titles: bool, needs_exe: fn(&str) -> bool) -> WindowView {
    look_at_windows(LookRequest {
        ids,
        titles,
        needs_exe,
    })
}

fn facts(hwnd: HWND) -> WindowFacts {
    find(&look(&[id(hwnd)], false, |_| false), hwnd).expect("頼んだ窓の行が在るはず")
}

fn find(view: &WindowView, hwnd: HWND) -> Option<WindowFacts> {
    view.windows.iter().find(|w| w.id == id(hwnd)).cloned()
}

fn resize(hwnd: HWND, width: i32, height: i32) {
    // SAFETY: Win32 境界。自分で作った窓の位置と大きさを変えるだけ。
    unsafe {
        SetWindowPos(
            hwnd,
            null_mut(),
            40,
            40,
            width,
            height,
            (SWP_NOACTIVATE | SWP_NOZORDER) as u32,
        )
    }
    .ok()
    .expect("SetWindowPos");
}

fn outer_rect(hwnd: HWND) -> RectI {
    let mut r = RECT::default();
    // SAFETY: Win32 境界。自分で作った窓の矩形を、呼び出しの間だけ生きる入れ物へ読む。
    unsafe { GetWindowRect(hwnd, &mut r) }
        .ok()
        .expect("GetWindowRect");
    RectI {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_a_shown_window_has_its_visible_frame() {
    // 見た目の枠は物理 px、GetWindowRect はプロセスの DPI の扱いに従うので、先にそろえる。
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(EX, SHOWN, None, |hwnd| {
        resize(hwnd, 30, 20);
        let f = facts(hwnd);
        assert_eq!(f.process, std::process::id());
        assert_eq!(f.class, "Static");
        assert!(f.visible && !f.owned && !f.minimized && !f.cloaked);
        assert_eq!(f.frame, Some(outer_rect(hwnd)));
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_the_frame_leaves_out_the_invisible_resize_border() {
    crate::runtime::ensure_process_dpi_awareness();
    let style = WS_OVERLAPPEDWINDOW as u32 | WS_VISIBLE as u32;
    with_test_window(EX, style, None, |hwnd| {
        resize(hwnd, 300, 200);
        let outer = outer_rect(hwnd);
        let frame = facts(hwnd).frame.expect("見た目の枠が読めるはず");
        assert!(
            outer.left < frame.left && frame.right < outer.right && frame.bottom < outer.bottom,
            "outer={outer:?} frame={frame:?}"
        );
    });
}

#[test]
fn a_hidden_window_has_no_frame() {
    with_test_window(EX, WS_POPUP, None, |hwnd| {
        let f = facts(hwnd);
        assert!(!f.visible);
        assert_eq!(f.frame, None);
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_a_minimized_window_has_no_frame() {
    with_test_window(EX, SHOWN, None, |hwnd| {
        // SAFETY: Win32 境界。自分で作った窓を最小化するだけ。
        let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
        let f = facts(hwnd);
        assert!(f.minimized && f.visible);
        assert_eq!(f.frame, None);
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_a_cloaked_window_has_no_frame() {
    with_test_window(EX, SHOWN, None, |hwnd| {
        let on = BOOL(1);
        // SAFETY: Win32 境界。自分で作った窓を隠すだけ。属性の型は BOOL で、入れ物はその大きさのまま渡す。
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_CLOAK as u32,
                (&raw const on).cast(),
                size_of::<BOOL>() as u32,
            )
        }
        .ok()
        .expect("DwmSetWindowAttribute");
        let f = facts(hwnd);
        assert!(f.cloaked && f.visible);
        assert_eq!(f.frame, None);
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_an_owned_window_has_its_visible_frame() {
    crate::runtime::ensure_process_dpi_awareness();
    with_test_window(EX, SHOWN, None, |owner| {
        with_test_window(EX, SHOWN, Some(owner), |hwnd| {
            resize(hwnd, 30, 20);
            let f = facts(hwnd);
            assert!(f.owned && f.visible && !f.cloaked);
            assert_eq!(f.frame, Some(outer_rect(hwnd)));
            assert!(!facts(owner).owned);
        });
    });
}

#[test]
fn only_a_window_with_every_caption_bit_is_captioned() {
    let caption = WS_CAPTION as u32;
    for (style, captioned) in [
        (WS_POPUP, false),
        (WS_POPUP | WS_BORDER as u32, false),
        (WS_POPUP | caption, true),
    ] {
        with_test_window(EX, style, None, |hwnd| {
            assert_eq!(facts(hwnd).captioned, captioned, "style=0x{style:08X}");
        });
    }
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_titles_are_read_only_when_asked() {
    with_test_window(EX, SHOWN, None, |hwnd| {
        assert_eq!(facts(hwnd).title, None);
        let asked = find(&look(&[], true, |_| false), hwnd);
        assert_eq!(asked.and_then(|f| f.title).as_deref(), Some(TITLE));
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_asking_for_titles_lists_shown_windows_front_to_back() {
    with_test_window(EX, SHOWN, None, |owner| {
        with_test_window(EX, SHOWN, Some(owner), |owned| {
            with_test_window(EX, WS_POPUP, None, |hidden| {
                let ours = |ids: &[WindowId]| -> Vec<WindowId> {
                    look(ids, true, |_| false)
                        .windows
                        .iter()
                        .map(|w| w.id)
                        .filter(|w| [id(owner), id(owned), id(hidden)].contains(w))
                        .collect()
                };
                // 所有された窓は、いつも持ち主より手前に居る。
                assert_eq!(ours(&[]), [id(owned), id(owner)]);
                assert_eq!(
                    ours(&[id(hidden), id(owner)]),
                    [id(owned), id(owner), id(hidden)]
                );
            });
        });
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_a_window_asked_twice_is_read_once() {
    with_test_window(EX, SHOWN, None, |hwnd| {
        let view = look(&[id(hwnd), id(hwnd)], false, |_| false);
        assert_eq!(view.own_process, std::process::id());
        assert_eq!(view.windows.iter().filter(|w| w.id == id(hwnd)).count(), 1);
    });
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_a_dead_or_null_window_is_left_out() {
    let hwnd = create_test_window(EX, SHOWN, None, w!("gone"));
    // SAFETY: Win32 境界。自分で作った窓を壊す。
    unsafe { DestroyWindow(hwnd) }.ok().expect("DestroyWindow");
    for titles in [false, true] {
        let view = look(&[id(hwnd), WindowId(0)], titles, |_| true);
        assert!(find(&view, hwnd).is_none());
        assert!(find(&view, null_mut()).is_none());
    }
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_debug_text_never_shows_the_title() {
    with_test_window(EX, SHOWN, None, |hwnd| {
        let view = look(&[id(hwnd)], true, |_| false);
        let f = find(&view, hwnd).expect("頼んだ窓の行が在るはず");
        assert_eq!(f.title.as_deref(), Some(TITLE));
        assert!(!format!("{f:?}{view:?}").contains(TITLE));
    });
}

#[test]
fn the_exe_name_is_read_only_for_the_classes_that_need_it() {
    let own = std::env::current_exe().expect("current_exe");
    let own = own.file_name().and_then(|n| n.to_str());
    with_test_window(EX, WS_POPUP, None, |hwnd| {
        assert_eq!(facts(hwnd).exe, None);
        // 隠れている窓でも読む。
        let view = look(&[id(hwnd)], false, |class| class == "Static");
        let f = find(&view, hwnd).expect("頼んだ窓の行が在るはず");
        assert_eq!(f.exe.as_deref(), own);
    });
}

#[test]
fn an_unreadable_exe_name_is_none_and_logged() {
    // 番号 0 のプロセスは、どの権限でも開けない。
    let (exe, events) = log_capture_kit::capture(|| exe_of(WindowId(16), "Static", 0));
    assert_eq!(exe, None);
    let lines: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("other_window_exe_unreadable"))
        .collect();
    assert_eq!(lines.len(), 1, "{events:?}");
    assert_eq!(lines[0].field_str("hwnd"), Some("0x10"));
    assert_eq!(lines[0].field_str("class"), Some("Static"));
}

#[test]
fn a_fake_port_can_sit_in_the_world() {
    #[derive(Default)]
    struct Fake(WatchPlan);
    impl OtherWindowPort for Fake {
        fn look(&self, request: LookRequest<'_>) -> WindowView {
            WindowView {
                own_process: 7,
                foreground: request.ids.first().copied(),
                windows: Vec::new(),
            }
        }
        fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError> {
            let changed = self.0 != *plan;
            self.0 = plan.clone();
            Ok(changed)
        }
        fn take_notice(&self) -> Notices {
            Notices {
                facts: self.0.any_window,
                order: self.0.foreground,
            }
        }
    }

    let mut world = World::new();
    world.insert_non_send(OtherWindows::new(Fake::default()));
    let plan = WatchPlan {
        foreground: true,
        ..Default::default()
    };
    let mut port = world.non_send_mut::<OtherWindows>();
    assert_eq!(port.watch(&plan), Ok(true));
    let view = port.look(LookRequest {
        ids: &[WindowId(3)],
        titles: false,
        needs_exe: |_| false,
    });
    assert_eq!(view.foreground, Some(WindowId(3)));
    assert_eq!(
        port.take_notice(),
        Notices {
            facts: false,
            order: true
        }
    );
}
