//! メニューの要求の開き元（キャラクターの窓・通知領域のアイコン）の決定論テスト。

use std::cell::Cell;

use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, forget_seat};
use areka_placement::seat_windows::{advance_seat_windows_epoch, seat_windows_epoch};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::menu::captions::CaptionMap;

fn seat(world: &mut World) -> GhostSeatId {
    let names = GhostSeatNames {
        name: "A".to_owned(),
        sakura_name: "s".to_owned(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn fake_hwnd(raw: usize) -> HWND {
    crate::handle_from_raw(raw as *mut std::ffi::c_void)
}

fn tray_request(world: &World, seat: GhostSeatId) -> MenuRequest {
    MenuRequest {
        scope: 0,
        seat,
        origin: MenuOrigin::TrayIcon {
            windows_epoch: seat_windows_epoch(world, seat).expect("席は在る"),
        },
        screen_pos: (10, 20),
    }
}

fn window_request(entity: Entity, seat: GhostSeatId) -> MenuRequest {
    MenuRequest {
        scope: 0,
        seat,
        origin: MenuOrigin::Window {
            entity,
            hwnd: fake_hwnd(0x1234),
        },
        screen_pos: (10, 20),
    }
}

fn menu_lines(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.contains("[menu]")).collect()
}

#[test]
fn a_tray_request_dies_when_the_windows_epoch_advances() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let request = tray_request(&world, seat);
    assert!(request.alive(&world));

    advance_seat_windows_epoch(&mut world, seat);

    assert!(!request.alive(&world));
}

#[test]
fn a_tray_request_dies_when_the_seat_is_gone() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let request = tray_request(&world, seat);

    forget_seat(&mut world, seat);

    assert!(!request.alive(&world));
}

#[test]
fn a_tray_request_survives_its_windows_losing_their_handles() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let window = world
        .spawn(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void))
        .id();
    let request = tray_request(&world, seat);

    world.entity_mut(window).remove::<WindowHandle>();

    assert!(request.alive(&world));
    assert!(!window_request(window, seat).alive(&world));
}

#[test]
fn the_owner_is_the_window_itself_or_the_taskbar_button_window() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let window = world.spawn_empty().id();
    assert_eq!(
        window_request(window, seat).owner(&mut world),
        Some(fake_hwnd(0x1234))
    );

    let tray = tray_request(&world, seat);
    assert_eq!(tray.owner(&mut world), None);
    world.spawn((
        TaskbarButtonWindow,
        WindowHandle::from_raw(0x5678 as *mut std::ffi::c_void),
    ));
    assert_eq!(tray.owner(&mut world), Some(fake_hwnd(0x5678)));
}

#[test]
fn only_tray_lines_carry_the_origin_field() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let window = world.spawn_empty().id();
    let plan = plan::build(Vec::new(), &CaptionMap::default());

    let (_, lines) = capture_lines(LineFormat::LevelFields, || {
        for request in [tray_request(&world, seat), window_request(window, seat)] {
            log_shown(&request, 0, Via::WinUi3);
            record_result(&request, &plan, Ok(None));
        }
    });

    let lines = menu_lines(&lines);
    assert_eq!(lines.len(), 4, "{lines:?}");
    for line in &lines[..2] {
        assert!(line.contains("origin=\"tray_icon\""), "{line:?}");
    }
    for line in &lines[2..] {
        assert!(!line.contains("origin"), "{line:?}");
    }
}

#[test]
fn a_tray_request_without_an_owner_is_dropped_as_display_failed() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let flag = Rc::new(Cell::new(false));
    let ready = ReadyMenu {
        request: tray_request(&world, seat),
        plan: plan::build(Vec::new(), &CaptionMap::default()),
        guard: InFlightGuard::engage(&flag),
    };

    let (_, lines) = capture_lines(LineFormat::LevelFields, || spawn_win32(&mut world, ready));

    let failed: Vec<_> = menu_lines(&lines)
        .into_iter()
        .filter(|l| l.contains("event=\"menu_display_failed\""))
        .collect();
    assert_eq!(failed.len(), 1, "{lines:?}");
    assert!(
        failed[0].contains("origin=\"tray_icon\""),
        "{:?}",
        failed[0]
    );
    assert!(!flag.get(), "要求を捨てたら印は降りる");
}
