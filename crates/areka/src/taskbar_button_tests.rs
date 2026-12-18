use super::*;
use crate::bindings::{
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};

fn installed_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(&mut world);
    world
}

fn the_button(world: &mut World) -> Entity {
    let mut q = world.query_filtered::<Entity, With<TaskbarButtonWindow>>();
    let all: Vec<Entity> = q.iter(world).collect();
    assert_eq!(all.len(), 1, "タスクバー用の窓の印はちょうど 1 つ");
    all[0]
}

#[test]
fn install_spawns_exactly_one_button_window() {
    let mut world = installed_world();
    the_button(&mut world);
}

#[test]
fn the_button_window_matches_the_declared_shape() {
    let mut world = installed_world();
    let button = the_button(&mut world);
    let e = world.entity(button);

    assert_eq!(e.get::<Name>().unwrap().as_str(), "Taskbar-Button-Window");

    let window = e.get::<Window>().unwrap();
    assert_eq!(window.title, "areka");
    assert!(window.parent.is_none());

    let style = e.get::<WindowStyle>().unwrap();
    let s = style.style.0;
    assert_eq!(
        s,
        WS_POPUP | WS_SYSMENU as u32,
        "WS_VISIBLE を含めほかの型を持たない"
    );
    for absent in [WS_MINIMIZEBOX, WS_MAXIMIZEBOX, WS_THICKFRAME] {
        assert_eq!(s & absent as u32, 0, "style {absent:#x}");
    }
    let ex = style.ex_style.0;
    assert_eq!(ex & WS_EX_APPWINDOW as u32, WS_EX_APPWINDOW as u32);
    for absent in [WS_EX_TOOLWINDOW, WS_EX_TOPMOST] {
        assert_eq!(ex & absent as u32, 0, "ex_style {absent:#x}");
    }

    let pos = e.get::<WindowPos>().unwrap();
    assert_eq!(pos.position, Some(Point { x: 0, y: 0 }));
    assert_eq!(pos.size, Some(SizeI::new(0, 0)));

    assert_eq!(
        e.get::<DpiSuggestedRectPolicy>(),
        Some(&DpiSuggestedRectPolicy::ExternalAuthority)
    );
    assert!(e.contains::<ShowWithoutActivation>());
    assert!(e.contains::<OnCloseRequest>());
    assert!(e.contains::<OnSessionEnd>());
}

#[derive(Resource, Default)]
struct CountingIcons {
    loads: Vec<(IconSize, u32)>,
    posts: Vec<(IconSize, usize)>,
    fail_load: bool,
}

impl IconCalls for CountingIcons {
    fn load(&mut self, size: IconSize, dpi: u32) -> windows_core::Result<usize> {
        self.loads.push((size, dpi));
        if self.fail_load {
            return Err(windows_core::Error::from_hresult(crate::bindings::E_FAIL));
        }
        Ok(dpi as usize * 10 + size as usize)
    }

    fn post(&mut self, _: WindowHandle, size: IconSize, icon: usize) -> windows_core::Result<()> {
        self.posts.push((size, icon));
        Ok(())
    }
}

#[derive(bevy_ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Tick;

fn icon_world(fail_load: bool) -> (World, Schedule, Entity) {
    let mut world = World::new();
    world.insert_resource(CountingIcons {
        fail_load,
        ..Default::default()
    });
    let button = world
        .spawn((
            TaskbarButtonWindow,
            TaskbarIcons::default(),
            DPI::from_dpi(96, 96),
            WindowHandle::from_raw(0x1000 as *mut core::ffi::c_void),
        ))
        .id();
    let mut schedule = Schedule::new(Tick);
    schedule.add_systems(on_taskbar_window_events::<CountingIcons>);
    (world, schedule, button)
}

fn counts(world: &World) -> (usize, usize) {
    let c = world.resource::<CountingIcons>();
    (c.loads.len(), c.posts.len())
}

#[test]
fn the_first_tick_with_a_handle_attaches_both_sizes_once() {
    let (mut world, mut schedule, _) = icon_world(false);
    schedule.run(&mut world);
    assert_eq!(counts(&world), (2, 2));
    let posted: Vec<IconSize> = world
        .resource::<CountingIcons>()
        .posts
        .iter()
        .map(|(s, _)| *s)
        .collect();
    assert_eq!(posted, [IconSize::Big, IconSize::Small]);

    schedule.run(&mut world);
    assert_eq!(counts(&world), (2, 2), "DPI が変わらなければ何もしない");
}

