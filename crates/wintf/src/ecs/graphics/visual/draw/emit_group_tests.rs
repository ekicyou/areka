//! まとめの節（`VisualGroup`）の答えの画素（WARP）。比べる点は塗りの境界から 2 画素以上離す。
//!
//! 木を組んで画面の外の口（`render_tree_offscreen`）で描く本番の道で確かめる。期待値は α 掛け済みの
//! 重ね方の式（S＝まとめの 1 枚・D＝親の画素）から手で求めた値（BGRA）。

use super::super::*;
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_BLEND_MODE_MULTIPLY, D2D1_COMPOSITE_MODE, D2D1_COMPOSITE_MODE_DESTINATION_IN,
    D2D1_COMPOSITE_MODE_DESTINATION_OVER, D2D1_COMPOSITE_MODE_SOURCE_ATOP,
    D2D1_COMPOSITE_MODE_SOURCE_COPY, D2D1_COMPOSITE_MODE_SOURCE_OVER,
};
use crate::ecs::graphics::clip::ClipShape;
use crate::numerics::Transform2D;
use bevy_ecs::hierarchy::ChildOf;
use windows_numerics::{Matrix3x2, Vector2};

/// `D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY`（このクレートの束縛に無い）。
pub(super) const BOUNDED_SOURCE_COPY: D2D1_COMPOSITE_MODE = 11;

fn group(mix: D2D1_COMPOSITE_MODE) -> VisualGroup {
    VisualGroup::new(MixMode::Composite(mix))
}

/// 16×16 の根。
fn root16(world: &mut World) -> Entity {
    world
        .spawn((Visual::default(), at(0.0, 0.0, 16.0, 16.0)))
        .id()
}

/// 親 `parent` の下に、`(l, t)-(r, b)` を色 `bgra` で塗った節を置く。
fn paint(world: &mut World, parent: Entity, (l, t, r, b): (f32, f32, f32, f32), bgra: [u8; 4]) {
    world.spawn((
        Visual::default(),
        at(l, t, r - l, b - t),
        solid(rect(0.0, 0.0, r - l, b - t), bgra),
        ChildOf(parent),
    ));
}

fn render16(world: &mut World, root: Entity) -> Pixels {
    render_tree_to_pixels(world, root, 16, 16, Matrix3x2::identity())
}

#[test]
fn destination_in_inside_a_group_does_not_reach_the_parent_pixels() {
    let mut world = World::new();
    let root = root16(&mut world);
    paint(&mut world, root, (0.0, 0.0, 16.0, 16.0), RED);
    let g = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, 16.0, 16.0),
            group(D2D1_COMPOSITE_MODE_SOURCE_OVER),
            ChildOf(root),
        ))
        .id();
    paint(&mut world, g, (0.0, 0.0, 8.0, 8.0), BLUE);
    world.spawn((
        Visual::default(),
        at(4.0, 4.0, 8.0, 8.0),
        VisualDrawContent {
            mix_mode: MixMode::Composite(D2D1_COMPOSITE_MODE_DESTINATION_IN),
            ..solid(rect(0.0, 0.0, 8.0, 8.0), RED)
        },
        ChildOf(g),
    ));

    // 拡大 2 は作業用の絵の道（拡大 1 は不透明度 1 の層の道）。
    for k in [1u32, 2] {
        let s = k as f32;
        let p = render_tree_to_pixels(&mut world, root, 16 * k, 16 * k, Matrix3x2::scale(s, s));
        pixel_near(&p, BLUE, 6 * k, 6 * k);
        // まとめの中では青の (0,0)-(4,4) が削られ、親の赤が見える。
        pixel_near(&p, RED, 2 * k, 2 * k);
        pixel_near(&p, RED, 10 * k, 10 * k);
        pixel_near(&p, RED, 14 * k, 14 * k);
    }
}

