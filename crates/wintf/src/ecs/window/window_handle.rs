//! WindowHandle コンポーネントとライフサイクルフック
//!
//! 作成済みウィンドウのハンドル情報とDPI関連の処理を提供する。窓でない取っ手の包み型もここに置く。

use core::ffi::c_void;

use bevy_ecs::prelude::*;
use tracing::debug;

use crate::api::*;
use crate::bindings::{
    AdjustWindowRectExForDpi, GWL_EXSTYLE, GWL_STYLE, GetDpiForWindow, HANDLE, HCURSOR, HMODULE,
    HMONITOR, HWND, IsIconic,
};
use crate::ecs::types::{RectI, from_rect, to_rect};
use crate::win_style::{WindowExStyleFlags, WindowStyleFlags};

use super::dpi::DPI;

/// 生の値から取っ手を組む（wintf の本番で取っ手を組み直すのはここだけ）。
fn handle_from_raw<T>(raw: *mut c_void) -> *mut T {
    raw as *mut T
}

// ============================================================================
// WindowHandle
// ============================================================================

/// 作成済みウィンドウのハンドル情報（システムが自動的に設定）
#[derive(Component, Debug, Copy, Clone)]
#[component(storage = "SparseSet", on_add = on_window_handle_add, on_remove = on_window_handle_remove)]
#[repr(transparent)]
pub struct WindowHandle {
    hwnd: HWND,
}

// SAFETY: WindowHandle は `hwnd: HWND` を持つ。
// 作る: UI スレッド（UISetup の `create_windows` が呼ぶ `EcsWindowFactory::create_window` が入れ、窓の手続きの
// `WindowMessage::from_executor` が値を写すために一時に作る。World は UI スレッドの `WinApp` が `Rc<RefCell<EcsWorld>>` で持ち、
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。例外は 1 つで、areka-session の矩形の読み手
// （`ghost_session_scope_rect.rs` の `standing`）は、`WindowKey` の整数から一時の値を自分のスレッドで作り、錠つきの表を引く
// `standing_rect` にだけ渡して、そこで捨てる。UI スレッドの中では、`window_insets.rs` の `receive` が、最小化を
// 尋ねるために `HWND` から一時に作る。
// 使う: 上の一時の値を除き、同じ UI スレッドだけ。wintf の Input の `dispatch_drag_events`、UISetup の `apply_window_pos_changes`・`apply_window_insets`・`apply_window_hidden`、GraphicsSetup の
// `init_window_graphics`、PreRenderSurface の `update_output_white`、FrameFinalize の `tooltip_frame`・`establish_owner_links`・
// `apply_window_band`・`apply_window_beside`・`apply_zorder_pair_maintenance`・`apply_zorder_chain`・
// `recheck_window_beside`、hook の `on_window_handle_add`・
// `on_window_handle_remove`、窓の手続きの `WM_WINDOWPOSCHANGED`、`spawn_local` で UI スレッドに回るクリック透過の判定
// `prune_dead_targets` とカーソルの答え `push_cursor`、`WindowPos::to_window_coords`。wintf の外では areka-placement の
// FrameFinalize の `register_ghost_windows_click_through` とドラッグの observer が呼ぶ `balloon_drag_held`・`apply_balloon_shift`・
// `enqueue_window_set_pos`、`&mut World` を取る `refresh_osuwari_targets`（`osuwari_watch.rs`。`as_raw` で窓の番号の
// 整数に写すだけ）、`begin_osuwari` が呼ぶ `acquire_osuwari_target`（`osuwari_watch.rs`。同じく番号に写すだけ）、areka-runtime の
// `publish_beside` が呼ぶ `owner_of`（`frame/osuwari_follow.rs`。`&World` で読み、`as_raw` の値を比べるだけ）、同じ crate の
// シェルの動きの相の `window_presence`（`frame/keyframe_motion.rs`。`&World` で読み、最小化を尋ねるだけ）、areka-placement の `resize_window_by`（`follow/window_move.rs`。最小化を尋ねるだけ）、areka-session の FrameFinalize の `sync_scope_window_table` と `&mut World` を取る `wire_reader`（読み手のスレッドと
// 分ける表へは `WindowKey` の整数に写して渡す）、本体のメニューの Input の `poll_menu_query` と押し離しの受け手が呼ぶ
// `handle_release`・`poll_once`・`finish`。係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。
// 捨てる: UI スレッド（窓の実体の despawn か、UI スレッドが持つ World と一緒に落ちる。窓そのものを壊すのは `WM_NCDESTROY`／
// `DestroyWindow` で、この型の Drop ではない）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、指す先をこの型が読み書きすることは無い。どの値も作ったスレッドの
// 外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for WindowHandle {}
// SAFETY: 共有の参照 `&WindowHandle` を持つのは UI スレッドの係と関数だけ（上と同じ World の持ち方とスケジュールの固定）で、同時の読みが起きない。
// 矩形の読み手の一時の値は、参照を別のスレッドへ渡さない。
unsafe impl Sync for WindowHandle {}

