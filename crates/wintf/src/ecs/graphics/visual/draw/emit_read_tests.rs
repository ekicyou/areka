//! 描き先を読む描き方（`BlendAtop`）の答えの画素（WARP）と、範囲 R の純粋なテスト。
//!
//! 見本は「同じ下の画素の上で、描き先の全面を写し・`BlendImage`・`SOURCE_ATOP` を D2D で直に組んだ答え」。
//! 的 40×20。下の画素は左半分が不透明の B1、右半分が α 128 の B2。

use super::super::{MixMode, VisualDrawContent};
use super::command::*;
use super::emit::{GroupWork, emit};
use super::emit_read::read_area;
use super::emit_test_support::*;
use crate::bindings::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_BLEND_MODE, D2D1_BLEND_MODE_MULTIPLY, D2D1_BLEND_MODE_SCREEN,
    D2D1_COMPOSITE_MODE_SOURCE_ATOP, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT, D2D1_PIXEL_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM,
    ID2D1Bitmap1, ID2D1CommandList, ID2D1DeviceContext6,
};
use crate::numerics::Aabb;
use bevy_ecs::entity::Entity;
use std::mem::ManuallyDrop;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

pub(super) const F: [u8; 4] = [204, 102, 51, 255];
pub(super) const B1: [u8; 4] = [179, 77, 153, 255];
pub(super) const B2: [u8; 4] = [102, 230, 77, 128];
pub(super) const W: u32 = 40;
pub(super) const H: u32 = 20;

pub(super) fn draw(content: &VisualDrawContent, world_mat: Matrix3x2, mix: MixMode) -> DrawCommand {
    DrawCommand::Draw(DrawItem {
        hash: 0,
        entity: Entity::PLACEHOLDER,
        version: 0,
        world_mat,
        world_aabb: content.local_aabb.transform(world_mat),
        command_list: content.command_list.clone(),
        interpolation_mode: content.interpolation_mode,
        mix_mode: mix,
        range_independent: false,
    })
}

pub(super) fn under() -> Vec<DrawCommand> {
    let id = Matrix3x2::identity();
    vec![
        draw(
            &solid(rect(0.0, 0.0, 20.0, 20.0), B1),
            id,
            MixMode::default(),
        ),
        draw(
            &solid(rect(20.0, 0.0, 40.0, 20.0), B2),
            id,
            MixMode::default(),
        ),
    ]
}

pub(super) fn source() -> VisualDrawContent {
    solid(rect(4.0, 4.0, 36.0, 16.0), F)
}

pub(super) fn with(
    mut commands: Vec<DrawCommand>,
    more: impl IntoIterator<Item = DrawCommand>,
) -> Vec<DrawCommand> {
    commands.extend(more);
    commands
}

/// 下の画素 `under` の上で、描き先の全面を写した絵に `list` を `to_px` と `blend` で `BlendImage` し、
/// 描き先へ `SOURCE_ATOP` で閉じた答え。
fn reference(
    root: Matrix3x2,
    under: &[DrawCommand],
    list: &ID2D1CommandList,
    to_px: Matrix3x2,
    interpolation: D2D1_INTERPOLATION_MODE,
    blend: D2D1_BLEND_MODE,
) -> Pixels {
    draw_to_pixels(W, H, root, |dc| {
        let dc6 = dc.cast().ok();
        emit(dc, dc6.as_ref(), root, under, &mut GroupWork::default());
        // SAFETY: Windows API 境界。`BeginDraw` の中。作業用の DC は自分の対の中で描く。
        unsafe {
            let mut target = None;
            dc.GetTarget(&mut target);
            let target: ID2D1Bitmap1 = target.unwrap().cast().unwrap();
            let copy = crate::ecs::graphics::composite::create_bitmap(
                dc,
                (W, H),
                crate::ecs::graphics::color::intermediate_format(
                    crate::ecs::graphics::color::ComposeMode::U8,
                ),
                D2D1_BITMAP_OPTIONS_TARGET,
            )
            .unwrap();
            dc.Flush(None, None).unwrap();
            copy.CopyFromBitmap(None, &target, None).unwrap();
            let work = warp_device()
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .unwrap();
            work.SetTarget(&copy);
            work.BeginDraw();
            work.SetTransform(&to_px);
            let work6: ID2D1DeviceContext6 = work.cast().unwrap();
            work6.BlendImage(list, blend, None, None, interpolation);
            work.EndDraw(None, None).unwrap();
            work.SetTarget(None);
            dc.SetTransform(&Matrix3x2::identity());
            dc.DrawImage(
                &copy,
                None,
                None,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_ATOP,
            );
            dc.SetTransform(&root);
        }
    })
}

