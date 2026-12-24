//! `DISSOLVE` の点の並びが描き先に残ること（WARP）と、点の原点・格子の計算（装置なし）。

use super::super::*;
use super::command::*;
use super::emit::emit;
use super::emit_dissolve::{dot_origin, tile_range};
use super::emit_test_support::*;
use crate::bindings::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BLEND_MODE_DISSOLVE,
    D2D1_BLEND_MODE_MULTIPLY, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR,
    DXGI_FORMAT_B8G8R8A8_UNORM, ID2D1DeviceContext, ID2D1Geometry,
};
use crate::com::shared::{D2D1CommandList, D2D1Geometry};
use crate::ecs::graphics::color::{ComposeMode, intermediate_format};
use crate::numerics::Aabb;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

pub(super) const DISSOLVE: MixMode = MixMode::Blend(D2D1_BLEND_MODE_DISSOLVE);
/// 半分の不透明度の一様な色（BGRA・straight）。
pub(super) const HALF: [u8; 4] = [200, 100, 50, 128];

fn node(n: u32) -> Entity {
    Entity::from_raw_u32(n).unwrap()
}

/// 画素ごとに違う色（BGRA・straight・α 128）。
fn color(x: i32, y: i32) -> [u8; 4] {
    [
        (x * 6 % 256) as u8,
        (y * 8 % 256) as u8,
        ((x * 5 + y * 7) % 256) as u8,
        128,
    ]
}

/// [`color`] の `w`×`h` の画像を等倍で描く中身。
fn colorful(w: u32, h: u32) -> VisualDrawContent {
    let dc = warp_dc();
    let bytes = (0..w * h)
        .flat_map(|i| {
            let [b, g, r, a] = color((i % w) as i32, (i / w) as i32);
            let mul = |c: u8| ((c as u32 * a as u32 * 2 + 255) / 510) as u8;
            [mul(b), mul(g), mul(r), a]
        })
        .collect();
    let bitmap = make_bitmap_as(
        &dc,
        w,
        h,
        D2D1_BITMAP_OPTIONS_NONE,
        Some(&Pixels { width: w, bytes }),
        DXGI_FORMAT_B8G8R8A8_UNORM,
    );
    // SAFETY: Windows API 境界。`BeginDraw` と `EndDraw` の対の中で記録する。
    let list = unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        dc.DrawBitmap(
            &bitmap,
            None,
            1.0,
            D2D1_INTERPOLATION_MODE_LINEAR,
            None,
            None,
        );
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        list.Close().unwrap();
        list
    };
    VisualDrawContent::new(
        Aabb::new(0.0, 0.0, w as f32, h as f32),
        D2D1CommandList::new(list),
    )
}

/// 節 `entity` の絵 `content` を `world_mat` に置いて `mix` で重ねる 1 件。
fn item(
    entity: Entity,
    content: &VisualDrawContent,
    world_mat: Matrix3x2,
    mix: MixMode,
) -> DrawCommand {
    DrawCommand::Draw(DrawItem {
        hash: 0,
        entity,
        version: 0,
        world_mat,
        world_aabb: content.local_aabb.transform(world_mat),
        command_list: content.command_list.clone(),
        interpolation_mode: content.interpolation_mode,
        mix_mode: mix,
        range_independent: false,
    })
}

/// 絵 `content` を `(x, y)` に置いて `DISSOLVE` で重ねる列。`sheet` なら 1 枚にまとめてから重ねる。
fn dissolve(content: &VisualDrawContent, (x, y): (f32, f32), sheet: bool) -> Vec<DrawCommand> {
    let world_mat = Matrix3x2::translation(x, y);
    if !sheet {
        return vec![item(node(1), content, world_mat, DISSOLVE)];
    }
    self::sheet(content, world_mat)
}

