//! ウィンドウ位置・サイズ・Z-order 管理
//!
//! - `ZOrder`: Z-order 設定
//! - `WindowPos`: ウィンドウ位置・サイズ・表示オプション（builder pattern）
//! - `SetWindowParentToLayoutRoot`: Window → LayoutRoot 親子関係設定コマンド

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use tracing::{debug, warn};

use crate::bindings::{
    AdjustWindowRectExForDpi, CW_USEDEFAULT, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST,
    RECT, SWP_ASYNCWINDOWPOS, SWP_DEFERERASE, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_NOCOPYBITS, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOREDRAW, SWP_NOSENDCHANGING, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW,
};
use crate::ecs::layout::LayoutRoot;
use crate::ecs::types::{Point, SizeI};
use crate::win_style::{SetWindowPosFlags, WindowExStyleFlags, WindowStyleFlags};

use super::window_handle::WindowHandle;

// ============================================================================
// ZOrder
// ============================================================================

/// Z-order の設定方法を表す列挙型
#[derive(Debug, Clone, Copy, Default)]
pub enum ZOrder {
    /// Z-orderを変更しない
    #[default]
    NoChange,
    /// 最前面（常に最前面）
    TopMost,
    /// 最前面ではない（通常のウィンドウ）
    NoTopMost,
    /// 最前面に配置
    Top,
    /// 最背面に配置
    Bottom,
    /// 指定したウィンドウの後ろに配置
    InsertAfter(WindowHandle),
}

impl PartialEq for ZOrder {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ZOrder::InsertAfter(a), ZOrder::InsertAfter(b)) => a.as_raw() == b.as_raw(),
            _ => core::mem::discriminant(self) == core::mem::discriminant(other),
        }
    }
}

impl Eq for ZOrder {}

// SAFETY: ZOrder は `InsertAfter(WindowHandle)` の枝で HWND を持つ。
// 作る: UI スレッド（`WindowPos` の欄として下の `WindowPos` と同じ所で作り、FrameFinalize の `apply_zorder_chain` の
// `nudge_command` と `apply_zorder_pair_maintenance` の `pair_fix_command` が局所の `WindowPos` に入れる。
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドだけ（枝の HWND を読むのは
// `get_hwnd_insert_after` で、呼ぶのは UISetup の `apply_window_pos_changes` と上の 2 つ。どれも `SetWindowPosCommand` へ写す）。
// 捨てる: UI スレッド（`WindowPos` と一緒に落ちるか、局所の値は上の 2 つの係の中で落ちる）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for ZOrder {}
// SAFETY: 共有の参照 `&ZOrder` を持つのは `WindowPos` を読む UI スレッドの係と関数だけ（`WindowPos` と同じ）で、同時の読みが起きない。
unsafe impl Sync for ZOrder {}

// ============================================================================
// WindowPos
// ============================================================================

/// ウィンドウの位置・サイズ・表示オプション
/// ウィンドウ作成時の初期位置・サイズにも使用される
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WindowPos {
    pub zorder: ZOrder,
    pub position: Option<Point>,
    pub size: Option<SizeI>,

    pub no_redraw: bool,        // SWP_NOREDRAW: 再描画しない
    pub no_activate: bool,      // SWP_NOACTIVATE: ウィンドウをアクティブにしない
    pub frame_changed: bool,    // SWP_FRAMECHANGED: フレーム変更を通知
    pub show_window: bool,      // SWP_SHOWWINDOW: ウィンドウを表示
    pub hide_window: bool,      // SWP_HIDEWINDOW: ウィンドウを非表示
    pub no_copy_bits: bool,     // SWP_NOCOPYBITS: クライアント領域をコピーしない
    pub no_owner_zorder: bool,  // SWP_NOOWNERZORDER: オーナーウィンドウのZ-orderを変更しない
    pub no_send_changing: bool, // SWP_NOSENDCHANGING: WM_WINDOWPOSCHANGINGを送信しない
    pub defer_erase: bool,      // SWP_DEFERERASE: WM_SYNCPAINTを送信しない
    pub async_window_pos: bool, // SWP_ASYNCWINDOWPOS: 非同期で処理
}

