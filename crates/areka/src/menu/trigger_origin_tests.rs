//! メニューの要求の開き元（キャラクターの窓・通知領域のアイコン・リンク）の決定論テスト。

use std::cell::Cell;
use std::sync::mpsc::{Receiver, channel};

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::KanadeMsg;
use areka_kanade::resources::ResourceOutcome;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, forget_seat, put_in_seat_map};
use areka_placement::seat_windows::{advance_seat_windows_epoch, seat_windows_epoch};
use areka_reactor::FoundationState;
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::reactor_show::FakeFoundation;
use crate::menu::{ItemBody, MenuItem};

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

fn link_request(seat: GhostSeatId) -> MenuRequest {
    MenuRequest {
        scope: 0,
        seat,
        origin: MenuOrigin::Link,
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
fn a_link_request_outlives_its_windows_and_its_seat() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let request = link_request(seat);
    assert!(request.alive(&world));

    advance_seat_windows_epoch(&mut world, seat);
    forget_seat(&mut world, seat);

    assert!(request.alive(&world));
}

#[test]
fn a_link_request_is_owned_by_the_taskbar_button_window_and_names_no_window() {
    let mut world = World::new();
    let seat = seat(&mut world);
    let link = link_request(seat);
    assert_eq!(link.owner(&mut world), None);
    world.spawn(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void));
    world.spawn((
        TaskbarButtonWindow,
        WindowHandle::from_raw(0x5678 as *mut std::ffi::c_void),
    ));

    assert_eq!(link.owner(&mut world), Some(fake_hwnd(0x5678)));
    assert_eq!(link.window_entity(), None);
    assert!(link.visible_resource().is_none());
}

#[test]
fn link_lines_carry_their_origin_and_a_frameless_selection_has_no_frame_field() {
    let mut world = World::new();
    let request = link_request(seat(&mut world));
    let frameless = MenuPlan::from_items(vec![("コピー: a".to_owned(), Rc::new(|_, _| {}))]);
    let framed = plan::build(
        vec![(
            Frame::Close,
            MenuItem {
                icon: None,
                label: "終了".to_owned(),
                caption_resource: None,
                enabled: true,
                checked: None,
                body: ItemBody::Action(Rc::new(|_, _| {})),
            },
        )],
        &CaptionMap::default(),
    );

    let (_, lines) = capture_lines(LineFormat::LevelFields, || {
        for plan in [&frameless, &framed] {
            assert!(record_result(&request, plan, Ok(Some(1))).is_some());
        }
    });

    let lines = menu_lines(&lines);
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(line.contains("event=\"menu_selected\""), "{line:?}");
        assert!(line.contains("origin=\"link\""), "{line:?}");
    }
    assert!(!lines[0].contains("frame="), "{:?}", lines[0]);
    assert!(lines[1].contains("frame=Close"), "{:?}", lines[1]);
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

