//! 層の中で描き先を読む件（WARP）と、描き先を読む件の判定の純粋なテスト。
//!
//! 層の中の `BlendAtop` は「層を使わずに同じ並びを描いた答え」と ±1。見本の組み方は層ごとに:
//! 不透明度の層と近道のまとめは、中身だけを透明へ描いた絵を下の画素へ不透明度つきで重ねる。
//! 図形の切り抜きの層は、覆いが全部の画素で中身を下の画素の上へ描いた絵、層の範囲の外で下の画素、
//! ほかはその間（層の縁の効きは塗った覆いより僅かに広い）。
//!
//! WARP は層の中身を描き先の絵の上に直に描く（`Flush` の後の描き先は、層の中身を不透明度 1 で下の
//! 画素へ重ねた画素）。層の中で先に描く件を半透明にして、その画素と層の中身を見分ける。

use super::super::{MixMode, VisualDrawContent};
use super::command::*;
use super::emit::{GroupWork, WorkUse, emit};
use super::emit_read::reads_destination;
use super::emit_read_tests::{B1, H, W, all_near, draw, source, under, with};
use super::emit_test_support::*;
use crate::bindings::{
    D2D_RECT_F, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BLEND_MODE_MULTIPLY, D2D1_COLOR_F,
    D2D1_ELLIPSE, D2D1_LAYER_OPTIONS1_INITIALIZE_FROM_BACKGROUND, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER,
    ID2D1Geometry, ID2D1Layer,
};
use crate::com::shared::D2D1Geometry;
use crate::numerics::Aabb;
use bevy_ecs::entity::Entity;
use std::mem::ManuallyDrop;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

const ATOP: MixMode = MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY);
const MULTIPLY: MixMode = MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY);

fn blue() -> VisualDrawContent {
    solid(rect(8.0, 2.0, 32.0, 18.0), [255, 0, 0, 128])
}

/// 層の中身: 先に α 128 の青を描き、その上に F を `mix` で描く（`world_mat` で置く）。
fn content(world_mat: Matrix3x2, mix: MixMode) -> Vec<DrawCommand> {
    vec![
        draw(&blue(), world_mat, MixMode::default()),
        draw(&source(), world_mat, mix),
    ]
}

fn opacity(opacity: f32) -> DrawCommand {
    DrawCommand::PushOpacity(OpacityLayer {
        entity: Entity::PLACEHOLDER,
        version: 0,
        opacity,
        world_aabb: Aabb::new(0.0, 0.0, W as f32, H as f32),
    })
}

fn shortcut_group() -> DrawCommand {
    let world_mat = Matrix3x2::translation(2.0, 1.0);
    let local = Aabb::new(4.0, 2.0, 36.0, 18.0);
    DrawCommand::PushGroup(GroupLayer {
        entity: Entity::PLACEHOLDER,
        version: 0,
        mix: MixMode::default(),
        opacity: 1.0,
        sampling: None,
        crop: None,
        world_mat,
        local_aabb: local,
        world_aabb: local.transform(world_mat),
    })
}

/// 中心 (20,10) の図形の切り抜き: 半径 9×6 の楕円と、45 度回した (-6,-6)-(6,6)。
fn geometry_clips() -> Vec<(&'static str, ClipGeometry)> {
    let factory = warp_factory();
    // SAFETY: Windows API 境界。生きている工場から図形を作るだけ。
    let (ellipse, square): (ID2D1Geometry, ID2D1Geometry) = unsafe {
        let ellipse = factory
            .CreateEllipseGeometry(&D2D1_ELLIPSE {
                point: Vector2 { x: 20.0, y: 10.0 },
                radiusX: 9.0,
                radiusY: 6.0,
            })
            .unwrap()
            .cast()
            .unwrap();
        let square = factory
            .CreateRectangleGeometry(&rect(-6.0, -6.0, 6.0, 6.0))
            .unwrap()
            .cast()
            .unwrap();
        (ellipse, square)
    };
    let rotated = Matrix3x2::rotation(45.0) * Matrix3x2::translation(20.0, 10.0);
    vec![
        (
            "ellipse",
            ClipGeometry {
                entity: Entity::PLACEHOLDER,
                version: 0,
                world_mat: Matrix3x2::identity(),
                geometry: D2D1Geometry::new(ellipse),
                world_aabb: Aabb::new(11.0, 4.0, 29.0, 16.0),
            },
        ),
        (
            "rotated",
            ClipGeometry {
                entity: Entity::PLACEHOLDER,
                version: 0,
                world_mat: rotated,
                geometry: D2D1Geometry::new(square),
                world_aabb: Aabb::new(-6.0, -6.0, 6.0, 6.0).transform(rotated),
            },
        ),
    ]
}

