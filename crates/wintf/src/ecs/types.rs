//! 共通幾何プリミティブ型
//!
//! ECS 層で使用する幾何学・空間型の唯一の定義箇所。
//! `#[repr(C)]` で Win32/D2D1 の構造体と同じ並びを持ち、束縛の構造体との変換は
//! crate の中の関数（`to_*`／`from_*`）で行う。

use bevy_ecs::prelude::*;
use windows_numerics::Vector2;

#[cfg(test)]
use crate::bindings::{D2D_SIZE_F, POINT, SIZE};
use crate::bindings::{D2D1_COLOR_F, RECT};

// ============================================================================
// Point — 整数座標ポイント（POINT 互換）
// ============================================================================

/// 整数座標ポイント（物理ピクセル）
///
/// Win32 `POINT` とメモリレイアウト互換 (`#[repr(C)]`)。
///
/// # メモリレイアウト
/// - `POINT { x: i32, y: i32 }` と完全フィールド名一致
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    /// 新しい Point を作成
    #[inline]
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

// ============================================================================
// PointF — 浮動小数点座標ポイント（Vector2 互換）
// ============================================================================

/// 浮動小数点座標ポイント（スクリーン座標系）
///
/// `windows_numerics::Vector2` とメモリレイアウト互換 (`#[repr(C)]`)。
/// D2D1 に `D2D_POINT_2F` は windows 0.62.2 に存在しないため、
/// `Vector2` を変換ターゲットとする。
///
/// # メモリレイアウト
/// - `Vector2 { x: f32, y: f32 }` — PascalCase ↔ snake_case マッピング
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