fn no_region(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 説明書だけを登記し、入力とメニューの結線が済んだ席。
fn wired_seat(world: &mut World) -> (GhostSeatId, Receiver<KanadeMsg>) {
    let seat = seat(world);
    let (tx, kanade) = channel::<KanadeMsg>();
    put_in_seat_map(
        world,
        seat,
        MouseWiring::new(tx.clone(), RegionSource::Mock(no_region)),
    );
    let mut wiring = MenuWiring::new(tx);
    wiring.registry.register(
        Frame::Info,
        Rc::new(|_, _| MenuItem {
            icon: None,
            label: "説明書".to_string(),
            caption_resource: Some("readmebutton.caption"),
            enabled: true,
            checked: None,
            body: ItemBody::Action(Rc::new(|_, _| {})),
        }),
    );
    put_in_seat_map(world, seat, wiring);
    (seat, kanade)
}

/// 照会を受け取り、問われた名前を返して「表示しない」を含む返事を送る。
fn answer_hidden(kanade: &Receiver<KanadeMsg>) -> Vec<ResourceId> {
    let KanadeMsg::ResourceQuery { ids, reply } = kanade.try_recv().expect("照会が 1 件届く")
    else {
        panic!("ResourceQuery を期待");
    };
    reply
        .send(vec![(
            ResourceId::Fixed("sakura.popupmenu.visible"),
            ResourceOutcome::Value("0".to_string()),
        )])
        .expect("受け口は生きている");
    ids
}

fn defer_double_click(world: &mut World, seat: GhostSeatId) {
    in_seat_map_mut::<MouseWiring>(world, seat)
        .expect("MouseWiring は在る")
        .defer_right_double_click(PendingDoubleClick {
            scope: 0,
            surface_pos: (7, 4),
            region: None,
        });
}

fn fake_foundation(world: &mut World) -> Rc<RefCell<FakeFoundation>> {
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state: FoundationState::Usable,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    world.insert_non_send(Rc::clone(&fake));
    fake
}

#[test]
fn a_tray_request_asks_no_visibility_and_is_never_suppressed() {
    let mut world = World::new();
    let (seat, kanade) = wired_seat(&mut world);
    let now = Instant::now();
    let request = tray_request(&world, seat);
    assert!(ask(&mut world, request, now));

    let ids = answer_hidden(&kanade);
    let (ready, lines) = capture_lines(LineFormat::LevelFields, || poll_once(&mut world, now));

    assert_eq!(ids, [ResourceId::Fixed("readmebutton.caption")]);
    assert!(ready.is_some(), "アイコンからは抑止しない");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("menu_suppressed_by_visible")),
        "{lines:?}"
    );
}

#[test]
fn a_tray_settlement_sends_no_mouse_event() {
    let mut world = World::new();
    let (seat, kanade) = wired_seat(&mut world);
    let now = Instant::now();
    let request = tray_request(&world, seat);
    assert!(ask(&mut world, request, now));
    defer_double_click(&mut world, seat);

    answer_hidden(&kanade);
    poll_once(&mut world, now);

    assert!(kanade.try_recv().is_err(), "マウスのイベントは送らない");
    assert!(
        take_deferred_double_click(&mut world, seat).is_none(),
        "預かりは捨てる"
    );
}

#[test]
fn a_tray_request_whose_ghost_ends_while_waiting_releases_the_foreground_once() {
    let mut world = World::new();
    let (seat, kanade) = wired_seat(&mut world);
    let fake = fake_foundation(&mut world);
    let now = Instant::now();
    let request = tray_request(&world, seat);
    assert!(ask(&mut world, request, now));

    advance_seat_windows_epoch(&mut world, seat);
    answer_hidden(&kanade);
    let ready = poll_once(&mut world, now);

    assert!(ready.is_none(), "開かない");
    assert_eq!(fake.borrow().releases, 1);
    assert!(!desk(&mut world).in_flight.get(), "印は降りる");
}

#[test]
fn a_window_request_whose_window_is_gone_does_not_release_the_foreground() {
    let mut world = World::new();
    let (seat, kanade) = wired_seat(&mut world);
    let fake = fake_foundation(&mut world);
    let window = world.spawn_empty().id();
    let now = Instant::now();
    assert!(ask(&mut world, window_request(window, seat), now));

    answer_hidden(&kanade);
    assert!(poll_once(&mut world, now).is_none());

    assert_eq!(fake.borrow().releases, 0);
}

/// Win32 の表示で前面を戻すのはリンクだけで、ほかの開き元の表示は変えない。
#[test]
fn only_the_link_menu_returns_the_foreground_after_the_win32_menu() {
    type Show = fn(HWND, (i32, i32), &MenuPlan) -> ShowResult;
    let mut world = World::new();
    let seat = seat(&mut world);
    let entity = world.spawn_empty().id();
    let shown_by = |request: MenuRequest| show_function(request.origin);
    let plain = win32::show as Show;
    assert!(std::ptr::fn_addr_eq(
        shown_by(window_request(entity, seat)),
        plain
    ));
    assert!(std::ptr::fn_addr_eq(
        shown_by(tray_request(&world, seat)),
        plain
    ));
    assert!(std::ptr::fn_addr_eq(
        shown_by(link_request(seat)),
        win32::show_and_return_foreground as Show
    ));
}