/// `push` と `pop` の間に `inner` を置いた層を、下の画素の上に描く列。
fn layered(push: DrawCommand, inner: Vec<DrawCommand>, pop: DrawCommand) -> Vec<DrawCommand> {
    let mut commands = under();
    commands.push(push);
    commands.extend(inner);
    commands.push(pop);
    commands
}

/// 列を描いて読み戻し、作業用の絵を作った数も返す。
fn replay_counting(commands: &[DrawCommand], root: Matrix3x2) -> (Pixels, u64) {
    let mut work = GroupWork::default();
    let px = draw_to_pixels(W, H, root, |dc| {
        let dc6 = dc.cast().ok();
        emit(dc, dc6.as_ref(), root, commands, &mut work);
    });
    (px, work.created())
}

/// 下の画素の上に、中身だけを透明へ描いた絵を `opacity` で重ねた答え（WUC の重ねと同じ写し）。
fn over_under(inner: &[DrawCommand], opacity: f32, root: Matrix3x2) -> Pixels {
    let below = replay_to_pixels(&under(), W, H, root);
    let above = replay_to_pixels(inner, W, H, root);
    composite(W, H, &[(&below, (0, 0), 1.0), (&above, (0, 0), opacity)])
}

#[test]
fn blend_atop_in_an_opacity_layer_matches_the_content_faded_over_the_under_pixels() {
    for root in [Matrix3x2::identity(), Matrix3x2::scale(1.5, 1.5)] {
        for o in [0.5, 1.0] {
            let inner = content(Matrix3x2::identity(), ATOP);
            let commands = layered(opacity(o), inner.clone(), DrawCommand::PopOpacity);
            let actual = replay_to_pixels(&commands, W, H, root);
            let expected = over_under(&inner, o, root);
            all_near(&format!("opacity {o} x{}", root.m11), &actual, &expected);
        }
    }
}

#[test]
fn blend_atop_in_a_shortcut_group_matches_the_content_over_the_under_pixels() {
    let id = Matrix3x2::identity();
    let inner = content(Matrix3x2::translation(2.0, 1.0), ATOP);
    let commands = layered(shortcut_group(), inner.clone(), DrawCommand::PopGroup);
    let actual = replay_to_pixels(&commands, W, H, id);
    all_near("shortcut group", &actual, &over_under(&inner, 1.0, id));
}

/// 図形 `clip` の層の覆い（α・0〜255）。`FillGeometry` の覆いは層の覆いと縁で違うので、同じ図形の
/// 層の中を不透明で塗って読む。
fn coverage(clip: &ClipGeometry, root: Matrix3x2) -> Pixels {
    draw_to_pixels(W, H, Matrix3x2::identity(), |dc| {
        let params = D2D1_LAYER_PARAMETERS1 {
            geometricMask: ManuallyDrop::new(Some(clip.geometry.get().clone())),
            maskTransform: clip.world_mat * root,
            ..plain_layer(rect(0.0, 0.0, W as f32, H as f32), 1.0)
        };
        let white = D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        // SAFETY: Windows API 境界。足場の `BeginDraw` の中。積んだ層は降ろす。
        unsafe {
            let brush = dc.CreateSolidColorBrush(&white, None).unwrap();
            dc.PushLayer(&params, None::<&ID2D1Layer>);
            dc.FillRectangle(&rect(0.0, 0.0, W as f32, H as f32), &brush);
            dc.PopLayer();
        }
        drop(ManuallyDrop::into_inner(params.geometricMask));
    })
}

