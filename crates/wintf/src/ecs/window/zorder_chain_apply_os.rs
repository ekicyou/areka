//! 窓の手掛かり `hwnd_of` と、実行環境（OS）への窓口 6 本を持つ子モジュール。

use bevy_ecs::prelude::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GWLP_HWNDPARENT, GetWindow};

use crate::api::{clear_window_owner, get_window_long_ptr, set_window_owner};

use super::super::command::{SetWindowPosCommand, guarded_set_window_pos};
use super::super::zorder_pair::measure_windows_in_front;
use super::HandleQuery;
#[cfg(test)]
use super::double;

/// Entity の窓ハンドルを引く（実体が無い／ハンドル未取得はどちらも `None`）。
pub(super) fn hwnd_of(handles: &HandleQuery, entity: Entity) -> Option<HWND> {
    match handles.get(entity) {
        Ok(Some(handle)) => Some(handle.hwnd),
        Ok(None) | Err(_) => None,
    }
}

// ============================================================================
// 実行環境への窓口（6 本だけ・檻はここを替え玉へ差し替える）
// ============================================================================

/// いまその窓を所有している窓を読む。所有者が無ければ NULL の窓ハンドルが返る。
///
/// 読むのは `GWLP_HWNDPARENT` である——トップレベル窓に対するこの欄は親子関係ではなく
/// **owner** を指し、`set_window_owner`／`clear_window_owner` が書くのと同じ欄である
/// （`api.rs` の檻が `GetWindow(GW_OWNER)` と同じ値になることを実窓で固定している）。
/// 書いた欄をそのまま読み戻す形にしてあるので、照合が別の概念を突き合わせることがない。
pub(super) fn os_read_owner(hwnd: HWND) -> windows::core::Result<HWND> {
    #[cfg(test)]
    if let Some(scripted) = double::read_owner(hwnd) {
        return scripted;
    }
    get_window_long_ptr(hwnd, GWLP_HWNDPARENT)
        .map(|value| super::WindowHandle::from_raw(value as *mut _).hwnd)
}

/// 所有関係を外す。
pub(super) fn os_clear_owner(hwnd: HWND) -> windows::core::Result<()> {
    #[cfg(test)]
    if let Some(scripted) = double::clear_owner(hwnd) {
        return scripted;
    }
    clear_window_owner(hwnd)
}

/// 所有関係を張る（`owned` が `owner` に所有される）。
pub(super) fn os_set_owner(owned: HWND, owner: HWND) -> windows::core::Result<()> {
    #[cfg(test)]
    if let Some(scripted) = double::set_owner(owned, owner) {
        return scripted;
    }
    set_window_owner(owned, owner)
}

/// 生の重なりで 1 つ奥に居る窓を読む（不可視の窓も含む・`GW_HWNDNEXT`）。
///
/// **これは実測の口ではない**——実測は不可視の窓を読み飛ばす
/// [`os_measure_front`] が担う。こちらは「これから出す指令が現在位置と同じ位置を
/// 要求していないか」を確かめるためのものであり、`SetWindowPos` が見るのと同じ
/// **生の**並びを読まなければ意味を成さない。読むのは書く直前の 1 度だけである。
pub(super) fn os_raw_next(hwnd: HWND) -> Option<HWND> {
    #[cfg(test)]
    if let Some(scripted) = double::raw_next(hwnd) {
        return scripted;
    }
    // SAFETY: Win32 境界。窓ハンドルに対する読み取り専用の走査。
    unsafe { GetWindow(hwnd, GW_HWNDNEXT) }.ok()
}

/// 後押しを 1 回出す（遅延キューを通さず直に書く）。
pub(super) fn os_nudge(cmd: &SetWindowPosCommand) -> windows::core::Result<()> {
    #[cfg(test)]
    if let Some(scripted) = double::nudge(cmd) {
        return scripted;
    }
    // SAFETY: Win32 境界。渡すのは呼び出し側が保持する `HWND` と整数だけであり、
    // 所有権も生存参照も持ち出さない。位置・寸法の欄は指令の組み立て方から
    // `SWP_NOMOVE | SWP_NOSIZE` が立つため読まれない。
    unsafe {
        guarded_set_window_pos(
            cmd.hwnd,
            cmd.hwnd_insert_after,
            cmd.x,
            cmd.y,
            cmd.width,
            cmd.height,
            cmd.flags,
        )
    }
}

/// 指定窓より手前に居る**可視の**窓を、手前へ向かって辿って集める。
pub(super) fn os_measure_front(hwnd: HWND) -> Vec<HWND> {
    #[cfg(test)]
    if let Some(scripted) = double::measure_front(hwnd) {
        return scripted;
    }
    measure_windows_in_front(hwnd).windows
}