impl Default for WindowPos {
    fn default() -> Self {
        Self {
            zorder: ZOrder::NoChange,
            position: Some(Point {
                x: CW_USEDEFAULT,
                y: CW_USEDEFAULT,
            }),
            size: Some(SizeI {
                width: CW_USEDEFAULT,
                height: CW_USEDEFAULT,
            }),
            no_redraw: false,
            no_activate: false,
            frame_changed: false,
            show_window: false,
            hide_window: false,
            no_copy_bits: false,
            no_owner_zorder: false,
            no_send_changing: false,
            defer_erase: false,
            async_window_pos: false,
        }
    }
}

// SAFETY: WindowPos は `zorder: ZOrder`（`InsertAfter(WindowHandle)` の枝）を持つ。
// 作る: UI スレッド（hook の `on_window_add` が既定値を入れ、areka-placement の `spawn_scope_windows` が World へ spawn する。
// World は UI スレッドの `WinApp` が `Rc<RefCell<EcsWorld>>` で持ち、`single_threaded_schedules` が 13 本のスケジュールを
// UI スレッドに固定する）。使う: 同じ UI スレッドだけ。wintf の Input の `dispatch_drag_events`、Update の
// `detect_display_change_system`、UISetup の `create_windows`（`EcsWindowFactory::create_window`）・`apply_window_pos_changes`・
// `apply_window_insets`、
// PostLayout の `sync_window_arrangement_from_window_pos`・`window_pos_sync_system`、FrameFinalize の `tooltip_frame`・
// `apply_zorder_chain`・`apply_zorder_pair_maintenance`、窓の手続き（`WM_WINDOWPOSCHANGED` が書き、クリックの `screen_point` と
// 当たり判定の `hit_test_in_window_ex` が読む）、`spawn_local` で UI スレッドに回るクリック透過の判定 `evaluate_targets`。
// wintf の外では areka-placement・areka-runtime・areka-input の係・observer と `&World`／`&mut World` を取る関数（areka-runtime の
// Update の `frame_system` の段、areka-placement のドラッグの observer `on_char_drag`・`on_balloon_drag` と終わりの対・
// `enqueue_window_set_pos`・`resize_window_to`・`reset_window_positions`、areka-input の `on_char_pointer_released`・`notify_drag`）で、
// どれも UI スレッドの World を通る。係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない（例外の PostLayout の
// `sync_simple_arrangements`・`propagate_global_arrangements` の `par_iter_mut` は COM も HWND も持たない `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（窓の実体の despawn か、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 欄の HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for WindowPos {}
// SAFETY: 共有の参照 `&WindowPos` を持つのは UI スレッドの係と関数だけ（上と同じ World の持ち方とスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for WindowPos {}

impl WindowPos {
    /// 新しい WindowPos を作成
    pub fn new() -> Self {
        Self::default()
    }

    /// Z-order を設定
    pub fn with_zorder(mut self, zorder: ZOrder) -> Self {
        self.zorder = zorder;
        self
    }

    /// Z-orderを変更しない（デフォルト）
    pub fn zorder_no_change(mut self) -> Self {
        self.zorder = ZOrder::NoChange;
        self
    }

    /// 最前面（常に最前面）に配置
    pub fn zorder_topmost(mut self) -> Self {
        self.zorder = ZOrder::TopMost;
        self
    }

    /// 最前面ではない（通常のウィンドウ）に変更
    pub fn zorder_notopmost(mut self) -> Self {
        self.zorder = ZOrder::NoTopMost;
        self
    }

    /// 最前面に配置
    pub fn zorder_top(mut self) -> Self {
        self.zorder = ZOrder::Top;
        self
    }

    /// 最背面に配置
    pub fn zorder_bottom(mut self) -> Self {
        self.zorder = ZOrder::Bottom;
        self
    }

    /// 指定したウィンドウの後ろに配置
    pub fn zorder_insert_after(mut self, hwnd: WindowHandle) -> Self {
        self.zorder = ZOrder::InsertAfter(hwnd);
        self
    }

    /// 位置を設定
    pub fn with_position(mut self, position: Point) -> Self {
        self.position = Some(position);
        self
    }

    /// サイズを設定
    pub fn with_size(mut self, size: SizeI) -> Self {
        self.size = Some(size);
        self
    }

    /// SWP_NOREDRAW フラグを設定
    pub fn no_redraw(mut self, value: bool) -> Self {
        self.no_redraw = value;
        self
    }

