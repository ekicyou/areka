//! まとめの 1 枚の中の `DISSOLVE` の点が、倍率・ほかの絵の出入り・入れ子の動きで変わらないこと（WARP）。
//!
//! 木を組んで画面の外の口で描く。サーフェスは根の下のまとめ 1 つで、原寸の範囲は 160×120。

use super::super::*;
use super::emit_dissolve_tests::{DISSOLVE, HALF, assert_about_half};
use super::emit_test_support::*;
use crate::bindings::D2D1_BLEND_MODE_MULTIPLY;
use crate::ecs::graphics::visual::placement::invert;
use crate::numerics::{Aabb, Transform2D};
use bevy_ecs::hierarchy::ChildOf;
use windows_numerics::{Matrix3x2, Vector2};

const W: f32 = 160.0;
const H: f32 = 120.0;
/// 描き先を読む重ね方。まとめの中に在ると、等倍でも 1 枚を通す。
const ATOP: MixMode = MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY);
/// `DISSOLVE` で重ねる一様な絵の大きさ。
const SIZE: (f32, f32) = (36.0, 28.0);

fn scale(x: f32, y: f32) -> Transform2D {
    Transform2D {
        scale: Vector2 { x, y },
        ..Transform2D::identity()
    }
}

/// `parent` の下の `(x, y)` に、`transform` で変形したまとめ。
fn group(
    world: &mut World,
    parent: Entity,
    (x, y): (f32, f32),
    transform: Transform2D,
    mix: MixMode,
) -> Entity {
    world
        .spawn((
            Visual::default(),
            at(x, y, 0.0, 0.0),
            VisualTransform(transform),
            VisualGroup::new(mix),
            ChildOf(parent),
        ))
        .id()
}

/// `parent` の下の `(x, y)` に、`transform` で変形した `w`×`h` の一様な絵を `mix` で重ねる。
fn picture(
    world: &mut World,
    parent: Entity,
    (x, y): (f32, f32),
    transform: Transform2D,
    (w, h): (f32, f32),
    (bgra, mix): ([u8; 4], MixMode),
) {
    world.spawn((
        Visual::default(),
        at(x, y, w, h),
        VisualTransform(transform),
        VisualDrawContent {
            mix_mode: mix,
            ..solid(rect(0.0, 0.0, w, h), bgra)
        },
        ChildOf(parent),
    ));
}

/// `DISSOLVE` の絵。
fn dissolve(world: &mut World, parent: Entity, pos: (f32, f32), transform: Transform2D) {
    picture(world, parent, pos, transform, SIZE, (HALF, DISSOLVE));
}

/// `DISSOLVE` でない小さい絵。
fn small(world: &mut World, parent: Entity, pos: (f32, f32), mix: MixMode) {
    let id = Transform2D::identity();
    picture(world, parent, pos, id, (4.0, 4.0), (RED, mix));
}

/// サーフェスのまとめの中身を `fill` で置き、根の拡大 `k` で描く。
fn render(k: f32, fill: impl FnOnce(&mut World, Entity)) -> Pixels {
    let mut world = World::new();
    let root = world.spawn((Visual::default(), at(0.0, 0.0, W, H))).id();
    let id = Transform2D::identity();
    let surface = group(&mut world, root, (0.0, 0.0), id, MixMode::default());
    fill(&mut world, surface);
    let (w, h) = ((W * k) as u32, (H * k) as u32);
    render_tree_to_pixels(&mut world, root, w, h, Matrix3x2::scale(k, k))
}

/// `DISSOLVE` の絵を `a` と `b` に置いたときの両方が覆う範囲を、縁から `inset` だけ狭めた矩形。
fn overlap(a: (f32, f32), b: (f32, f32), inset: f32) -> Aabb {
    Aabb::new(
        a.0.max(b.0) + inset,
        a.1.max(b.1) + inset,
        a.0.min(b.0) + SIZE.0 - inset,
        a.1.min(b.1) + SIZE.1 - inset,
    )
}

/// `to_px` で的へ写した矩形 `area` の内側の画素が、1 チャネル `tolerance` 以内で同じか。
/// 外れたら、点が載った・消えた画素（α の差が大きい）と丸めの差を分けて数を出す。
fn assert_same_dots(
    what: &str,
    [before, after]: [&Pixels; 2],
    (area, to_px): (Aabb, Matrix3x2),
    tolerance: u8,
) {
    let back = invert(to_px).unwrap();
    let height = before.bytes.len() as u32 / 4 / before.width;
    let (mut total, mut alpha, mut moved, mut rounded, mut worst) = (0, 0, 0, 0, 0);
    for y in 0..height {
        for x in 0..before.width {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let lx = cx * back.m11 + cy * back.m21 + back.m31;
            let ly = cx * back.m12 + cy * back.m22 + back.m32;
            if lx < area.left() || lx >= area.right() || ly < area.top() || ly >= area.bottom() {
                continue;
            }
            let (a, b) = (before.at(x, y), after.at(x, y));
            let diff = a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap();
            total += 1;
            alpha += a[3] as usize;
            worst = worst.max(diff);
            if diff > tolerance {
                if a[3].abs_diff(b[3]) > 16 {
                    moved += 1;
                } else {
                    rounded += 1;
                }
            }
        }
    }
    assert!(total >= 300, "{what}: 比べた画素が {total} しかない");
    // 補間で広げた点でも、α の平均は載った割合に等しい。
    assert_about_half(alpha / 255, total);
    assert_eq!(
        (moved, rounded),
        (0, 0),
        "{what}: {total} 画素中の（点が違う, 丸めが違う）画素。差の最大 {worst}"
    );
}