impl PointF {
    /// 新しい PointF を作成
    #[inline]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

// ============================================================================
// Size — 浮動小数点サイズ（D2D_SIZE_F 互換）
// ============================================================================

/// レイアウトサイズ（幅と高さ）
///
/// D2D1 `D2D_SIZE_F` とメモリレイアウト互換 (`#[repr(C)]`)。
/// レイアウト計算後の確定サイズを保持する値オブジェクト。
///
/// # フィールド
/// - `width`: 幅（ピクセル単位、物理ピクセル）
/// - `height`: 高さ（ピクセル単位、物理ピクセル）
///
/// # 使用例
/// ```
/// use wintf::ecs::Size;
///
/// let size = Size { width: 100.0, height: 50.0 };
/// assert_eq!(size.width, 100.0);
/// ```
#[repr(C)]
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

// ============================================================================
// SizeI — 整数サイズ（SIZE 互換）
// ============================================================================

/// 整数版サイズ型
///
/// Win32 `SIZE` とメモリレイアウト互換 (`#[repr(C)]`)。
///
/// # メモリレイアウト
/// - `SIZE { cx: i32, cy: i32 }` — フィールド名マッピング: width↔cx, height↔cy
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SizeI {
    pub width: i32,
    pub height: i32,
}

impl SizeI {
    /// 新しい SizeI を作成
    #[inline]
    pub fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

// ============================================================================
// Offset — 浮動小数点オフセット（親からの相対位置）
// ============================================================================

/// オフセット（親からの相対位置）
///
/// D2D1 には直接対応型がないが、`D2D_POINT_2F` 互換のレイアウト。
///
/// # フィールド
/// - `x`: X方向オフセット（ピクセル単位）
/// - `y`: Y方向オフセット（ピクセル単位）
#[repr(C)]
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Offset {
    pub x: f32,
    pub y: f32,
}

// ============================================================================
// Rect — 浮動小数点矩形（D2D_RECT_F 互換）
// ============================================================================

/// バウンディングボックス用矩形
///
/// D2D1 `D2D_RECT_F` とメモリレイアウト互換 (`#[repr(C)]`)。
///
/// # メモリレイアウト
/// - `D2D_RECT_F { left, top, right, bottom: f32 }` と完全フィールド名一致
///
/// # Note
/// ボックスモデル用の `Rect<T>`（`dimension.rs`）とは別の型。
/// こちらはバウンディングボックス・描画矩形用途。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

// ============================================================================
// RectI — 整数矩形（RECT 互換）
// ============================================================================

/// 整数矩形（物理ピクセル）。Win32 `RECT` と同じ並び。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 物理ピクセルの幅（画面の向き）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InsetsPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 整数座標の点。Win32 `POINT` と同じ並び（[`Point`] と同じ型）。
pub type PointI = Point;

// ============================================================================
// ColorF — 浮動小数点色（D2D1_COLOR_F 互換）
// ============================================================================

/// 浮動小数点の色（RGBA）。D2D1 `D2D1_COLOR_F` と同じ並び。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ColorF {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

// ============================================================================
// 変換
// ============================================================================

// --- PointF ↔ Vector2 ---

impl From<Vector2> for PointF {
    #[inline]
    fn from(v: Vector2) -> Self {
        Self { x: v.x, y: v.y }
    }
}

impl From<PointF> for Vector2 {
    #[inline]
    fn from(p: PointF) -> Self {
        Self { x: p.x, y: p.y }
    }
}

#[inline]
pub(crate) fn to_rect(r: RectI) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[inline]
pub(crate) fn from_rect(r: RECT) -> RectI {
    RectI {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn to_point(p: Point) -> POINT {
    POINT { x: p.x, y: p.y }
}

#[cfg(test)]
#[inline]
pub(crate) fn from_point(p: POINT) -> Point {
    Point { x: p.x, y: p.y }
}

#[cfg(test)]
#[inline]
pub(crate) fn to_size(s: SizeI) -> SIZE {
    SIZE {
        cx: s.width,
        cy: s.height,
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn from_size(s: SIZE) -> SizeI {
    SizeI {
        width: s.cx,
        height: s.cy,
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn to_size_f(s: Size) -> D2D_SIZE_F {
    D2D_SIZE_F {
        width: s.width,
        height: s.height,
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn from_size_f(s: D2D_SIZE_F) -> Size {
    Size {
        width: s.width,
        height: s.height,
    }
}

#[inline]
pub(crate) fn to_color(c: ColorF) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

#[cfg(test)]
#[inline]
pub(crate) fn from_color(c: D2D1_COLOR_F) -> ColorF {
    ColorF {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

// ============================================================================
// テスト
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem;

    // --- メモリレイアウト互換性テスト ---

    #[test]
    fn test_point_memory_layout() {
        assert_eq!(mem::size_of::<Point>(), mem::size_of::<POINT>());
        assert_eq!(mem::align_of::<Point>(), mem::align_of::<POINT>());
    }

    #[test]
    fn test_pointf_memory_layout() {
        assert_eq!(mem::size_of::<PointF>(), mem::size_of::<Vector2>());
        assert_eq!(mem::align_of::<PointF>(), mem::align_of::<Vector2>());
    }

    #[test]
    fn test_size_memory_layout() {
        assert_eq!(mem::size_of::<Size>(), mem::size_of::<D2D_SIZE_F>());
        assert_eq!(mem::align_of::<Size>(), mem::align_of::<D2D_SIZE_F>());
    }

    #[test]
    fn test_sizei_memory_layout() {
        assert_eq!(mem::size_of::<SizeI>(), mem::size_of::<SIZE>());
        assert_eq!(mem::align_of::<SizeI>(), mem::align_of::<SIZE>());
    }

    #[test]
    fn test_rect_memory_layout() {
        use crate::bindings::D2D_RECT_F;
        assert_eq!(mem::size_of::<Rect>(), mem::size_of::<D2D_RECT_F>());
        assert_eq!(mem::align_of::<Rect>(), mem::align_of::<D2D_RECT_F>());
    }

    #[test]
    fn test_recti_memory_layout() {
        assert_eq!(mem::size_of::<RectI>(), mem::size_of::<RECT>());
        assert_eq!(mem::align_of::<RectI>(), mem::align_of::<RECT>());
    }

    #[test]
    fn test_colorf_memory_layout() {
        assert_eq!(mem::size_of::<ColorF>(), mem::size_of::<D2D1_COLOR_F>());
        assert_eq!(mem::align_of::<ColorF>(), mem::align_of::<D2D1_COLOR_F>());
    }

    // --- 往復テスト ---

    #[test]
    fn test_point_roundtrip() {
        let original = Point { x: 42, y: -17 };
        let win32 = to_point(original);
        assert_eq!((win32.x, win32.y), (42, -17));
        assert_eq!(from_point(win32), original);
    }

    #[test]
    fn test_pointf_roundtrip() {
        // 任意の座標でよい（円周率・ネイピア数の意図はない）。`3.14`／`2.71` は
        // clippy::approx_constant が定数の近似と誤検知するため、意味を持たない値を使う。
        let original = PointF { x: 1.25, y: -2.5 };
        let vec2: Vector2 = original.into();
        let back: PointF = vec2.into();
        assert_eq!(original, back);
    }

    #[test]
    fn test_size_roundtrip() {
        let original = Size {
            width: 1920.0,
            height: 1080.0,
        };
        let d2d = to_size_f(original);
        assert_eq!((d2d.width, d2d.height), (1920.0, 1080.0));
        assert_eq!(from_size_f(d2d), original);
    }

    #[test]
    fn test_sizei_roundtrip() {
        let original = SizeI {
            width: 800,
            height: 600,
        };
        let win32 = to_size(original);
        assert_eq!((win32.cx, win32.cy), (800, 600));
        assert_eq!(from_size(win32), original);
    }

    #[test]
    fn test_rect_roundtrip() {
        use crate::numerics::{RectF, from_rect_f, to_rect_f};
        let original = Rect {
            left: 10.0,
            top: 20.0,
            right: 110.0,
            bottom: 70.0,
        };
        let d2d = to_rect_f(RectF {
            left: original.left,
            top: original.top,
            right: original.right,
            bottom: original.bottom,
        });
        let back = from_rect_f(d2d);
        assert_eq!(
            Rect {
                left: back.left,
                top: back.top,
                right: back.right,
                bottom: back.bottom,
            },
            original
        );
    }

    #[test]
    fn test_recti_roundtrip() {
        let original = RectI {
            left: -10,
            top: 20,
            right: 110,
            bottom: 70,
        };
        let win32 = to_rect(original);
        assert_eq!(
            (win32.left, win32.top, win32.right, win32.bottom),
            (-10, 20, 110, 70)
        );
        assert_eq!(from_rect(win32), original);
    }

    #[test]
    fn test_colorf_roundtrip() {
        let original = ColorF {
            r: 0.25,
            g: 0.5,
            b: 0.75,
            a: 1.0,
        };
        let d2d = to_color(original);
        assert_eq!((d2d.r, d2d.g, d2d.b, d2d.a), (0.25, 0.5, 0.75, 1.0));
        assert_eq!(from_color(d2d), original);
    }

    // --- コンストラクタテスト ---

    #[test]
    fn test_point_new() {
        let p = Point::new(100, 200);
        assert_eq!(p.x, 100);
        assert_eq!(p.y, 200);
    }

    #[test]
    fn test_pointf_new() {
        // 任意の座標でよい（clippy::approx_constant の誤検知回避・上の roundtrip と同旨）。
        let p = PointF::new(1.25, 2.5);
        assert_eq!(p.x, 1.25);
        assert_eq!(p.y, 2.5);
    }

    #[test]
    fn test_sizei_new() {
        let s = SizeI::new(800, 600);
        assert_eq!(s.width, 800);
        assert_eq!(s.height, 600);
    }
}
