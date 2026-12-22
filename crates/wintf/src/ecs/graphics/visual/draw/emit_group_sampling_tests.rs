//! 補間の指定の在るまとめ（`VisualGroup::sampling`）の答えの画素（U8 と F16）。WARP で描く。強いせん断だけは実 GPU で
//! 描く（WARP は作れる絵の上限が大きく、大きすぎる 1 枚でも失敗しない）。

use super::super::*;
use super::emit_group_tests::BOUNDED_SOURCE_COPY;
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_COMPOSITE_MODE, D2D1_COMPOSITE_MODE_DESTINATION_IN, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_LINEAR,
};
use crate::ecs::graphics::ClipShape;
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

/// 8×8 の不透明な白を、まとめの局所の矩形 `crop`（左・上・右・下）で切り抜くまとめの節。
fn cropped_sheet(
    world: &mut World,
    parent: Entity,
    (x, y): (f32, f32),
    mat: Matrix3x2,
    mix: D2D1_COMPOSITE_MODE,
    [l, t, r, b]: [f32; 4],
) -> Entity {
    let g = world
        .spawn((
            Visual::default(),
            at(x, y, 0.0, 0.0),
            VisualTransform(Transform2D {
                mat,
                ..Transform2D::identity()
            }),
            VisualGroup {
                sampling: Some(D2D1_INTERPOLATION_MODE_LINEAR),
                ..VisualGroup::new(MixMode::Composite(mix))
            },
            ChildOf(parent),
        ))
        .id();
    let clip = world
        .spawn((
            Visual {
                clip: Some(ClipShape::Rectangle),
                ..Visual::default()
            },
            VisualTransform(Transform2D::identity()),
            at(l, t, r - l, b - t),
            ChildOf(g),
        ))
        .id();
    world.spawn((
        Visual::default(),
        at(-l, -t, 8.0, 8.0),
        solid(rect(0.0, 0.0, 8.0, 8.0), WHITE),
        ChildOf(clip),
    ));
    clip
}

/// 透明か白（`below`）の 40×40 の面。
fn plate(world: &mut World, mode: ComposeMode, below: Option<[u8; 4]>) -> Entity {
    let side = rect(0.0, 0.0, 40.0, 40.0);
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, 40.0, 40.0), mode))
        .id();
    if let Some(bgra) = below {
        world.spawn((Visual::default(), solid(side, bgra), ChildOf(root)));
    }
    root
}

/// `[左, 上, 右, 下]` の中は不透明な白、外は全部透明。
fn assert_white_only_in(p: &Pixels, [l, t, r, b]: [u32; 4], what: &str) {
    for (x, y) in (0..1600).map(|i| (i % 40, i / 40)) {
        let inside = (l..r).contains(&x) && (t..b).contains(&y);
        let want = if inside { WHITE } else { [0; 4] };
        assert_eq!(p.at(x, y), want, "{what} ({x}, {y})");
    }
}

/// 切り抜いて広げたまとめは、切り抜きの縁がぼけも外へはみ出しもしない。下を消す重ね方は、1 枚を小さく切っても
/// 描き先の全部に効く。
#[test]
fn widened_group_ends_sharply_at_its_crop() {
    let grow = Matrix3x2::scale(4.0, 4.0);
    let mirror = Matrix3x2::scale(-4.0, 4.0);
    let quarter = Matrix3x2 {
        m11: 0.0,
        m12: 4.0,
        m21: -4.0,
        m22: 0.0,
        m31: 0.0,
        m32: 0.0,
    };
    for (what, place, mat, crop, area) in [
        (
            "整数のずれだけ",
            (3.0, 2.0),
            Matrix3x2::identity(),
            [2.0, 1.0, 6.0, 5.0],
            [5, 3, 9, 7],
        ),
        (
            "整数",
            (3.0, 2.0),
            grow,
            [2.0, 1.0, 6.0, 5.0],
            [11, 6, 27, 22],
        ),
        (
            "端数",
            (3.0, 2.0),
            grow,
            [1.25, 1.5, 5.75, 6.25],
            [8, 8, 26, 27],
        ),
        (
            "1 画素より細い",
            (3.0, 2.0),
            grow,
            [2.25, 1.0, 2.75, 5.0],
            [12, 6, 14, 22],
        ),
        (
            "絵の外まで",
            (3.0, 2.0),
            grow,
            [-3.0, 2.0, 5.0, 30.0],
            [3, 10, 23, 34],
        ),
        (
            "絵の全部より広い",
            (3.0, 2.0),
            grow,
            [-1.0, -1.0, 9.0, 9.0],
            [3, 2, 35, 34],
        ),
        (
            "裏返し",
            (36.0, 2.0),
            mirror,
            [1.25, 1.0, 6.0, 5.0],
            [12, 6, 31, 22],
        ),
        (
            "90 度",
            (36.0, 2.0),
            quarter,
            [2.0, 1.25, 6.0, 5.0],
            [16, 10, 31, 26],
        ),
        (
            "面の外まで",
            (-9.0, 2.0),
            grow,
            [1.0, 1.0, 6.0, 5.0],
            [0, 6, 15, 22],
        ),
    ] {
        for mode in [ComposeMode::U8, ComposeMode::F16] {
            for (mix, below) in [
                (D2D1_COMPOSITE_MODE_SOURCE_OVER, None),
                (BOUNDED_SOURCE_COPY, None),
                (D2D1_COMPOSITE_MODE_DESTINATION_IN, Some(WHITE)),
            ] {
                let mut world = World::new();
                let root = plate(&mut world, mode, below);
                cropped_sheet(&mut world, root, place, mat, mix, crop);
                let p = render_tree_to_pixels(&mut world, root, 40, 40, Matrix3x2::identity());
                assert_white_only_in(&p, area, &format!("{what} {mode:?} {mix}"));
            }
        }
    }
}

