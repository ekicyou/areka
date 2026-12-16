//! 窓を OS の水準で隠す印と、その付け外しを窓書込の指令へ写す系。

use bevy_ecs::prelude::*;
use tracing::{debug, trace};

use super::command::SetWindowPosCommand;
use super::transition_diag::{ORIGIN_WINDOW_HIDDEN, WriteTag};
use super::window_handle::WindowHandle;
use super::{KeepDirectlyAbove, ReassertZOrder};
use crate::api::get_foreground_window;
use crate::bindings::{
    HWND, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
};
use crate::win_style::SetWindowPosFlags;

/// 付いている間、窓を OS の水準で隠す印。生成の前に付いていれば、隠した状態で作る。
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WindowHidden;

/// 印 [`WindowHidden`] の付け外しを、表示の旗だけの指令へ写す系。
///
/// 窓がまだ無い実体は写さない（生成の側が印を読む）。
///
/// 出した窓の組には、次の回で重なりの直し（[`ReassertZOrder`]）を頼む。重なりの実測は
/// 見えない窓を読み飛ばし、出す指令が流れるのは刻みの後なので、同じ回に頼むと出る前の
/// 並びで判断してしまう。次の回は、積んだ指令が立てる起床の旗で必ず回る。
///
/// 前面は取らない。隠す窓が前面のときだけ、同じ回に出す組のキャラクターの窓（組の相手の窓）へ渡す。
/// `SWP_NOACTIVATE` つきで隠した窓は前面のまま残り、見えない窓が Alt＋F4 などのキーを受け続けるため。
pub fn apply_window_hidden(
    commands: Commands,
    shown: Local<Vec<Entity>>,
    pairs: Query<(Entity, &KeepDirectlyAbove)>,
    hidden: Query<(Entity, &WindowHandle), Added<WindowHidden>>,
    unmarked: RemovedComponents<WindowHidden>,
    visible: Query<&WindowHandle, Without<WindowHidden>>,
) {
    apply_hidden(
        commands,
        shown,
        pairs,
        hidden,
        unmarked,
        visible,
        get_foreground_window,
    );
}

/// 系の中身（前面の窓の読みを引数で受ける）。
fn apply_hidden(
    mut commands: Commands,
    mut shown: Local<Vec<Entity>>,
    pairs: Query<(Entity, &KeepDirectlyAbove)>,
    hidden: Query<(Entity, &WindowHandle), Added<WindowHidden>>,
    mut unmarked: RemovedComponents<WindowHidden>,
    visible: Query<&WindowHandle, Without<WindowHidden>>,
    foreground: impl FnOnce() -> Option<HWND>,
) {
    if !shown.is_empty() {
        for (entity, declaration) in &pairs {
            if shown.contains(&entity) || shown.contains(&declaration.peer) {
                commands.entity(entity).insert(ReassertZOrder::default());
            }
        }
        shown.clear();
    }
    let mut hiding = hidden.iter().peekable();
    let foreground = hiding.peek().and_then(|_| foreground());
    let mut hand_over = false;
    for (entity, handle) in hiding {
        hand_over |= Some(handle.hwnd()) == foreground;
        enqueue_visibility(entity, *handle, SWP_HIDEWINDOW | SWP_NOACTIVATE);
    }
    for entity in unmarked.read() {
        match visible.get(entity) {
            Ok(handle) => {
                let heir = hand_over && pairs.iter().any(|(_, pair)| pair.peer == entity);
                let keep = if heir { 0 } else { SWP_NOACTIVATE };
                enqueue_visibility(entity, *handle, SWP_SHOWWINDOW | keep);
                hand_over &= !heir;
                shown.push(entity);
            }
            Err(_) => trace!(
                ?entity,
                "[apply_window_hidden] 窓が無いか、印が付け直されているので出さない"
            ),
        }
    }
    if hand_over {
        debug!("[apply_window_hidden] 前面の窓を隠したが、同じ回に出す組が無いので前面を渡さない");
    }
}

/// 位置・大きさを変えず、表示の旗だけを書く指令を積む（`SWP_NOACTIVATE` の無い指令だけが前面を受け取る）。
fn enqueue_visibility(entity: Entity, handle: WindowHandle, visibility: i32) {
    debug!(
        ?entity,
        hwnd = ?handle.hwnd(),
        show = visibility & SWP_SHOWWINDOW != 0,
        activate = visibility & SWP_NOACTIVATE == 0,
        "[apply_window_hidden] 窓の見え方の指令を積む"
    );
    let flags = visibility | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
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