pub(super) fn all_near(what: &str, actual: &Pixels, expected: &Pixels) {
    for y in 0..H {
        for x in 0..W {
            let (a, e) = (actual.at(x, y), expected.at(x, y));
            let ok = a
                .iter()
                .zip(e)
                .all(|(&a, e)| (a as i16 - e as i16).abs() <= 1);
            assert!(ok, "{what} ({x}, {y}): got {a:?}, expected {e:?}");
        }
    }
}

/// `area` の外の画素がバイトで `before` と同じ。
fn outside_unchanged(what: &str, actual: &Pixels, before: &Pixels, area: super::diff::PxRect) {
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let inside = x >= area.left && x < area.right && y >= area.top && y < area.bottom;
            if !inside {
                let (a, b) = (actual.at(x as u32, y as u32), before.at(x as u32, y as u32));
                assert_eq!(a, b, "{what} ({x}, {y}) は R の外");
            }
        }
    }
}

#[test]
fn blend_atop_item_matches_copy_blend_and_source_atop_composed_directly() {
    let content = source();
    let center = Matrix3x2::translation(-20.0, -10.0) * Matrix3x2::scale(0.6, 0.6);
    let cases = [
        ("identity", Matrix3x2::identity(), Matrix3x2::identity()),
        (
            "rotation",
            center * Matrix3x2::rotation(30.0) * Matrix3x2::translation(20.0, 10.0),
            Matrix3x2::identity(),
        ),
        (
            "scale",
            Matrix3x2::scale(0.5, 0.5),
            Matrix3x2::scale(1.5, 1.5),
        ),
    ];
    let size = D2D_SIZE_U {
        width: W,
        height: H,
    };
    for (name, world_mat, root) in cases {
        let before = replay_to_pixels(&under(), W, H, root);
        for blend in [D2D1_BLEND_MODE_MULTIPLY, D2D1_BLEND_MODE_SCREEN] {
            let what = format!("{name} {blend:?}");
            let commands = with(
                under(),
                [draw(&content, world_mat, MixMode::BlendAtop(blend))],
            );
            let actual = replay_to_pixels(&commands, W, H, root);
            let to_px = world_mat * root;
            let expected = reference(
                root,
                &under(),
                content.command_list.get(),
                to_px,
                content.interpolation_mode,
                blend,
            );
            all_near(&what, &actual, &expected);
            let exact = content.local_aabb.transform(to_px);
            let linear = [to_px.m11, to_px.m12, to_px.m21, to_px.m22];
            let area = read_area(exact, linear, content.interpolation_mode, size);
            assert!(!area.is_empty(), "{what}");
            outside_unchanged(&what, &actual, &before, area);
        }
    }
}

#[test]
fn blend_atop_item_keeps_the_destination_alpha() {
    // 較正: 乗算の見本（emit_blend_tests の式の値）。不透明の下はブレンドの色、半透明の下は
    // ブレンドの色に下の α を掛けた値（α は下のまま）。
    let commands = with(
        under(),
        [draw(
            &source(),
            Matrix3x2::identity(),
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        )],
    );
    let px = replay_to_pixels(&commands, W, H, Matrix3x2::identity());
    pixel_near(&px, [143, 31, 31, 255], 10, 10);
    pixel_near(&px, [71, 49, 17, 128], 30, 10);
    pixel_near(&px, B1, 1, 1);
}

