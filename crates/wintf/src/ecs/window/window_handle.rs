//! WindowHandle コンポーネントとライフサイクルフック
//!
//! 作成済みウィンドウのハンドル情報とDPI関連の処理を提供する。

use bevy_ecs::prelude::*;
use tracing::debug;
use windows::Win32::Foundation::*;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::api::*;

use super::dpi::DPI;

// ============================================================================
// WindowHandle
// ============================================================================

/// 作成済みウィンドウのハンドル情報（システムが自動的に設定）
#[derive(Component, Debug, Copy, Clone)]
#[component(storage = "SparseSet", on_add = on_window_handle_add, on_remove = on_window_handle_remove)]
pub struct WindowHandle {
    pub hwnd: HWND,
}

// SAFETY: WindowHandle は `hwnd: HWND` を持つ。
// 作る: UI スレッド（UISetup の `create_windows` が呼ぶ `EcsWindowFactory::create_window` が入れ、窓の手続きの
// `WindowMessage::from_executor` が値を写すために一時に作る。World は UI スレッドの `WinApp` が `Rc<RefCell<EcsWorld>>` で持ち、
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。
// 使う: 同じ UI スレッドだけ。wintf の Input の `dispatch_drag_events`、UISetup の `apply_window_pos_changes`、GraphicsSetup の
// `init_window_graphics`、PreRenderSurface の `update_output_white`、FrameFinalize の `tooltip_frame`・`establish_owner_links`・
// `apply_window_band`・`apply_zorder_pair_maintenance`・`apply_zorder_chain`、hook の `on_window_handle_add`・
// `on_window_handle_remove`、窓の手続きの `WM_WINDOWPOSCHANGED`、`spawn_local` で UI スレッドに回るクリック透過の判定
// `prune_dead_targets` とカーソルの答え `push_cursor`、`WindowPos::to_window_coords`。wintf の外では areka-placement の
// FrameFinalize の `register_ghost_windows_click_through` とドラッグの observer が呼ぶ `balloon_drag_held`・`apply_balloon_shift`・
// `enqueue_window_set_pos`、areka-session の FrameFinalize の `sync_scope_window_table` と `&mut World` を取る `wire_reader`（読み手のスレッドと
// 分ける表へは `WindowKey` の整数に写して渡す）、本体のメニューの Input の `poll_menu_query` と押し離しの受け手が呼ぶ
// `handle_release`・`poll_once`・`finish`。係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。
// 捨てる: UI スレッド（窓の実体の despawn か、UI スレッドが持つ World と一緒に落ちる。窓そのものを壊すのは `WM_NCDESTROY`／
// `DestroyWindow` で、この型の Drop ではない）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for WindowHandle {}
// SAFETY: 共有の参照 `&WindowHandle` を持つのは UI スレッドの係と関数だけ（上と同じ World の持ち方とスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for WindowHandle {}

impl WindowHandle {
    /// 生の値から取っ手を作る（wintf の本番で `HWND` を組む唯一の所）。
    pub(crate) fn from_raw(raw: *mut core::ffi::c_void) -> WindowHandle {
        WindowHandle { hwnd: HWND(raw) }
    }

    /// ウィンドウのDPI値を取得
    pub fn get_dpi(&self) -> u32 {
        unsafe { GetDpiForWindow(self.hwnd) }
    }

    /// ウィンドウスタイルと拡張スタイルを取得
    pub fn get_style(&self) -> Result<(WINDOW_STYLE, WINDOW_EX_STYLE), String> {
        let style = match get_window_long_ptr(self.hwnd, GWL_STYLE) {
            Ok(v) => WINDOW_STYLE(v as u32),
            Err(e) => {
                return Err(format!(
                    "GetWindowLongPtrW(GWL_STYLE) failed for HWND {:?}: {:?}",
                    self.hwnd, e
                ));
            }
        };

        let ex_style = match get_window_long_ptr(self.hwnd, GWL_EXSTYLE) {
            Ok(v) => WINDOW_EX_STYLE(v as u32),
            Err(e) => {
                return Err(format!(
                    "GetWindowLongPtrW(GWL_EXSTYLE) failed for HWND {:?}: {:?}",
                    self.hwnd, e
                ));
            }
        };

        Ok((style, ex_style))
    }

