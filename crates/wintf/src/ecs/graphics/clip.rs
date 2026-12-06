//! クリップ形状の型定義
//!
//! Visual コンポーネントのクリッピングに使用する形状 enum。
//! 矩形クリップ（角張り・全角統一角丸・各角個別角丸）の3バリアントと、
//! 任意の図形（局所の DIP）のバリアントを提供する。

use tracing::warn;
use windows::Win32::Graphics::Direct2D::ID2D1Geometry;

/// クリップ形状を表現する enum
///
/// # バリアント
/// - `Rectangle` — 角張った矩形クリップ（追加パラメーターなし）
/// - `RoundedRectangle` — 全角統一の角丸矩形クリップ
/// - `RoundedRectangleIndividual` — 各角個別設定の角丸矩形クリップ
/// - `Geometry` — 任意の図形（局所の DIP）。描画の木の節だけが効かせ、描画面の持ち主
///   （WUC）では `warn!` を 1 度残して切り抜かない
///
/// # 使用例
/// ```
/// use wintf::ecs::ClipShape;
///
/// let rect = ClipShape::Rectangle;
/// let rounded = ClipShape::rounded_rectangle(10.0);
/// let individual = ClipShape::rounded_rectangle_individual(5.0, 10.0, 15.0, 20.0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ClipShape {
    /// 角張った矩形クリップ
    Rectangle,
    /// 全角統一の角丸矩形クリップ
    RoundedRectangle { radius: f32 },
    /// 各角個別設定の角丸矩形クリップ
    RoundedRectangleIndividual {
        top_left: f32,
        top_right: f32,
        bottom_left: f32,
        bottom_right: f32,
    },
    /// 任意の図形の切り抜き（局所の DIP）。`GraphicsCore::d2d_factory()` の工場で作ること。
    /// `PartialEq` は COM の番地比べ（同じ図形か）。
    Geometry(ID2D1Geometry),
}

// SAFETY: ClipShape は `ID2D1Geometry`（`Geometry` の枝）を持つ。
// 作る: `Visual.clip` を書く World を持つスレッド（UI スレッドが持つ World なら UI スレッド。`single_threaded_schedules` が
// 13 本のスケジュールを UI スレッドに固定する。`render_tree_offscreen` に渡す使い捨ての World なら、それを組んだスレッド）。
// 使う: 同じスレッドの係だけ（Composition の `clip_sync_system`、PreRenderSurface の `update_draw_trees` が図形を複製して
// 描画の木へ写す、GraphicsSetup の `invalidate_dependent_components`。使い捨ての World では `render_tree_offscreen` の中）。
// 捨てる: 同じスレッド（`invalidate_dependent_components` が「切り抜きなし」へ戻すか、World と一緒に落ちる）。
// 健全な理由: 図形は MULTI_THREADED の工場（`GraphicsCore::d2d_factory()`）から作る装置に依らない資源で、D2D が工場の中で
// 呼び出しを直列化するので、どのスレッドから同時に呼んでもよい。別の工場で作った図形を入れる道は型で閉じられないので、
// 「`GraphicsCore::d2d_factory()` の工場で作る」を使い手の約束とする。
unsafe impl Send for ClipShape {}
// SAFETY: 共有の参照 `&ClipShape` を持つのは World を持つスレッドの係だけ（上と同じ）で、MULTI_THREADED の工場が直列化するので同時の読みも安全。
unsafe impl Sync for ClipShape {}

impl ClipShape {
    /// 全角統一の角丸矩形クリップを作成する。
    ///
    /// 負の `radius` は 0.0 にクランプされ、`warn!` ログが出力される。
    pub fn rounded_rectangle(radius: f32) -> Self {
        if radius < 0.0 {
            warn!(
                value = radius,
                "ClipShape::RoundedRectangle radius is negative, clamping to 0.0"
            );
        }
        ClipShape::RoundedRectangle {
            radius: radius.max(0.0),
        }
    }

    /// 各角個別設定の角丸矩形クリップを作成する。
    ///
    /// 負の値は各フィールドごとに 0.0 にクランプされ、`warn!` ログが出力される。
    pub fn rounded_rectangle_individual(
        top_left: f32,
        top_right: f32,
        bottom_left: f32,
        bottom_right: f32,
    ) -> Self {
        if top_left < 0.0 || top_right < 0.0 || bottom_left < 0.0 || bottom_right < 0.0 {
            warn!(
                top_left = top_left,
                top_right = top_right,
                bottom_left = bottom_left,
                bottom_right = bottom_right,
                "ClipShape::RoundedRectangleIndividual has negative radius values, clamping to 0.0"
            );
        }
        ClipShape::RoundedRectangleIndividual {
            top_left: top_left.max(0.0),
            top_right: top_right.max(0.0),
            bottom_left: bottom_left.max(0.0),
            bottom_right: bottom_right.max(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_rectangle_creation() {
        let clip = ClipShape::rounded_rectangle(10.0);
        assert_eq!(clip, ClipShape::RoundedRectangle { radius: 10.0 });
    }

    #[test]
    fn rounded_rectangle_zero_radius() {
        let clip = ClipShape::rounded_rectangle(0.0);
        assert_eq!(clip, ClipShape::RoundedRectangle { radius: 0.0 });
    }

    #[test]
    fn rounded_rectangle_negative_clamped_to_zero() {
        let clip = ClipShape::rounded_rectangle(-5.0);
        assert_eq!(clip, ClipShape::RoundedRectangle { radius: 0.0 });
    }

    #[test]
    fn rounded_rectangle_individual_creation() {
        let clip = ClipShape::rounded_rectangle_individual(5.0, 10.0, 15.0, 20.0);
        assert_eq!(
            clip,
            ClipShape::RoundedRectangleIndividual {
                top_left: 5.0,
                top_right: 10.0,
                bottom_left: 15.0,
                bottom_right: 20.0,
            }
        );
    }

    #[test]
    fn rounded_rectangle_individual_negative_clamped() {
        let clip = ClipShape::rounded_rectangle_individual(-1.0, -2.0, -3.0, -4.0);
        assert_eq!(
            clip,
            ClipShape::RoundedRectangleIndividual {
                top_left: 0.0,
                top_right: 0.0,
                bottom_left: 0.0,
                bottom_right: 0.0,
            }
        );
    }

    #[test]
    fn rounded_rectangle_individual_partial_negative_clamped() {
        let clip = ClipShape::rounded_rectangle_individual(-1.0, 5.0, -3.0, 10.0);
        assert_eq!(
            clip,
            ClipShape::RoundedRectangleIndividual {
                top_left: 0.0,
                top_right: 5.0,
                bottom_left: 0.0,
                bottom_right: 10.0,
            }
        );
    }

    #[test]
    fn visual_default_clip_is_none() {
        let visual = super::super::Visual::default();
        assert_eq!(visual.clip, None);
    }

    #[test]
    fn visual_set_clip() {
        let mut visual = super::super::Visual::default();
        visual.set_clip(Some(ClipShape::Rectangle));
        assert_eq!(visual.clip, Some(ClipShape::Rectangle));
        visual.set_clip(None);
        assert_eq!(visual.clip, None);
    }
}