/// 絵 `content` を 1 枚にまとめ、`world_mat` に置いて `DISSOLVE` で重ねる列。
fn sheet(content: &VisualDrawContent, world_mat: Matrix3x2) -> Vec<DrawCommand> {
    vec![
        DrawCommand::PushGroup(GroupLayer {
            entity: node(1),
            version: 0,
            mix: DISSOLVE,
            opacity: 1.0,
            sampling: None,
            crop: None,
            world_mat,
            local_aabb: content.local_aabb,
            world_aabb: content.local_aabb.transform(world_mat),
        }),
        item(node(1), content, world_mat, MixMode::default()),
        DrawCommand::PopGroup,
    ]
}

/// 点が載ったか。`DISSOLVE` の答えは不透明か透明のどちらかしかない。
fn dot(px: &Pixels, x: i32, y: i32) -> bool {
    let a = px.at(x as u32, y as u32)[3];
    assert!(a == 0 || a == 255, "({x}, {y}): α {a}");
    a == 255
}

/// 載った割合が半分に近い（全部載る・全部載らない絵の比べは何も確かめない）。
pub(super) fn assert_about_half(on: usize, total: usize) {
    let share = on as f32 / total as f32;
    assert!(
        (share - 0.5).abs() < 0.1,
        "載った割合 {share}（{total} 画素）"
    );
}

#[test]
fn the_dot_origin_moves_with_the_corner_of_the_sheet() {
    let at = |x, y| dot_origin(Matrix3x2::translation(x, y));
    assert_eq!(dot_origin(Matrix3x2::identity()), (0.0, 0.0));
    assert_eq!(at(3.0, -7.0), (3.0, -7.0));
    assert_eq!(at(5.0 - 1e-4, -5.0 - 1e-4), (5.0, -5.0));
    for t in [0.5, -0.5, 0.0, 12.0, -3.0, 7.0 - 1e-4, 0.25, -0.75] {
        for n in [1.0, 2.0, 37.0, -1.0, -64.0] {
            let (x, y) = at(t, -t);
            assert_eq!(at(t - n, -t - n), (x - n, y - n), "t={t} n={n}");
        }
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 65_536.0] {
        assert_eq!(at(bad, 3.0), (0.0, 0.0), "{bad}");
        assert_eq!(at(3.0, -bad), (0.0, 0.0), "{bad}");
    }
}

#[test]
fn tiles_cover_only_the_target() {
    assert_eq!(tile_range(10.0, 50.0, 2.0, 1000, 0.0), 0..1);
    assert_eq!(tile_range(250.0, 254.0, 2.0, 1000, 0.0), 0..1);
    assert_eq!(tile_range(250.0, 254.5, 2.0, 1000, 0.0), 0..2);
    assert_eq!(tile_range(10.0, 50.0, 2.0, 1000, 40.0), -1..1);
    assert_eq!(tile_range(-1e9, 1e9, 2.0, 1000, -10.0), 0..4);
    assert_eq!(
        tile_range(f32::NEG_INFINITY, f32::INFINITY, 2.0, 300, 0.0),
        0..2
    );
    assert_eq!(tile_range(f32::NAN, f32::NAN, 2.0, 300, 0.0), 0..2);
    for (low, high) in [
        (-90.0, -5.0),
        (400.0, 500.0),
        (f32::INFINITY, f32::INFINITY),
    ] {
        assert!(
            tile_range(low, high, 2.0, 300, -7.0).is_empty(),
            "{low}〜{high}"
        );
    }
}

#[test]
fn dots_stay_when_a_plain_picture_moves() {
    const W: i32 = 40;
    const H: i32 = 30;
    let picture = colorful(W as u32, H as u32);
    // 外形の左上は的の (8, 6)。
    let root = Matrix3x2::translation(8.0, 6.0);
    for sheet in [false, true] {
        let draw = |(x, y): (i32, i32)| {
            let commands = dissolve(&picture, (x as f32, y as f32), sheet);
            replay_to_pixels(&commands, 80, 64, root)
        };
        let base = (10, 8);
        let before = draw(base);
        for moved in [(11, 8), (13, 10), (-4, -3)] {
            let after = draw(moved);
            let (mut on, mut total, mut differ) = (0, 0, 0);
            for y in base.1.max(moved.1)..(base.1.min(moved.1) + H) {
                for x in base.0.max(moved.0)..(base.0.min(moved.0) + W) {
                    let (tx, ty) = (x + 8, y + 6);
                    let lit = dot(&after, tx, ty);
                    total += 1;
                    on += lit as usize;
                    differ += (dot(&before, tx, ty) != lit) as usize;
                    if lit {
                        let [b, g, r, _] = color(x - moved.0, y - moved.1);
                        pixel_near(&after, [b, g, r, 255], tx as u32, ty as u32);
                    }
                }
            }
            assert_eq!(
                differ, 0,
                "まとめ {sheet}・{base:?}→{moved:?}: 点の載り方が違う画素（{total} 画素中）"
            );
            assert_about_half(on, total);
        }
    }
}

