//! 絵に当てる変形の行列と、切り抜きの矩形。

/// 2x2 部と平行移動の 6 つの数。点は行ベクトルとして `p' = p·M` で写す。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// x が x' に掛かる分。
    pub m11: f32,
    /// x が y' に掛かる分。
    pub m12: f32,
    /// y が x' に掛かる分。
    pub m21: f32,
    /// y が y' に掛かる分。
    pub m22: f32,
    /// 平行移動 X。
    pub dx: f32,
    /// 平行移動 Y。
    pub dy: f32,
}

impl Affine {
    /// 点を写す。
    pub fn map(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            x * self.m11 + y * self.m21 + self.dx,
            x * self.m12 + y * self.m22 + self.dy,
        )
    }
}

/// 切り抜きの矩形（左・上・右・下）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    /// 左端。
    pub left: f32,
    /// 上端。
    pub top: f32,
    /// 右端。
    pub right: f32,
    /// 下端。
    pub bottom: f32,
}
