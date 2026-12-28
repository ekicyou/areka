//! ウィンドウコンポーネント定義・ライフサイクルフック
//!
//! - `DpiChangeContext`: WM_DPICHANGED → WM_WINDOWPOSCHANGED 間の DPI 同期伝達
//! - `Window`: ウィンドウ作成パラメータ
//! - `OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`: 窓のできごとを受ける関数
//! - `KeyDown`: `OnKeyDown` へ渡すキー入力
//! - `WindowStyle`: スタイル・拡張スタイル
//!
//! `WindowHandle` は `window_handle.rs` にある。

use crate::bindings::{GetDpiForSystem, WS_EX_LAYERED, WS_POPUP, WS_VISIBLE};
use crate::ecs::Visual;
use crate::ecs::types::RectI;
use crate::win_style::{WindowExStyleFlags, WindowStyleFlags};
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use std::cell::RefCell;
use std::path::PathBuf;
use tracing::{debug, trace};

use super::dpi::DPI;
use super::window_handle::WindowHandle;
use super::window_pos::{SetWindowParentToLayoutRoot, WindowPos};

// ============================================================================
// DpiChangeContext - WM_DPICHANGED → WM_WINDOWPOSCHANGED 間の DPI 同期伝達
// ============================================================================

/// DPI変更コンテキスト
///
/// `WM_DPICHANGED`と`WM_WINDOWPOSCHANGED`間で新DPIを同期的に受け渡す。
/// `DefWindowProcW`内から`SetWindowPos`が呼ばれ、その中で`WM_WINDOWPOSCHANGED`が
/// 同期的に発火するため、スレッドローカルコンテキストで情報を渡す。
#[derive(Debug, Clone)]
pub struct DpiChangeContext {
    /// 新しいDPI値
    pub new_dpi: DPI,
    /// Windowsが推奨するウィンドウRECT（物理座標）
    pub suggested_rect: RectI,
}

thread_local! {
    /// DPI変更コンテキストのスレッドローカルストレージ
    static DPI_CHANGE_CONTEXT: RefCell<Option<DpiChangeContext>> = const { RefCell::new(None) };
}

impl DpiChangeContext {
    /// 新しいDpiChangeContextを作成
    pub fn new(new_dpi: DPI, suggested_rect: RectI) -> Self {
        Self {
            new_dpi,
            suggested_rect,
        }
    }

    /// コンテキストをスレッドローカルに設定
    ///
    /// `WM_DPICHANGED`ハンドラから`DefWindowProcW`を呼ぶ前に呼び出す。
    pub fn set(ctx: DpiChangeContext) {
        trace!(
            dpi_x = ctx.new_dpi.dpi_x,
            dpi_y = ctx.new_dpi.dpi_y,
            suggested_left = ctx.suggested_rect.left,
            suggested_top = ctx.suggested_rect.top,
            suggested_right = ctx.suggested_rect.right,
            suggested_bottom = ctx.suggested_rect.bottom,
            "DpiChangeContext::set"
        );
        DPI_CHANGE_CONTEXT.with(|cell| {
            *cell.borrow_mut() = Some(ctx);
        });
    }

    /// コンテキストを取得・消費
    ///
    /// `WM_WINDOWPOSCHANGED`ハンドラから呼び出し、コンテキストが存在すれば
    /// 取得して消費（Noneにリセット）する。
    pub fn take() -> Option<DpiChangeContext> {
        DPI_CHANGE_CONTEXT.with(|cell| {
            let ctx = cell.borrow_mut().take();
            if let Some(ref c) = ctx {
                trace!(
                    dpi_x = c.new_dpi.dpi_x,
                    dpi_y = c.new_dpi.dpi_y,
                    "DpiChangeContext::take consumed"
                );
            }
            ctx
        })
    }
}

// ============================================================================
// Window
// ============================================================================

