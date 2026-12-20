//! 入れ物の使い回し（WARP）。大きさが変わっても絵は伸びる回だけ作り、1×1 の写し先は作り直さない。
//! 使い回した入れ物の合成・読み・写しは、同じ大きさの作りたての入れ物とバイトで一致する。

use super::composite::SurfaceComposite;
use super::composite_damage_tests::item;
use super::visual::Visual;
use super::visual::emit_test_support::*;
use super::visual::*;
use crate::bindings::*;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use windows_numerics::Matrix3x2;

const SMALL: (u32, u32) = (20, 20);
/// 木を描く拡大（16×16 の木が 40×40 になり、SMALL の外へはみ出す）。
const SCALE: f32 = 2.5;

fn scale(s: f32) -> Matrix3x2 {
    Matrix3x2 {
        m11: s,
        m22: s,
        ..Matrix3x2::identity()
    }
}

/// 16×16 の根の下に青 (2,2) と、描き先を読んで混ぜる赤 (8,8)（右下へはみ出す）。
fn tree_commands_with_read(world: &mut World) -> Vec<DrawCommand> {
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, 16.0, 16.0)))
        .id();
    item(world, root, 2.0, 2.0, BLUE);
    let red = VisualDrawContent {
        mix_mode: MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY),
        ..solid(rect(0.0, 0.0, 8.0, 8.0), RED)
    };
    world.spawn((
        Visual::default(),
        at(8.0, 8.0, 8.0, 8.0),
        red,
        ChildOf(root),
    ));
    tree_commands(world, root, None)
}

fn bitmap_size(comp: &SurfaceComposite) -> (u32, u32) {
    // SAFETY: 生きている絵の大きさを読むだけ。
    let s = unsafe { comp.bitmap().GetPixelSize() };
    (s.width, s.height)
}

#[test]
fn bitmap_is_made_only_when_the_size_grows_and_staging_is_never_remade() {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (16, 16)).unwrap();
    let staging = comp.staging();
    // 前の絵を持ったまま比べる（番地の使い回しで同じに見えない）。
    let mut made = vec![comp.bitmap().clone()];
    let steps = [
        ((24, 20), true),
        ((16, 16), false),
        ((24, 20), false),
        ((16, 16), false),
        ((20, 30), true),
        ((24, 20), false),
        ((24, 30), false),
    ];
    for (size, grows) in steps {
        comp.reuse(size).unwrap();
        assert_eq!(comp.size(), size);
        let remade = made.last() != Some(comp.bitmap());
        assert_eq!(remade, grows, "{size:?} で絵を作ったか");
        if remade {
            made.push(comp.bitmap().clone());
        }
        assert_eq!(
            comp.staging(),
            staging,
            "{size:?} で 1×1 の写し先を作り直した"
        );
    }
    assert_eq!(made.len(), 3, "作った絵は初めの 1 枚と伸びた 2 回だけ");
    assert_eq!(bitmap_size(&comp), (24, 30));
}

#[test]
fn reuse_forgets_the_previous_compose() {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (40, 40)).unwrap();
    comp.compose(&dc, scale(1.0), None, &[]).unwrap();
    comp.remember(Some(Vec::new()), None, Matrix3x2::identity(), true);
    comp.mark_presented();
    comp.reuse(SMALL).unwrap();
    assert_eq!(comp.generation(), 0);
    assert!(comp.prev_entries().is_none());
    assert!(!comp.same_scale(Matrix3x2::identity()));
    assert!(!comp.presented());
}

#[test]
fn reused_composite_matches_a_fresh_one_in_compose_reads_and_copies() {
    let mut world = World::new();
    let commands = tree_commands_with_read(&mut world);
    let dc = warp_dc();
    let mut reused = SurfaceComposite::new(&dc, (40, 40)).unwrap();
    // 同じ世代の番号で前の答えを返さないかを見るため、透明な (10,10) を控えに入れておく。
    reused.compose(&dc, scale(1.0), None, &[]).unwrap();
    assert_eq!(reused.read_pixel(10, 10).unwrap(), CLEAR);
    reused.reuse(SMALL).unwrap();
    let mut fresh = SurfaceComposite::new(&dc, SMALL).unwrap();
    for comp in [&mut reused, &mut fresh] {
        comp.compose(&dc, scale(SCALE), None, &commands).unwrap();
    }
    assert_eq!(bitmap_size(&reused), (40, 40));

    let want = fresh.read_all(warp_device()).unwrap();
    assert!(want.chunks(4).any(|p| p[3] == 255), "不透明の画素が無い");
    assert_eq!(reused.read_all(warp_device()).unwrap(), want, "全体の読み");
    for y in 0..SMALL.1 {
        for x in 0..SMALL.0 {
            assert_eq!(
                reused.read_pixel(x, y).unwrap(),
                fresh.read_pixel(x, y).unwrap(),
                "1 画素の読み ({x},{y})"
            );
        }
    }

    // 写し先は入れ物の絵より大きく、描画面の外へ出した画素があれば違いに出る。
    let at = POINT { x: 3, y: 2 };
    let id = Matrix3x2::identity();
    let copy = |c: &SurfaceComposite| draw_to_linear_pixels(48, 48, id, |d| c.copy_to(d, at)).bytes;
    assert_eq!(copy(&reused), copy(&fresh), "描画面への写し");
    let inter =
        |c: &SurfaceComposite| draw_to_pixels(48, 48, id, |d| c.draw_intermediate(d, at)).bytes;
    assert_eq!(inter(&reused), inter(&fresh), "色を変えない写し");
    let part = px(4, 4, 20, 20);
    let rect_copy =
        |c: &SurfaceComposite| draw_to_linear_pixels(48, 48, id, |d| c.copy_rect_to(d, part, at));
    assert_eq!(
        rect_copy(&reused).bytes,
        rect_copy(&fresh).bytes,
        "範囲の写し"
    );
}
