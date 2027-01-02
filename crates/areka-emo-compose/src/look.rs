//! 対象へ後から当てる値と、掛ける順のとおりの変形の行列。

use std::collections::BTreeMap;

use crate::origin::PicturePath;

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
    /// 何も動かさない写し。
    pub(crate) const IDENTITY: Affine = Affine {
        m11: 1.0,
        m12: 0.0,
        m21: 0.0,
        m22: 1.0,
        dx: 0.0,
        dy: 0.0,
    };

    /// 自分で写した点を、`next` の原点から `from` の所に置いて `next` で写し、同じだけ戻す写し。
    /// 有限の数に収まらなければ `None`。
    pub(crate) fn then(&self, next: &Affine, from: (i64, i64)) -> Option<Affine> {
        let wide = |m: &Affine| [m.m11, m.m12, m.m21, m.m22, m.dx, m.dy].map(f64::from);
        let ([a11, a12, a21, a22, ax, ay], [b11, b12, b21, b22, bx, by]) = (wide(self), wide(next));
        let (x, y) = (from.0 as f64, from.1 as f64);
        let [m11, m12, m21, m22, dx, dy] = [
            a11 * b11 + a12 * b21,
            a11 * b12 + a12 * b22,
            a21 * b11 + a22 * b21,
            a21 * b12 + a22 * b22,
            (ax + x) * b11 + (ay + y) * b21 + bx - x,
            (ax + x) * b12 + (ay + y) * b22 + by - y,
        ]
        .map(|v| v as f32);
        let all = [m11, m12, m21, m22, dx, dy];
        all.iter().all(|v| v.is_finite()).then_some(Affine {
            m11,
            m12,
            m21,
            m22,
            dx,
            dy,
        })
    }

    /// 点を写す。
    #[cfg(test)]
    pub(crate) fn map(&self, (x, y): (f32, f32)) -> (f32, f32) {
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

/// 対象へ後から当てる値。既定は「何も変えない値」。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 位置のずれ（ピクセル）。
    pub translate: (f32, f32),
    /// 倍率（横・縦、負なら裏返す）。
    pub scale: (f32, f32),
    /// せん断（度・横と縦）。
    pub skew: (f32, f32),
    /// 回転（度・時計回り）。
    pub rotate: f32,
    /// 透過度（1 で元のまま、0 で透明）。
    pub opacity: f32,
    /// 変形の中心（対象の範囲の左上からのピクセル）。`None` なら範囲の真ん中。
    pub center: Option<(f32, f32)>,
    /// 切り抜きの矩形。
    pub crop: Option<Crop>,
}

/// 対象ごとの、後から当てる値の組。
pub type Looks = BTreeMap<PicturePath, Look>;

/// 後から当てる値の名前。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LookField {
    /// 位置のずれ。
    Translate,
    /// 倍率。
    Scale,
    /// せん断。
    Skew,
    /// 回転。
    Rotate,
    /// 透過度。
    Opacity,
    /// 変形の中心。
    Center,
    /// 切り抜き。
    Crop,
}

/// 値を当てたときに、呼び手が記録する事。
#[derive(Clone, Debug, PartialEq)]
pub enum LookIssue {
    /// 有限でない数を持つ値を、当てていないものとした。
    NotFinite {
        /// 対象。
        path: PicturePath,
        /// 当てなかった値。
        field: LookField,
    },
    /// 絵が線につぶれて描けない。
    Collapsed {
        /// 対象。
        path: PicturePath,
    },
}

/// 変形した絵に、描く画素が無い理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoPicture {
    /// 倍率か切り抜きで範囲が空になった（記録しない）。
    Empty,
    /// 線につぶれたか、行列が有限の数に収まらない（記録する）。
    Collapsed,
}

/// これより薄い絵は、覆いの割合を 8 ビットの α に直すと 0 になる（ピクセル）。
pub(crate) const MIN_THICKNESS: f64 = 1.0 / 512.0;