#[test]
fn blend_atop_in_a_geometry_clip_matches_the_content_drawn_without_the_layer_inside_the_shape() {
    for root in [Matrix3x2::identity(), Matrix3x2::scale(1.25, 1.25)] {
        let below = replay_to_pixels(&under(), W, H, root);
        let unclipped = replay_to_pixels(
            &with(under(), content(Matrix3x2::identity(), ATOP)),
            W,
            H,
            root,
        );
        for (shape, clip) in geometry_clips() {
            let what = format!("{shape} x{}", root.m11);
            let commands = layered(
                DrawCommand::PushClipGeometry(clip.clone()),
                content(Matrix3x2::identity(), ATOP),
                DrawCommand::PopClipGeometry,
            );
            let actual = replay_to_pixels(&commands, W, H, root);
            let mask = coverage(&clip, root);
            let b = clip.world_aabb.transform(root).0;
            let in_bounds = |x: u32, y: u32| {
                let (x, y) = (x as f32, y as f32);
                x >= b.left.floor()
                    && x < b.right.ceil()
                    && y >= b.top.floor()
                    && y < b.bottom.ceil()
            };
            let mut inside = 0;
            for y in 0..H {
                for x in 0..W {
                    let (a, u, n) = (actual.at(x, y), below.at(x, y), unclipped.at(x, y));
                    match mask.at(x, y)[3] {
                        255 => {
                            inside += 1;
                            pixel_near(&actual, n, x, y);
                        }
                        _ if !in_bounds(x, y) => assert_eq!(a, u, "{what} ({x}, {y}) は層の外"),
                        _ => {
                            let between = (0..4).all(|i| {
                                let (lo, hi) = (u[i].min(n[i]), u[i].max(n[i]));
                                (lo as i16 - 1..=hi as i16 + 1).contains(&(a[i] as i16))
                            });
                            assert!(
                                between,
                                "{what} ({x}, {y}): {a:?} は {u:?} と {n:?} の間でない"
                            );
                        }
                    }
                }
            }
            assert!(inside > 40, "{what}: 図形の中の画素が {inside}");
        }
    }
}

#[test]
fn blend_atop_in_an_opacity_layer_reads_what_the_layer_drew_first() {
    // 較正: 青（α 0.5）の上は N = F×0.5 + 乗算(F,青)×0.5 = (204,51,25.5,255) を青の α で閉じた
    // (102,25.5,12.75,127.5) が層の中身。層×0.5 を B1 へ重ねて (185,71,121,255)。青の外の層は透明で
    // F は載らない。
    let commands = layered(
        opacity(0.5),
        content(Matrix3x2::identity(), ATOP),
        DrawCommand::PopOpacity,
    );
    let px = replay_to_pixels(&commands, W, H, Matrix3x2::identity());
    pixel_near(&px, [185, 71, 121, 255], 12, 10);
    pixel_near(&px, B1, 5, 10);
}

/// 下の画素の上に、層 `params` を手で積んで `inner` を描いた答え（描き先を読む件の無い今の手順）。
fn by_hand(
    root: Matrix3x2,
    params: impl Fn() -> D2D1_LAYER_PARAMETERS1,
    copy: bool,
    inner: &[DrawCommand],
) -> Pixels {
    draw_to_pixels(W, H, root, |dc| {
        let dc6 = dc.cast().ok();
        emit(dc, dc6.as_ref(), root, &under(), &mut GroupWork::default());
        let params = params();
        // SAFETY: Windows API 境界。足場の `BeginDraw` の中。積んだ層は下で降ろす。
        unsafe {
            dc.SetTransform(&Matrix3x2::identity());
            if copy {
                dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            }
            dc.PushLayer(&params, None::<&ID2D1Layer>);
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        drop(ManuallyDrop::into_inner(params.geometricMask));
        emit(dc, dc6.as_ref(), root, inner, &mut GroupWork::default());
        // SAFETY: 同上。
        unsafe { dc.PopLayer() };
    })
}

fn plain_layer(bounds: D2D_RECT_F, opacity: f32) -> D2D1_LAYER_PARAMETERS1 {
    D2D1_LAYER_PARAMETERS1 {
        contentBounds: bounds,
        geometricMask: ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity,
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    }
}

fn assert_today(what: &str, commands: &[DrawCommand], root: Matrix3x2, expected: &Pixels) {
    let (actual, created) = replay_counting(commands, root);
    assert_eq!(actual.bytes, expected.bytes, "{what}");
    assert_eq!(created, 0, "{what}: 作業用の絵を作らない");
}

#[test]
fn layers_without_destination_reads_draw_the_same_bytes_as_today() {
    for root in [Matrix3x2::identity(), Matrix3x2::scale(1.5, 1.5)] {
        let inner = content(Matrix3x2::identity(), MULTIPLY);
        let s = root.m11;
        let bounds = rect(0.0, 0.0, W as f32 * s, H as f32 * s);
        assert_today(
            &format!("opacity x{s}"),
            &layered(opacity(0.5), inner.clone(), DrawCommand::PopOpacity),
            root,
            &by_hand(root, || plain_layer(bounds, 0.5), false, &inner),
        );
        for (shape, clip) in geometry_clips() {
            let b = clip.world_aabb.transform(root).0;
            let params = || D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect(
                    b.left.floor(),
                    b.top.floor(),
                    b.right.ceil(),
                    b.bottom.ceil(),
                ),
                geometricMask: ManuallyDrop::new(Some(clip.geometry.get().clone())),
                maskTransform: clip.world_mat * root,
                layerOptions: D2D1_LAYER_OPTIONS1_INITIALIZE_FROM_BACKGROUND,
                ..plain_layer(D2D_RECT_F::default(), 1.0)
            };
            assert_today(
                &format!("{shape} x{s}"),
                &layered(
                    DrawCommand::PushClipGeometry(clip.clone()),
                    inner.clone(),
                    DrawCommand::PopClipGeometry,
                ),
                root,
                &by_hand(root, params, true, &inner),
            );
        }
    }
    let id = Matrix3x2::identity();
    let inner = content(Matrix3x2::translation(2.0, 1.0), MULTIPLY);
    assert_today(
        "shortcut group",
        &layered(shortcut_group(), inner.clone(), DrawCommand::PopGroup),
        id,
        &by_hand(
            id,
            || plain_layer(rect(6.0, 3.0, 38.0, 19.0), 1.0),
            false,
            &inner,
        ),
    );
}

