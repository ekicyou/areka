//! 計画から `HMENU` への写し（[`build`]）の読み戻しテスト。
//!
//! 組み立てた `HMENU` を OS の読み出し API（項目数・識別子・状態・子メニュー・文字列）で
//! 読み戻す。窓もメッセージループも要らず、画面には何も出ない。表示（[`show`]）は
//! 操作を待って止まるのでここからは呼ばない（確認は実機）。
//!
//! 期待値はすべて書き下した値で、[`build`] 自身から導かない。

use windows_core::PWSTR;

use crate::bindings::{
    GetMenuItemCount, GetMenuItemID, GetMenuState, GetMenuStringW, GetSubMenu, MF_BYPOSITION,
    MF_SEPARATOR,
};

use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::layout::layout_tests::{FULL_OUTLINE, full_snapshot};
use crate::menu::plan;

fn item(id: u32, label: &str, enabled: bool, checked: bool) -> PlanEntry {
    PlanEntry::Item {
        icon: None,
        id,
        label: label.to_owned(),
        enabled,
        checked,
    }
}

/// 位置で指した項目の状態。下位 8 ビットが状態の旗、サブメニューなら上位 8 ビットが子の数。
fn state(menu: HMENU, pos: u32) -> u32 {
    // SAFETY: `menu` はこのテストが組み立てて保持している有効なメニューで、範囲外の位置には
    // API が `u32::MAX` を返すだけである。
    unsafe { GetMenuState(menu, pos, MF_BYPOSITION as u32) }
}

fn has(state: u32, flag: i32) -> bool {
    state & flag as u32 != 0
}

fn id_at(menu: HMENU, pos: i32) -> u32 {
    // SAFETY: `state` と同じ（有効なメニュー・範囲外は `u32::MAX`）。
    unsafe { GetMenuItemID(menu, pos) }
}

fn count(menu: HMENU) -> i32 {
    // SAFETY: `state` と同じ（有効なメニュー）。
    unsafe { GetMenuItemCount(menu) }
}

fn label_at(menu: HMENU, pos: u32) -> String {
    let mut buffer = [0u16; 64];
    // SAFETY: `buffer` は呼び出しの間だけ貸す書き込み先で、長さは API へ一緒に渡る。
    let len = unsafe {
        GetMenuStringW(
            menu,
            pos,
            PWSTR(buffer.as_mut_ptr()),
            buffer.len() as i32,
            MF_BYPOSITION as u32,
        )
    };
    String::from_utf16_lossy(&buffer[..len as usize])
}

#[test]
fn build_copies_order_ids_flags_and_labels_into_the_hmenu() {
    let entries = vec![
        item(1, "ふつう", true, false),
        item(2, "説明書(&R)", false, false),
        item(3, "現在", true, true),
        PlanEntry::Separator,
        PlanEntry::Submenu {
            icon: None,
            label: "ゴースト".to_owned(),
            enabled: true,
            children: vec![item(4, "子一", true, true), item(5, "子二", false, false)],
        },
        PlanEntry::Submenu {
            icon: None,
            label: "シェル".to_owned(),
            enabled: false,
            children: vec![],
        },
    ];

    let menu = build(&entries).expect("the menu builds");

    assert_eq!(count(*menu), 6);

    // 識別子は計画のものがそのまま載る。サブメニューの見出しは識別子を持たない。
    assert_eq!(id_at(*menu, 0), 1);
    assert_eq!(id_at(*menu, 1), 2);
    assert_eq!(id_at(*menu, 2), 3);
    assert_eq!(id_at(*menu, 4), u32::MAX);

    // 有効・無効・チェックの写し。
    let plain = state(*menu, 0);
    assert!(!has(plain, MF_GRAYED) && !has(plain, MF_CHECKED) && !has(plain, MF_SEPARATOR));
    let disabled = state(*menu, 1);
    assert!(has(disabled, MF_GRAYED) && !has(disabled, MF_CHECKED));
    let checked = state(*menu, 2);
    assert!(has(checked, MF_CHECKED) && !has(checked, MF_GRAYED));
    assert!(has(state(*menu, 3), MF_SEPARATOR));

    // 文字列は UTF-16 へ写り、`&` はそのまま渡る。
    assert_eq!(label_at(*menu, 0), "ふつう");
    assert_eq!(label_at(*menu, 1), "説明書(&R)");
    assert_eq!(label_at(*menu, 4), "ゴースト");

    // サブメニュー: 見出しは子メニューを開く項目で、子は登記順に並ぶ。
    let heading = state(*menu, 4);
    assert!(has(heading, MF_POPUP) && !has(heading, MF_GRAYED));
    assert_eq!(heading >> 8, 2, "the high byte carries the child count");
    // SAFETY: `state` と同じ（有効なメニュー・子メニューが無い位置には無効なハンドルが返る）。
    let child = unsafe { GetSubMenu(*menu, 4) };
    assert!(!child.is_null());
    assert_eq!(count(child), 2);
    assert_eq!(id_at(child, 0), 4);
    assert_eq!(id_at(child, 1), 5);
    assert!(has(state(child, 0), MF_CHECKED));
    assert!(has(state(child, 1), MF_GRAYED));
    assert_eq!(label_at(child, 1), "子二");

    // 無効な見出しは灰色で、子が無くても子メニューを開く項目のままである。
    let disabled_heading = state(*menu, 5);
    assert!(has(disabled_heading, MF_POPUP) && has(disabled_heading, MF_GRAYED));
}

