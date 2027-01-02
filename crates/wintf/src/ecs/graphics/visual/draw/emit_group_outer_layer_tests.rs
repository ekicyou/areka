//! 層で描く外のまとめの中身が内のまとめ 1 つだけのとき、外の層を積まずに描く道（WARP）。層を積まないこと・外の層を積む絵との画素の差（U8 は同じ・F16 は丸め 1 つ分まで）・描く範囲・条件の外の列は変わらないこと。

use super::super::*;
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_BLEND_MODE_MULTIPLY, D2D1_COMPOSITE_MODE_SOURCE_IN, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1DeviceContext,
};
use crate::ecs::graphics::ClipShape;
use crate::ecs::graphics::color::{ComposeMode, f16_to_f32, rows_to_bgra8};
use crate::numerics::{Aabb, Transform2D};
use bevy_ecs::hierarchy::ChildOf;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

const SIDE: f32 = 24.0;
/// 的の四辺に足す画素。根の外へにじむ画素も読む。
const PAD: f32 = 4.0;
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// 外のまとめの左上。整数なので、画面の倍率が 1 なら外のまとめは層で描かれる。
const OUTER_AT: (f32, f32) = (2.0, 1.0);

/// 内のまとめの中の絵。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Content {
    /// 内側に収まる楕円・帯・1 画素の線。
    Shapes,
    /// 根の全面を覆う不透明な矩形（広げると根の端で切られる）。
    Full,
    /// 内のまとめの 1 枚の四辺まで届く不透明な矩形（根の内側に余白が在る）。
    Inset,
    /// 小数の位置に置いた矩形。
    Fraction,
}

impl Content {
    /// 内のまとめの節の、根の中の左上と辺の長さ。
    fn frame(self) -> (f32, f32) {
        match self {
            Content::Inset => (3.0, SIDE - 6.0),
            _ => (0.0, SIDE),
        }
    }
}

struct Scene {
    world: World,
    root: Entity,
    outer: Entity,
}

/// `content` の内のまとめの、中心のまわりの拡大と回転（度）。
fn turn(content: Content, scale: f32, degrees: f32) -> Transform2D {
    let c = content.frame().1 / 2.0;
    Transform2D {
        anchor: Vector2 { x: c, y: c },
        scale: Vector2 { x: scale, y: scale },
        rotation: degrees.to_radians(),
        ..Transform2D::identity()
    }
}

/// 24×24 の根 → `OUTER_AT` に置いた原寸の外のまとめ → 内の節 → 絵。`inner` が在れば、内の節はその変形を持つまとめ。
/// 無ければ、動きの無い絵（外のまとめだけ）。
fn scene(content: Content, inner: Option<(Transform2D, VisualGroup)>) -> Scene {
    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, SIDE, SIDE)))
        .id();
    let (ox, oy) = OUTER_AT;
    let outer = world
        .spawn((
            Visual::default(),
            at(ox, oy, SIDE - ox, SIDE - oy),
            VisualGroup::new(MixMode::default()),
            ChildOf(root),
        ))
        .id();
    let (corner, side) = content.frame();
    let node = world
        .spawn((
            Visual::default(),
            at(corner - ox, corner - oy, side, side),
            WorldVisual::default(),
            ChildOf(outer),
        ))
        .id();
    if let Some((turn, group)) = inner {
        world
            .entity_mut(node)
            .insert((VisualTransform(turn), group));
    }
    if content == Content::Shapes {
        world.spawn((
            Visual::default(),
            at(5.0, 5.0, 14.0, 14.0),
            solid_ellipse(14.0, 14.0, RED),
            ChildOf(node),
        ));
    }
    let mut paint = |(l, t, w, h): (f32, f32, f32, f32), bgra| {
        world.spawn((
            Visual::default(),
            at(l, t, w, h),
            solid(rect(0.0, 0.0, w, h), bgra),
            ChildOf(node),
        ));
    };
    match content {
        Content::Shapes => {
            paint((7.0, 10.0, 10.0, 3.0), WHITE);
            for x in [8.0, 11.0, 13.0, 16.0] {
                paint((x, 6.0, 1.0, 12.0), BLUE);
            }
        }
        Content::Full | Content::Inset => {
            paint((0.0, 0.0, side, side), WHITE);
            for x in [5.0, 8.0, 10.0, 13.0] {
                paint((x, 4.0, 1.0, 9.0), BLUE);
            }
        }
        Content::Fraction => {
            paint((0.5, 2.5, 11.0, 8.5), RED);
            paint((6.5, 9.5, 12.0, 10.0), WHITE);
            paint((2.5, 14.5, 1.0, 6.5), BLUE);
        }
    }
    Scene { world, root, outer }
}