fn group_with(mix: MixMode, inner: Vec<DrawCommand>) -> Vec<DrawCommand> {
    let DrawCommand::PushGroup(mut group) = shortcut_group() else {
        unreachable!()
    };
    group.mix = mix;
    let mut commands = vec![DrawCommand::PushGroup(group)];
    commands.extend(inner);
    commands.push(DrawCommand::PopGroup);
    commands
}

#[test]
fn reads_destination_counts_a_nested_group_by_its_own_mix_only() {
    let id = Matrix3x2::identity();
    let plain = || draw(&source(), id, MixMode::default());
    let atop = || draw(&source(), id, ATOP);
    assert!(reads_destination(&[plain(), atop()]));
    assert!(!reads_destination(&[
        plain(),
        draw(&source(), id, MULTIPLY)
    ]));
    assert!(!reads_destination(&group_with(
        MixMode::default(),
        vec![atop()]
    )));
    assert!(reads_destination(&group_with(ATOP, vec![plain()])));
    let nested = group_with(
        MixMode::default(),
        group_with(MixMode::default(), vec![atop()]),
    );
    assert!(!reads_destination(&nested));
    assert!(
        reads_destination(&with(nested, [atop()])),
        "まとめの後の件は数える"
    );
    let in_layer = layered(opacity(0.5), vec![atop()], DrawCommand::PopOpacity);
    assert!(reads_destination(&in_layer), "層の中の件は数える");
}

#[test]
fn layers_with_destination_reads_are_drawn_on_a_scratch_bitmap() {
    // 較正: WARP では層の道でも同じ答えになるので、答えでなく作業用の絵の控えで道を見分ける。
    let id = Matrix3x2::identity();
    let (_, clip) = geometry_clips().remove(0);
    let cases = [
        (
            "opacity",
            layered(opacity(0.5), content(id, ATOP), DrawCommand::PopOpacity),
            WorkUse::Opacity,
        ),
        (
            "geometry clip",
            layered(
                DrawCommand::PushClipGeometry(clip),
                content(id, ATOP),
                DrawCommand::PopClipGeometry,
            ),
            WorkUse::Clip,
        ),
        (
            "shortcut group",
            layered(
                shortcut_group(),
                content(Matrix3x2::translation(2.0, 1.0), ATOP),
                DrawCommand::PopGroup,
            ),
            WorkUse::Group,
        ),
    ];
    let mut direct = Vec::new();
    for (what, commands, scratch) in cases {
        let mut work = GroupWork::default();
        draw_to_pixels(W, H, id, |dc| {
            let dc6 = dc.cast().ok();
            emit(dc, dc6.as_ref(), id, &commands, &mut work);
        });
        if !work.holds(scratch) {
            direct.push(what);
        }
    }
    assert!(direct.is_empty(), "作業用の絵で描かない層: {direct:?}");
}

#[test]
fn a_clipped_semi_transparent_node_keeps_one_scratch_bitmap_per_layer_across_frames() {
    // build は同じ節の図形の切り抜きを不透明度の層の内側に積む（大きさの違う 2 枚の作業用の絵）。
    let id = Matrix3x2::identity();
    let (_, clip) = geometry_clips().remove(0);
    let commands = layered(
        opacity(0.5),
        layered(
            DrawCommand::PushClipGeometry(clip),
            content(id, ATOP),
            DrawCommand::PopClipGeometry,
        )
        .split_off(under().len()),
        DrawCommand::PopOpacity,
    );
    let mut work = GroupWork::default();
    for _ in 0..3 {
        draw_to_pixels(W, H, id, |dc| {
            let dc6 = dc.cast().ok();
            emit(dc, dc6.as_ref(), id, &commands, &mut work);
        });
    }
    assert_eq!(
        work.created(),
        3,
        "層 2 枚と描き先の写し 1 枚を 1 度だけ作る"
    );
}
