//! Windows.UI.Composition (WUC) interop 安全 wrapper 群。
//!
//! WUC の interop インターフェイス（`ICompositorInterop` /
//! `ICompositorDesktopInterop` / `ICompositionDrawingSurfaceInterop`）は、
//! IID＋void** out-param を伴う `unsafe` メソッドを露出する。本モジュールは
//! それらを安全な Rust wrapper（`#[inline(always)]`・`Result` 返却・`unsafe` の局所化）へ包む。

use core::ffi::c_void;

use windows_core::{Error, Interface, Result};

use crate::bindings::{
    CompositionGraphicsDevice, CreateDispatcherQueueController, DQTYPE_THREAD_CURRENT,
    DesktopWindowTarget, DispatcherQueueOptions, E_POINTER, HWND,
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop, ID2D1Device,
    ID2D1DeviceContext, ID2D1DeviceContext3, POINT, RECT,
};
use crate::com::shared::DispatcherQueueController;

/// `ICompositorInterop` の interop メソッドを安全 wrapper 化する Ext trait。
///
/// 既存の D2D デバイスから `CompositionGraphicsDevice` を生成する
/// `CreateGraphicsDevice` を包む。
pub(crate) trait CompositorInteropExt {
    /// CreateGraphicsDevice — 既存 D2D デバイスから合成グラフィックスデバイスを生成。
    fn create_graphics_device(&self, d2d_device: &ID2D1Device)
    -> Result<CompositionGraphicsDevice>;
}

impl CompositorInteropExt for ICompositorInterop {
    #[inline(always)]
    fn create_graphics_device(
        &self,
        d2d_device: &ID2D1Device,
    ) -> Result<CompositionGraphicsDevice> {
        // SAFETY: d2d_device は呼び出しの間生きている COM の参照で、作った装置は戻りの Result が持つ。
        let device = unsafe { self.CreateGraphicsDevice(d2d_device)? };
        Ok(device.as_interface::<CompositionGraphicsDevice>().clone())
    }
}

/// `ICompositorDesktopInterop` の interop メソッドを安全 wrapper 化する Ext trait。
///
/// HWND に束縛した `DesktopWindowTarget` を生成する
/// `CreateDesktopWindowTarget` を包む。
pub(crate) trait CompositorDesktopInteropExt {
    /// CreateDesktopWindowTarget — HWND への合成出力先ターゲットを生成。
    fn create_desktop_window_target(
        &self,
        hwnd: HWND,
        topmost: bool,
    ) -> Result<DesktopWindowTarget>;
}

impl CompositorDesktopInteropExt for ICompositorDesktopInterop {
    #[inline(always)]
    fn create_desktop_window_target(
        &self,
        hwnd: HWND,
        topmost: bool,
    ) -> Result<DesktopWindowTarget> {
        // SAFETY: hwnd は値で渡す窓の取っ手で、作った出力先は戻りの Result が持つ。
        let target = unsafe { self.CreateDesktopWindowTarget(hwnd, topmost)? };
        Ok(target.as_interface::<DesktopWindowTarget>().clone())
    }
}

/// `ICompositionDrawingSurfaceInterop` の interop メソッドを安全 wrapper 化する Ext trait。
///
/// D2D 直描き経路（`BeginDraw`→D2D DC 描画→`EndDraw`）を包む。
pub(crate) trait DrawingSurfaceInteropExt {
    /// BeginDraw — 更新矩形を渡し、`ID2D1DeviceContext3` へ cast した D2D デバイスコンテキストと
    /// atlas offset（描く位置の平行移動）を返す。
    fn begin_draw(&self, update_rect: Option<&RECT>) -> Result<(ID2D1DeviceContext3, POINT)>;
    /// EndDraw — 描画を終了する。
    fn end_draw(&self) -> Result<()>;
}

impl DrawingSurfaceInteropExt for ICompositionDrawingSurfaceInterop {
    #[inline(always)]
    fn begin_draw(&self, update_rect: Option<&RECT>) -> Result<(ID2D1DeviceContext3, POINT)> {
        let update_rect = update_rect.map(|r| r as *const _);
        let mut update_offset = POINT::default();
        // SAFETY: 更新矩形は None か呼び出しの間生きている値を指し、出の先は生きている POINT 1 つ。
        let dc: ID2D1DeviceContext = unsafe { self.BeginDraw(update_rect, &mut update_offset)? };
        Ok((dc.cast()?, update_offset))
    }

    #[inline(always)]
    fn end_draw(&self) -> Result<()> {
        // SAFETY: self は生きた描画面の interop で、引数を取らない。
        unsafe { self.EndDraw() }.ok()
    }
}

/// DispatcherQueueController を現在スレッド種別（`DQTYPE_THREAD_CURRENT`）で生成する。
///
/// WUC の `Compositor` は同一 UI スレッド上に DispatcherQueue を要求する。
/// `apartment` は呼び出し側の COM 状態に応じて選ぶ（COM 初期化済みなら `DQTAT_COM_NONE`、
/// 未初期化なら `DQTAT_COM_ASTA`）。
#[inline(always)]
pub fn create_dispatcher_queue_controller(apartment: i32) -> Result<DispatcherQueueController> {
    let options = DispatcherQueueOptions {
        dwSize: core::mem::size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: apartment,
    };
    create_controller(options).map(DispatcherQueueController::new)
}

fn create_controller(
    options: DispatcherQueueOptions,
) -> Result<crate::bindings::DispatcherQueueController> {
    let mut controller: Option<crate::bindings::DispatcherQueueController> = None;
    // SAFETY: 出の場所は `Option<DispatcherQueueController>`（null の COM のポインタと同じ表現）で、
    // 成功なら OS が参照 1 つを書き、`Option` が解放を引き受ける。
    unsafe {
        CreateDispatcherQueueController(
            options,
            (&mut controller as *mut Option<crate::bindings::DispatcherQueueController>)
                .cast::<*mut c_void>(),
        )
        .ok()?;
    }
    controller.ok_or_else(|| Error::from_hresult(E_POINTER))
}

#[cfg(test)]
#[path = "wuc_tests.rs"]
mod tests;
