pub use crate::ecs::types::{Offset, Size};

/// レイアウトスケール（DPIスケール、ViewBox等）
///
/// 負の値はその軸で裏返す（外接枠は絶対値の倍率と同じ場所・描画面の中で裏返して描く）。
/// 0 の軸は外接枠の幅が 0 になり、描画面を作らない＝描かない。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutScale {
    pub x: f32,
    pub y: f32,
}

impl Default for LayoutScale {
    fn default() -> Self {
        Self { x: 1.0, y: 1.0 }
    }
}
