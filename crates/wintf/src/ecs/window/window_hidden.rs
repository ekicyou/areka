//! 窓を OS の水準で隠す印と、その付け外しを窓書込の指令へ写す系。

use bevy_ecs::prelude::*;
use tracing::{debug, trace};

use super::command::SetWindowPosCommand;
use super::transition_diag::{ORIGIN_WINDOW_HIDDEN, WriteTag};
use super::window_handle::WindowHandle;
use crate::bindings::{
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
};
use crate::win_style::SetWindowPosFlags;

/// 付いている間、窓を OS の水準で隠す印。生成の前に付いていれば、隠した状態で作る。
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WindowHidden;

/// 印 [`WindowHidden`] の付け外しを、表示の旗だけの指令へ写す系。
///
/// 窓がまだ無い実体は写さない（生成の側が印を読む）。
pub fn apply_window_hidden(
    hidden: Query<(Entity, &WindowHandle), Added<WindowHidden>>,
    mut unmarked: RemovedComponents<WindowHidden>,
    visible: Query<&WindowHandle, Without<WindowHidden>>,
) {
    for (entity, handle) in &hidden {
        enqueue_visibility(entity, *handle, SWP_HIDEWINDOW);
    }
    for entity in unmarked.read() {
        match visible.get(entity) {
            Ok(handle) => enqueue_visibility(entity, *handle, SWP_SHOWWINDOW),
            Err(_) => trace!(
                ?entity,
                "[apply_window_hidden] 窓が無いか、印が付け直されているので出さない"
            ),
        }
    }
}

/// 位置・大きさ・重なり・前面を変えず、表示の旗だけを書く指令を積む。
fn enqueue_visibility(entity: Entity, handle: WindowHandle, visibility: i32) {
    debug!(
        ?entity,
        hwnd = ?handle.hwnd(),
        show = visibility == SWP_SHOWWINDOW,
        "[apply_window_hidden] 窓の見え方の指令を積む"
    );
    let flags = visibility | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    SetWindowPosCommand::enqueue(
        SetWindowPosCommand::new(handle, 0, 0, 0, 0, SetWindowPosFlags(flags as u32), None)
            .with_tag(WriteTag {
                origin: ORIGIN_WINDOW_HIDDEN,
                ..WriteTag::UNTAGGED
            }),
    );
}

#[cfg(test)]
#[path = "window_hidden_tests.rs"]
mod tests;