/// 楕円・帯・線を、中心のまわりに `scale` 倍した内のまとめ `inner` で包んだ場面（外のまとめは整数の位置）。
fn shapes(scale: f32, inner: VisualGroup) -> Scene {
    let turn = turn(Content::Shapes, scale, 0.0);
    scene(Content::Shapes, Some((turn, inner)))
}

fn plain() -> VisualGroup {
    VisualGroup::new(MixMode::default())
}

fn sampled(mode: D2D1_INTERPOLATION_MODE) -> VisualGroup {
    VisualGroup {
        sampling: Some(mode),
        ..plain()
    }
}

/// 根の全面の不透明な絵を、いちばん下に足す。
fn lay_backdrop(s: &mut Scene) {
    let below = s
        .world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, SIDE, SIDE),
            solid(rect(0.0, 0.0, SIDE, SIDE), [200, 90, 30, 255]),
            ChildOf(s.root),
        ))
        .id();
    s.world.entity_mut(s.root).insert_children(0, &[below]);
}

/// 先頭の外のまとめの中身を、何も切らない矩形の切り抜きで包む。中身がまとめ 1 つだけでなくなるので、
/// 外のまとめは層を省かずに描かれる。
fn keep_outer_layer(mut commands: Vec<DrawCommand>) -> Vec<DrawCommand> {
    let first = |c: &DrawCommand| matches!(c, DrawCommand::PushGroup(_));
    let at = commands.iter().position(first).expect("外のまとめ");
    let DrawCommand::PushGroup(outer) = &commands[at] else {
        unreachable!();
    };
    let clip = ClipRect {
        entity: outer.entity,
        version: 0,
        world_aabb: Aabb::new(-4096.0, -4096.0, 4096.0, 4096.0),
    };
    let end = super::emit::pair_end(&commands, at + 1);
    commands.insert(end, DrawCommand::PopClipRect);
    commands.insert(at + 1, DrawCommand::PushClipRect(clip));
    commands
}

/// 画面の倍率 `k` の根の変換。的の縁に `PAD` 画素を空ける。
fn root_of(k: f32) -> Matrix3x2 {
    Matrix3x2::scale(k, k) * Matrix3x2::translation(PAD, PAD)
}

fn side_of(k: f32) -> u32 {
    (SIDE * k).ceil() as u32 + 2 * PAD as u32
}

/// `commands` を倍率 `k` で描いた絵と、描き終えた控え（積んだ層と作業用の絵の数を読む）。
fn replay_with_work(commands: &[DrawCommand], k: f32) -> (Pixels, GroupWork) {
    let (root, side) = (root_of(k), side_of(k));
    let mut work = GroupWork::default();
    let pixels = draw_to_pixels(side, side, root, |dc| {
        let dc6 = dc.cast().ok();
        super::emit(dc, dc6.as_ref(), root, commands, &mut work);
    });
    (pixels, work)
}

fn replay(commands: &[DrawCommand], k: f32) -> Pixels {
    replay_with_work(commands, k).0
}

/// `commands` を `F16` の的へ等倍で描いた、半精度の値（1 画素に 4 つ）と、8 ビットへ直した絵。
fn replay_f16(commands: &[DrawCommand]) -> (Vec<f32>, Pixels) {
    let (root, side, mode) = (root_of(1.0), side_of(1.0), ComposeMode::F16);
    let draw = |dc: &ID2D1DeviceContext| {
        let dc6 = dc.cast().ok();
        super::emit(dc, dc6.as_ref(), root, commands, &mut GroupWork::new(mode));
    };
    draw_to_rows(side, side, root, draw, mode, |rows, pitch| {
        let values = rows
            .chunks(pitch as usize)
            .flat_map(|row| row[..side as usize * 8].as_chunks::<2>().0)
            .map(|bits| f16_to_f32(u16::from_le_bytes(*bits)))
            .collect();
        let bytes = rows_to_bgra8(rows, pitch, (side, side), mode);
        (values, Pixels { width: side, bytes })
    })
}