#[test]
fn dots_do_not_depend_on_the_root_scale() {
    // 絵の左上がそのまま 1 枚の左上になる。
    for (what, pos, zoom) in [
        ("等倍", (11.0, 7.0), 1.0),
        ("2 倍", (9.0, 5.0), 2.0),
        ("左上が外形の左上", (0.0, 0.0), 1.0),
    ] {
        let draw = |k| render(k, |w, s| dissolve(w, s, pos, scale(zoom, zoom)));
        let original = draw(1.0);
        let to_surface = Matrix3x2::scale(zoom, zoom) * Matrix3x2::translation(pos.0, pos.1);
        for k in [1.25, 1.5, 2.0] {
            let zoomed = draw(k);
            let grow = Matrix3x2::scale(k, k);
            let layer = Layer {
                pixels: &original,
                transform: grow,
                opacity: 1.0,
                clip: None,
            };
            let expected = composite_layers((W * k) as u32, (H * k) as u32, &[layer]);
            let area = overlap((0.0, 0.0), (0.0, 0.0), 2.0);
            let what = format!("{what}・拡大 {k}");
            assert_same_dots(&what, [&expected, &zoomed], (area, to_surface * grow), 1);
        }
    }
}

#[test]
fn dots_stay_when_another_picture_changes_the_corner_of_the_sheet() {
    const POS: (f32, f32) = (31.0, 24.0);
    for zoom in [1.0, 2.0] {
        for (k, reads, tolerance) in [(1.0, true, 0), (1.25, false, 1)] {
            let draw = |other: Option<(f32, f32)>| {
                render(k, |w, s| {
                    if let Some(pos) = other {
                        small(w, s, pos, MixMode::default());
                    }
                    dissolve(w, s, POS, scale(zoom, zoom));
                    if reads {
                        small(w, s, (120.0, 100.0), ATOP);
                    }
                })
            };
            let to_px = Matrix3x2::scale(zoom, zoom)
                * Matrix3x2::translation(POS.0, POS.1)
                * Matrix3x2::scale(k, k);
            let area = overlap((0.0, 0.0), (0.0, 0.0), 2.0);
            let before = draw(None);
            for other in [
                (0.0, 0.0),
                (3.0, 2.0),
                (14.0, 9.0),
                (40.0, 5.0),
                (6.0, 90.0),
            ] {
                let after = draw(Some(other));
                let what = format!("絵 {zoom} 倍・拡大 {k}・別の絵 {other:?}");
                assert_same_dots(&what, [&before, &after], (area, to_px), tolerance);
            }
        }
    }
}

#[test]
fn dots_inside_a_plain_nested_group_stay_when_it_moves() {
    const LOCAL: (f32, f32) = (5.0, 4.0);
    let id = Transform2D::identity;
    let on_surface = |(x, y): (f32, f32)| (x + LOCAL.0, y + LOCAL.1);
    for (what, mix, reads) in [
        ("層", MixMode::default(), false),
        ("MULTIPLY", MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY), false),
        ("描き先を読む絵", MixMode::default(), true),
    ] {
        let draw = |pos| {
            render(1.0, |w, s| {
                let nested = group(w, s, pos, id(), mix);
                dissolve(w, nested, LOCAL, id());
                if reads {
                    small(w, nested, (50.0, 40.0), ATOP);
                }
            })
        };
        let base = (4.0, 3.0);
        let before = draw(base);
        for pos in [base, (13.0, 9.0), (15.0, 11.0), (2.0, 3.0), (-10.0, -6.0)] {
            let after = draw(pos);
            let place = (
                overlap(on_surface(base), on_surface(pos), 0.0),
                Matrix3x2::identity(),
            );
            let what = format!("{what}・{base:?}→{pos:?}");
            assert_same_dots(&what, [&before, &after], place, 0);
            if mix == MixMode::default() && !reads {
                let bare = render(1.0, |w, s| dissolve(w, s, on_surface(pos), id()));
                assert!(bare.bytes == after.bytes, "{what}: 入れ子なしの絵と違う");
            }
        }
    }
}

#[test]
fn dots_inside_a_scaled_nested_group_stay_while_it_rests() {
    let rotated = Transform2D {
        rotation: 30f32.to_radians(),
        ..Transform2D::identity()
    };
    for (what, transform, pos, tolerance) in [
        // 外形の左上は、入れ子の局所で (−0.5, −0.5)。
        ("2 倍", scale(2.0, 2.0), (1.0, 1.0), 0),
        ("2 倍", scale(2.0, 2.0), (6.0, 4.0), 0),
        ("反転", scale(-1.0, 1.0), (70.0, 1.0), 0),
        ("回転", rotated, (50.0, 10.0), 1),
    ] {
        let draw = |inner, corner: Option<(f32, f32)>| {
            render(1.0, |w, s| {
                let nested = group(w, s, pos, transform, MixMode::default());
                if let Some(corner) = corner {
                    small(w, nested, corner, MixMode::default());
                }
                dissolve(w, nested, inner, Transform2D::identity());
            })
        };
        let to_px = transform.pivot_srt() * Matrix3x2::translation(pos.0, pos.1);
        let base = (6.0, 5.0);
        let before = draw(base, None);
        for inner in [base, (7.0, 5.0), (9.0, 8.0)] {
            // (−3, −2) は、2 倍の入れ子では一部がサーフェスの外に出る。
            for corner in [None, Some((0.0, 0.0)), Some((-3.0, -2.0)), Some((2.0, 1.0))] {
                let after = draw(inner, corner);
                let what = format!("{what} {pos:?}・絵 {inner:?}・別の絵 {corner:?}");
                let area = overlap(base, inner, 2.0);
                assert_same_dots(&what, [&before, &after], (area, to_px), tolerance);
            }
        }
    }
}