#[test]
fn dots_stay_when_a_picture_moves_by_a_fraction() {
    let picture = solid(rect(0.0, 0.0, 40.0, 30.0), HALF);
    let root = Matrix3x2::translation(8.0, 6.0);
    for sheet in [false, true] {
        let draw = |x, y| replay_to_pixels(&dissolve(&picture, (x, y), sheet), 80, 64, root);
        let before = draw(10.0, 8.0);
        for d in [0.25, 0.5, 0.75] {
            for (dx, dy) in [(d, 0.0), (0.0, d), (d, d)] {
                let after = draw(10.0 + dx, 8.0 + dy);
                let mut on = 0;
                // 絵の縁 (18, 14)-(58, 44) から 2 画素を除く。
                for y in 16..42 {
                    for x in 20..56 {
                        assert_eq!(
                            before.at(x, y),
                            after.at(x, y),
                            "まとめ {sheet}・({dx}, {dy}): ({x}, {y})"
                        );
                        on += dot(&after, x as i32, y as i32) as usize;
                    }
                }
                assert_about_half(on, 26 * 36);
            }
        }
    }
}

#[test]
fn a_tree_without_dissolve_makes_no_dot_work() {
    let picture = solid(rect(0.0, 0.0, 40.0, 30.0), HALF);
    let id = Matrix3x2::identity();
    let mut work = GroupWork::default();
    let play = |commands: &[DrawCommand], work: &mut GroupWork| {
        draw_to_pixels(64, 64, id, |dc| {
            emit(dc, dc.cast().ok().as_ref(), id, commands, work)
        })
    };

    let plain = [MixMode::default(), MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY)]
        .map(|mix| item(node(1), &picture, id, mix));
    play(&plain, &mut work);
    assert!(work.dots.is_empty());
    assert_eq!(work.dots.created(), 0);

    let commands = dissolve(&picture, (5.0, 5.0), false);
    let first = play(&commands, &mut work);
    let created = work.dots.created();
    assert_eq!(created, 2, "点を打つ前の絵と、格子 1 つの点の絵");
    let second = play(&commands, &mut work);
    assert_eq!(work.dots.created(), created, "2 回目は使い回す");
    assert_eq!(first.bytes, second.bytes);
    assert_eq!(
        (work.created(), work.len()),
        (0, 0),
        "まとめの控えに数えない"
    );

    play(&plain, &mut work);
    assert!(work.dots.is_empty(), "DISSOLVE が無くなれば放す");
}

#[test]
fn dot_work_is_remade_on_device_change() {
    let draw = |dc: &ID2D1DeviceContext, work: &mut GroupWork| {
        let picture = solid_on(dc, rect(0.0, 0.0, 8.0, 8.0), RED);
        let commands = dissolve(&picture, (0.0, 0.0), false);
        let target = make_bitmap_as(
            dc,
            16,
            16,
            D2D1_BITMAP_OPTIONS_TARGET,
            None,
            intermediate_format(ComposeMode::U8),
        );
        // SAFETY: Windows API 境界。`BeginDraw` と `EndDraw` の対の中で描く。
        unsafe {
            dc.SetTarget(&target);
            dc.BeginDraw();
            let dc6 = dc.cast().ok();
            emit(dc, dc6.as_ref(), Matrix3x2::identity(), &commands, work);
            dc.EndDraw(None, None).ok().expect("前の装置の絵を描かない");
            dc.SetTarget(None);
        }
    };
    let mut work = GroupWork::default();
    let mut created = Vec::new();
    for dc in [warp_dc(), warp_dc(), other_device_dc()] {
        draw(&dc, &mut work);
        created.push(work.dots.created());
    }
    assert_eq!(created, [2, 2, 4]);
}