fn largest_difference(a: &Pixels, b: &Pixels) -> u8 {
    assert_eq!(a.bytes.len(), b.bytes.len());
    let pairs = a.bytes.iter().zip(&b.bytes);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

#[test]
fn inner_mix_works_on_the_empty_outer_sheet_not_on_the_pixels_below() {
    // 透明な外の 1 枚に SOURCE_IN で重ねると何も残らない。下の画素に直に重ねると下が消える。
    let inner = VisualGroup::new(MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_IN));
    let mut s = shapes(1.25, inner);
    lay_backdrop(&mut s);
    let commands = tree_commands(&mut s.world, s.root, None);
    for k in [1.0, 1.5] {
        let p = replay(&commands, k);
        let clear = replay(&commands[..1], k);
        assert_eq!(p.bytes, clear.bytes, "{k}");
    }
}

#[test]
fn outer_layer_is_skipped_only_at_opacity_one_around_a_single_inner_group() {
    let linear = sampled(D2D1_INTERPOLATION_MODE_LINEAR);
    let layers = |s: &mut Scene| {
        let commands = tree_commands(&mut s.world, s.root, None);
        replay_with_work(&commands, 1.0).1.layers()
    };
    assert_eq!(layers(&mut shapes(1.25, linear)), 0);

    let mut faded = shapes(1.25, linear);
    faded.world.entity_mut(faded.outer).insert(VisualGroup {
        opacity: 0.5,
        ..plain()
    });
    assert_eq!(layers(&mut faded), 1);

    let mut two = shapes(1.25, linear);
    two.world.spawn((
        Visual::default(),
        at(0.0, 0.0, 6.0, 6.0),
        VisualTransform(turn(Content::Shapes, 1.25, 0.0)),
        linear,
        solid(rect(0.0, 0.0, 6.0, 6.0), BLUE),
        ChildOf(two.outer),
    ));
    assert_eq!(layers(&mut two), 1);
}

#[test]
fn sampling_of_the_outer_group_does_not_keep_its_layer() {
    // 層で描くときは、外のまとめの補間の指定を使わない。
    let linear = sampled(D2D1_INTERPOLATION_MODE_LINEAR);
    let mut s = shapes(1.25, linear);
    s.world.entity_mut(s.outer).insert(linear);
    lay_backdrop(&mut s);
    let commands = tree_commands(&mut s.world, s.root, None);
    let (p, work) = replay_with_work(&commands, 1.0);
    let (kept, kept_work) = replay_with_work(&keep_outer_layer(commands), 1.0);
    assert_eq!((work.layers(), kept_work.layers()), (0, 1));
    assert!(p.bytes == kept.bytes);
}

#[test]
fn in_f16_the_pixels_without_the_outer_layer_are_within_one_rounding_step_of_those_with_it() {
    // 下に画素が無ければ同じ値。在れば、半精度の丸め 1 つ分（0.5 以上の値の刻みの 2^-11）まで。
    let step = 2f32.powi(-11);
    let half = Vector2 { x: 0.5, y: 0.5 };
    let turns = [
        Transform2D {
            offset: half,
            ..Transform2D::identity()
        },
        turn(Content::Shapes, 1.03, 0.0),
        turn(Content::Shapes, 1.1, 17.0),
    ];
    for (turn, inner, backdrop) in turns
        .iter()
        .flat_map(|t| [plain(), sampled(D2D1_INTERPOLATION_MODE_LINEAR)].map(|i| (*t, i)))
        .flat_map(|(t, i)| [(t, i, false), (t, i, true)])
    {
        let mut s = scene(Content::Shapes, Some((turn, inner)));
        if backdrop {
            lay_backdrop(&mut s);
        }
        let commands = tree_commands(&mut s.world, s.root, None);
        let (skipped, skipped8) = replay_f16(&commands);
        let (kept, kept8) = replay_f16(&keep_outer_layer(commands));
        let apart = |(a, b): (&f32, &f32)| (a - b).abs();
        let far = skipped.iter().zip(&kept).map(apart).fold(0.0, f32::max);
        let far8 = largest_difference(&skipped8, &kept8);
        let (most, most8) = if backdrop { (step, 1) } else { (0.0, 0) };
        assert!(
            far <= most && far8 <= most8,
            "{turn:?} {inner:?} 下の絵 {backdrop}: 差 {far:e}・8 ビットで {far8}"
        );
    }
}

