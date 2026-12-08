//! crate をまたいで渡す COM の包む構造体と、描画の 3 種の安全なメソッド。
//!
//! どの包む構造体も中のインターフェース 1 つだけを持つ `#[repr(transparent)]` で、受け手の束縛の
//! 同じインターフェースとは `new`（持ち主を移す）・`from_ref`（借りて見る）・`as_interface`（借りて
//! 読み替える）で行き来する。どれも QueryInterface も AddRef も起こさない。IID が違う型を渡すと
//! 組み立て（`cargo build`）で止まる。

use windows_core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

use crate::bindings;
use crate::com::d2d::{D2D1CommandListExt, D2D1DeviceContextExt, D2D1DeviceExt};
use crate::ecs::types::{ColorF, to_color};
use crate::numerics::{RectF, to_rect_f};

macro_rules! com_wrappers {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)*) => {$(
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name($inner);

        impl $name {
            /// 受け手の束縛の COM から持ち主を移して包む。
            #[inline]
            pub fn new<T: Interface>(interface: T) -> Self {
                // IID の一致は `as_interface` の const の確かめが組み立てで止める。
                let _ = interface.as_interface::<$inner>();
                // SAFETY: IID は組み立てで一致を確かめられ、移すのは `interface` が持っていた参照 1 つの持ち主。
                Self(unsafe { <$inner as Interface>::from_raw(interface.into_raw()) })
            }

            /// 中のインターフェースを受け手の束縛の型として借りて読み替える。
            #[inline]
            pub fn as_interface<T: Interface>(&self) -> &T {
                self.0.as_interface()
            }

            /// 受け手の束縛の COM の参照を、包む構造体として借りて見る。
            #[inline]
            pub fn from_ref<T: Interface>(interface: &T) -> &Self {
                let inner: &$inner = interface.as_interface();
                // SAFETY: `T: Interface` は COM のポインタ 1 つと同じ表現、`Self` は `#[repr(transparent)]` で
                // 中のインターフェースと同じ表現、IID は組み立てで一致を確かめられる。寿命は `interface` と同じ。
                unsafe { &*(inner as *const $inner).cast::<Self>() }
            }

            #[inline]
            #[allow(dead_code, reason = "外の crate へ渡すだけで、crate の中では中身を読まない種がある")]
            pub(crate) fn get(&self) -> &$inner {
                &self.0
            }
        }
    )*};
}

com_wrappers! {
    /// D2D の工場（`ID2D1Factory`）。
    D2D1Factory(bindings::ID2D1Factory);
    /// D2D のデバイス（`ID2D1Device`）。
    D2D1Device(bindings::ID2D1Device);
    /// D2D のデバイスコンテキスト（`ID2D1DeviceContext`）。
    D2D1DeviceContext(bindings::ID2D1DeviceContext);
    /// D2D の命令の列（`ID2D1CommandList`）。
    D2D1CommandList(bindings::ID2D1CommandList);
    /// D2D のビットマップ（`ID2D1Bitmap1`）。
    D2D1Bitmap1(bindings::ID2D1Bitmap1);
    /// D2D の絵（`ID2D1Image`）。
    D2D1Image(bindings::ID2D1Image);
    /// D2D の形（`ID2D1Geometry`）。
    D2D1Geometry(bindings::ID2D1Geometry);
    /// D2D の単色の塗り（`ID2D1SolidColorBrush`）。
    D2D1SolidColorBrush(bindings::ID2D1SolidColorBrush);
    /// DirectWrite の工場（`IDWriteFactory2`）。
    DWriteFactory2(bindings::IDWriteFactory2);
    /// DirectWrite の文字の書式（`IDWriteTextFormat`）。
    DWriteTextFormat(bindings::IDWriteTextFormat);
    /// DirectWrite の文字のレイアウト（`IDWriteTextLayout`）。
    DWriteTextLayout(bindings::IDWriteTextLayout);
    /// WIC の工場（`IWICImagingFactory2`）。
    WICImagingFactory2(bindings::IWICImagingFactory2);
    /// WIC の画素の源（`IWICBitmapSource`）。
    WICBitmapSource(bindings::IWICBitmapSource);
    /// D3D11 のデバイス（`ID3D11Device`）。
    D3D11Device(bindings::ID3D11Device);
    /// D3D11 のデバイスコンテキスト（`ID3D11DeviceContext`）。
    D3D11DeviceContext(bindings::ID3D11DeviceContext);
    /// DXGI のデバイス（`IDXGIDevice4`）。
    DXGIDevice4(bindings::IDXGIDevice4);
    /// WinRT の合成の工場（`Compositor`）。
    Compositor(bindings::Compositor);
    /// WinRT の合成の Visual（`Visual`）。
    Visual(bindings::Visual);
    /// WinRT の合成の描画面（`CompositionDrawingSurface`）。
    CompositionDrawingSurface(bindings::CompositionDrawingSurface);
    /// WinRT の合成の描画面の塗り（`CompositionSurfaceBrush`）。
    CompositionSurfaceBrush(bindings::CompositionSurfaceBrush);
    /// WinRT の合成のグラフィックスデバイス（`CompositionGraphicsDevice`）。
    CompositionGraphicsDevice(bindings::CompositionGraphicsDevice);
    /// WinRT の合成の窓の出力先（`DesktopWindowTarget`）。
    DesktopWindowTarget(bindings::DesktopWindowTarget);
    /// WinRT の DispatcherQueue の持ち主（`DispatcherQueueController`）。
    DispatcherQueueController(bindings::DispatcherQueueController);
}