/// Windowコンポーネント - ウィンドウ作成に必要な基本パラメータを保持
/// スタイルや位置・サイズは WindowStyle, WindowPos コンポーネントで指定
#[derive(Component, Debug, Clone)]
#[component(on_add = on_window_add)]
pub struct Window {
    pub title: String,
    pub parent: Option<WindowHandle>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            title: "Window".to_string(),
            parent: None,
        }
    }
}

// SAFETY: Window は `parent: Option<WindowHandle>` を持つ。
// 作る: UI スレッド（areka-placement の `spawn_scope_windows` と wintf の例が World へ spawn する。World は UI スレッドの `WinApp` が
// `Rc<RefCell<EcsWorld>>` で持ち、`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。
// 使う: 同じ UI スレッドだけ（欄を読むのは UISetup の `create_windows` が呼ぶ `EcsWindowFactory::create_window` だけ。hook の
// `on_window_add` は commands を積むだけで、ほかの係・関数は `Window` が在るかを見るだけで欄を読まない）。
// 捨てる: UI スレッド（窓の手続きの `WM_CLOSE` か areka-placement の scope と席の片付けが実体を despawn するか、
// UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for Window {}
// SAFETY: 共有の参照 `&Window` を持つのは UI スレッドの係と関数だけ（上と同じ World の持ち方とスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for Window {}

// ============================================================================
// OnCloseRequest
// ============================================================================

/// OS の閉鎖要求（`WM_CLOSE`＝Alt＋F4・`taskkill`（`/F` なし）・「タスクの終了」）が来たとき、
/// 窓を消す代わりに呼ぶ関数。付けなければ従来どおり窓が消える（despawn）。
///
/// `OnDragEnd` と同型の「窓に関数を差す部品」だが、閉鎖要求はバブリングしないので
/// `Phase` も `sender` も持たない最小の署名。関数は World 借用中に呼ばれる。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnCloseRequest(pub fn(world: &mut World, entity: Entity));

// ============================================================================
// OnIconicThumbnail
// ============================================================================

/// DWM がタスクバーの縮小図を求めた（`WM_DWMSENDICONICTHUMBNAIL`）とき、上限の幅・高さを渡して呼ぶ関数。
/// 付けなければ既定の手続きへ渡す。
///
/// [`OnCloseRequest`] と同型の「窓に関数を差す部品」。関数は World 借用中に呼ばれる。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnIconicThumbnail(
    pub fn(world: &mut World, entity: Entity, max_width: u32, max_height: u32),
);

// ============================================================================
// ShowWithoutActivation
// ============================================================================

/// 窓を作った直後に前面を取らずに出す（`SW_SHOWNA`）印。付けなければ従来どおり `SW_SHOW`。
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct ShowWithoutActivation;

// ============================================================================
// AlwaysClickThrough
// ============================================================================

/// 窓を見せる前からクリックを素通しする（`WS_EX_LAYERED | WS_EX_TRANSPARENT`）印。
///
/// 窓を作るときだけ読む。作った後に付け外ししても窓は変わらない。素通しにできなければ窓を捨て、
/// [`WindowCreationFailed`](crate::WindowCreationFailed) を付ける。
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct AlwaysClickThrough;

// ============================================================================
// OnSessionEnd
// ============================================================================

/// OS がセッションの終了（シャットダウン・再起動・ログオフ）を確定したとき
/// （`WM_ENDSESSION` の wParam が真）に呼ぶ関数。付けなければ何もしない。
///
/// [`OnCloseRequest`] と同型の「窓に関数を差す部品」。関数は World 借用中に呼ばれ、
/// 戻った直後にプロセスが終了させられうる（後始末を済ませてから戻ること）。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnSessionEnd(pub fn(world: &mut World, entity: Entity));

// ============================================================================
// OnFilesDropped
// ============================================================================

/// ファイル・フォルダが窓へ落とされた（`WM_DROPFILES`）とき、落とされた物の絶対パスの
/// 一覧を渡して呼ぶ関数。付けなければ何もしない。
///
/// [`OnSessionEnd`] と同型の「窓に関数を差す部品」で、引数に一覧が増えるだけ。
/// 関数は World 借用中に呼ばれる。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnFilesDropped(pub fn(world: &mut World, entity: Entity, paths: Vec<PathBuf>));

