//! 全画面のアプリの判定（前面の窓が、ゴーストの窓と同じモニタの全体を覆っているか）。

use bevy_ecs::prelude::*;
use tracing::warn;
use wintf::ecs::window::{LookRequest, OtherWindows, WindowView};

use super::osuwari_target::{is_shell, needs_exe};
use super::visibility::rects_intersect;
use super::window_move::window_rect_of;
use super::{MonitorDpiTable, MonitorFrame, MonitorSnapshot, RectPx, monitor_frames};

#[cfg(test)]
#[path = "full_screen_tests.rs"]
mod tests;

/// 全画面のアプリを使っているか調べられなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullScreenUnreadable {
    /// ほかの窓を読む口が World に無い。
    NoWindowPort,
    /// モニタの表が無いか、0 台である。
    NoMonitors,
    /// 前面の窓の枠が読めない。
    NoFrame,
}

/// `windows`（見えている窓）のどれかと同じモニタを、前面の窓が全画面で覆っているか。
pub fn full_screen_over(world: &World, windows: &[Entity]) -> Result<bool, FullScreenUnreadable> {
    let port = world
        .get_non_send::<OtherWindows>()
        .ok_or(FullScreenUnreadable::NoWindowPort)?;
    let monitors = match (
        world.get_resource::<MonitorSnapshot>(),
        world.get_resource::<MonitorDpiTable>(),
    ) {
        (Some(snapshot), Some(table)) => monitor_frames(snapshot, table),
        _ => Vec::new(),
    };
    if monitors.is_empty() {
        return Err(FullScreenUnreadable::NoMonitors);
    }
    let ghost: Vec<_> = windows
        .iter()
        .filter_map(|&window| {
            let rect = window_rect_of(world, window);
            if rect.is_none() {
                warn!(
                    entity = ?window,
                    "[full-screen] 窓の位置または寸が未確定で矩形を組めない → この窓はどのモニタにも無いものとする"
                );
            }
            rect
        })
        .collect();
    let view = port.look(LookRequest {
        ids: &[],
        titles: false,
        needs_exe,
    });
    judge(&view, &monitors, &ghost)
}

/// 読んだ事実だけで決める部分。
fn judge(
    view: &WindowView,
    monitors: &[MonitorFrame],
    ghost: &[RectPx],
) -> Result<bool, FullScreenUnreadable> {
    let Some(facts) = view
        .windows
        .iter()
        .find(|facts| Some(facts.id) == view.foreground)
    else {
        return Ok(false);
    };
    if facts.process == view.own_process
        || is_shell(facts)
        || !facts.visible
        || facts.minimized
        || facts.cloaked
    {
        return Ok(false);
    }
    let frame = facts.frame.ok_or(FullScreenUnreadable::NoFrame)?;
    Ok(monitors.iter().any(|monitor| {
        let bounds = monitor.bounds;
        let whole = frame.left <= bounds.left
            && frame.top <= bounds.top
            && frame.right >= bounds.right
            && frame.bottom >= bounds.bottom;
        // 作業領域が全体と同じモニタでは、最大化した窓も全体を覆う。
        let not_maximized = monitor.work_area != bounds || !facts.captioned;
        whole && not_maximized && ghost.iter().any(|&rect| rects_intersect(rect, bounds))
    }))
}
