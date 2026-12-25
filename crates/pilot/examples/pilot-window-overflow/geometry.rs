//! 立つ矩形・余白・窓の矩形・根のずらしの計算と、描く絵の矩形。

use crate::bindings::{D2D1_COLOR_F, RECT};

/// 倍率 100% の立つ矩形の大きさ。
const STANDING: (i32, i32) = (240, 320);
/// 1 px おきの縞の印（立つ矩形の左上からの物理 px と一辺）。両端とも縞の色になるよう奇数にする。
pub const STRIPES: (i32, i32, i32) = (16, 16, 65);
/// 入れ子の子の印（同上）。
pub const CHILD: (i32, i32, i32) = (120, 16, 33);

/// 窓に当てる値の一揃い。`at` は立つ矩形の左上（画面の物理 px）、`margins` は左・上・右・下の原寸 px。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: (i32, i32),
    pub margins: [i32; 4],
    pub dpi: u32,
    pub centered: bool,
}

pub fn square((x, y, side): (i32, i32, i32)) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + side,
        bottom: y + side,
    }
}

pub fn shift(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT {
        left: r.left + dx,
        top: r.top + dy,
        right: r.right + dx,
        bottom: r.bottom + dy,
    }
}

pub fn contains(r: &RECT, x: i32, y: i32) -> bool {
    (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
}

pub fn show(r: &RECT) -> String {
    format!("({},{},{},{})", r.left, r.top, r.right, r.bottom)
}

impl View {
    fn px(&self, v: i32) -> i32 {
        (f64::from(v) * f64::from(self.dpi) / 96.0).round() as i32
    }

    pub fn insets(&self) -> [i32; 4] {
        self.margins.map(|m| self.px(m))
    }

    /// 立つ矩形の物理の大きさ。
    pub fn size(&self) -> (i32, i32) {
        (self.px(STANDING.0), self.px(STANDING.1))
    }

    pub fn standing(&self) -> RECT {
        let (w, h) = self.size();
        RECT {
            left: self.at.0,
            top: self.at.1,
            right: self.at.0 + w,
            bottom: self.at.1 + h,
        }
    }

    pub fn window(&self) -> RECT {
        let [l, t, r, b] = self.insets();
        let s = self.standing();
        RECT {
            left: s.left - l,
            top: s.top - t,
            right: s.right + r,
            bottom: s.bottom + b,
        }
    }

    /// 根の Visual のずらしと、親の大きさに掛ける割合。中央に置くときは窓の中央から数える。
    pub fn root_offset(&self) -> ((f32, f32), f32) {
        let [l, t, r, b] = self.insets();
        if !self.centered {
            return ((l as f32, t as f32), 0.0);
        }
        let (w, h) = self.size();
        (((l - r - w) as f32 / 2.0, (t - b - h) as f32 / 2.0), 0.5)
    }

    /// 立つ矩形の左上を原点にした不透明な矩形。胴と、各辺の余白の半分まで出る腕。
    pub fn opaque_rects(&self) -> [(RECT, D2D1_COLOR_F); 5] {
        let [l, t, r, b] = self.insets().map(|v| v / 2);
        let (w, h) = self.size();
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let gray = D2D1_COLOR_F {
            r: 0.35,
            g: 0.35,
            b: 0.35,
            a: 1.0,
        };
        let orange = D2D1_COLOR_F {
            r: 1.0,
            g: 0.55,
            b: 0.0,
            a: 1.0,
        };
        [
            (rect(0, 0, w, h), gray),
            (rect(-l, h / 3, 0, h * 2 / 3), orange),
            (rect(w / 3, -t, w * 2 / 3, 0), orange),
            (rect(w, h / 3, w + r, h * 2 / 3), orange),
            (rect(w / 3, h, w * 2 / 3, h + b), orange),
        ]
    }

    /// 立つ矩形の左上から数えた点に絵が在るか。
    pub fn opaque_at(&self, x: i32, y: i32) -> bool {
        self.opaque_rects().iter().any(|(r, _)| contains(r, x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: View = View {
        at: (100, 200),
        margins: [30, 41, 0, 7],
        dpi: 120,
        centered: false,
    };

    #[test]
    fn window_is_the_standing_rect_plus_rounded_insets() {
        assert_eq!(VIEW.insets(), [38, 51, 0, 9]);
        assert_eq!(show(&VIEW.standing()), "(100,200,400,600)");
        assert_eq!(show(&VIEW.window()), "(62,149,400,609)");
    }

    #[test]
    fn both_root_placements_put_the_standing_rect_at_the_left_top_insets() {
        let centered = View {
            centered: true,
            ..VIEW
        };
        let win = VIEW.window();
        let client = ((win.right - win.left) as f32, (win.bottom - win.top) as f32);
        for v in [VIEW, centered] {
            let ((x, y), ratio) = v.root_offset();
            assert_eq!((x + client.0 * ratio, y + client.1 * ratio), (38.0, 51.0));
        }
    }

    #[test]
    fn margins_are_opaque_only_on_the_arms() {
        assert!(VIEW.opaque_at(0, 0));
        assert!(VIEW.opaque_at(-19, 200));
        assert!(!VIEW.opaque_at(-20, 200));
        assert!(!VIEW.opaque_at(-1, 0));
        assert!(VIEW.opaque_at(150, -25));
        assert!(!VIEW.opaque_at(300, 200));
    }
}