    /// SWP_NOACTIVATE フラグを設定
    pub fn no_activate(mut self, value: bool) -> Self {
        self.no_activate = value;
        self
    }

    /// SWP_FRAMECHANGED フラグを設定
    pub fn frame_changed(mut self, value: bool) -> Self {
        self.frame_changed = value;
        self
    }

    /// SWP_SHOWWINDOW フラグを設定
    pub fn show_window(mut self, value: bool) -> Self {
        self.show_window = value;
        self
    }

    /// SWP_HIDEWINDOW フラグを設定
    pub fn hide_window(mut self, value: bool) -> Self {
        self.hide_window = value;
        self
    }

    /// SWP_NOCOPYBITS フラグを設定
    pub fn no_copy_bits(mut self, value: bool) -> Self {
        self.no_copy_bits = value;
        self
    }

    /// SWP_NOOWNERZORDER フラグを設定
    pub fn no_owner_zorder(mut self, value: bool) -> Self {
        self.no_owner_zorder = value;
        self
    }

    /// SWP_NOSENDCHANGING フラグを設定
    pub fn no_send_changing(mut self, value: bool) -> Self {
        self.no_send_changing = value;
        self
    }

    /// SWP_DEFERERASE フラグを設定
    pub fn defer_erase(mut self, value: bool) -> Self {
        self.defer_erase = value;
        self
    }

    /// SWP_ASYNCWINDOWPOS フラグを設定
    pub fn async_window_pos(mut self, value: bool) -> Self {
        self.async_window_pos = value;
        self
    }

    /// bool の欄から `SetWindowPos` のフラグを組む
    ///
    /// 呼び手は `apply_window_pos_changes`・`nudge_command`・`pair_fix_command`。
    pub fn build_flags_for_system(&self) -> SetWindowPosFlags {
        let mut flags = 0;

        if self.position.is_none() {
            flags |= SWP_NOMOVE;
        }

        if self.size.is_none() {
            flags |= SWP_NOSIZE;
        }

        if self.zorder == ZOrder::NoChange {
            flags |= SWP_NOZORDER;
        }

        if self.no_redraw {
            flags |= SWP_NOREDRAW;
        }
        if self.no_activate {
            flags |= SWP_NOACTIVATE;
        }
        if self.frame_changed {
            flags |= SWP_FRAMECHANGED;
        }
        if self.show_window {
            flags |= SWP_SHOWWINDOW;
        }
        if self.hide_window {
            flags |= SWP_HIDEWINDOW;
        }
        if self.no_copy_bits {
            flags |= SWP_NOCOPYBITS;
        }
        if self.no_owner_zorder {
            flags |= SWP_NOOWNERZORDER;
        }
        if self.no_send_changing {
            flags |= SWP_NOSENDCHANGING;
        }
        if self.defer_erase {
            flags |= SWP_DEFERERASE;
        }
        if self.async_window_pos {
            flags |= SWP_ASYNCWINDOWPOS;
        }

        SetWindowPosFlags(flags as u32)
    }

    /// ZOrder から `SetWindowPos` の hwnd_insert_after を得る
    ///
    /// 呼び手は `apply_window_pos_changes`・`nudge_command`・`pair_fix_command`。
    pub fn get_hwnd_insert_after(&self) -> Option<WindowHandle> {
        match self.zorder {
            ZOrder::NoChange => None,
            ZOrder::TopMost => Some(WindowHandle::new(HWND_TOPMOST)),
            ZOrder::NoTopMost => Some(WindowHandle::new(HWND_NOTOPMOST)),
            ZOrder::Top => Some(WindowHandle::new(HWND_TOP)),
            ZOrder::Bottom => Some(WindowHandle::new(HWND_BOTTOM)),
            ZOrder::InsertAfter(hwnd) => Some(hwnd),
        }
    }

    /// クライアント領域の座標・サイズをウィンドウ全体の座標・サイズに変換する。
    ///
    /// # Arguments
    /// * `window_handle` - 変換対象のウィンドウハンドル
    ///
    /// # Returns
    /// * `Ok((x, y, width, height))` - 変換後のウィンドウ全体座標（左上x, 左上y, 幅, 高さ）
    /// * `Err(String)` - Win32 API呼び出し失敗時のエラーメッセージ
    ///
    /// # Notes
    /// - `WindowHandle::client_to_window_coords`に委譲
    /// - Windows 11専用実装（DPIフォールバック不要）
    pub fn to_window_coords(
        &self,
        window_handle: &WindowHandle,
    ) -> Result<(i32, i32, i32, i32), String> {
        let position = self.position.unwrap_or(Point { x: 0, y: 0 });
        let size = self.size.unwrap_or(SizeI {
            width: 0,
            height: 0,
        });

        window_handle.client_to_window_coords(position, size)
    }