impl D2D1Device {
    /// デバイスコンテキストを作る（`CreateDeviceContext`）。
    #[inline]
    pub fn create_device_context(&self, options: i32) -> Result<D2D1DeviceContext> {
        self.0.create_device_context(options).map(D2D1DeviceContext)
    }
}

impl D2D1DeviceContext {
    /// 変換の行列を置く（`SetTransform`）。
    #[inline]
    pub fn set_transform(&self, transform: &Matrix3x2) {
        self.0.set_transform(transform)
    }

    /// 的を色で塗りつぶす（`Clear`）。`None` は透明の黒。
    #[inline]
    pub fn clear(&self, color: Option<&ColorF>) {
        self.0.clear(color.map(|c| to_color(*c)).as_ref())
    }

    /// 単色の塗りを作る（`CreateSolidColorBrush`）。
    #[inline]
    pub fn create_solid_color_brush(&self, color: &ColorF) -> Result<D2D1SolidColorBrush> {
        self.0
            .create_solid_color_brush(&to_color(*color), None)
            .map(D2D1SolidColorBrush)
    }

    /// ビットマップを描く（`DrawBitmap`）。
    #[inline]
    pub fn draw_bitmap(
        &self,
        bitmap: &D2D1Bitmap1,
        dest: Option<&RectF>,
        opacity: f32,
        interpolation: i32,
        src: Option<&RectF>,
    ) {
        let dest = dest.map(|r| to_rect_f(*r));
        let src = src.map(|r| to_rect_f(*r));
        self.0.draw_bitmap(
            &bitmap.0,
            dest.as_ref(),
            opacity,
            interpolation,
            src.as_ref(),
            None,
        )
    }

    /// 矩形を塗る（`FillRectangle`）。
    #[inline]
    pub fn fill_rectangle(&self, rect: &RectF, brush: &D2D1SolidColorBrush) {
        self.0.fill_rectangle(&to_rect_f(*rect), &brush.0)
    }

    /// 楕円を塗る（`FillEllipse`）。
    #[inline]
    pub fn fill_ellipse(
        &self,
        center: Vector2,
        radius_x: f32,
        radius_y: f32,
        brush: &D2D1SolidColorBrush,
    ) {
        let ellipse = bindings::D2D1_ELLIPSE {
            point: center,
            radiusX: radius_x,
            radiusY: radius_y,
        };
        self.0.fill_ellipse(&ellipse, &brush.0)
    }
}

impl D2D1CommandList {
    /// 命令の列を閉じる（`Close`）。
    #[inline]
    pub fn close(&self) -> Result<()> {
        self.0.close()
    }
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
