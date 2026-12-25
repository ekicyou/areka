//! 窓の生成の位置・失敗・記録。
//!
//! 本物の窓を作るテストは、作った直後に `ShowWindow(SW_HIDE)` で隠してから確かめる。

use super::*;
use crate::api::is_window_visible;
use crate::ecs::types::Point;
use crate::ecs::window::window_system::create_windows;
use crate::ecs::window::{apply_window_hidden, flush_window_pos_commands};
use crate::ecs::world::EcsWorldSelfRef;
use bevy_ecs::schedule::{Schedule, SingleThreadedExecutor};
use bevy_ecs::system::RunSystemOnce;
use log_capture_kit::count_levels;
use std::rc::Rc;
use windows_core::w;

use crate::bindings::{
    CreateWindowExW, DestroyWindow, GetWindowRect, RECT, SW_HIDE, WS_POPUP, WS_VISIBLE,
};

fn shared_world() -> Rc<RefCell<EcsWorld>> {
    Rc::new(RefCell::new(EcsWorld::new()))
}

fn popup(
    title: &str,
    parent: Option<WindowHandle>,
    pos: WindowPos,
) -> (Window, WindowStyle, WindowPos) {
    (
        Window {
            title: title.to_string(),
            parent,
        },
        WindowStyle {
            style: WindowStyleFlags(WS_POPUP),
            ex_style: WindowExStyleFlags(WS_EX_LAYERED as u32),
        },
        pos,
    )
}

fn hide(world: &World, entity: Entity) -> HWND {
    let hwnd = world
        .get::<WindowHandle>(entity)
        .expect("WindowHandle が付くべき")
        .hwnd();
    // SAFETY: このスレッドで作ったばかりの生きた窓を隠すだけ（戻り値は前の可視の状態）。
    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    hwnd
}

/// 両方既定なら呼ばない・位置だけなら大きさを変えない・大きさだけなら動かさない・両方なら両方。
#[test]
fn initial_pos_flags_four_cases() {
    let base = SWP_NOZORDER | SWP_NOACTIVATE;
    assert_eq!(initial_pos_flags(CW_USEDEFAULT, CW_USEDEFAULT), None);
    assert_eq!(
        initial_pos_flags(100, CW_USEDEFAULT),
        Some(base | SWP_NOSIZE)
    );
    assert_eq!(
        initial_pos_flags(CW_USEDEFAULT, 300),
        Some(base | SWP_NOMOVE)
    );
    assert_eq!(initial_pos_flags(100, 300), Some(base));
}

/// 位置だけを与えた本物の窓は、作った時点で左上がその位置にある。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_position_only_window_is_created_at_the_given_position() {
    let shared = shared_world();
    let mut world = World::new();
    world.insert_non_send(WindowRegistry::<LibWindow<WndState>>::new());
    let pos = WindowPos {
        position: Some(Point { x: 123, y: 77 }),
        ..Default::default()
    };
    let entity = world.spawn(popup("PosOnly", None, pos)).id();

    EcsWindowFactory::create_window(&mut world, entity, Rc::downgrade(&shared));
    let hwnd = hide(&world, entity);

    let mut rect = RECT::default();
    // SAFETY: 生きた自分の窓の矩形を、スタックの RECT へ書かせるだけ。
    unsafe { GetWindowRect(hwnd, &mut rect) }
        .ok()
        .expect("GetWindowRect");
    assert_eq!((rect.left, rect.top), (123, 77));
}

/// 失敗の枝は印を入れ、`error` を 1 行だけ残す。
#[test]
fn creation_failure_marks_entity_and_logs_one_error() {
    let mut world = World::new();
    let entity = world.spawn(Window::default()).id();
    let ((), counts) = count_levels(|| mark_creation_failed(&mut world, entity, "boom"));
    assert!(world.get::<WindowCreationFailed>(entity).is_some());
    assert_eq!(counts.error, 1);
}

/// 印の付いた実体には `create_windows` が窓を作らない。印を外すと次の刻みで作る。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_create_windows_skips_marked_entity_until_the_mark_is_removed() {
    let shared = shared_world();
    let mut world = World::new();
    world.insert_non_send(EcsWorldSelfRef(Rc::downgrade(&shared)));
    world.insert_non_send(WindowRegistry::<LibWindow<WndState>>::new());
    let entity = world
        .spawn((
            popup("Marked", None, WindowPos::default()),
            WindowCreationFailed,
        ))
        .id();

    world.run_system_once(create_windows).unwrap();
    assert!(
        world.get::<WindowHandle>(entity).is_none(),
        "印の付いた実体は作らない"
    );

    world.entity_mut(entity).remove::<WindowCreationFailed>();
    world.run_system_once(create_windows).unwrap();
    hide(&world, entity);
}