/// 入れ子のまとめは、それぞれの座標で切り抜く。
#[test]
fn nested_crops_cut_each_in_its_own_space() {
    let mut world = World::new();
    let root = plate(&mut world, ComposeMode::U8, None);
    let over = D2D1_COMPOSITE_MODE_SOURCE_OVER;
    let twice = Matrix3x2::scale(2.0, 2.0);
    let outer = [1.5, 3.0, 7.0, 6.5];
    let clip = cropped_sheet(&mut world, root, (4.0, 3.0), twice, over, outer);
    let picture = world.get::<Children>(clip).unwrap()[0];
    world.despawn(picture);
    // 外のまとめの (-3, 0) から始まる中のまとめは、外の座標の (1, 2)〜(9, 10) に見える。
    let inner = [2.0, 1.0, 6.0, 5.0];
    cropped_sheet(
        &mut world,
        clip,
        (-3.0 - 1.5, 0.0 - 3.0),
        twice,
        over,
        inner,
    );
    let p = render_tree_to_pixels(&mut world, root, 40, 40, Matrix3x2::identity());
    assert_white_only_in(&p, [7, 9, 18, 16], "入れ子");
}

/// 絵に掛からない切り抜きは何も描かないが、下を消す重ね方は効く。
#[test]
fn a_crop_away_from_the_picture_draws_nothing_and_still_erases() {
    let twice = Matrix3x2::scale(2.0, 2.0);
    // 外接矩形どうしは重なるが、絵そのものは切り抜きに掛からない。
    let oblique = twice * Matrix3x2::rotation(45f32.to_radians());
    for (mat, place, crop) in [
        (twice, (3.0, 2.0), [9.0, 0.0, 12.0, 4.0]),
        (twice, (-10.0, 2.0), [0.0, 0.0, 4.0, 4.0]),
        (oblique, (20.0, 3.0), [9.0, 0.0, 12.0, 4.0]),
    ] {
        for (mix, want) in [
            (D2D1_COMPOSITE_MODE_SOURCE_OVER, BLACK),
            (D2D1_COMPOSITE_MODE_DESTINATION_IN, [0; 4]),
        ] {
            let mut world = World::new();
            let root = plate(&mut world, ComposeMode::U8, Some(BLACK));
            cropped_sheet(&mut world, root, place, mat, mix, crop);
            let p = render_tree_to_pixels(&mut world, root, 40, 40, Matrix3x2::identity());
            for (x, y) in (0..1600).map(|i| (i % 40, i / 40)) {
                assert_eq!(p.at(x, y), want, "{crop:?} {mix} ({x}, {y})");
            }
        }
    }
}

/// 斜めに回した切り抜きは、切り抜きの縁で 1 度だけ薄まり、中は欠けず外へ出ない。
#[test]
fn an_oblique_crop_is_antialiased_once_at_its_own_edge() {
    let (sin, cos) = 30f32.to_radians().sin_cos();
    let mat = Matrix3x2 {
        m11: 3.0 * cos,
        m12: 3.0 * sin,
        m21: -3.0 * sin,
        m22: 3.0 * cos,
        m31: 0.0,
        m32: 0.0,
    };
    for crop in [
        [2.0, 1.0, 7.0, 6.0],
        [1.5, 1.25, 6.5, 6.75],
        [0.0, 0.0, 8.0, 8.0],
    ] {
        let mut world = World::new();
        let root = plate(&mut world, ComposeMode::U8, None);
        let over = D2D1_COMPOSITE_MODE_SOURCE_OVER;
        cropped_sheet(&mut world, root, (14.0, 3.0), mat, over, crop);
        let p = render_tree_to_pixels(&mut world, root, 40, 40, Matrix3x2::identity());
        let [l, t, r, b] = crop.map(|v| v * 3.0);
        let mut edges = 0;
        for (x, y) in (0..1600).map(|i| (i % 40, i / 40)) {
            // 画素の真ん中を絵の向きへ戻した点から、切り抜きの縁までの深さ（面の画素・外なら負）。
            let (dx, dy) = (x as f32 + 0.5 - 14.0, y as f32 + 0.5 - 3.0);
            let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
            let depth = (u - l).min(r - u).min(v - t).min(b - v);
            let alpha = p.at(x, y)[3];
            if depth > 0.75 {
                assert_eq!(alpha, 255, "{crop:?} ({x}, {y}) 深さ {depth}");
            } else if depth < -0.75 {
                assert_eq!(alpha, 0, "{crop:?} ({x}, {y}) 深さ {depth}");
            } else if (u - l > 2.0) as u8
                + (r - u > 2.0) as u8
                + (v - t > 2.0) as u8
                + (b - v > 2.0) as u8
                == 3
            {
                // 1 本の辺だけに掛かる画素の濃さは、覆いの割合（深さ＋0.5）に近い。
                let want = (depth + 0.5).clamp(0.0, 1.0) * 255.0;
                assert!(
                    (f32::from(alpha) - want).abs() < 32.0,
                    "{crop:?} ({x}, {y}): {alpha} want {want}"
                );
                edges += 1;
            }
        }
        assert!(edges > 20, "{crop:?}: 縁の画素が {edges}");
    }
}
