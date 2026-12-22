//! まとめの節（子孫を透明から始まる 1 枚に描き、閉じるとき重ね方つきで親へ重ねる）。

use super::{MixMode, VisualVersion, WorldVisual, clamp_opacity};
use crate::bindings::D2D1_INTERPOLATION_MODE;
use bevy_ecs::prelude::*;

/// まとめの節。節と子孫を透明から始まる 1 枚に描き、閉じるとき `opacity` を掛け、節の変換を当てて
/// `mix` で親の画素へ重ねる。
///
/// - 中の重ね方とブレンドは、同じまとめの中で先に描いた画素にだけ効く。
/// - 中は節の局所の座標（節の変換の前・1 DIP＝1 画素）の解像度で描く。
/// - 同じ節では外から、不透明度の層（`Visual::opacity`）→ まとめ → 切り抜き。
/// - `mix` が `SOURCE_OVER` でない重ね方なら、1 枚は今の軸に沿う切り抜きまで透明で広がって重なる
///   （描く中身の件と同じ）。
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(WorldVisual, VisualVersion)]
pub struct VisualGroup {
    pub mix: MixMode,
    /// 1 枚に描いた後、`mix` で重ねる前に掛ける不透明度（0〜1）。0 でも透明な 1 枚として重ねる。
    /// NaN は 1、範囲の外は 0〜1 に収めて描く。
    pub opacity: f32,
    /// `Some` なら、1 枚を縁の薄れない 1 つの絵として、この補間で節の行列に載せる。`None` は `LINEAR` で描き、
    /// 広げると縁の画素に外の透明な画素が混ざる。
    pub sampling: Option<D2D1_INTERPOLATION_MODE>,
}

impl VisualGroup {
    /// 不透明度 1・補間の指定なしのまとめ。
    pub const fn new(mix: MixMode) -> Self {
        Self {
            mix,
            opacity: 1.0,
            sampling: None,
        }
    }

    /// 描くときの不透明度（`Visual::clamped_opacity` と同じ収め方）。
    pub(crate) fn clamped_opacity(&self) -> f32 {
        clamp_opacity(self.opacity)
    }
}
