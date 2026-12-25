//! 横・縦・符号を持つタグの倍率（`TagScale`）と、描く・窓の大きさ・当たりの逆算・上限・文字の計算。

use crate::presenter::OverflowMargin;
use crate::scale::TAG_CAP;
use areka_emo_compose::ScaleRatio;
use wintf::ecs::InsetsPx;

/// 横・縦のタグの倍率（1.0 = 100%・負はその軸で裏返す・0 はその軸を描かない）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagScale {
    x: f64,
    y: f64,
}

/// 倍率の大きさ（1.0 = 等倍）を `ScaleRatio` にする。0 に近い値は 1 / 1,000,000 に寄せる。
fn ratio_of(magnitude: f64) -> ScaleRatio {
    const UNIT: f64 = 1_000_000.0;
    let num = (magnitude.min(4000.0) * UNIT).round().max(1.0) as u32;
    ScaleRatio::new(num, UNIT as u32).unwrap_or(ScaleRatio::ONE)
}

/// 1 軸の k × |t|（0 の軸は `None`）。
fn axis_ratio(k: ScaleRatio, t: f64) -> Option<ScaleRatio> {
    (t != 0.0).then(|| k.mul(ratio_of(t.abs())))
}

fn axis_extent(k: ScaleRatio, t: f64, native: u32) -> u32 {
    axis_ratio(k, t).map_or(1, |r| r.scale_len(native))
}

fn axis_unscale(k: ScaleRatio, t: f64, physical: u32, p: i64) -> i64 {
    let Some(r) = axis_ratio(k, t) else {
        return k.unscale_coord(p);
    };
    let p = if t < 0.0 {
        i64::from(physical) - 1 - p
    } else {
        p
    };
    r.unscale_coord(p)
}

fn axis_text(k: ScaleRatio, t: f64) -> String {
    let Some(r) = axis_ratio(k, t) else {
        return "0".to_string();
    };
    let (num, den) = r.parts();
    let (num, den) = (u128::from(num), u128::from(den));
    let body = if (100 * num).is_multiple_of(den) {
        (100 * num / den).to_string()
    } else {
        let h = (2 * 10000 * num + den) / (2 * den);
        let text = format!("{}.{:02}", h / 100, h % 100);
        match text.strip_suffix('0') {
            Some(trimmed) if !trimmed.ends_with('.') => trimmed.to_string(),
            _ => text,
        }
    };
    if t < 0.0 { format!("-{body}") } else { body }
}

impl TagScale {
    /// 等倍（100%・100%）。
    pub const ONE: TagScale = TagScale { x: 1.0, y: 1.0 };

    /// 横と縦の百分率から作る（有限でない値は `None`）。
    pub fn from_percent(x: f64, y: f64) -> Option<TagScale> {
        (x.is_finite() && y.is_finite()).then_some(TagScale {
            x: x / 100.0,
            y: y / 100.0,
        })
    }

    /// 横と縦の倍率そのもの（1.0 = 100%）。表へ書いて `from_axes` で戻す。
    pub fn axes(self) -> (f64, f64) {
        (self.x, self.y)
    }

    /// `axes` の値から戻す。
    pub fn from_axes(x: f64, y: f64) -> TagScale {
        TagScale { x, y }
    }

    /// 横縦とも 100% か。
    pub fn is_identity(self) -> bool {
        self == TagScale::ONE
    }

    /// どちらかの軸が 0 か（描く・当てるを止める）。
    pub fn has_zero_axis(self) -> bool {
        self.x == 0.0 || self.y == 0.0
    }

    /// 描画の倍率（符号つき）。
    pub fn layout_scale(self, k: ScaleRatio) -> (f32, f32) {
        let k = k.as_f32();
        (self.x as f32 * k, self.y as f32 * k)
    }

    /// 窓の大きさ。0 の軸は 1 画素。
    pub fn extent(self, k: ScaleRatio, native: (u32, u32)) -> (u32, u32) {
        (
            axis_extent(k, self.x, native.0),
            axis_extent(k, self.y, native.1),
        )
    }