impl WindowHandle {
    /// 生の値から取っ手を作る。
    pub fn from_raw(raw: *mut c_void) -> WindowHandle {
        WindowHandle {
            hwnd: handle_from_raw(raw),
        }
    }

    pub(crate) fn new(hwnd: HWND) -> WindowHandle {
        WindowHandle { hwnd }
    }

    /// 取っ手の生の値。
    pub fn as_raw(self) -> *mut c_void {
        self.hwnd as *mut c_void
    }

    pub(crate) fn hwnd(self) -> HWND {
        self.hwnd
    }

    /// 窓が最小化されているかを答える。
    pub fn is_minimized(&self) -> bool {
        // SAFETY: Win32 境界。取っ手の値を渡すだけの読みで、無効な取っ手には偽が返る。
        unsafe { IsIconic(self.hwnd) }.as_bool()
    }

    /// ウィンドウのDPI値を取得
    pub fn get_dpi(&self) -> u32 {
        // SAFETY: Win32 境界。窓の DPI を読むだけで、無効な取っ手には 0 が返る。
        unsafe { GetDpiForWindow(self.hwnd) }
    }

    /// ウィンドウスタイルと拡張スタイルを取得
    pub fn get_style(&self) -> Result<(WindowStyleFlags, WindowExStyleFlags), String> {
        let style = match get_window_long_ptr(self.hwnd, GWL_STYLE) {
            Ok(v) => WindowStyleFlags(v as u32),
            Err(e) => {
                return Err(format!(
                    "GetWindowLongPtrW(GWL_STYLE) failed for HWND {:?}: {:?}",
                    self.hwnd, e
                ));
            }
        };

        let ex_style = match get_window_long_ptr(self.hwnd, GWL_EXSTYLE) {
            Ok(v) => WindowExStyleFlags(v as u32),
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
    /// * `Ok(RectI)` - ウィンドウ全体の矩形
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn client_to_window_rect(&self, client_rect: RectI) -> Result<RectI, String> {
        let (style, ex_style) = self.get_style()?;
        let dpi = self.get_dpi();
        if dpi == 0 {
            return Err(format!(
                "GetDpiForWindow returned 0 for HWND {:?}",
                self.hwnd
            ));
        }

        let mut rect = to_rect(client_rect);
        // SAFETY: Win32 境界。スタック上の矩形を書き換えるだけで、窓の状態は変えない。
        let result =
            unsafe { AdjustWindowRectExForDpi(&mut rect, style.0, false.into(), ex_style.0, dpi) }
                .ok();

        if result.is_err() {
            return Err(format!(
                "AdjustWindowRectExForDpi failed for HWND {:?}: {:?}",
                self.hwnd, result
            ));
        }

        Ok(from_rect(rect))
    }

    /// ウィンドウ全体RECTをクライアント領域RECTに変換（逆変換）
    ///
    /// `AdjustWindowRectExForDpi` の逆変換。
    ///
    /// # Arguments
    /// * `window_rect` - ウィンドウ全体の矩形
    ///
    /// # Returns
    /// * `Ok(RectI)` - クライアント領域の矩形
    /// * `Err(String)` - 変換失敗時のエラーメッセージ
    pub fn window_to_client_rect(&self, window_rect: RectI) -> Result<RectI, String> {
        let origin_client = RectI {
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

        Ok(RectI {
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
        let client_rect = RectI {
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
        let window_rect = RectI {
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
// 窓でない取っ手
// ============================================================================

macro_rules! raw_handle {
    ($(#[$doc:meta])* $name:ident($raw:ty)) => {
        $(#[$doc])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
        #[repr(transparent)]
        pub struct $name($raw);

        impl $name {
            /// 生の値から取っ手を作る。
            pub fn from_raw(raw: *mut c_void) -> Self {
                Self(handle_from_raw(raw))
            }

            /// 取っ手の生の値。
            pub fn as_raw(self) -> *mut c_void {
                self.0 as *mut c_void
            }

            #[allow(dead_code, reason = "ThreadHandle は公開の口のための型で、crate の中では生の値を読まない")]
            pub(crate) fn get(self) -> $raw {
                self.0
            }
        }
    };
}

raw_handle!(
    /// カーソルの取っ手（`HCURSOR`）。
    CursorHandle(HCURSOR)
);
raw_handle!(
    /// モニターの取っ手（`HMONITOR`）。
    MonitorHandle(HMONITOR)
);
raw_handle!(
    /// モジュールの取っ手（`HMODULE`）。
    ModuleHandle(HMODULE)
);
raw_handle!(
    /// スレッドの取っ手（`HANDLE`）。
    ThreadHandle(HANDLE)
);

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
        // SAFETY: Win32 境界。窓の DPI を読むだけ。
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
        crate::ecs::cursor::answer::forget_last_shown(*handle);
        super::window_insets::forget(hwnd);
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

    /// 包み型は取っ手と同じ大きさで、生の値を変えずに往復する。
    #[test]
    fn handle_wrappers_round_trip_the_raw_value() {
        use core::mem::size_of;
        assert_eq!(size_of::<WindowHandle>(), size_of::<HWND>());
        assert_eq!(size_of::<CursorHandle>(), size_of::<HCURSOR>());
        assert_eq!(size_of::<MonitorHandle>(), size_of::<HMONITOR>());
        assert_eq!(size_of::<ModuleHandle>(), size_of::<HMODULE>());
        assert_eq!(size_of::<ThreadHandle>(), size_of::<HANDLE>());

        let raw = 0x1234usize as *mut c_void;
        assert_eq!(WindowHandle::from_raw(raw).as_raw(), raw);
        assert_eq!(WindowHandle::from_raw(raw).hwnd() as *mut c_void, raw);
        assert_eq!(CursorHandle::from_raw(raw).as_raw(), raw);
        assert_eq!(MonitorHandle::from_raw(raw).as_raw(), raw);
        assert_eq!(ModuleHandle::from_raw(raw).as_raw(), raw);
        assert_eq!(ThreadHandle::from_raw(raw).get(), raw);
        assert_eq!(
            CursorHandle::from_raw(raw),
            CursorHandle::from_raw(raw),
            "同じ生の値の取っ手は等しい"
        );
    }

    /// 枠のある様式（`WS_OVERLAPPEDWINDOW`）の見えない実窓で、クライアント → 外枠 →
    /// クライアントの変換が元の値に戻ることを確かめる。既定の `WS_POPUP` は枠の差が 0 で、
    /// `window_to_client_rect` の引き算の符号を誤っても赤にならないため、差が 0 でない窓で見る。
    #[test]
    fn framed_window_client_to_window_round_trips() {
        crate::api::with_test_window(
            0,
            crate::bindings::WS_OVERLAPPEDWINDOW as u32,
            None,
            |hwnd| {
                let handle = WindowHandle::new(hwnd);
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

    #[test]
    fn is_minimized_follows_the_os_mark() {
        crate::api::with_test_window(0, crate::bindings::WS_POPUP, None, |hwnd| {
            let handle = WindowHandle::new(hwnd);
            assert!(!handle.is_minimized());
            crate::api::mark_minimized(hwnd);
            assert!(handle.is_minimized());
        });
    }
}