#[test]
fn blend_atop_item_outside_the_target_draws_nothing() {
    let commands = with(
        under(),
        [draw(
            &source(),
            Matrix3x2::translation(100.0, 100.0),
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        )],
    );
    let id = Matrix3x2::identity();
    let mut work = GroupWork::default();
    let px = draw_to_pixels(W, H, id, |dc| {
        let dc6 = dc.cast().ok();
        emit(dc, dc6.as_ref(), id, &commands, &mut work);
    });
    assert_eq!(px.bytes, replay_to_pixels(&under(), W, H, id).bytes);
    assert_eq!(work.created(), 0, "R が空なら作業用の絵を作らない");
}

/// 局所 (4,4)-(36,16) の F を中身に持ち、`world_mat` で置いて `mix` で重ねるまとめ。
fn group(world_mat: Matrix3x2, mix: MixMode) -> Vec<DrawCommand> {
    let local = Aabb::new(4.0, 4.0, 36.0, 16.0);
    vec![
        DrawCommand::PushGroup(GroupLayer {
            entity: Entity::PLACEHOLDER,
            version: 0,
            mix,
            opacity: 1.0,
            sampling: None,
            crop: None,
            world_mat,
            local_aabb: local,
            world_aabb: local.transform(world_mat),
        }),
        draw(&source(), world_mat, MixMode::default()),
        DrawCommand::PopGroup,
    ]
}

#[test]
fn blend_atop_group_matches_copy_blend_and_source_atop_composed_directly() {
    let id = Matrix3x2::identity();
    let world_mat = Matrix3x2::translation(2.0, 1.0);
    let before = replay_to_pixels(&under(), W, H, id);
    let content = source();
    for blend in [D2D1_BLEND_MODE_MULTIPLY, D2D1_BLEND_MODE_SCREEN] {
        let what = format!("group {blend:?}");
        let commands = with(under(), group(world_mat, MixMode::BlendAtop(blend)));
        let actual = replay_to_pixels(&commands, W, H, id);
        let expected = reference(
            id,
            &under(),
            content.command_list.get(),
            world_mat,
            D2D1_INTERPOLATION_MODE_LINEAR,
            blend,
        );
        all_near(&what, &actual, &expected);
        let area = read_area(
            Aabb::new(4.0, 4.0, 36.0, 16.0).transform(world_mat),
            [1.0, 0.0, 0.0, 1.0],
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D_SIZE_U {
                width: W,
                height: H,
            },
        );
        outside_unchanged(&what, &actual, &before, area);
    }
}

#[test]
fn blend_atop_group_keeps_content_and_copy_bitmaps_apart() {
    let id = Matrix3x2::identity();
    let commands = with(
        under(),
        group(
            Matrix3x2::translation(2.0, 1.0),
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        ),
    );
    let mut work = GroupWork::default();
    for _ in 0..3 {
        draw_to_pixels(W, H, id, |dc| {
            let dc6 = dc.cast().ok();
            emit(dc, dc6.as_ref(), id, &commands, &mut work);
        });
    }
    assert_eq!(work.len(), 2, "まとめの中身と描き先の写しは別の控え");
    assert_eq!(work.created(), 2, "同じ節・大きさの間は作り直さない");
}

#[test]
fn blend_atop_without_blend_draws_source_atop() {
    let id = Matrix3x2::identity();
    let content = source();
    let atop = with(
        under(),
        [draw(
            &content,
            id,
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        )],
    );
    let composite = with(
        under(),
        [draw(
            &content,
            id,
            MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_ATOP),
        )],
    );
    let actual = replay_to_pixels_without_blend(&atop, W, H, id);
    all_near("no DC6", &actual, &replay_to_pixels(&composite, W, H, id));
}

fn source_atop_commands() -> Vec<DrawCommand> {
    with(
        under(),
        [draw(
            &source(),
            Matrix3x2::identity(),
            MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_ATOP),
        )],
    )
}