#[test]
fn without_the_outer_layer_the_pixels_are_the_same_as_with_it() {
    // 画面の倍率が 1 で外のまとめが整数の位置なら、外のまとめは層で描かれる。不透明度 1 の層は範囲で切るだけ。
    let half = Vector2 { x: 0.5, y: 0.5 };
    let inners = [
        plain(),
        sampled(D2D1_INTERPOLATION_MODE_LINEAR),
        sampled(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC),
        sampled(D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR),
        VisualGroup {
            opacity: 0.5,
            ..sampled(D2D1_INTERPOLATION_MODE_LINEAR)
        },
    ];
    for content in [
        Content::Shapes,
        Content::Full,
        Content::Inset,
        Content::Fraction,
    ] {
        let turns = [
            turn(content, 1.0, 0.0),
            turn(content, 1.03, 0.0),
            Transform2D {
                offset: half,
                ..turn(content, 1.03, 0.0)
            },
            turn(content, 1.25, 0.0),
            turn(content, 0.8, 0.0),
            turn(content, 0.5, 0.0),
            turn(content, 4.0, 0.0),
            turn(content, 1.1, 17.0),
        ];
        for (turn, inner, backdrop) in turns
            .iter()
            .flat_map(|t| inners.iter().map(move |i| (*t, *i)))
            .flat_map(|(t, i)| [(t, i, false), (t, i, true)])
        {
            let mut s = scene(content, Some((turn, inner)));
            if backdrop {
                lay_backdrop(&mut s);
            }
            let commands = tree_commands(&mut s.world, s.root, None);
            let (skipped, work) = replay_with_work(&commands, 1.0);
            let (kept, kept_work) = replay_with_work(&keep_outer_layer(commands), 1.0);
            let what = format!("{content:?} {turn:?} {inner:?} 下の絵 {backdrop}");
            assert_eq!(kept_work.layers(), work.layers() + 1, "{what}");
            assert!(
                skipped.bytes == kept.bytes,
                "{what}: 差 {}",
                largest_difference(&skipped, &kept)
            );
        }
    }
}

#[test]
fn without_the_outer_layer_the_picture_stays_inside_the_range_of_the_outer_group() {
    // 内のまとめを 4 倍に広げ、絵の左と上の辺を画素の半分に置く。1 枚の縁の薄い画素は、広げると外のまとめの
    // 範囲（描き直しの範囲）の外まで届く。
    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, 48.0, 48.0)))
        .id();
    let outer = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, 48.0, 48.0),
            plain(),
            ChildOf(root),
        ))
        .id();
    let inner = world
        .spawn((
            Visual::default(),
            at(0.0, 0.0, 12.0, 12.0),
            VisualTransform(Transform2D {
                scale: Vector2 { x: 4.0, y: 4.0 },
                ..Transform2D::identity()
            }),
            plain(),
            ChildOf(outer),
        ))
        .id();
    world.spawn((
        Visual::default(),
        at(2.5, 2.5, 4.5, 4.5),
        solid(rect(0.0, 0.0, 4.5, 4.5), RED),
        ChildOf(inner),
    ));
    let commands = tree_commands(&mut world, root, None);
    let identity = Matrix3x2::identity();
    let range = entries(&commands, identity, (48, 48)).expect("項")[0].bounds;
    let p = replay_to_pixels(&commands, 48, 48, identity);
    pixel_near(&p, RED, 20, 20);
    assert_eq!(
        p.bytes,
        replay_to_pixels(&keep_outer_layer(commands), 48, 48, identity).bytes
    );
    for (x, y) in (0..48 * 48).map(|i| (i % 48, i / 48)) {
        let inside = (range.left..range.right).contains(&(x as i32))
            && (range.top..range.bottom).contains(&(y as i32));
        assert!(inside || p.at(x, y) == CLEAR, "({x}, {y}) {range:?}");
    }
}