// ============================================================================
// OnKeyDown
// ============================================================================

/// 窓が受けたキーの押下（`WM_KEYDOWN`・`WM_SYSKEYDOWN`）。修飾キーは押下を受けた時点の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyDown {
    /// 仮想キーコード（`wParam`）
    pub vk: u16,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// 押しっぱなしによる繰り返し（`lParam` の 30 ビット目）
    pub repeat: bool,
}

/// 窓がキーの押下を受けたときにアプリへ知らせる関数（[`OnFilesDropped`] と同じ形）。
///
/// 関数は World 借用中に呼ばれる。真を返すと wintf はその押下を消費し（`Some(LRESULT(0))`）、
/// `DefWindowProc` へ渡さない。偽なら今どおり `DefWindowProc` へ渡る。
#[derive(Component, Clone, Copy)]
#[component(storage = "SparseSet")]
pub struct OnKeyDown(pub fn(world: &mut World, entity: Entity, key: KeyDown) -> bool);

// ============================================================================
// WindowStyle
// ============================================================================

/// Window Style / Ex Style
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WindowStyle {
    pub style: WindowStyleFlags,
    pub ex_style: WindowExStyleFlags,
}

impl Default for WindowStyle {
    fn default() -> Self {
        Self {
            // 透過ウィンドウはフレームを持たないため WS_POPUP を使用する。
            // WS_OVERLAPPEDWINDOW だと AdjustWindowRectExForDpi が
            // タイトルバー・ボーダー分（約17px）を client↔window 変換時に加減算し、
            // ドラッグのたびにサイズが縮小するバグを引き起こす。
            style: WindowStyleFlags(WS_POPUP | WS_VISIBLE as u32),
            // 既定 ex_style は WS_EX_LAYERED 据え置き（レガシー・無害）。
            // WUC 単一パイプラインでは compute_ex_style が生成時に WS_EX_LAYERED を
            // 無条件で落とし WS_EX_NOREDIRECTIONBITMAP を付与するため、この既定値は
            // ウィンドウ生成後には残らない。
            ex_style: WindowExStyleFlags(WS_EX_LAYERED as u32),
        }
    }
}

// ============================================================================
// on_window_add hook
// ============================================================================

