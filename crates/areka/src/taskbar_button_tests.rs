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
    assert_eq!(s & WS_POPUP, WS_POPUP);
    assert_eq!(s & WS_VISIBLE as u32, WS_VISIBLE as u32);
    assert_eq!(s & WS_SYSMENU as u32, WS_SYSMENU as u32);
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