#[test]
fn a_dpi_change_reattaches_and_a_seen_dpi_is_not_reloaded() {
    let (mut world, mut schedule, button) = icon_world(false);
    schedule.run(&mut world);

    *world.get_mut::<DPI>(button).unwrap() = DPI::from_dpi(144, 144);
    schedule.run(&mut world);
    assert_eq!(counts(&world), (4, 4), "新しい DPI は読んで付け直す");
    assert_eq!(
        world.resource::<CountingIcons>().loads[2..],
        [(IconSize::Big, 144), (IconSize::Small, 144)]
    );

    *world.get_mut::<DPI>(button).unwrap() = DPI::from_dpi(96, 96);
    schedule.run(&mut world);
    assert_eq!(
        counts(&world),
        (4, 6),
        "前に見た DPI は読み直さずに付け直す"
    );
    assert_eq!(
        world.resource::<CountingIcons>().posts[4..],
        world.resource::<CountingIcons>().posts[..2]
    );
}

#[test]
fn an_unloadable_icon_is_not_attached_and_the_next_change_tries_again() {
    let (mut world, mut schedule, button) = icon_world(true);
    schedule.run(&mut world);
    assert_eq!(counts(&world), (2, 0));

    *world.get_mut::<DPI>(button).unwrap() = DPI::from_dpi(96, 96);
    schedule.run(&mut world);
    assert_eq!(counts(&world), (4, 0));
}

#[test]
fn the_close_and_session_end_hooks_are_the_session_crate_ones() {
    let mut world = installed_world();
    let button = the_button(&mut world);
    let e = world.entity(button);

    assert_eq!(
        e.get::<OnCloseRequest>().unwrap().0 as *const (),
        areka_session::app_exit::on_taskbar_close as *const ()
    );
    assert_eq!(
        e.get::<OnSessionEnd>().unwrap().0 as *const (),
        areka_session::session_end::on_os_session_end as *const ()
    );
}

fn world_with_button_and_two_ghost_seats()
-> (World, Entity, [areka_placement::seat::GhostSeatId; 2]) {
    use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
    use areka_placement::spawn::GhostWindowMarker;

    let mut world = installed_world();
    world.insert_non_send(wintf::AppExit::new());
    let button = the_button(&mut world);
    let seats = ["a", "b"].map(|n| {
        let names = GhostSeatNames {
            name: n.to_string(),
            sakura_name: n.to_string(),
        };
        let (seat, _) = GhostSeatIndex::allocate(&mut world, names);
        for _ in 0..2 {
            world.spawn(GhostWindowMarker { seat });
        }
        seat
    });
    (world, button, seats)
}

fn ghost_windows_left(world: &mut World) -> usize {
    world
        .query_filtered::<Entity, With<areka_placement::spawn::GhostWindowMarker>>()
        .iter(world)
        .count()
}

#[test]
fn the_button_survives_closing_the_ghost_windows_for_a_switch() {
    let (mut world, button, [first, second]) = world_with_button_and_two_ghost_seats();

    let closed = areka_session::app_exit::close_windows_for_restart(&mut world, first).closed();
    assert_eq!((closed, ghost_windows_left(&mut world)), (2, 2));
    assert_eq!(the_button(&mut world), button);

    let closed = areka_session::app_exit::close_windows_for_restart(&mut world, second).closed();
    assert_eq!((closed, ghost_windows_left(&mut world)), (2, 0));
    assert_eq!(
        the_button(&mut world),
        button,
        "全席の窓を閉じても窓の印は 1 つ残る"
    );
    assert!(!world.non_send::<wintf::AppExit>().is_requested());
}

#[test]
fn the_button_survives_quit_app_while_the_ghost_windows_go() {
    let (mut world, button, _) = world_with_button_and_two_ghost_seats();

    let closed =
        areka_session::app_exit::quit_app(&mut world, areka_session::app_exit::ExitOrigin::Escape);
    assert_eq!((closed, ghost_windows_left(&mut world)), (4, 0));
    assert_eq!(the_button(&mut world), button);
    assert!(world.non_send::<wintf::AppExit>().is_requested());
}

#[test]
fn the_thumbnail_hook_is_the_win32_answer() {
    let mut world = installed_world();
    let button = the_button(&mut world);
    assert_eq!(
        world.entity(button).get::<OnIconicThumbnail>().unwrap().0 as *const (),
        thumbnail::answer_thumbnail::<thumbnail::Win32Thumbnail> as *const ()
    );
}