    /// クライアント領域RECTをウィンドウ全体RECTに変換
    ///
    /// # Arguments
    /// * `client_rect` - クライアント領域の矩形
    ///
    /// # Returns
    /// * `Ok(RECT)` - ウィンドウ全体の矩形
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn client_to_window_rect(&self, client_rect: RECT) -> Result<RECT, String> {
        let (style, ex_style) = self.get_style()?;
        let dpi = self.get_dpi();
        if dpi == 0 {
            return Err(format!(
                "GetDpiForWindow returned 0 for HWND {:?}",
                self.hwnd
            ));
        }

        let mut rect = client_rect;
        let result = unsafe { AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, dpi) };

        if result.is_err() {
            return Err(format!(
                "AdjustWindowRectExForDpi failed for HWND {:?}: {:?}",
                self.hwnd, result
            ));
        }

        Ok(rect)
    }

    /// ウィンドウ全体RECTをクライアント領域RECTに変換（逆変換）
    ///
    /// `AdjustWindowRectExForDpi` の逆変換。
    ///
    /// # Arguments
    /// * `window_rect` - ウィンドウ全体の矩形
    ///
    /// # Returns
    /// * `Ok(RECT)` - クライアント領域の矩形
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn window_to_client_rect(&self, window_rect: RECT) -> Result<RECT, String> {
        let origin_client = RECT {
            left: 0,
            top: 0,
            right: 100, // サイズは差分計算には影響しない
            bottom: 100,
        };
        let origin_window = self.client_to_window_rect(origin_client)?;

        let left_diff = origin_window.left - origin_client.left;
        let top_diff = origin_window.top - origin_client.top;
        let right_diff = origin_window.right - origin_client.right;
        let bottom_diff = origin_window.bottom - origin_client.bottom;

        Ok(RECT {
            left: window_rect.left - left_diff,
            top: window_rect.top - top_diff,
            right: window_rect.right - right_diff,
            bottom: window_rect.bottom - bottom_diff,
        })
    }

    /// クライアント領域の座標・サイズをウィンドウ全体の座標・サイズに変換
    ///
    /// # Arguments
    /// * `position` - クライアント領域の左上座標
    /// * `size` - クライアント領域のサイズ
    ///
    /// # Returns
    /// * `Ok((x, y, width, height))` - ウィンドウ全体座標
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn client_to_window_coords(
        &self,
        position: crate::ecs::Point,
        size: crate::ecs::SizeI,
    ) -> Result<(i32, i32, i32, i32), String> {
        let client_rect = RECT {
            left: position.x,
            top: position.y,
            right: position.x + size.width,
            bottom: position.y + size.height,
        };
        let window_rect = self.client_to_window_rect(client_rect)?;
        Ok((
            window_rect.left,
            window_rect.top,
            window_rect.right - window_rect.left,
            window_rect.bottom - window_rect.top,
        ))
    }

    /// ウィンドウ全体の座標・サイズをクライアント領域の座標・サイズに変換
    ///
    /// # Arguments
    /// * `x` - ウィンドウ左上X座標
    /// * `y` - ウィンドウ左上Y座標
    /// * `width` - ウィンドウ幅
    /// * `height` - ウィンドウ高さ
    ///
    /// # Returns
    /// * `Ok((POINT, SIZE))` - クライアント領域の座標とサイズ
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn window_to_client_coords(
        &self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<(crate::ecs::Point, crate::ecs::SizeI), String> {
        let window_rect = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let client_rect = self.window_to_client_rect(window_rect)?;
        Ok((
            crate::ecs::Point {
                x: client_rect.left,
                y: client_rect.top,
            },
            crate::ecs::SizeI {
                width: client_rect.right - client_rect.left,
                height: client_rect.bottom - client_rect.top,
            },
        ))
    }
}

// ============================================================================
// WindowHandle lifecycle hooks
// ============================================================================