impl Default for Look {
    fn default() -> Self {
        Self {
            translate: (0.0, 0.0),
            scale: (1.0, 1.0),
            skew: (0.0, 0.0),
            rotate: 0.0,
            opacity: 1.0,
            center: None,
            crop: None,
        }
    }
}

impl Look {
    /// 「何も変えない値」か（中心だけが在っても、絵は変わらない）。
    pub(crate) fn is_identity(&self) -> bool {
        let Self {
            translate,
            scale,
            skew,
            rotate,
            opacity,
            center: _,
            crop,
        } = *self;
        let plain = Self::default();
        translate == plain.translate
            && scale == plain.scale
            && skew == plain.skew
            && rotate == plain.rotate
            && opacity == plain.opacity
            && crop.is_none()
    }

    /// 有限でない数を持つ値を既定に戻した組と、戻した値の名前。
    pub fn finite(&self) -> (Self, Vec<LookField>) {
        let (mut look, plain, mut dropped) = (*self, Self::default(), Vec::new());
        let pair = |(x, y): (f32, f32)| x.is_finite() && y.is_finite();
        if !pair(look.translate) {
            look.translate = plain.translate;
            dropped.push(LookField::Translate);
        }
        if !pair(look.scale) {
            look.scale = plain.scale;
            dropped.push(LookField::Scale);
        }
        if !pair(look.skew) {
            look.skew = plain.skew;
            dropped.push(LookField::Skew);
        }
        if !look.rotate.is_finite() {
            look.rotate = plain.rotate;
            dropped.push(LookField::Rotate);
        }
        if !look.opacity.is_finite() {
            look.opacity = plain.opacity;
            dropped.push(LookField::Opacity);
        }
        if look.center.is_some_and(|center| !pair(center)) {
            look.center = plain.center;
            dropped.push(LookField::Center);
        }
        if look
            .crop
            .is_some_and(|c| !pair((c.left, c.top)) || !pair((c.right, c.bottom)))
        {
            look.crop = plain.crop;
            dropped.push(LookField::Crop);
        }
        (look, dropped)
    }

    /// 大きさ `size` の範囲の左上からの座標を、中心を揃えて 倍率 → せん断 → 回転 → ずれ の順に写す行列。
    ///
    /// 有限でない値は、先に [`Look::finite`] で外しておく。
    pub(crate) fn matrix(&self, size: (u32, u32)) -> Result<Affine, NoPicture> {
        let wide = |(x, y): (f32, f32)| (f64::from(x), f64::from(y));
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let (sx, sy) = wide(self.scale);
        let cut_away = self
            .crop
            .is_some_and(|c| c.right <= c.left || c.bottom <= c.top);
        if cut_away || w * sx.abs() < MIN_THICKNESS || h * sy.abs() < MIN_THICKNESS {
            return Err(NoPicture::Empty);
        }

        let (skew_x, skew_y) = wide(self.skew);
        let (tan_x, tan_y) = (skew_x.to_radians().tan(), skew_y.to_radians().tan());
        let (sin, cos) = f64::from(self.rotate).to_radians().sin_cos();
        let m11 = sx * (cos - tan_y * sin);
        let m12 = sx * (sin + tan_y * cos);
        let m21 = sy * (tan_x * cos - sin);
        let m22 = sy * (tan_x * sin + cos);

        let area = (w * h * sx * sy * (1.0 - tan_x * tan_y)).abs();
        let longer = (w * m11.hypot(m12)).max(h * m21.hypot(m22));
        let (cx, cy) = self.center.map_or((w / 2.0, h / 2.0), wide);
        let (tx, ty) = wide(self.translate);
        let [m11, m12, m21, m22, dx, dy] = [
            m11,
            m12,
            m21,
            m22,
            cx + tx - (cx * m11 + cy * m21),
            cy + ty - (cx * m12 + cy * m22),
        ]
        .map(|v| v as f32);
        if area / longer < MIN_THICKNESS
            || ![m11, m12, m21, m22, dx, dy].iter().all(|v| v.is_finite())
        {
            return Err(NoPicture::Collapsed);
        }
        Ok(Affine {
            m11,
            m12,
            m21,
            m22,
            dx,
            dy,
        })
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
