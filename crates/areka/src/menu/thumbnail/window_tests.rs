use std::rc::Rc;

use areka_placement::test_support::with_com_initialized;
use areka_reactor::ScreenRect;
use bevy_ecs::prelude::*;
use wintf::WinApp;
use wintf::ecs::window::StayOnTop;
use wintf::ecs::world::EcsWorldSelfRef;
use wintf::ecs::{
    AlwaysClickThrough, Arrangement, BitmapSource, BitmapSourceGraphics, BitmapSourceResource,
    BoxStyle, DpiSuggestedRectPolicy, HitTest, LayoutScale, Monitor, Offset, Point, RectI,
    ShowWithoutActivation, Size, SizeI, Visual, WicCore, Window, WindowHandle, WindowPos,
    WindowStyle, flush_window_pos_commands,
};

use super::super::place::{Screen, place};
use super::super::{position_of, size_of};
use super::ThumbnailWindow;
use crate::bindings::{WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};

fn frame(wic: &WicCore) -> BitmapSourceResource {
    BitmapSourceResource::from_pbgra(wic, 1, 1, 4, &[0; 4]).expect("1 画素の絵")
}

#[test]
fn spawns_a_window_and_a_picture_child_in_physical_px() {
    with_com_initialized(|| {
        let wic = WicCore::new().unwrap();
        let first = frame(&wic);
        let mut world = World::new();
        let position = Point { x: -30, y: 41 };
        let size = SizeI::new(151, 99);
        let shown = ThumbnailWindow::spawn(&mut world, position, size, &first);

        let window = world.entity(shown.window);
        assert_eq!(window.get::<Window>().unwrap().title, "");
        let style = window.get::<WindowStyle>().unwrap();
        assert_eq!(style.style.0, WS_POPUP);
        assert_eq!(
            style.ex_style.0,
            (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as u32
        );
        let pos = window.get::<WindowPos>().unwrap();
        assert_eq!((pos.position, pos.size), (Some(position), Some(size)));
        assert!(window.contains::<StayOnTop>());
        assert!(window.contains::<ShowWithoutActivation>());
        assert!(window.contains::<AlwaysClickThrough>());
        assert!(!window.contains::<BoxStyle>());
        assert_eq!(window.get::<HitTest>(), Some(&HitTest::none()));
        assert_eq!(
            window.get::<DpiSuggestedRectPolicy>(),
            Some(&DpiSuggestedRectPolicy::ExternalAuthority)
        );

        let picture = world.entity(shown.picture);
        assert_eq!(
            picture.get::<ChildOf>().map(ChildOf::parent),
            Some(shown.window)
        );
        assert_eq!(
            picture.get::<Arrangement>(),
            Some(&Arrangement {
                offset: Offset { x: 0.0, y: 0.0 },
                scale: LayoutScale { x: 1.0, y: 1.0 },
                size: Size {
                    width: 151.0,
                    height: 99.0
                },
            })
        );
        assert!(picture.contains::<Visual>());
        assert!(picture.contains::<BitmapSourceGraphics>());
        assert_eq!(
            picture.get::<BitmapSourceResource>().unwrap().source(),
            first.source()
        );
        assert_eq!(picture.get::<HitTest>(), Some(&HitTest::none()));
        assert!(!picture.contains::<BitmapSource>());
    });
}

#[test]
fn set_frame_swaps_the_picture_and_despawn_leaves_no_entity() {
    with_com_initialized(|| {
        let wic = WicCore::new().unwrap();
        let (first, second) = (frame(&wic), frame(&wic));
        let mut world = World::new();
        let shown =
            ThumbnailWindow::spawn(&mut world, Point { x: 0, y: 0 }, SizeI::new(1, 1), &first);

        shown.set_frame(&mut world, &second);
        let picture = world.get::<BitmapSourceResource>(shown.picture).unwrap();
        assert_eq!(picture.source(), second.source());
        assert_ne!(picture.source(), first.source());

        let (window, picture) = (shown.window, shown.picture);
        shown.despawn(&mut world);
        assert!(world.get_entity(window).is_err());
        assert!(world.get_entity(picture).is_err());
    });
}

/// 生成された束縛（`tests/support`）。窓の矩形を OS から読むのに使う。
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
#[path = "../../../tests/support/bindings.rs"]
mod os;

fn hwnd_of(app: &WinApp, entity: Entity) -> os::HWND {
    let world = app.world();
    let world = world.borrow();
    let handle = world.world().get::<WindowHandle>(entity);
    handle.expect("この刻みで窓が作られるべき").as_raw().cast()
}

/// 本番の 1 巡を回し、積まれた窓の書き込みを OS へ流す。
fn tick(app: &WinApp) {
    app.world().borrow_mut().try_tick_world();
    flush_window_pos_commands();
}

fn os_rect(hwnd: os::HWND) -> RectI {
    let mut rect = os::RECT::default();
    // SAFETY: 生きた自分の窓の矩形を、スタックの RECT へ書かせるだけ。
    unsafe { os::GetWindowRect(hwnd, &mut rect) }
        .ok()
        .expect("GetWindowRect");
    RectI {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[test]
#[ignore = "GUI: 窓を出す（排他テストの机で --ignored gui_）"]
fn gui_thumbnail_window_has_the_placed_rect() {
    let app = WinApp::new().expect("WinApp::new");
    // 仮想化された座標では 1 px の違いが隠れるので、このスレッドは実の物理 px で読む。
    // SAFETY: このスレッドの DPI の扱いを定数で切り替えるだけ。
    let previous =
        unsafe { os::SetThreadDpiAwarenessContext(os::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    assert!(!previous.is_null(), "SetThreadDpiAwarenessContext");
    // `WinApp::run` と同じく自分への参照を据え、メッセージループなしで窓を作らせる。
    let self_ref = EcsWorldSelfRef(Rc::downgrade(&app.world()));
    app.world()
        .borrow_mut()
        .world_mut()
        .insert_non_send(self_ref);

    let work = {
        let world = app.world();
        let mut world = world.borrow_mut();
        let mut monitors = world.world_mut().query::<&Monitor>();
        monitors
            .iter(world.world())
            .next()
            .expect("モニタ")
            .work_area
    };
    // 段を作業領域の左端と右端に置き、右側と左側の両方の置き方を通す。
    let at = |left: i32, top: i32| {
        let stage = ScreenRect {
            left,
            top: work.top,
            right: left + 100,
            bottom: work.top + 200,
        };
        let row = ScreenRect {
            top: work.top + top,
            bottom: work.top + top + 20,
            ..stage
        };
        (row, stage)
    };
    let placed = |(row, stage): (ScreenRect, ScreenRect), dpi: u32, image: (u32, u32)| {
        place(row, &[stage], &Screen { work, dpi }, image).expect("置けるはず")
    };

    let frame = frame(&WicCore::new().unwrap());
    let cases = [
        (at(work.left, 11), 96, (37, 23)),
        (at(work.left, 11), 120, (37, 23)),
        (at(work.right - 100, 13), 144, (51, 33)),
        (at(work.right - 100, 13), 192, (29, 41)),
    ];
    let shown: Vec<_> = cases
        .into_iter()
        .map(|(seat, dpi, image)| {
            let rect = placed(seat, dpi, image);
            let window = ThumbnailWindow::spawn(
                app.world().borrow_mut().world_mut(),
                position_of(rect),
                size_of(rect),
                &frame,
            );
            (window, rect, dpi)
        })
        .collect();

    tick(&app);
    let hwnds: Vec<_> = shown
        .iter()
        .map(|(window, ..)| hwnd_of(&app, window.window))
        .collect();
    for ((_, rect, dpi), &hwnd) in shown.iter().zip(&hwnds) {
        assert_eq!(os_rect(hwnd), *rect, "dpi={dpi}");
        // SAFETY: 自分の窓が見えているかを OS に尋ねるだけ。
        assert!(
            unsafe { os::IsWindowVisible(hwnd) }.as_bool(),
            "窓が見えていない"
        );
    }

    // 行が動いたときの移動（大きさはそのまま）。
    let moved = placed(at(work.left, 47), 120, (37, 23));
    assert_ne!(moved, shown[1].1);
    shown[1]
        .0
        .move_to(app.world().borrow_mut().world_mut(), position_of(moved));
    tick(&app);
    assert_eq!(os_rect(hwnds[1]), moved, "move_to の後");

    for (window, ..) in shown {
        window.despawn(app.world().borrow_mut().world_mut());
    }
    tick(&app);
    drop(app);
    for hwnd in hwnds {
        // SAFETY: 壊した窓の番号を OS に尋ねるだけ。
        assert!(
            !unsafe { os::IsWindowVisible(hwnd) }.as_bool(),
            "窓が残った"
        );
    }
}
