//! タスクバーのボタンの持ち主になる見えない窓の宣言と、作れた・作れなかった・壊れたの記録。

use bevy_ecs::component::Mutable;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use tracing::{error, info, warn};
use wintf::ecs::window::{OnCloseRequest, OnIconicThumbnail, OnSessionEnd};
use wintf::ecs::{
    DPI, DpiSuggestedRectPolicy, FrameFinalize, Point, ShowWithoutActivation, SizeI, Window,
    WindowHandle, WindowPos, WindowStyle,
};
use wintf::{WindowCreationFailed, WindowExStyleFlags, WindowStyleFlags};

mod thumbnail;

use crate::bindings::{
    GetModuleHandleW, GetSystemMetricsForDpi, HWND, ICON_BIG, ICON_SMALL, IMAGE_ICON, LoadImageW,
    PostMessageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WM_SETICON, WS_EX_APPWINDOW,
    WS_POPUP, WS_SYSMENU,
};

/// タスクバーのボタンの持ち主の窓の印（areka 全体で 1 つ）。
#[derive(Component)]
pub(crate) struct TaskbarButtonWindow;

/// タスクバー用の窓を 1 枚宣言し、作れた・作れなかったときの系を登録する。
pub(crate) fn install(world: &mut World) {
    world.spawn(window_bundle());
    world.insert_resource(Win32Icons);
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, on_taskbar_window_events::<Win32Icons>);
    thumbnail::install(world);
}

/// ボタンのアイコンの大小。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IconSize {
    Big,
    Small,
}

impl IconSize {
    fn label(self) -> &'static str {
        match self {
            IconSize::Big => "big",
            IconSize::Small => "small",
        }
    }
}

/// アイコンを読む・付ける Win32 の呼び出し（試験で差し替える）。
pub(crate) trait IconCalls: Resource + Component<Mutability = Mutable> {
    fn load(&mut self, size: IconSize, dpi: u32) -> windows_core::Result<usize>;
    fn post(&mut self, hwnd: WindowHandle, size: IconSize, icon: usize)
    -> windows_core::Result<()>;
}

/// 本物の Win32 でアイコンを読み・付ける。
#[derive(Resource)]
pub(crate) struct Win32Icons;

impl IconCalls for Win32Icons {
    fn load(&mut self, size: IconSize, dpi: u32) -> windows_core::Result<usize> {
        let (cx, cy) = match size {
            IconSize::Big => (SM_CXICON, SM_CYICON),
            IconSize::Small => (SM_CXSMICON, SM_CYSMICON),
        };
        // SAFETY: 自分の exe のモジュールの取っ手と、組の 1 番の番号を資源の名に写した値を渡すだけ。
        // 読めなければ null が返り、最後の誤りを読む。
        let icon = unsafe {
            LoadImageW(
                GetModuleHandleW(windows_core::PCWSTR::null()),
                windows_core::PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON as u32,
                GetSystemMetricsForDpi(cx, dpi),
                GetSystemMetricsForDpi(cy, dpi),
                0,
            )
        };
        if icon.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        Ok(icon as usize)
    }

    fn post(
        &mut self,
        hwnd: WindowHandle,
        size: IconSize,
        icon: usize,
    ) -> windows_core::Result<()> {
        let which = match size {
            IconSize::Big => ICON_BIG,
            IconSize::Small => ICON_SMALL,
        };
        // SAFETY: 窓へ知らせを積むだけで待たない。窓が壊れていれば失敗が返る。
        unsafe {
            PostMessageW(
                hwnd.as_raw() as HWND,
                WM_SETICON as u32,
                which as usize,
                icon as isize,
            )
        }
        .ok()
    }
}

/// DPI ごとに読んだアイコンの取っ手（壊さず、プロセスの終わりに OS が回収する）。
#[derive(Component, Default)]
pub(crate) struct TaskbarIcons(Vec<(u32, IconSize, usize)>);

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
            // WS_VISIBLE は持たせない: 生成後の SetWindowLongPtrW で立つと表示の切り替わりが起きず、
            // シェルが窓の出現を知らずにボタンを出さないことがある。表示は wintf の ShowWindow に任せる。
            style: WindowStyleFlags(WS_POPUP | WS_SYSMENU as u32),
            ex_style: WindowExStyleFlags(WS_EX_APPWINDOW as u32),
        },
        WindowPos {
            position: Some(Point { x: 0, y: 0 }),
            size: Some(SizeI::new(0, 0)),
            ..Default::default()
        },
        DpiSuggestedRectPolicy::ExternalAuthority,
        ShowWithoutActivation,
        TaskbarIcons::default(),
        OnCloseRequest(areka_session::app_exit::on_taskbar_close),
        OnSessionEnd(areka_session::session_end::on_os_session_end),
        OnIconicThumbnail(thumbnail::answer_thumbnail::<thumbnail::Win32Thumbnail>),
    )
}

type IconDue = (
    With<TaskbarButtonWindow>,
    Or<(Added<WindowHandle>, Changed<DPI>)>,
);

fn on_taskbar_window_events<C: IconCalls>(
    created: Query<&WindowHandle, (With<TaskbarButtonWindow>, Added<WindowHandle>)>,
    failed: Query<Entity, (With<TaskbarButtonWindow>, Added<WindowCreationFailed>)>,
    mut due: Query<(&WindowHandle, &DPI, &mut TaskbarIcons), IconDue>,
    mut calls: ResMut<C>,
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
    for (handle, dpi, mut icons) in &mut due {
        for size in [IconSize::Big, IconSize::Small] {
            attach_icon(&mut *calls, *handle, dpi.dpi_y as u32, size, &mut icons);
        }
    }
}

fn attach_icon(
    calls: &mut impl IconCalls,
    hwnd: WindowHandle,
    dpi: u32,
    size: IconSize,
    icons: &mut TaskbarIcons,
) {
    let cached = icons
        .0
        .iter()
        .find(|(d, s, _)| *d == dpi && *s == size)
        .map(|(_, _, icon)| *icon);
    let icon = match cached {
        Some(icon) => icon,
        None => match calls.load(size, dpi) {
            Ok(icon) => {
                icons.0.push((dpi, size, icon));
                icon
            }
            Err(error) => {
                warn!(
                    event = "taskbar_button_icon_failed",
                    size = size.label(),
                    dpi,
                    error = %error,
                    "[taskbar_button] アイコンを読めない。付けずに続ける"
                );
                return;
            }
        },
    };
    if let Err(error) = calls.post(hwnd, size, icon) {
        warn!(
            event = "taskbar_button_icon_failed",
            size = size.label(),
            dpi,
            error = %error,
            "[taskbar_button] アイコンを付けられない。付けずに続ける"
        );
    }
}

#[cfg(test)]
#[path = "taskbar_button_tests.rs"]
mod tests;