#[test]
fn dots_continue_across_the_tiles() {
    // 外形の左上は的の (40, 30)。絵は外形の左上から 0 と 256 の線を、縦も横もまたぐ。
    const O: (i32, i32) = (40, 30);
    const SIZE: (i32, i32) = (320, 300);
    let root = Matrix3x2::translation(O.0 as f32, O.1 as f32);
    let draw = |commands: &[DrawCommand]| replay_to_pixels(commands, 370, 340, root);
    let sized = |bgra| solid(rect(0.0, 0.0, SIZE.0 as f32, SIZE.1 as f32), bgra);

    let opaque = draw(&dissolve(&sized(BLUE), (-30.0, -20.0), false));
    for y in 0..340 {
        for x in 0..370 {
            let inside = (10..10 + SIZE.0).contains(&x) && (10..10 + SIZE.1).contains(&y);
            let expected = if inside { BLUE } else { CLEAR };
            assert_eq!(opaque.at(x as u32, y as u32), expected, "({x}, {y})");
        }
    }

    let half = sized(HALF);
    let cell = draw(&dissolve(&half, (0.0, 0.0), false));
    for at in [(-30, -20), (-29, -20), (-27, -12)] {
        let px = draw(&dissolve(&half, (at.0 as f32, at.1 as f32), false));
        let (mut on, mut total) = (0, 0);
        for y in at.1..(at.1 + SIZE.1).min(340 - O.1) {
            for x in at.0..(at.0 + SIZE.0).min(370 - O.0) {
                // 二重に載れば割合が、格子がずれれば並びが、線の内側の 1 枚と違う。
                let (cx, cy) = (x.rem_euclid(256), y.rem_euclid(256));
                let lit = dot(&px, x + O.0, y + O.1);
                assert_eq!(
                    lit,
                    dot(&cell, cx + O.0, cy + O.1),
                    "{at:?}: 外形の左上から ({x}, {y})"
                );
                total += 1;
                on += lit as usize;
            }
        }
        assert_about_half(on, total);
    }

    let other = solid(rect(0.0, 0.0, 60.0, 50.0), [10, 220, 90, 128]);
    let alone = |entity, content, x, y| {
        [item(
            entity,
            content,
            Matrix3x2::translation(x, y),
            DISSOLVE,
        )]
    };
    let a = alone(node(1), &half, -30.0, -20.0);
    let b = alone(node(2), &other, 225.0, 230.0);
    let layers = [(&draw(&a), (0, 0), 1.0), (&draw(&b), (0, 0), 1.0)];
    let both = draw(&[a, b].concat());
    assert!(both.bytes == composite(370, 340, &layers).bytes);
}

#[test]
fn dots_reach_the_blurred_edge_beyond_a_tile() {
    // 補間の指定の無い 1 枚を 8 倍に広げると、縁が 2 画素より外へにじむ。右の縁は 256 の線の 3 画素手前。
    let content = solid(rect(0.0, 0.0, 8.0, 8.0), HALF);
    let id = Matrix3x2::identity();
    let reach = |right: f32| {
        let world_mat = Matrix3x2::scale(8.0, 8.0) * Matrix3x2::translation(right - 64.0, 20.0);
        let px = replay_to_pixels(&sheet(&content, world_mat), 300, 100, id);
        let last = (0..300).rfind(|&x| (0..100).any(|y| dot(&px, x, y)));
        last.unwrap() - right as i32
    };
    assert_eq!(reach(253.0), reach(200.0));
    assert_eq!(reach(253.0), 3);
}