    /// 生成のときの窓の外枠の座標と大きさ（クライアント領域の値から）。
    ///
    /// 位置も大きさも既定（`CW_USEDEFAULT`）なら、そのまま返す（API を呼ばない）。
    /// それ以外は、空の矩形を `AdjustWindowRectExForDpi` に渡して枠の 4 辺を得て、
    /// 与えられた側にだけ足す（位置＝左上へ left・top、大きさ＝幅へ right-left・高さへ bottom-top）。
    /// 既定の側は `CW_USEDEFAULT` のまま返す。API が失敗したら `warn!` を残して元の値を返す。
    /// `dpi` が 0 なら 96 を使う。
    ///
    /// # Returns
    /// * `(x, y, width, height)` - 窓の外枠の座標と大きさ
    pub fn to_window_coords_for_creation(
        &self,
        style: WindowStyleFlags,
        ex_style: WindowExStyleFlags,
        dpi: u32,
    ) -> (i32, i32, i32, i32) {
        let position = self.position.unwrap_or(Point {
            x: CW_USEDEFAULT,
            y: CW_USEDEFAULT,
        });
        let size = self.size.unwrap_or(SizeI {
            width: CW_USEDEFAULT,
            height: CW_USEDEFAULT,
        });
        // 既定かの判定は initial_pos_flags と同じく x・width で決める
        let position_given = position.x != CW_USEDEFAULT;
        let size_given = size.width != CW_USEDEFAULT;
        let original = (position.x, position.y, size.width, size.height);
        if !position_given && !size_given {
            return original;
        }

        // 高 DPI で枠の厚みが合うよう、実際の DPI で求める
        let dpi = if dpi == 0 { 96 } else { dpi };

        // bMenu=false なら枠の 4 辺は位置にも大きさにもよらない
        let mut frame = RECT::default();
        // SAFETY: Win32 境界。スタックの `frame` へ書かせるだけで、呼出のあいだ生きている。
        let result =
            unsafe { AdjustWindowRectExForDpi(&mut frame, style.0, false.into(), ex_style.0, dpi) };
        if !result.as_bool() {
            let result: windows_core::Result<()> = Err(windows_core::Error::from_thread());
            warn!(
                error = ?result,
                "AdjustWindowRectExForDpi failed during window creation, using original values"
            );
            return original;
        }

        let (x, y) = if position_given {
            (position.x + frame.left, position.y + frame.top)
        } else {
            (position.x, position.y)
        };
        let (width, height) = if size_given {
            (
                size.width + frame.right - frame.left,
                size.height + frame.bottom - frame.top,
            )
        } else {
            (size.width, size.height)
        };
        (x, y, width, height)
    }
}

// ============================================================================
// SetWindowParentToLayoutRoot
// ============================================================================

/// Window追加時にLayoutRootの子として設定するためのコマンド
pub(super) struct SetWindowParentToLayoutRoot {
    pub(super) entity: Entity,
}

impl Command for SetWindowParentToLayoutRoot {
    type Out = ();

    fn apply(self, world: &mut World) {
        let mut query = world.query_filtered::<Entity, With<LayoutRoot>>();
        let layout_root = query.iter(world).next();

        if let Some(root) = layout_root {
            if let Ok(mut entity_mut) = world.get_entity_mut(self.entity) {
                if !entity_mut.contains::<ChildOf>() {
                    debug!(
                        root = ?root,
                        entity = ?self.entity,
                        "Setting ChildOf for Window entity"
                    );
                    entity_mut.insert(ChildOf(root));
                }
            }
        } else {
            // LayoutRoot が無ければ親を付けない（本番は EcsWorld::new が Window より先に作る前提）
            debug!(
                entity = ?self.entity,
                "No LayoutRoot; Window entity left without ChildOf"
            );
        }
    }
}

#[cfg(test)]
mod tests;
