//! 描く大きさと反転。元の大きさの絵を広げ・縮めて裏返す決まり。

use crate::look::Affine;

/// 元の大きさの絵を、描く大きさへ広げ・縮めて裏返す決まり。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fit {
    /// 元の大きさ（どちらの辺も 0 でない）。
    pub from: (u32, u32),
    /// 描く大きさ。
    pub to: (u32, u32),
    /// （左右, 上下）に裏返すか。
    pub flip: (bool, bool),
}

impl Fit {
    /// 元の座標を描く座標へ写す行列。裏返しても描く範囲は `(0,0)`〜`to` のまま。
    pub fn matrix(&self) -> Affine {
        let axis = |from: u32, to: u32, flip: bool| {
            let scale = to as f32 / from as f32;
            if flip {
                (-scale, to as f32)
            } else {
                (scale, 0.0)
            }
        };
        let (m11, dx) = axis(self.from.0, self.to.0, self.flip.0);
        let (m22, dy) = axis(self.from.1, self.to.1, self.flip.1);
        Affine {
            m11,
            m12: 0.0,
            m21: 0.0,
            m22,
            dx,
            dy,
        }
    }

    /// どちらかの軸が縮むか。
    pub fn shrinks(&self) -> bool {
        self.to.0 < self.from.0 || self.to.1 < self.from.1
    }
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
