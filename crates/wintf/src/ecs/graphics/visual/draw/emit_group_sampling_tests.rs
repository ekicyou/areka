//! 補間の指定の在るまとめ（`VisualGroup::sampling`）の答えの画素（WARP・U8 と F16）。

use super::super::*;
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR,
};
use crate::ecs::graphics::color::ComposeMode;
use crate::numerics::Transform2D;
use bevy_ecs::hierarchy::ChildOf;
use windows_numerics::{Matrix3x2, Vector2};

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// `from`×`from` の不透明な白に `lines` の黒い縦線（幅 1）を引いたまとめを `(at_, at_)` に置き、
/// `to`×`to` にして `side`×`side` の的へ描く。
fn render_sheet(
    mode: ComposeMode,
    sampling: D2D1_INTERPOLATION_MODE,
    opacity: f32,
    (from, to): (u32, u32),
    lines: impl Iterator<Item = u32>,
    at_: u32,
    side: u32,
) -> Pixels {
    let mut world = World::new();
    let (f, s) = (from as f32, side as f32);
    let k = to as f32 / f;
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, s, s), mode))
        .id();
    let g = world
        .spawn((
            Visual::default(),
            at(at_ as f32, at_ as f32, f, f),
            VisualTransform(Transform2D {
                scale: Vector2 { x: k, y: k },
                ..Transform2D::identity()
            }),
            VisualGroup {
                opacity,
                sampling: Some(sampling),
                ..VisualGroup::new(MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_OVER))
            },
            ChildOf(root),
        ))
        .id();
    let mut paint = |l: f32, w: f32, bgra| {
        world.spawn((
            Visual::default(),
            at(l, 0.0, w, f),
            solid(rect(0.0, 0.0, w, f), bgra),
            ChildOf(g),
        ));
    };
    paint(0.0, f, WHITE);
    for x in lines {
        paint(x as f32, 1.0, BLACK);
    }
    render_tree_to_pixels(&mut world, root, side, side, Matrix3x2::identity())
}

#[test]
fn shrunken_group_averages_one_line_in_eight_pixels() {
    // 白 7 画素と黒 1 画素の平均。F16 は線形の値の平均（7/8 をガンマの値へ直すと 240）。
    for (mode, mean) in [(ComposeMode::U8, 223u8), (ComposeMode::F16, 240)] {
        let lines = (0..8).map(|i| i * 8 + 3);
        let hqc = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
        let p = render_sheet(mode, hqc, 1.0, (64, 8), lines, 0, 8);
        for (x, y) in (0..64).map(|i| (i % 8, i / 8)) {
            let [b, g, r, a] = p.at(x, y);
            assert!(
                a == 255 && [b, g, r].iter().all(|v| v.abs_diff(mean) <= 2),
                "{mode:?} ({x}, {y}): got {:?}, mean {mean}",
                p.at(x, y)
            );
        }
    }
}

#[test]
fn widened_group_keeps_its_edge_pixels_opaque_and_does_not_bleed() {
    let linear = D2D1_INTERPOLATION_MODE_LINEAR;
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        for (from, to) in [(4, 8), (4, 6), (7, 10), (3, 10), (11, 13)] {
            for (opacity, alpha) in [(1.0, 255u8), (0.5, 128)] {
                let p = render_sheet(mode, linear, opacity, (from, to), 0..0, 2, 16);
                for (x, y) in (0..256).map(|i| (i % 16, i / 16)) {
                    let inside = (2..2 + to).contains(&x) && (2..2 + to).contains(&y);
                    let want = if inside { alpha } else { 0 };
                    assert!(
                        p.at(x, y)[3].abs_diff(want) <= u8::from(inside && opacity < 1.0),
                        "{mode:?} {from}->{to} opacity {opacity} ({x}, {y}): got {:?}, alpha {want}",
                        p.at(x, y)
                    );
                }
            }
        }
    }
}