#[test]
fn closing_mix_composes_the_group_as_one_image_onto_the_parent() {
    // 親: 左半分 (0,0)-(8,16) が赤。まとめ: 青の (4,4)-(12,8) と (4,10)-(12,12)。
    // 点: 親だけ (2,2)・両方 (6,6)・まとめだけ (10,6)・まとめの外接矩形の中の透明と親 (6,9)・どちらも無い (14,14)。
    let points = [(2, 2), (6, 6), (10, 6), (6, 9), (14, 14)];
    let cases = [
        (
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
            [RED, BLUE, BLUE, RED, CLEAR],
        ),
        (
            D2D1_COMPOSITE_MODE_SOURCE_ATOP,
            [RED, BLUE, CLEAR, RED, CLEAR],
        ),
        (
            D2D1_COMPOSITE_MODE_DESTINATION_OVER,
            [RED, RED, BLUE, RED, CLEAR],
        ),
        (
            D2D1_COMPOSITE_MODE_DESTINATION_IN,
            [CLEAR, RED, CLEAR, CLEAR, CLEAR],
        ),
        (
            D2D1_COMPOSITE_MODE_SOURCE_COPY,
            [CLEAR, BLUE, BLUE, CLEAR, CLEAR],
        ),
    ];
    for (mix, expected) in cases {
        let mut world = World::new();
        let root = root16(&mut world);
        paint(&mut world, root, (0.0, 0.0, 8.0, 16.0), RED);
        let g = world
            .spawn((
                Visual::default(),
                at(0.0, 0.0, 16.0, 16.0),
                group(mix),
                ChildOf(root),
            ))
            .id();
        paint(&mut world, g, (4.0, 4.0, 12.0, 8.0), BLUE);
        paint(&mut world, g, (4.0, 10.0, 12.0, 12.0), BLUE);

        let p = render16(&mut world, root);

        for ((x, y), e) in points.into_iter().zip(expected) {
            let got = p.at(x, y);
            let near = got
                .iter()
                .zip(e)
                .all(|(&a, e)| (a as i16 - e as i16).abs() <= 1);
            assert!(near, "{mix:?} ({x}, {y}): got {got:?}, expected {e:?}");
        }
    }
}

#[test]
fn opacity_layer_wraps_the_group_so_the_closing_mix_sees_only_the_layer() {
    let mut world = World::new();
    let root = root16(&mut world);
    paint(&mut world, root, (0.0, 0.0, 16.0, 16.0), RED);
    let mut faded = Visual::default();
    faded.set_opacity(0.5);
    let g = world
        .spawn((
            faded,
            at(0.0, 0.0, 16.0, 16.0),
            group(D2D1_COMPOSITE_MODE_DESTINATION_IN),
            ChildOf(root),
        ))
        .id();
    paint(&mut world, g, (4.0, 4.0, 12.0, 12.0), BLUE);

    let p = render16(&mut world, root);

    // まとめは透明から始まる不透明度の層へ `DESTINATION_IN` で重なる（層は透明のまま）ので、親は変わらない。
    // 順が逆（まとめ → 不透明度）なら (6,6) は半分の赤、(2,2) は透明になる。
    pixel_near(&p, RED, 6, 6);
    pixel_near(&p, RED, 2, 2);
}

#[test]
fn clip_of_the_group_node_cuts_the_inside_not_the_closing_mix() {
    let mut world = World::new();
    let root = root16(&mut world);
    paint(&mut world, root, (0.0, 0.0, 16.0, 16.0), RED);
    let g = world
        .spawn((
            Visual {
                clip: Some(ClipShape::Rectangle),
                ..Default::default()
            },
            at(4.0, 4.0, 8.0, 8.0),
            group(D2D1_COMPOSITE_MODE_DESTINATION_IN),
            ChildOf(root),
        ))
        .id();
    paint(&mut world, g, (-4.0, -4.0, 12.0, 12.0), BLUE);

    let p = render16(&mut world, root);

    pixel_near(&p, RED, 6, 6);
    // 切り抜きはまとめの内側。1 枚は (4,4)-(12,12) だけが不透明で、その外の親は削られる。
    pixel_near(&p, CLEAR, 2, 2);
    pixel_near(&p, CLEAR, 14, 14);
}

#[test]
fn inside_is_drawn_at_local_resolution_and_then_scaled() {
    let mut world = World::new();
    let root = root16(&mut world);
    let g = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, 4.0, 4.0),
            VisualTransform(Transform2D {
                scale: Vector2 { x: 4.0, y: 4.0 },
                ..Transform2D::identity()
            }),
            group(D2D1_COMPOSITE_MODE_SOURCE_OVER),
            ChildOf(root),
        ))
        .id();
    // 局所の x＝1.5 の縁: 原寸では列 0 が赤・列 1 が被覆 0.5。
    paint(&mut world, g, (0.0, 0.0, 1.5, 4.0), RED);

    let p = render16(&mut world, root);

    // 4 倍の `LINEAR`: 物理 x の中心 (x+0.5)/4 を列 0（中心 0.5・α 1）と列 1（中心 1.5・α 0.5）で補間する。
    // x＝2 → 0.625: 0.875×1＋0.125×0.5＝0.9375。x＝5 → 1.375: 0.125×1＋0.875×0.5＝0.5625。
    // 拡大してから描けば縁は物理 x＝6 で、どちらも α 255 になる。
    pixel_near(&p, [0, 0, 239, 239], 2, 8);
    pixel_near(&p, [0, 0, 143, 143], 5, 8);
}