#[test]
fn outer_group_that_needs_its_layer_or_holds_more_than_one_inner_group_draws_as_before() {
    let linear = sampled(D2D1_INTERPOLATION_MODE_LINEAR);
    let mut scenes = Vec::new();
    let outers = [
        VisualGroup {
            opacity: 0.5,
            ..plain()
        },
        VisualGroup::new(MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_IN)),
        VisualGroup::new(MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY)),
    ];
    for outer in outers {
        let mut s = shapes(1.25, linear);
        s.world.entity_mut(s.outer).insert(outer);
        scenes.push(s);
    }

    let mut s = shapes(1.25, linear);
    s.world.entity_mut(s.outer).insert(Visual {
        clip: Some(ClipShape::Rectangle),
        ..Visual::default()
    });
    scenes.push(s);

    let mut s = shapes(1.25, linear);
    s.world.spawn((
        Visual::default(),
        at(0.0, 0.0, 2.0, 2.0),
        solid(rect(0.0, 0.0, 2.0, 2.0), BLUE),
        ChildOf(s.outer),
    ));
    scenes.push(s);

    let mut s = shapes(1.25, linear);
    s.world
        .entity_mut(s.outer)
        .insert(solid(rect(0.0, 0.0, 2.0, 2.0), BLUE));
    scenes.push(s);

    // 内のまとめが 2 つ。
    let mut s = shapes(1.25, linear);
    s.world.spawn((
        Visual::default(),
        at(0.0, 0.0, 6.0, 6.0),
        VisualTransform(turn(Content::Shapes, 1.25, 0.0)),
        linear,
        solid(rect(0.0, 0.0, 6.0, 6.0), BLUE),
        ChildOf(s.outer),
    ));
    scenes.push(s);

    for (i, mut s) in scenes.into_iter().enumerate() {
        lay_backdrop(&mut s);
        let commands = tree_commands(&mut s.world, s.root, None);
        let (p, work) = replay_with_work(&commands, 1.0);
        let (kept, kept_work) = replay_with_work(&keep_outer_layer(commands), 1.0);
        assert_eq!(work.layers(), kept_work.layers(), "場面 {i}");
        assert!(p.bytes == kept.bytes, "場面 {i}");
    }
}

#[test]
fn off_the_pixel_grid_the_outer_group_keeps_its_own_picture() {
    // 画面の倍率が 1 でなければ、外のまとめは作業用の絵で描く。内の 1 枚をじかに描くと、動きの無い絵（外のまとめ
    // だけ）と縁の画素が跳ぶか、根の端で切られる絵が正解から遠ざかる（WARP で測った）ので、絵を 2 枚とも作る。
    let linear = sampled(D2D1_INTERPOLATION_MODE_LINEAR);
    for k in [1.25, 1.5, 2.0] {
        for content in [Content::Inset, Content::Full, Content::Shapes] {
            let mut rest = scene(content, None);
            let commands = tree_commands(&mut rest.world, rest.root, None);
            let rest = replay(&commands, k);

            let still = turn(content, 1.0, 0.0);
            let mut s = scene(content, Some((still, linear)));
            let commands = tree_commands(&mut s.world, s.root, None);
            let p = replay(&commands, k);
            assert!(
                p.bytes == rest.bytes,
                "{k} {content:?}: 差 {}",
                largest_difference(&p, &rest)
            );

            let moving = turn(content, 1.03, 0.0);
            let mut s = scene(content, Some((moving, linear)));
            let commands = tree_commands(&mut s.world, s.root, None);
            let (p, work) = replay_with_work(&commands, k);
            assert_eq!(work.len(), 2, "{k} {content:?}");
            let kept = replay(&keep_outer_layer(commands), k);
            assert!(p.bytes == kept.bytes, "{k} {content:?}");
        }
    }
}