/// Windowコンポーネントが追加されたときに呼ばれるフック
/// WindowをLayoutRootの子として自動的に設定し、Visual/WindowPosコンポーネントを自動挿入する
fn on_window_add(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;

    world
        .commands()
        .queue(SetWindowParentToLayoutRoot { entity });

    if world.get::<Visual>(entity).is_none() {
        world.commands().entity(entity).insert(Visual::default());
    }

    // CreateWindow 実行前に WindowPos が存在する必要がある。
    if world.get::<WindowPos>(entity).is_none() {
        world.commands().entity(entity).insert(WindowPos::default());
        debug!(
            entity = ?entity,
            "WindowPos component inserted in on_window_add"
        );
    }

    // CreateWindowExW 前にシステム DPI で初期化する。最初のレイアウト計算から DPI
    // スケーリングを効かせ、Frame 2 でのサイズジャンプ（800x700 → 1000x875 等）を防ぐ。
    // 窓作成後に on_window_handle_add が GetDpiForWindow() の値へ更新する。
    if world.get::<DPI>(entity).is_none() {
        // SAFETY: Win32 境界。引数を取らずシステムの DPI を読むだけ。
        let system_dpi = unsafe { GetDpiForSystem() } as u16;
        let dpi = if system_dpi > 0 {
            DPI::from_dpi(system_dpi, system_dpi)
        } else {
            DPI::default()
        };
        world.commands().entity(entity).insert(dpi);
        debug!(
            entity = ?entity,
            dpi_x = dpi.dpi_x,
            dpi_y = dpi.dpi_y,
            "DPI pre-initialized with system DPI in on_window_add"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{WS_CAPTION, WS_OVERLAPPEDWINDOW};

    // ===== unsafe impl Send/Sync の不変条件 =====

    /// `Window` は `parent: Option<WindowHandle>`（中の HWND は生のポインタ・非 Send/Sync）
    /// を内包するため手動 `unsafe impl Send/Sync` で Send+Sync を表明している。本テストは
    /// その不変条件をコンパイル時に固定する回帰検知器（device 非依存）。将来 parent 以外に
    /// 非 Send なフィールドが追加され手動 impl が撤去された場合に検出する。
    #[test]
    fn test_window_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Window>();
    }

    // ===== Window::default =====

    #[test]
    fn test_window_default_fields() {
        let w = Window::default();
        assert_eq!(w.title, "Window");
        assert!(w.parent.is_none());
    }

    // ===== WindowStyle::default =====

    #[test]
    fn test_window_style_default_is_popup_visible_layered() {
        // 既定 style は WS_POPUP | WS_VISIBLE。
        // 既定 ex_style は WS_EX_LAYERED 据え置き（factory が生成時に落とす）。
        let style = WindowStyle::default();
        assert_eq!(style.style, WindowStyleFlags(WS_POPUP | WS_VISIBLE as u32));
        assert_eq!(style.ex_style, WindowExStyleFlags(WS_EX_LAYERED as u32));
    }

    #[test]
    fn test_window_style_default_does_not_use_overlappedwindow() {
        let style = WindowStyle::default();
        assert_eq!(
            style.style & WindowStyleFlags(WS_OVERLAPPEDWINDOW as u32),
            WindowStyleFlags(WS_POPUP & WS_OVERLAPPEDWINDOW as u32),
            "既定スタイルは WS_OVERLAPPEDWINDOW のキャプション/ボーダービットを含まない"
        );
        assert_eq!(
            style.style & WindowStyleFlags(WS_CAPTION as u32),
            WindowStyleFlags(0)
        );
    }

    #[test]
    fn test_window_style_partial_eq() {
        let a = WindowStyle::default();
        let b = WindowStyle::default();
        assert_eq!(a, b);
        let c = WindowStyle {
            style: WindowStyleFlags(WS_POPUP),
            ex_style: WindowExStyleFlags(WS_EX_LAYERED as u32),
        };
        assert_ne!(a, c);
    }

    // ===== DpiChangeContext (thread_local set/take) =====

    #[test]
    fn test_dpi_change_context_new_stores_fields() {
        let dpi = DPI::from_dpi(144, 144);
        let rect = RectI {
            left: 1,
            top: 2,
            right: 3,
            bottom: 4,
        };
        let ctx = DpiChangeContext::new(dpi, rect);
        assert_eq!(ctx.new_dpi, dpi);
        assert_eq!(ctx.suggested_rect.left, 1);
        assert_eq!(ctx.suggested_rect.bottom, 4);
    }

    #[test]
    fn test_dpi_change_context_take_returns_none_when_unset() {
        // 同一テストスレッドで set しない限り空。先に drain して前提を揃える。
        let _ = DpiChangeContext::take();
        assert!(DpiChangeContext::take().is_none());
    }

    #[test]
    fn test_dpi_change_context_set_then_take_consumes() {
        let _ = DpiChangeContext::take();

        let dpi = DPI::from_dpi(120, 120);
        let rect = RectI {
            left: 10,
            top: 20,
            right: 110,
            bottom: 120,
        };
        DpiChangeContext::set(DpiChangeContext::new(dpi, rect));

        let taken = DpiChangeContext::take().expect("context should be present after set");
        assert_eq!(taken.new_dpi, dpi);
        assert_eq!(taken.suggested_rect.right, 110);

        assert!(
            DpiChangeContext::take().is_none(),
            "take は消費的（take 後は None に戻る）"
        );
    }
}
