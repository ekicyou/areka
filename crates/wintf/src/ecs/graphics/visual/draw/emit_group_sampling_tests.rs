//! 補間の指定の在るまとめ（`VisualGroup::sampling`）の答えの画素（U8 と F16）。WARP で描く。強いせん断だけは実 GPU で
//! 描く（WARP は作れる絵の上限が大きく、大きすぎる 1 枚でも失敗しない）。

use super::super::*;
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_COMPOSITE_MODE, D2D1_COMPOSITE_MODE_DESTINATION_IN, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_LINEAR,
};
use crate::ecs::graphics::color::ComposeMode;
use crate::ecs::graphics::{GraphicsCore, render_tree_offscreen};
use crate::ecs::test_support::capture_under_filter;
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

/// 不透明な白の 200×200 の上に、横へ 89.8 度せん断した 600×200 の黒いまとめを `mix` で重ねて実 GPU で描く。
fn render_sheared(mode: ComposeMode, mix: D2D1_COMPOSITE_MODE, y: f32) -> (Pixels, String) {
    let core = GraphicsCore::new().expect("実 GPU の装置");
    let dc = core.device_context().unwrap().get();
    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, 200.0, 200.0), mode))
        .id();
    world.spawn((
        Visual::default(),
        solid_on(dc, rect(0.0, 0.0, 200.0, 200.0), WHITE),
        ChildOf(root),
    ));
    let g = world
        .spawn((
            Visual::default(),
            at(-250.0, y, 600.0, 200.0),
            VisualTransform(Transform2D {
                mat: Matrix3x2 {
                    m21: 89.8f32.to_radians().tan(),
                    ..Matrix3x2::identity()
                },
                ..Transform2D::identity()
            }),
            VisualGroup {
                sampling: Some(D2D1_INTERPOLATION_MODE_LINEAR),
                ..VisualGroup::new(MixMode::Composite(mix))
            },
            ChildOf(root),
        ))
        .id();
    world.spawn((
        Visual::default(),
        solid_on(dc, rect(0.0, 0.0, 600.0, 200.0), BLACK),
        ChildOf(g),
    ));
    let mut pixels = None;
    let log = capture_under_filter("error", || {
        let device = core.d2d_device().unwrap().get();
        let size = (200, 200);
        let image =
            render_tree_offscreen(device, &mut world, root, size, Matrix3x2::identity()).unwrap();
        pixels = Some(Pixels {
            width: image.width,
            bytes: image.bytes,
        });
    });
    (pixels.unwrap(), log)
}

#[test]
fn strongly_sheared_group_is_drawn_without_an_error() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let (p, log) = render_sheared(mode, D2D1_COMPOSITE_MODE_SOURCE_OVER, 0.0);
        assert_eq!(log, "", "{mode:?}");
        // 絵は 1 行ごとに 286 画素だけ右へずれるので、1 行目を覆い、4 行目より下では右の外に在る。
        for (color, x, y) in [
            (BLACK, 100, 0),
            (BLACK, 180, 0),
            (WHITE, 0, 3),
            (WHITE, 100, 100),
            (WHITE, 199, 199),
        ] {
            pixel_near(&p, color, x, y);
        }
    }
}

#[test]
fn erasing_sheared_group_outside_the_view_still_erases() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        // 絵は上端で始まってすぐ右へ抜けるので、見える所には 1 画素も無い。
        let (p, log) = render_sheared(mode, D2D1_COMPOSITE_MODE_DESTINATION_IN, -20.0);
        assert_eq!(log, "", "{mode:?}");
        for (x, y) in [(0, 0), (100, 100), (199, 199)] {
            pixel_near(&p, [0, 0, 0, 0], x, y);
        }
    }
}
