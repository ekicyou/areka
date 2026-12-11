//! タスクバーのボタンの持ち主になる見えない窓の宣言と、作れた・作れなかった・壊れたの記録。

use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use tracing::{error, info};
use wintf::ecs::window::{OnCloseRequest, OnSessionEnd};
use wintf::ecs::{
    DpiSuggestedRectPolicy, FrameFinalize, Point, ShowWithoutActivation, SizeI, Window,
    WindowHandle, WindowPos, WindowStyle,
};
use wintf::{WindowCreationFailed, WindowExStyleFlags, WindowStyleFlags};

use crate::bindings::{WS_EX_APPWINDOW, WS_POPUP, WS_SYSMENU, WS_VISIBLE};

/// タスクバーのボタンの持ち主の窓の印（areka 全体で 1 つ）。
#[derive(Component)]
pub(crate) struct TaskbarButtonWindow;

/// タスクバー用の窓を 1 枚宣言し、作れた・作れなかったときの系を登録する。
pub(crate) fn install(world: &mut World) {
    world.spawn(window_bundle());
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, on_taskbar_window_events);
}

/// `run()` の後に、壊したタスクバー用の窓を記録する。
pub(crate) fn note_after_run(world: &mut World) {
    let mut q = world.query_filtered::<&WindowHandle, With<TaskbarButtonWindow>>();
    for handle in q.iter(world) {
        info!(
            event = "taskbar_button_destroyed",
            hwnd = ?handle.as_raw(),
            "[taskbar_button] タスクバー用の窓を壊した"
        );
    }
}

fn window_bundle() -> impl Bundle {
    (
        Name::new("Taskbar-Button-Window"),
        TaskbarButtonWindow,
        Window {
            title: "areka".to_string(),
            parent: None,
        },
        WindowStyle {
            style: WindowStyleFlags(WS_POPUP | (WS_VISIBLE | WS_SYSMENU) as u32),
            ex_style: WindowExStyleFlags(WS_EX_APPWINDOW as u32),
        },
        WindowPos {
            position: Some(Point { x: 0, y: 0 }),
            size: Some(SizeI::new(0, 0)),
            ..Default::default()
        },
        DpiSuggestedRectPolicy::ExternalAuthority,
        ShowWithoutActivation,
        OnCloseRequest(areka_session::app_exit::on_taskbar_close),
        OnSessionEnd(areka_session::session_end::on_os_session_end),
    )
}

fn on_taskbar_window_events(
    created: Query<&WindowHandle, (With<TaskbarButtonWindow>, Added<WindowHandle>)>,
    failed: Query<Entity, (With<TaskbarButtonWindow>, Added<WindowCreationFailed>)>,
) {
    for handle in &created {
        info!(
            event = "taskbar_button_created",
            hwnd = ?handle.as_raw(),
            "[taskbar_button] タスクバー用の窓を作った"
        );
    }
    for entity in &failed {
        error!(
            event = "taskbar_button_create_failed",
            entity = ?entity,
            "[taskbar_button] タスクバー用の窓を作れない。ボタン無しで続ける"
        );
    }
}

#[cfg(test)]
#[path = "taskbar_button_tests.rs"]
mod tests;
