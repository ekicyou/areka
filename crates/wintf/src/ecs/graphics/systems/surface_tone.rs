//! 根の合成の色空間と窓の画面の白の倍率を、木の描画面へ届ける係。

use super::init::format_entity_name;
use crate::bindings::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use crate::com::display_config::{self, MonitorOutput};
use crate::ecs::App;
use crate::ecs::graphics::color::{ComposeMode, SurfaceTone, white_scale};
use crate::ecs::graphics::{SurfaceGraphics, SurfaceGraphicsDirty};
use crate::ecs::window::{MonitorHandle, WindowHandle};
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use std::collections::HashSet;
use tracing::{debug, info, warn};

/// 窓の今の画面（HMONITOR の値）と白の倍率。
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct OutputMonitor {
    pub hmonitor: isize,
    pub white_scale: f32,
}

type ProbeFn = dyn Fn(WindowHandle) -> (isize, windows_core::Result<MonitorOutput>) + Send + Sync;

/// 窓の画面とその出口の明るさを読む口（無ければ OS から読む）。
#[derive(Resource)]
pub struct OutputProbe(pub Box<ProbeFn>);

fn read_window_output(handle: WindowHandle) -> (isize, windows_core::Result<MonitorOutput>) {
    // SAFETY: MonitorFromWindow は窓ハンドルを読むだけで、無効なハンドルにも近い画面か NULL を返す。
    let monitor = unsafe { MonitorFromWindow(handle.hwnd(), MONITOR_DEFAULTTONEAREST as u32) };
    (
        monitor as isize,
        display_config::read(MonitorHandle::from_raw(monitor as *mut core::ffi::c_void)),
    )
}

/// 窓ができたときと出口の明るさを読み直す印が立ったときだけ窓の画面を読み、白の倍率を窓に置く。
pub fn update_output_white(
    mut commands: Commands,
    app: Option<ResMut<App>>,
    probe: Option<Res<OutputProbe>>,
    mut windows: Query<(
        Entity,
        &WindowHandle,
        Option<&mut OutputMonitor>,
        Option<&Name>,
    )>,
) {
    let stale = app.is_some_and(|mut app| app.take_output_tone_stale());
    for (entity, handle, current, name) in &mut windows {
        if current.is_some() && !stale {
            continue;
        }
        let (hmonitor, read) = match &probe {
            Some(p) => (p.0)(*handle),
            None => read_window_output(*handle),
        };
        let window = format_entity_name(entity, name);
        let scale = match &read {
            Ok(out) => white_scale(out.hdr, out.sdr_white_nits),
            Err(err) => {
                warn!(
                    window = %window,
                    hmonitor = format_args!("0x{:X}", hmonitor),
                    hresult = format_args!("0x{:08X}", err.code().0),
                    "output white level unreadable: drawing with scRGB 1.0"
                );
                1.0
            }
        };
        let previous = current.as_ref().map_or(1.0, |c| c.white_scale);
        let changed = scale != previous;
        if let Ok(out) = &read {
            debug!(
                window = %window,
                hmonitor = format_args!("0x{:X}", hmonitor),
                hdr = out.hdr,
                sdr_white_nits = out.sdr_white_nits,
                white_scale = scale,
                changed,
                "output white re-read"
            );
        }
        if changed && let Ok(out) = &read {
            info!(
                window = %window,
                hmonitor = format_args!("0x{:X}", hmonitor),
                hdr = out.hdr,
                sdr_white_nits = out.sdr_white_nits,
                white_scale = scale,
                "output white scale changed"
            );
        }
        let next = OutputMonitor {
            hmonitor,
            white_scale: scale,
        };
        match current {
            Some(mut c) if c.white_scale != scale => *c = next,
            Some(mut c) => c.bypass_change_detection().hmonitor = hmonitor,
            None => {
                commands.entity(entity).insert(next);
            }
        }
    }
}

type ToneSource = (
    Entity,
    Option<Ref<'static, ComposeMode>>,
    Option<&'static Name>,
);
type ToneSourceChanged = Or<(Changed<ComposeMode>, Changed<OutputMonitor>)>;

/// 作られた描画面と、根の合成の色空間か窓の白の倍率が変わった木の描画面に、根から引いた値を書く。
pub fn resolve_surface_tone(
    changed: Query<ToneSource, ToneSourceChanged>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    modes: Query<&ComposeMode>,
    outputs: Query<&OutputMonitor>,
    mut surfaces: Query<(Entity, &mut SurfaceGraphics, &mut SurfaceGraphicsDirty)>,
) {
    let mut targets: HashSet<Entity> = surfaces
        .iter_mut()
        .filter(|(_, s, _)| s.is_added())
        .map(|(e, _, _)| e)
        .collect();
    for (root, mode, name) in &changed {
        if mode.is_some_and(|m| m.is_changed() && *m == ComposeMode::F16) {
            debug!(
                root = %format_entity_name(root, name),
                "compose mode F16 found on root"
            );
        }
        targets.insert(root);
        targets.extend(children.iter_descendants(root));
    }
    for entity in targets {
        let Ok((_, surface, dirty)) = surfaces.get_mut(entity) else {
            continue;
        };
        apply_tone(entity, surface, dirty, &parents, &modes, &outputs);
    }
}

fn apply_tone(
    entity: Entity,
    mut surface: Mut<SurfaceGraphics>,
    mut dirty: Mut<SurfaceGraphicsDirty>,
    parents: &Query<&ChildOf>,
    modes: &Query<&ComposeMode>,
    outputs: &Query<&OutputMonitor>,
) {
    let mut tone = SurfaceTone::default();
    let (mut mode_found, mut white_found) = (false, false);
    for e in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
        if !mode_found && let Ok(m) = modes.get(e) {
            tone.mode = *m;
            mode_found = true;
        }
        if !white_found && let Ok(o) = outputs.get(e) {
            tone.white_scale = o.white_scale;
            white_found = true;
        }
        if mode_found && white_found {
            break;
        }
    }
    let surface = surface.bypass_change_detection();
    if surface.tone() == tone {
        return;
    }
    surface.set_tone(tone);
    let slot = surface.composite_slot();
    let Some(composite) = slot.as_mut() else {
        return;
    };
    // 合成の色空間が同じなら set_tone は作り直さず失敗しない。違えば違う尺度の値を混ぜないよう捨てて全部描く。
    if composite.tone().mode == tone.mode && composite.set_tone(tone).is_ok() {
        composite.request_present();
    } else {
        *slot = None;
    }
    dirty.set_changed();
}

/// 写しを失った入れ物を持つ描画面に描き直しを頼む。
pub fn retry_lost_present(
    mut surfaces: Query<(
        Entity,
        &SurfaceGraphics,
        &mut SurfaceGraphicsDirty,
        Option<&Name>,
    )>,
) {
    for (entity, surface, mut dirty, name) in &mut surfaces {
        if surface.composite().is_some_and(|c| c.present_lost()) {
            debug!(
                entity = %format_entity_name(entity, name),
                "redraw requested after lost present"
            );
            dirty.set_changed();
        }
    }
}