/// WindowHandleコンポーネントが追加された直後に呼ばれるフック
fn on_window_handle_add(
    mut world: bevy_ecs::world::DeferredWorld,
    hook: bevy_ecs::lifecycle::HookContext,
) {
    let entity = hook.entity;
    if let Some(handle) = world.get::<WindowHandle>(entity) {
        let hwnd = handle.hwnd;
        debug!(
            entity = ?entity,
            hwnd = ?hwnd,
            "WindowHandle added"
        );

        // on_window_add がシステム DPI で事前挿入済み。実際値と違うときだけ更新する（マルチモニタ）。
        let dpi_value = unsafe { GetDpiForWindow(hwnd) };
        let dpi_component = if dpi_value > 0 {
            DPI::from_dpi(dpi_value as u16, dpi_value as u16)
        } else {
            DPI::default()
        };
        let existing_dpi = world.get::<DPI>(entity).copied();
        if existing_dpi != Some(dpi_component) {
            debug!(
                entity = ?entity,
                old_dpi = ?existing_dpi,
                new_dpi_x = dpi_component.dpi_x,
                new_dpi_y = dpi_component.dpi_y,
                "DPI updated from GetDpiForWindow (differs from system DPI)"
            );
            world.commands().entity(entity).insert(dpi_component);
        } else {
            debug!(
                entity = ?entity,
                dpi_x = dpi_component.dpi_x,
                dpi_y = dpi_component.dpi_y,
                "DPI unchanged (matches pre-initialized system DPI)"
            );
        }

        if let Some(mut app) = world.get_resource_mut::<crate::ecs::app::App>() {
            app.on_window_created(entity);
        }
    }
}

/// WindowHandleコンポーネントが削除される直前に呼ばれるフック
fn on_window_handle_remove(
    mut world: bevy_ecs::world::DeferredWorld,
    hook: bevy_ecs::lifecycle::HookContext,
) {
    let entity = hook.entity;
    // このタイミングではまだWindowHandleにアクセスできる
    if let Some(handle) = world.get::<WindowHandle>(entity) {
        let hwnd = handle.hwnd;
        crate::ecs::cursor::answer::forget_last_shown(hwnd);
        debug!(
            entity = ?entity,
            hwnd = ?hwnd,
            "Entity being removed, window handle released"
        );

        // アプリに通知（ウィンドウカウント更新）。OS の窓の破棄はここでは行わず、
        // 登録簿の掃除（`reconcile_window_registry`）が `RemovedComponents<Window>` を見て行う。
        if let Some(mut app) = world.get_resource_mut::<crate::ecs::app::App>() {
            app.on_window_destroyed(entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `WindowHandle` は手動 `unsafe impl Send/Sync` で Send+Sync を表明している。
    /// 手動 impl が外れて Send/Sync が壊れたらコンパイル時に検出する。
    #[test]
    fn test_window_handle_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<WindowHandle>();
    }

    /// 枠のある様式（`WS_OVERLAPPEDWINDOW`）の見えない実窓で、クライアント → 外枠 →
    /// クライアントの変換が元の値に戻ることを確かめる。既定の `WS_POPUP` は枠の差が 0 で、
    /// `window_to_client_rect` の引き算の符号を誤っても赤にならないため、差が 0 でない窓で見る。
    #[test]
    fn framed_window_client_to_window_round_trips() {
        crate::api::with_test_window(
            WINDOW_EX_STYLE::default(),
            WS_OVERLAPPEDWINDOW,
            None,
            |hwnd| {
                let handle = WindowHandle { hwnd };
                let position = crate::ecs::Point { x: 100, y: 200 };
                let size = crate::ecs::SizeI {
                    width: 300,
                    height: 150,
                };
                let (x, y, w, h) = handle
                    .client_to_window_coords(position, size)
                    .expect("client_to_window_coords");
                // 枠の差が 0 だと符号の誤りを見分けられないので、外枠が広がっていることを先に確かめる
                assert!(
                    x < position.x && y < position.y && w > size.width && h > size.height,
                    "外枠がクライアントより広くない: ({x}, {y}, {w}, {h})"
                );
                let (back_pos, back_size) = handle
                    .window_to_client_coords(x, y, w, h)
                    .expect("window_to_client_coords");
                assert_eq!((back_pos.x, back_pos.y), (position.x, position.y));
                assert_eq!(
                    (back_size.width, back_size.height),
                    (size.width, size.height)
                );
            },
        );
    }
}