/// 中の重なりへ個別に掛けず、1 枚に描いた後で掛ける。
#[test]
fn group_opacity_scales_the_sheet_before_the_closing_mix() {
    // 親: 左半分 (0,0)-(8,16) が赤。まとめ: 青い 2 枚が (6,4)-(10,12) で重なる (4,4)-(12,12)。
    // 点: 両方 (6,6)・まとめだけ (10,6)・親だけ (2,2)。
    let points = [(6, 6), (10, 6), (2, 2)];
    let over = MixMode::default();
    let cut = MixMode::Composite(D2D1_COMPOSITE_MODE_DESTINATION_IN);
    let multiply = MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY);
    let half_blue = [128, 0, 0, 128];
    let cases = [
        (over, 1.0, [BLUE, BLUE, RED]),
        (over, 0.5, [[128, 0, 127, 255], half_blue, RED]),
        (over, 0.0, [RED, CLEAR, RED]),
        (cut, 1.0, [RED, CLEAR, CLEAR]),
        (cut, 0.5, [[0, 0, 128, 128], CLEAR, CLEAR]),
        (cut, 0.0, [CLEAR, CLEAR, CLEAR]),
        (multiply, 1.0, [[0, 0, 0, 255], CLEAR, RED]),
        (multiply, 0.5, [[0, 0, 127, 255], CLEAR, RED]),
        (multiply, 0.0, [RED, CLEAR, RED]),
    ];
    for (mix, opacity, expected) in cases {
        let mut world = World::new();
        let root = root16(&mut world);
        paint(&mut world, root, (0.0, 0.0, 8.0, 16.0), RED);
        let g = world
            .spawn((
                Visual::default(),
                at(0.0, 0.0, 16.0, 16.0),
                VisualGroup {
                    opacity,
                    ..VisualGroup::new(mix)
                },
                ChildOf(root),
            ))
            .id();
        paint(&mut world, g, (4.0, 4.0, 10.0, 12.0), BLUE);
        paint(&mut world, g, (6.0, 4.0, 12.0, 12.0), BLUE);

        // `SOURCE_OVER` は拡大 1 が層の道・拡大 2 が作業用の絵の道。
        for k in [1u32, 2] {
            let s = k as f32;
            let p = render_tree_to_pixels(&mut world, root, 16 * k, 16 * k, Matrix3x2::scale(s, s));
            for ((x, y), e) in points.into_iter().zip(expected) {
                let got = p.at(x * k, y * k);
                let near = got.iter().zip(e).all(|(&a, e)| a.abs_diff(e) <= 1);
                assert!(
                    near,
                    "{mix:?} {opacity} x{k} ({x}, {y}): got {got:?}, expected {e:?}"
                );
            }
        }
    }
}

#[test]
fn transparent_child_still_gives_its_range_to_the_erasing_parent_group() {
    let mut world = World::new();
    let root = root16(&mut world);
    paint(&mut world, root, (0.0, 0.0, 16.0, 16.0), RED);
    let eraser = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, 16.0, 16.0),
            group(D2D1_COMPOSITE_MODE_DESTINATION_IN),
            ChildOf(root),
        ))
        .id();
    let hidden = world
        .spawn((
            Visual::default(),
            at(4.0, 4.0, 8.0, 8.0),
            VisualGroup {
                opacity: 0.0,
                ..group(D2D1_COMPOSITE_MODE_SOURCE_OVER)
            },
            ChildOf(eraser),
        ))
        .id();
    paint(&mut world, hidden, (0.0, 0.0, 8.0, 8.0), BLUE);

    for k in [1u32, 2] {
        let s = k as f32;
        let p = render_tree_to_pixels(&mut world, root, 16 * k, 16 * k, Matrix3x2::scale(s, s));
        pixel_near(&p, CLEAR, 8 * k, 8 * k);
        pixel_near(&p, CLEAR, 2 * k, 2 * k);
    }
}

/// 絵の範囲だけを置き換える使い方: 範囲の切り抜きの中で `BOUNDED_SOURCE_COPY` のまとめを重ねる。
#[test]
fn group_opacity_replaces_only_the_clipped_range() {
    for (opacity, inside) in [(1.0, BLUE), (0.5, [128, 0, 0, 128]), (0.0, CLEAR)] {
        let mut world = World::new();
        let root = root16(&mut world);
        paint(&mut world, root, (0.0, 0.0, 16.0, 16.0), RED);
        let range = world
            .spawn((
                Visual {
                    clip: Some(ClipShape::Rectangle),
                    ..Default::default()
                },
                at(4.0, 4.0, 8.0, 8.0),
                VisualTransform(Transform2D::identity()),
                ChildOf(root),
            ))
            .id();
        let g = world
            .spawn((
                Visual::default(),
                at(0.0, 0.0, 8.0, 8.0),
                VisualGroup {
                    opacity,
                    ..group(BOUNDED_SOURCE_COPY)
                },
                ChildOf(range),
            ))
            .id();
        paint(&mut world, g, (0.0, 0.0, 8.0, 8.0), BLUE);

        for k in [1u32, 2] {
            let s = k as f32;
            let p = render_tree_to_pixels(&mut world, root, 16 * k, 16 * k, Matrix3x2::scale(s, s));
            pixel_near(&p, inside, 8 * k, 8 * k);
            pixel_near(&p, RED, 2 * k, 2 * k);
        }
    }
}