/// 読み戻したメニューの姿。項目は「番号 名前」、見出しは「名前 ▸」、子は字下げ。
fn outline(menu: HMENU, indent: &str, out: &mut Vec<String>) {
    for pos in 0..count(menu) {
        // SAFETY: `state` と同じ（有効なメニュー・子メニューが無い位置には null が返る）。
        let child = unsafe { GetSubMenu(menu, pos) };
        let label = label_at(menu, pos as u32);
        if !child.is_null() {
            out.push(format!("{indent}{label} ▸"));
            outline(child, &format!("{indent}  "), out);
        } else if has(state(menu, pos as u32), MF_SEPARATOR) {
            out.push(format!("{indent}──"));
        } else {
            out.push(format!("{indent}{} {label}", id_at(menu, pos)));
        }
    }
}

/// 全部の枠の計画が、並び・見出し・区切り線・項目名のどれも変わらずに載る。
#[test]
fn the_full_menu_reads_back_in_the_same_layout() {
    let plan = plan::build(full_snapshot(), &CaptionMap::default());

    let menu = build(&plan.entries).expect("the menu builds");

    let mut shown = Vec::new();
    outline(*menu, "", &mut shown);
    assert_eq!(shown, FULL_OUTLINE);
}

/// 絵の欄は読まないので、1 段目の全部の項目に絵を付けても同じメニューになる。
#[test]
fn icons_do_not_change_the_menu() {
    let mut snapshot = full_snapshot();
    for (_, item) in &mut snapshot {
        item.icon = Some(areka_reactor::MenuIcon::Glyph("M0 0h16v16z"));
    }
    let plan = plan::build(snapshot, &CaptionMap::default());

    let menu = build(&plan.entries).expect("the menu builds");

    let mut shown = Vec::new();
    outline(*menu, "", &mut shown);
    assert_eq!(shown, FULL_OUTLINE);
}

/// 余白で広げた窓でも、同じ立つ座標が同じ画面座標になる（窓は 2 枚とも見せない）。
#[test]
fn the_menu_position_is_the_same_with_and_without_insets() {
    use crate::bindings::{CreateWindowExW, DestroyWindow, WS_POPUP};
    use bevy_ecs::prelude::World;
    use bevy_ecs::system::RunSystemOnce;
    use std::ptr::null_mut;
    use windows_core::w;
    use wintf::ecs::window::{
        WindowInsets, apply_window_insets, drain_window_pos_commands, insets_double,
    };
    use wintf::ecs::{InsetsPx, Point, SizeI, Window, WindowHandle, WindowPos};

    let hidden_window = |x, y, width, height| {
        // SAFETY: Win32 境界。見せない窓を、このテストのスレッドで作る。
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                w!("Static"),
                w!("menu-position"),
                WS_POPUP,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null(), "CreateWindowExW");
        hwnd
    };
    let plain = hidden_window(100, 200, 300, 500);
    let widened = hidden_window(89, 178, 344, 566);

    let mut world = World::new();
    world.spawn((
        Window::default(),
        WindowHandle::from_raw(widened.cast()),
        WindowPos {
            position: Some(Point::new(100, 200)),
            size: Some(SizeI::new(300, 500)),
            ..Default::default()
        },
        WindowInsets(InsetsPx {
            left: 11,
            top: 22,
            right: 33,
            bottom: 44,
        }),
    ));
    world.run_system_once(apply_window_insets).unwrap();
    let flushed = insets_double::flush_without_os(&drain_window_pos_commands());

    // 負の座標は、上と左へはみ出した絵の上で離した点。
    let points = [(0, 0), (30, 40), (-5, -7)];
    let answers = points.map(|(x, y)| {
        (
            client_to_screen(plain, x, y),
            client_to_screen(widened, x, y),
        )
    });
    insets_double::clear_tables();
    for hwnd in [plain, widened] {
        // SAFETY: このテストが作った窓を、作ったスレッドで壊す。
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    let os = flushed.last().expect("余白の指令が流れた").expanded;
    assert_eq!((os.left, os.top, os.right, os.bottom), (89, 178, 433, 744));
    let expected = points.map(|(x, y)| Some((100 + x, 200 + y)));
    assert_eq!(answers, expected.map(|at| (at, at)));
}