#[test]
fn dots_do_not_change_under_a_clip_or_a_layer() {
    let picture = solid(rect(0.0, 0.0, 40.0, 30.0), HALF);
    let reader = solid(rect(0.0, 0.0, 4.0, 4.0), RED);
    // 世界の (0, 0) は的の (8, 6)。切り抜きと層の範囲は、どの置き方でも絵の一部だけに掛かる。
    let root = Matrix3x2::translation(8.0, 6.0);
    let area = Aabb::new(18.0, 12.0, 43.0, 31.0);
    let inside = |x: u32, y: u32| (26..51).contains(&x) && (18..37).contains(&y);
    let in_ellipse = |x: u32, y: u32| {
        let (dx, dy) = ((x as f32 - 38.0) / 12.5, (y as f32 - 27.0) / 9.5);
        dx * dx + dy * dy < 0.7
    };
    // SAFETY: Windows API 境界。生きている工場から図形を作るだけ。
    let ellipse: ID2D1Geometry = unsafe {
        warp_factory().CreateEllipseGeometry(&D2D1_ELLIPSE {
            point: Vector2 { x: 30.5, y: 21.5 },
            radiusX: 12.5,
            radiusY: 9.5,
        })
    }
    .unwrap()
    .into();
    let (entity, version) = (node(2), 0);
    let clip_rect = DrawCommand::PushClipRect(ClipRect {
        entity,
        version,
        world_aabb: area,
    });
    let clip_ellipse = DrawCommand::PushClipGeometry(ClipGeometry {
        entity,
        version,
        world_mat: Matrix3x2::identity(),
        geometry: D2D1Geometry::new(ellipse),
        world_aabb: area,
    });
    let layer = DrawCommand::PushOpacity(OpacityLayer {
        entity,
        version,
        opacity: 0.5,
        world_aabb: area,
    });
    for (place, world_mat) in [
        ("整数", Matrix3x2::translation(10.0, 8.0)),
        ("小数", Matrix3x2::translation(10.3, 8.6)),
        (
            "回転",
            Matrix3x2::rotation(20.0) * Matrix3x2::translation(20.0, 4.0),
        ),
    ] {
        let draw = item(node(1), &picture, world_mat, DISSOLVE);
        let bare = replay_to_pixels(std::slice::from_ref(&draw), 80, 64, root);
        // 描き先を読む件が中に在る層は、層を使わず別の絵に描く道を通る。
        let read = item(
            node(3),
            &reader,
            Matrix3x2::translation(60.0, 50.0),
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        );
        for reads in [false, true] {
            let under = |push: &DrawCommand, pop: DrawCommand| {
                let mut commands = vec![push.clone(), draw.clone()];
                commands.extend(reads.then(|| read.clone()));
                commands.push(pop);
                replay_to_pixels(&commands, 80, 64, root)
            };
            let clipped = under(&clip_rect, DrawCommand::PopClipRect);
            let masked = under(&clip_ellipse, DrawCommand::PopClipGeometry);
            let faded = under(&layer, DrawCommand::PopOpacity);
            let (mut on, mut total, mut on_mask, mut total_mask) = (0, 0, 0, 0);
            for y in 0..64 {
                for x in 0..80 {
                    let what = format!("{place}・描き先を読む件 {reads}: ({x}, {y})");
                    if !inside(x, y) {
                        assert_eq!(clipped.at(x, y), CLEAR, "矩形の外 {what}");
                        continue;
                    }
                    assert_eq!(clipped.at(x, y), bare.at(x, y), "矩形 {what}");
                    let lit = dot(&bare, x as i32, y as i32);
                    let alpha = faded.at(x, y)[3];
                    let expected = if lit { 128 } else { 0 };
                    assert!(alpha.abs_diff(expected) <= 1, "層 {what}: α {alpha}");
                    (on, total) = (on + lit as usize, total + 1);
                    if in_ellipse(x, y) {
                        assert_eq!(dot(&masked, x as i32, y as i32), lit, "図形 {what}");
                        (on_mask, total_mask) = (on_mask + lit as usize, total_mask + 1);
                    }
                }
            }
            assert_eq!(total, 25 * 19);
            assert_about_half(on, total);
            assert!(total_mask > 200, "図形の中 {total_mask} 画素");
            assert_about_half(on_mask, total_mask);
        }
    }
}
