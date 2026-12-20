//! 配置の掛け算: 負の倍率と 0 の倍率の外接枠

use super::*;

fn parent() -> GlobalArrangement {
    GlobalArrangement::from(Arrangement {
        offset: Offset { x: 100.0, y: 50.0 },
        size: Size {
            width: 400.0,
            height: 300.0,
        },
        ..Default::default()
    })
}

fn child(sx: f32, sy: f32) -> Arrangement {
    Arrangement {
        offset: Offset { x: 4.0, y: 6.0 },
        scale: LayoutScale { x: sx, y: sy },
        size: Size {
            width: 32.0,
            height: 16.0,
        },
    }
}

#[test]
fn negative_scale_box_is_where_the_positive_scale_puts_it() {
    let upright = parent() * child(1.25, 2.0);
    let want = D2DRect {
        left: 104.0,
        top: 56.0,
        right: 144.0,
        bottom: 88.0,
    };
    assert_eq!(upright.bounds, want, "較正: 正の倍率の外接枠");
    for (sx, sy) in [(-1.25, 2.0), (1.25, -2.0), (-1.25, -2.0)] {
        let g = parent() * child(sx, sy);
        assert_eq!(g.bounds, want, "倍率 ({sx}, {sy}) の外接枠");
        assert_eq!(g.scale(), (sx, sy), "変換は符号を持ったまま");
    }
}

#[test]
fn zero_scale_axis_keeps_zero_width() {
    let x0 = parent() * child(0.0, 2.0);
    assert_eq!((x0.width(), x0.height()), (0.0, 32.0));
    let y0 = parent() * child(-1.25, 0.0);
    assert_eq!((y0.width(), y0.height()), (40.0, 0.0));
}