const WM_LBUTTONUP: i32 = 0x0202;
const WM_RBUTTONDOWN: i32 = 0x0204;
const WM_APP: i32 = 0x8000;

/// このテストのスレッドのキューへ、窓を指さずに 1 通ずつ積む。
fn post(messages: &[i32]) {
    for &message in messages {
        // SAFETY: 窓の無い投函は、このスレッド自身のキューへ値を積むだけである。
        unsafe { PostMessageW(std::ptr::null_mut(), message as u32, 0, 0) }
            .ok()
            .expect("PostMessageW");
    }
}

/// このスレッドのキューに残る全部を、番号と `wParam` で取り出す（`WM_QUIT` で終える）。
fn queued() -> Vec<(i32, usize)> {
    let mut left = Vec::new();
    let mut msg = MSG::default();
    // SAFETY: `msg` は呼び出しの間だけ貸す書き込み先で、見るのはこのスレッドのキューだけである。
    while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE as u32) }.as_bool()
    {
        left.push((msg.message as i32, msg.wParam));
        if msg.message == WM_QUIT as u32 {
            break;
        }
    }
    left
}

const LEFT_PRESSES: [i32; 6] = [
    WM_LBUTTONDOWN,
    WM_LBUTTONUP,
    WM_LBUTTONDBLCLK,
    WM_LBUTTONUP,
    WM_LBUTTONDOWN,
    WM_LBUTTONUP,
];

/// 選ばずに閉じたら、残った左の押下・離し・ダブルクリックだけが全部消え、ほかは順のまま残る。
#[test]
fn closing_without_a_choice_removes_only_the_queued_left_presses() {
    post(&[WM_APP]);
    post(&LEFT_PRESSES);
    post(&[WM_RBUTTONDOWN, WM_LBUTTONDOWN, WM_APP + 1]);

    assert!(matches!(outcome(0, 0), Ok(None)));

    assert_eq!(
        queued(),
        [(WM_APP, 0), (WM_RBUTTONDOWN, 0), (WM_APP + 1, 0)]
    );
}

/// 終了の要求は、終了コードごとキューに残る。
#[test]
fn closing_without_a_choice_keeps_the_quit_request() {
    post(&LEFT_PRESSES);
    // SAFETY: 値を渡すだけで、このテストのスレッドのキューに終了の要求を立てる。
    unsafe { PostQuitMessage(37) };

    assert!(matches!(outcome(0, 0), Ok(None)));

    assert_eq!(queued(), [(WM_QUIT, 37)]);
}

/// 項目を選んだときと表示に失敗したときは、キューに触らない。
#[test]
fn a_choice_or_a_failure_leaves_the_queue_alone() {
    post(&LEFT_PRESSES);

    assert!(matches!(outcome(5, 0), Ok(Some(5))));
    assert!(matches!(outcome(0, 87), Err(ShowError::Track(_))));

    assert_eq!(queued(), LEFT_PRESSES.map(|message| (message, 0)));
}

fn fake_window(raw: usize) -> HWND {
    crate::handle_from_raw(raw as *mut std::ffi::c_void)
}

/// 持ち主が前面に残ったときだけ、出す前の窓へ戻す。
#[test]
fn the_foreground_returns_only_when_the_owner_kept_it() {
    let (balloon, owner, other) = (fake_window(1), fake_window(2), fake_window(3));
    let none = std::ptr::null_mut();
    assert!(returns_foreground(balloon, owner, owner));
    assert!(!returns_foreground(balloon, owner, other), "外の窓を押した");
    assert!(!returns_foreground(balloon, owner, none), "移る途中");
    assert!(!returns_foreground(none, owner, owner), "前の窓が無い");
    assert!(!returns_foreground(owner, owner, owner), "もとから持ち主");
}
