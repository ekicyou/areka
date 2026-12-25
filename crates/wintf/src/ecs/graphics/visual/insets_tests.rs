//! 余白のある描画面の大きさ・窓枠・根の変換の計算（装置なし）と、余白の中へ描いた画素（WARP）。

use super::draw::emit_test_support::*;
use super::*;
use crate::bindings::{D2D1_BLEND_MODE_DISSOLVE, D2D1_INTERPOLATION_MODE_LINEAR};
use crate::ecs::graphics::composite::{SurfaceComposite, compose_planned};
use crate::ecs::graphics::damage::FullReason;
use crate::ecs::graphics::systems::{
    calculate_surface_size_from_global_arrangement, replay_transform,
};
use crate::ecs::layout::{Arrangement, GlobalArrangement, LayoutScale};
use crate::ecs::types::InsetsPx;
use crate::ecs::{Offset, Size};
use crate::numerics::{Aabb, Transform2D};
use windows_numerics::Matrix3x2;

const GREEN: [u8; 4] = [0, 255, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// 4 辺とも違う幅。
const EDGES: SurfaceInsets = SurfaceInsets(InsetsPx {
    left: 7,
    top: 5,
    right: 11,
    bottom: 3,
});
const SCALES: [(f32, f32); 7] = [
    (1.0, 1.0),
    (1.25, 1.25),
    (1.5, 1.5),
    (2.0, 2.0),
    (-1.25, 1.25),
    (1.25, -1.25),
    (-1.5, -1.5),
];

fn size(width: f32, height: f32) -> Size {
    Size { width, height }
}

/// (100.25, 40.5) に置いた大きさ `size`・倍率 `(x, y)` の持ち主の配置。
fn global(size: Size, (x, y): (f32, f32)) -> GlobalArrangement {
    GlobalArrangement::default()
        * Arrangement {
            offset: Offset { x: 100.25, y: 40.5 },
            scale: LayoutScale { x, y },
            size,
        }
}

fn bits(m: Matrix3x2) -> [u32; 6] {
    [m.m11, m.m12, m.m21, m.m22, m.m31, m.m32].map(f32::to_bits)
}

#[test]
fn surface_grows_by_whole_pixels_from_the_rounded_up_size() {
    for scale in SCALES {
        for extent in [size(32.0, 16.0), size(33.0, 17.0)] {
            let g = global(extent, scale);
            let (w, h) = calculate_surface_size_from_global_arrangement(&g).unwrap();
            assert_eq!(surface_size_px(&g, None), Some((w, h)), "{scale:?}");
            let zero = SurfaceInsets::default();
            assert_eq!(surface_size_px(&g, Some(&zero)), Some((w, h)), "{scale:?}");
            assert_eq!(
                surface_size_px(&g, Some(&EDGES)),
                Some((w + 18, h + 8)),
                "{scale:?}"
            );
        }
    }
}

#[test]
fn an_empty_owner_has_no_surface_even_with_insets() {
    let none = |g| assert_eq!(surface_size_px(&g, Some(&EDGES)), None);
    none(global(size(0.0, 16.0), (1.0, 1.0)));
    none(global(size(32.0, 16.0), (1.0, 0.0)));
}

#[test]
fn an_empty_owner_keeps_its_plain_view_even_with_insets() {
    for (extent, scale) in [(size(0.0, 0.0), (1.0, 1.0)), (size(32.0, 16.0), (1.0, 0.0))] {
        let view = visible_rect(extent, &global(extent, scale), Some(&EDGES));
        assert_eq!(view, Aabb::new(0.0, 0.0, extent.width, extent.height));
    }
}

#[test]
fn without_insets_the_view_and_the_root_transform_are_untouched() {
    for scale in SCALES.into_iter().chain([(0.0, 1.0)]) {
        let extent = size(33.3, 17.7);
        let g = global(extent, scale);
        let flip = |s: f32, extent: f32| if s < 0.0 { extent } else { 0.0 };
        let before = Matrix3x2 {
            m11: scale.0,
            m12: 0.0,
            m21: 0.0,
            m22: scale.1,
            m31: flip(scale.0, g.width()),
            m32: flip(scale.1, g.height()),
        };
        for insets in [None, Some(&SurfaceInsets::default())] {
            let view = visible_rect(extent, &g, insets);
            assert_eq!(view, Aabb::new(0.0, 0.0, 33.3, 17.7), "{scale:?}");
            let root = replay_transform(&g, None, insets);
            assert_eq!(bits(root), bits(before), "{scale:?}");
        }
    }
}

/// 窓枠は根の変換で、余白つきの描画面の全部へ写る（裏返した軸も）。
#[test]
fn the_view_covers_the_owner_and_the_insets_on_the_screen_side() {
    for scale in SCALES {
        let extent = size(32.0, 16.0);
        let g = global(extent, scale);
        let view = visible_rect(extent, &g, Some(&EDGES));
        let on_surface = view.transform(replay_transform(&g, None, Some(&EDGES)));
        let (w, h) = surface_size_px(&g, Some(&EDGES)).unwrap();
        for (got, want) in [
            (on_surface.left(), 0.0),
            (on_surface.top(), 0.0),
            (on_surface.right(), w as f32),
            (on_surface.bottom(), h as f32),
        ] {
            assert!((got - want).abs() < 1e-3, "{scale:?}: {on_surface:?}");
        }
    }
    let view = |scale| {
        visible_rect(
            size(32.0, 16.0),
            &global(size(32.0, 16.0), scale),
            Some(&EDGES),
        )
    };
    assert_eq!(view((2.0, 2.0)), Aabb::new(-3.5, -2.5, 37.5, 17.5));
    assert_eq!(
        view((-2.0, 2.0)),
        Aabb::new(-5.5, -2.5, 35.5, 17.5),
        "左右を裏返すと画面の右の幅が絵の左に来る"
    );
}

#[test]
fn a_zero_side_keeps_the_owner_edge() {
    let left_only = SurfaceInsets(InsetsPx {
        left: 5,
        ..Default::default()
    });
    let extent = size(33.3, 17.7);
    let view = |scale| visible_rect(extent, &global(extent, scale), Some(&left_only));
    assert_eq!(view((1.25, 1.25)), Aabb::new(-4.0, 0.0, 33.3, 17.7));
    assert_eq!(view((-1.25, 1.25)), Aabb::new(0.0, 0.0, 33.3 + 4.0, 17.7));
}

#[test]
fn a_list_in_physical_pixels_ignores_the_insets() {
    let segment = DrawTree {
        device_px: true,
        ..Default::default()
    };
    let g = global(size(32.0, 16.0), (1.25, 1.25));
    assert_eq!(
        replay_transform(&g, Some(&segment), Some(&EDGES)),
        Matrix3x2::identity()
    );
}

/// 本番の係と同じ計算（大きさ・窓枠・根の変換）で描いた絵。
fn paint(
    world: &mut World,
    root: Entity,
    scale: (f32, f32),
    insets: Option<&SurfaceInsets>,
) -> Pixels {
    let extent = world.get::<Arrangement>(root).unwrap().size;
    let g = global(extent, scale);
    let size = surface_size_px(&g, insets).expect("描画面ができる");
    let commands = tree_commands(world, root, Some(visible_rect(extent, &g, insets)));
    let dc = warp_dc();
    let mut slot = Some(SurfaceComposite::new(&dc, size).unwrap());
    compose_planned(
        &mut slot,
        &dc,
        Some(FullReason::First),
        replay_transform(&g, None, insets),
        None,
        &commands,
        size,
    )
    .unwrap();
    Pixels {
        width: size.0,
        bytes: slot.unwrap().read_all(warp_device()).unwrap(),
    }
}

fn owner(world: &mut World, extent: Size) -> Entity {
    let parts = (Visual::default(), at(0.0, 0.0, extent.width, extent.height));
    world.spawn(parts).id()
}

/// 外形 32×16 の 4 方向へまたぐ絵・余白の角だけに在る絵・余白の外の絵。4 の倍数なので、どの倍率でも縁が画素に揃う。
const RECTS: [([f32; 4], [u8; 4]); 6] = [
    ([-8.0, 4.0, 8.0, 12.0], RED),
    ([8.0, -8.0, 20.0, 4.0], BLUE),
    ([28.0, 0.0, 44.0, 12.0], GREEN),
    ([16.0, 12.0, 24.0, 24.0], WHITE),
    ([-4.0, -4.0, 0.0, 0.0], GREEN),
    ([60.0, 0.0, 64.0, 16.0], RED),
];

#[test]
fn pixels_beyond_the_outline_land_in_the_insets_on_all_sides() {
    let mut world = World::new();
    let root = owner(&mut world, size(32.0, 16.0));
    for ([l, t, r, b], color) in RECTS {
        world.spawn((
            Visual::default(),
            at(l, t, r - l, b - t),
            solid(rect(0.0, 0.0, r - l, b - t), color),
            ChildOf(root),
        ));
    }
    for (sx, sy) in SCALES {
        let (w, h) = ((32.0 * sx.abs()) as i32, (16.0 * sy.abs()) as i32);
        let color_at = |x: i32, y: i32| {
            let dip = |p: i32, s: f32, extent: i32| {
                let from = if s < 0.0 { extent } else { 0 };
                (p as f32 + 0.5 - from as f32) / s
            };
            let (x, y) = (dip(x, sx, w), dip(y, sy, h));
            let hit = |[l, t, r, b]: [f32; 4]| l < x && x < r && t < y && y < b;
            let top = RECTS.iter().rfind(|(rect, _)| hit(*rect));
            top.map_or(CLEAR, |(_, color)| *color)
        };
        for insets in [None, Some(&EDGES)] {
            let e = insets.map_or(InsetsPx::default(), |i| i.0);
            let got = paint(&mut world, root, (sx, sy), insets);
            assert_eq!(got.width as i32, e.left + w + e.right);
            let mut lit = [0; 4];
            for y in -e.top..h + e.bottom {
                for x in -e.left..w + e.right {
                    let px = got.at((x + e.left) as u32, (y + e.top) as u32);
                    assert_eq!(px, color_at(x, y), "({sx}, {sy}) {insets:?}: ({x}, {y})");
                    for (side, out) in [x < 0, y < 0, x >= w, y >= h].into_iter().enumerate() {
                        lit[side] += (out && px != CLEAR) as u32;
                    }
                }
            }
            let expected = insets.is_some();
            assert!(
                lit.iter().all(|&n| (n > 0) == expected),
                "({sx}, {sy}) {insets:?}: 左・上・右・下の外の画素 {lit:?}"
            );
        }
    }
}

/// 縁のにじむ絵・補間する絵・半透明の層・まとめを、端数の位置に置く。`turned` なら回した絵も足す。
fn rich(world: &mut World, extent: Size, turned: bool) -> Entity {
    let root = owner(world, extent);
    let mut put = |parent, x, y, content| {
        let parts = (Visual::default(), at(x, y, 9.0, 7.0), ChildOf(parent));
        world.spawn((parts, content)).id()
    };
    put(root, -4.3, 2.6, solid_ellipse(9.0, 7.0, RED));
    put(root, 11.2, -3.7, solid_ellipse(9.0, 7.0, BLUE));
    put(root, 28.4, 6.1, solid_ellipse(9.0, 7.0, GREEN));
    put(
        root,
        6.7,
        13.3,
        checker(RED, D2D1_INTERPOLATION_MODE_LINEAR, 8),
    );
    let faded = put(root, 3.3, 3.9, solid_ellipse(9.0, 7.0, GREEN));
    let sheet = world
        .spawn((
            Visual::default(),
            at(20.2, 2.4, 8.0, 8.0),
            VisualGroup {
                opacity: 0.6,
                sampling: Some(D2D1_INTERPOLATION_MODE_LINEAR),
                ..VisualGroup::new(MixMode::default())
            },
            ChildOf(root),
        ))
        .id();
    world.spawn((
        Visual::default(),
        at(0.0, 0.0, 8.0, 8.0),
        checker(RED, D2D1_INTERPOLATION_MODE_LINEAR, 8),
        ChildOf(sheet),
    ));
    world.get_mut::<Visual>(faded).unwrap().opacity = 0.5;
    if turned {
        let mut t = Transform2D::identity();
        t.rotation = 0.4;
        world.spawn((
            Visual::default(),
            at(14.1, 5.2, 8.0, 8.0),
            VisualTransform(t),
            checker(BLUE, D2D1_INTERPOLATION_MODE_LINEAR, 8),
            ChildOf(root),
        ));
    }
    root
}

/// 軸に沿う絵はビットで同じ。回した絵だけは、行列の平行移動の丸めで縁が 1 段まで違いうる。
#[test]
fn pixels_inside_the_outline_equal_the_picture_without_insets() {
    let extents = [size(32.0, 16.0), size(33.0, 17.0)];
    for (extent, turned) in extents.into_iter().flat_map(|e| [(e, false), (e, true)]) {
        let mut world = World::new();
        let root = rich(&mut world, extent, turned);
        for (sx, sy) in SCALES {
            let plain = paint(&mut world, root, (sx, sy), None);
            let wide = paint(&mut world, root, (sx, sy), Some(&EDGES));
            let (w, h) = (extent.width * sx.abs(), extent.height * sy.abs());
            let (mut lit, mut soft) = (0, 0);
            for y in 0..h as u32 {
                for x in 0..w as u32 {
                    let (px, got) = (plain.at(x, y), wide.at(x + 7, y + 5));
                    let step = px.iter().zip(got).map(|(a, b)| a.abs_diff(b)).max();
                    assert!(
                        step <= Some(turned as u8),
                        "{extent:?} ({sx}, {sy}): ({x}, {y}) {px:?} → {got:?}"
                    );
                    lit += (px[3] > 0) as u32;
                    soft += (1..255).contains(&px[3]) as u32;
                }
            }
            assert!(lit > 100 && soft > 50, "較正: {lit}・{soft}");
        }
    }
}

/// `DISSOLVE` の点は、余白が在っても外形の左上から数える。
#[test]
fn dissolve_dots_are_counted_from_the_outline() {
    let mut world = World::new();
    let root = owner(&mut world, size(64.0, 32.0));
    let half = solid(rect(0.0, 0.0, 88.0, 56.0), [200, 100, 50, 128]);
    world.spawn((
        Visual::default(),
        at(-12.0, -12.0, 88.0, 56.0),
        VisualDrawContent {
            mix_mode: MixMode::Blend(D2D1_BLEND_MODE_DISSOLVE),
            ..half
        },
        ChildOf(root),
    ));
    for scale in SCALES {
        let plain = paint(&mut world, root, scale, None);
        let wide = paint(&mut world, root, scale, Some(&EDGES));
        let height = |p: &Pixels| p.bytes.len() as u32 / 4 / p.width;
        let share = |on: u32, total: u32| (on as f32 / total as f32 - 0.5).abs() < 0.1;
        let (mut on, mut total) = (0, 0);
        for y in 0..height(&plain) {
            for x in 0..plain.width {
                assert_eq!(
                    wide.at(x + 7, y + 5),
                    plain.at(x, y),
                    "{scale:?} ({x}, {y})"
                );
                (on, total) = (on + (plain.at(x, y)[3] == 255) as u32, total + 1);
            }
        }
        assert!(share(on, total), "{scale:?}: 内側 {on}/{total}");
        let all = wide.bytes.chunks(4).filter(|px| px[3] == 255).count() as u32;
        let (on, total) = (all - on, wide.width * height(&wide) - total);
        assert!(share(on, total), "{scale:?}: 余白の中 {on}/{total}");
    }
}