/// 壊した親を渡すと、付け替えの失敗を `error` で残し、窓は作られる。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_broken_parent_logs_error_and_still_creates_the_window() {
    // SAFETY: Win32 境界。作ってすぐ壊した窓の HWND を「壊れた親」として使う。
    let dead = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("dead-parent"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if dead.is_null() {
        panic!(
            "STATIC の窓を作る: {:?}",
            windows_core::Error::from_thread()
        );
    }
    // SAFETY: 同じスレッドで直前に作った生きた窓を、一度だけ壊す。
    unsafe { DestroyWindow(dead) }.ok().expect("DestroyWindow");

    let shared = shared_world();
    let mut world = World::new();
    world.insert_non_send(WindowRegistry::<LibWindow<WndState>>::new());
    let entity = world
        .spawn(popup(
            "BrokenParent",
            Some(WindowHandle::new(dead)),
            WindowPos::default(),
        ))
        .id();

    let ((), counts) = count_levels(|| {
        EcsWindowFactory::create_window(&mut world, entity, Rc::downgrade(&shared))
    });
    hide(&world, entity);
    assert!(counts.error >= 1, "親の付け替えの失敗は error で残す");
}

/// 登録簿の無い World で作ると、その場で作って入れ、`error` を 1 行残す。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_missing_registry_logs_one_error() {
    let shared = shared_world();
    let mut world = World::new();
    let entity = world
        .spawn(popup("NoRegistry", None, WindowPos::default()))
        .id();

    let ((), counts) = count_levels(|| {
        EcsWindowFactory::create_window(&mut world, entity, Rc::downgrade(&shared))
    });
    hide(&world, entity);
    assert!(
        world
            .get_non_send::<WindowRegistry<LibWindow<WndState>>>()
            .is_some_and(|r| !r.is_empty()),
        "その場で作った登録簿に入る"
    );
    assert_eq!(counts.error, 1);
}

/// 見えるスタイルを持つ窓を作る。`hidden` なら隠す印を付けてから作る。
fn create_visible_style_window(world: &mut World, hidden: bool) -> Entity {
    let shared = shared_world();
    world.insert_non_send(WindowRegistry::<LibWindow<WndState>>::new());
    let pos = WindowPos {
        position: Some(Point { x: 123, y: 77 }),
        ..Default::default()
    };
    let (window, mut style, pos) = popup("Hidden", None, pos);
    style.style = WindowStyleFlags(WS_POPUP | WS_VISIBLE as u32);
    let entity = world.spawn((window, style, pos)).id();
    if hidden {
        world.entity_mut(entity).insert(WindowHidden);
    }
    EcsWindowFactory::create_window(world, entity, Rc::downgrade(&shared));
    entity
}

fn hwnd_of(world: &World, entity: Entity) -> HWND {
    world.get::<WindowHandle>(entity).expect("handle").hwnd()
}

/// 隠す印の無い窓は作った時点で見え、印の付いた窓は見えない。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_only_the_marked_window_is_created_invisible() {
    let mut plain = World::new();
    let shown = create_visible_style_window(&mut plain, false);
    let was_visible = is_window_visible(hwnd_of(&plain, shown));
    hide(&plain, shown);
    assert!(was_visible, "印の無い窓は今までどおり見える");

    let mut marked = World::new();
    let hidden = create_visible_style_window(&mut marked, true);
    assert!(!is_window_visible(hwnd_of(&marked, hidden)));
}

/// 隠して作った本物の窓は、印を外すと同じ矩形で見え、付け直すと隠れる。
#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_toggling_the_marker_shows_and_hides_the_window_in_place() {
    let mut world = World::new();
    let entity = create_visible_style_window(&mut world, true);
    let hwnd = hwnd_of(&world, entity);
    let rect = || {
        let mut rect = RECT::default();
        // SAFETY: 生きた自分の窓の矩形を、スタックの RECT へ書かせるだけ。
        unsafe { GetWindowRect(hwnd, &mut rect) }
            .ok()
            .expect("GetWindowRect");
        (rect.left, rect.top, rect.right, rect.bottom)
    };
    let created_at = rect();
    let mut schedule = Schedule::default();
    // 指令の列はスレッドごとなので、流すこのスレッドで系を回す。
    schedule.set_executor(SingleThreadedExecutor::new());
    schedule.add_systems(apply_window_hidden);
    schedule.run(&mut world);
    flush_window_pos_commands();

    world.entity_mut(entity).remove::<WindowHidden>();
    schedule.run(&mut world);
    flush_window_pos_commands();
    let (shown, shown_at) = (is_window_visible(hwnd), rect());

    world.entity_mut(entity).insert(WindowHidden);
    schedule.run(&mut world);
    flush_window_pos_commands();

    assert!(shown, "印を外すと見える");
    assert_eq!(shown_at, created_at, "位置も大きさも変えない");
    assert!(!is_window_visible(hwnd), "付け直すと隠れる");
}
