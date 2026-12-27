//! 初めからクリックを素通しする印の付いた窓の作り。

use super::*;
use crate::api::{get_foreground_window, get_window_long_ptr, is_window_visible};
use crate::bindings::{
    DestroyWindow, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};
use crate::ecs::types::{Point, SizeI};
use crate::ecs::window::apply_window_band;
use crate::ecs::world::FrameFinalize;
use crate::runtime::WinApp;
use log_capture_kit::count_levels;

const CLICK_THROUGH: u32 = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as u32;

/// 本番と同じ結線の World。帯の系は、areka の本番と同じ確定段に足す。
fn wired_app() -> WinApp {
    let app = WinApp::new().expect("WinApp::new");
    app.wire_new_path();
    app.world()
        .borrow_mut()
        .add_systems(FrameFinalize, apply_window_band);
    app
}

/// 前面を取らず常に手前の小さな窓を宣言する。
fn spawn_window(app: &WinApp) -> Entity {
    app.world()
        .borrow_mut()
        .world_mut()
        .spawn((
            Window::default(),
            WindowStyle {
                style: WindowStyleFlags(WS_POPUP),
                ex_style: WindowExStyleFlags((WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as u32),
            },
            WindowPos {
                position: Some(Point { x: 40, y: 40 }),
                size: Some(SizeI {
                    width: 32,
                    height: 32,
                }),
                ..Default::default()
            },
            StayOnTop,
            ShowWithoutActivation,
        ))
        .id()
}

fn mark(app: &WinApp, entity: Entity, bundle: impl bevy_ecs::bundle::Bundle) {
    app.world()
        .borrow_mut()
        .world_mut()
        .entity_mut(entity)
        .insert(bundle);
}

fn hwnd_of(app: &WinApp, entity: Entity) -> HWND {
    app.world()
        .borrow()
        .world()
        .get::<WindowHandle>(entity)
        .expect("この刻みで窓が作られるべき")
        .hwnd()
}

fn ex_style(hwnd: HWND) -> u32 {
    get_window_long_ptr(hwnd, GWL_EXSTYLE).expect("拡張スタイルを読めるはず") as u32
}

/// 印のある窓だけが、作った刻みの終わりに素通しになっている（隠したまま作る）。
#[test]
fn only_the_marked_window_is_click_through_at_the_end_of_its_first_tick() {
    let app = wired_app();
    let marked = spawn_window(&app);
    mark(&app, marked, (WindowHidden, AlwaysClickThrough));
    let plain = spawn_window(&app);
    mark(&app, plain, WindowHidden);

    app.world().borrow_mut().try_tick_world();

    let (marked, plain) = (hwnd_of(&app, marked), hwnd_of(&app, plain));
    assert!(!is_window_visible(marked) && !is_window_visible(plain));
    assert_eq!(
        ex_style(plain) & CLICK_THROUGH,
        0,
        "印の無い窓は今までどおり"
    );
    assert_eq!(ex_style(marked), ex_style(plain) | CLICK_THROUGH);
}

/// 素通しにできなければ窓を返さず（捨てる）、失敗の印と `error` を 1 行残す。
#[test]
fn a_window_that_cannot_be_click_through_is_discarded_and_marked() {
    let mut world = World::new();
    let entity = world.spawn(Window::default()).id();
    let state = WndState {
        world: Weak::new(),
        entity,
    };
    let lib_window =
        LibWindow::new_ex(WindowType::TopLevel, 0, state, make_wndproc()).expect("窓を作る");
    // SAFETY: 同じスレッドで直前に作った生きた窓を壊す。後の drop の `DestroyWindow` は、
    // 無くなった窓の番号に対する失敗で終わる。
    unsafe { DestroyWindow(lib_window.hwnd().cast()) }
        .ok()
        .expect("DestroyWindow");

    let (kept, counts) = count_levels(|| make_click_through(&mut world, entity, lib_window));

    assert!(kept.is_none());
    assert!(world.get::<WindowCreationFailed>(entity).is_some());
    assert_eq!(counts.error, 1);
}

/// 見せて作った窓は、作った刻みの終わりに素通しで帯に居て、前面の窓を変えない。
#[test]
#[ignore = "GUI: 窓を出す（排他テストの机で --ignored gui_）"]
fn gui_always_click_through_window_is_transparent_before_it_is_shown() {
    let app = wired_app();
    let entity = spawn_window(&app);
    mark(&app, entity, AlwaysClickThrough);
    let foreground = get_foreground_window();

    app.world().borrow_mut().try_tick_world();

    let hwnd = hwnd_of(&app, entity);
    let (visible, ex, after) = (
        is_window_visible(hwnd),
        ex_style(hwnd),
        get_foreground_window(),
    );
    drop(app);
    let wanted = CLICK_THROUGH | WS_EX_TOPMOST as u32;
    assert!(visible, "窓は見えているべき");
    assert_eq!(ex & wanted, wanted);
    assert_eq!(after, foreground, "前面の窓は変わらない");
}