    /// 余白の物理の幅（画面の向き）。各辺を `scale_len` で丸め、負の軸は左右・上下を入れ替える。
    pub(crate) fn screen_insets(self, k: ScaleRatio, m: OverflowMargin) -> InsetsPx {
        let axis = |t: f64, low: u32, high: u32| {
            let ratio = axis_ratio(k, t);
            let px = |len| {
                let len = ratio.map_or(0, |r| r.scale_len(len));
                i32::try_from(len).unwrap_or(i32::MAX)
            };
            if t < 0.0 {
                (px(high), px(low))
            } else {
                (px(low), px(high))
            }
        };
        let (left, right) = axis(self.x, m.left, m.right);
        let (top, bottom) = axis(self.y, m.top, m.bottom);
        InsetsPx {
            left,
            top,
            right,
            bottom,
        }
    }

    /// 画面が余白 `m` で実際に見せる幅（原寸・絵の向きの左上右下）。[`Self::screen_insets`] の幅を、wintf が
    /// 間引きの窓枠を出すのと同じ計算で戻す（丸めの分だけ `m` と違う）。0 の軸は 0。
    pub(crate) fn revealed(self, k: ScaleRatio, m: OverflowMargin) -> [f32; 4] {
        let px = self.screen_insets(k, m);
        let axis = |scale: f32, low: i32, high: i32| {
            let native = |px: i32| {
                if scale == 0.0 {
                    0.0
                } else {
                    px as f32 / scale.abs()
                }
            };
            if scale < 0.0 {
                (native(high), native(low))
            } else {
                (native(low), native(high))
            }
        };
        let (scale_x, scale_y) = self.layout_scale(k);
        let (left, right) = axis(scale_x, px.left, px.right);
        let (top, bottom) = axis(scale_y, px.top, px.bottom);
        [left, top, right, bottom]
    }

    /// 窓の画素 `p` から native の画素への逆算（負の軸は先に裏返す）。
    pub fn unscale_point(self, k: ScaleRatio, physical: (u32, u32), p: (i64, i64)) -> (i64, i64) {
        (
            axis_unscale(k, self.x, physical.0, p.0),
            axis_unscale(k, self.y, physical.1, p.1),
        )
    }

    /// 表示の倍率 `display_factor` との積が上限を越える軸を、符号を保って上限へ下げる。下げたかも返す。
    pub fn capped(self, display_factor: f64) -> (TagScale, bool) {
        // DPI の倍率だけで上限を越える画面では、その倍率（タグ 100%）を上限にする（DPI の倍率は下げない）。
        let limit = TAG_CAP.max(display_factor);
        let cap = |t: f64| {
            // 百分率の割り算で ±1 ulp ずれた「ちょうど上限」を下げない。
            if display_factor * t.abs() > limit * (1.0 + 1e-9) {
                (limit / display_factor).copysign(t)
            } else {
                t
            }
        };
        let out = TagScale {
            x: cap(self.x),
            y: cap(self.y),
        };
        (out, out != self)
    }

    /// 横と縦の百分率（符号つき）。
    pub fn percent(self) -> (f64, f64) {
        (self.x * 100.0, self.y * 100.0)
    }

    /// バルーンへ掛ける倍率（横と縦の絶対値の小さい方を縦横そろえる・裏返さない）。
    pub fn balloon(self) -> TagScale {
        let m = self.uniform();
        TagScale { x: m, y: m }
    }

    /// 文字の層へ渡す縦横そろった倍率（横と縦の絶対値の小さい方）。
    pub fn uniform(self) -> f64 {
        self.x.abs().min(self.y.abs())
    }

    /// `scaling` の横・縦の百分率の文字（符号つき）。
    pub fn percent_texts(self, k: ScaleRatio) -> (String, String) {
        (axis_text(k, self.x), axis_text(k, self.y))
    }
}

#[cfg(test)]
#[path = "tag_scale_tests.rs"]
mod tests;