fn blend_atop_commands() -> Vec<DrawCommand> {
    with(
        under(),
        [draw(
            &source(),
            Matrix3x2::identity(),
            MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        )],
    )
}

#[test]
fn target_that_is_not_a_bitmap_falls_back_to_source_atop() {
    let id = Matrix3x2::identity();
    let dc = warp_dc();
    // SAFETY: Windows API 境界。`BeginDraw` と `EndDraw` の対の中で描く。
    let list = unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        let dc6 = dc.cast().ok();
        emit(
            &dc,
            dc6.as_ref(),
            id,
            &blend_atop_commands(),
            &mut GroupWork::default(),
        );
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        list.Close().unwrap();
        list
    };
    let actual = render_list_to_pixels(&list, W, H, id);
    all_near(
        "command list target",
        &actual,
        &replay_to_pixels(&source_atop_commands(), W, H, id),
    );
}

/// `R8G8B8A8` の的（作業用の絵と形式が違うので写しが失敗する）へ描いて読み戻す。
fn replay_rgba(commands: &[DrawCommand]) -> Vec<u8> {
    let dc = warp_dc();
    let props = |options| D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_R8G8B8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    };
    let size = D2D_SIZE_U {
        width: W,
        height: H,
    };
    let row = (W * 4) as usize;
    let mut bytes = vec![0u8; row * H as usize];
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は少なくとも `pitch * H` バイトを指す。
    unsafe {
        let target = dc
            .CreateBitmap(size, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET))
            .unwrap();
        let staging = dc
            .CreateBitmap(
                size,
                None,
                0,
                &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
            )
            .unwrap();
        dc.SetTarget(&target);
        dc.BeginDraw();
        dc.Clear(None);
        let dc6 = dc.cast().ok();
        emit(
            &dc,
            dc6.as_ref(),
            Matrix3x2::identity(),
            commands,
            &mut GroupWork::default(),
        );
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        staging.CopyFromBitmap(None, &target, None).unwrap();
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging.Map(D2D1_MAP_OPTIONS_READ, &mut mapped).unwrap();
        for y in 0..H as usize {
            std::ptr::copy_nonoverlapping(
                mapped.bits.add(y * mapped.pitch as usize),
                bytes.as_mut_ptr().add(y * row),
                row,
            );
        }
        staging.Unmap().unwrap();
    }
    bytes
}

#[test]
fn failed_copy_falls_back_to_source_atop() {
    let actual = replay_rgba(&blend_atop_commands());
    let expected = replay_rgba(&source_atop_commands());
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert!((*a as i16 - *e as i16).abs() <= 1, "byte {i}: {a} vs {e}");
    }
}

#[test]
fn read_area_rounds_outward_adds_bleed_and_clips_to_the_target() {
    let size = D2D_SIZE_U {
        width: 40,
        height: 20,
    };
    let id = [1.0, 0.0, 0.0, 1.0];
    let exact = Aabb::new(4.5, 4.2, 30.1, 15.9);
    let nearest = read_area(exact, id, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, size);
    assert_eq!(nearest, px(4, 4, 31, 16));
    // にじみの余白は ceil(2 × s)・s は 1 未満なら 1。
    let linear = read_area(exact, id, D2D1_INTERPOLATION_MODE_LINEAR, size);
    assert_eq!(linear, px(2, 2, 33, 18));
    let scaled = read_area(
        exact,
        [1.5, 0.0, 0.0, 1.5],
        D2D1_INTERPOLATION_MODE_LINEAR,
        size,
    );
    assert_eq!(scaled, px(1, 1, 34, 19));
    let edge = Aabb::new(-3.0, 10.0, 45.0, 30.0);
    assert_eq!(
        read_area(edge, id, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, size),
        px(0, 10, 40, 20)
    );
    let outside = Aabb::new(50.0, 0.0, 60.0, 10.0);
    assert!(read_area(outside, id, D2D1_INTERPOLATION_MODE_LINEAR, size).is_empty());
}
