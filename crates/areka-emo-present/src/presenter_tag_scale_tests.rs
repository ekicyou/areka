//! タグの倍率を描く・大きさ・比べ・当たりに掛けることの檻（GPU）。
//!
//! | 檻 | 固定する性質 |
//! |---|---|
//! | 書く口 | 描き直さず、変わったかを返す。未装着は断る |
//! | 横縦別に描く | 窓の大きさ・配置の倍率・倍率の記録がタグの倍率込み。同じ値の描き直しは飛ばす |
//! | 合計の上限 | 下げた値で描き、下げる前と描いた値を読める |
//! | 見えていない間 | 窓の大きさだけがタグの倍率込み |
//! | 裏返した当たり | 入れ物の α の当たりと名前が、裏返す前の同じ絵の所と一致する |

use bevy_ecs::world::World;
use wintf::ecs::{Arrangement, hit_test_entity};

use super::test_support::{
    FIVE_SHAPES, FIVE_SHAPES_MASK, gradient_with_alpha, hide_ok, load_hit_shell,
    make_world_with_gpu, mount_entities, paint_screen, screen_point, show_ok,
    spawn_window_with_dpi, straight_image,
};
use super::*;

const T: TargetId = TargetId(0);
const W: i64 = 80;
const H: i64 = 16;

fn tag(x: f64, y: f64) -> TagScale {
    TagScale::from_percent(x, y).unwrap()
}

/// 5 つの形の面（80×16）に、左右・上下とも対称でない透明の画素を混ぜたシェル。
fn holed_assets() -> (EmoWorld, AtlasTable) {
    let mask = straight_image(16, 16, |x, _| {
        if x < 8 {
            [0, 0, 255, 255]
        } else {
            [255, 0, 0, 255]
        }
    });
    let face = gradient_with_alpha(
        80,
        16,
        0x15,
        |x, y| {
            if (x * 3 + y * 5) % 7 < 2 { 0 } else { 0xFF }
        },
    );
    load_hit_shell(FIVE_SHAPES, (80, 16, face), vec![(FIVE_SHAPES_MASK, mask)])
}

fn shown(dpi: u16, assets: (EmoWorld, AtlasTable)) -> (World, EmoPresenter) {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, dpi);
    let (emo_world, atlas) = assets;
    presenter.attach_target(T, window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, T, 0);
    presenter.take_scale_changes();
    presenter.take_pending_resize(T);
    (world, presenter)
}

fn layout_scale(world: &World, presenter: &EmoPresenter) -> (f32, f32) {
    let a = world
        .get::<Arrangement>(mount_entities(presenter, T).0)
        .expect("描画面の持ち主に配置がある");
    (a.scale.x, a.scale.y)
}

/// client 物理 px の（入れ物の α が当たるか, 名前, 縮約した点）。
fn probe(
    world: &World,
    presenter: &EmoPresenter,
    x: i64,
    y: i64,
) -> (bool, Option<String>, (i64, i64)) {
    let surface = mount_entities(presenter, T).0;
    let alpha = hit_test_entity(
        world,
        surface,
        screen_point(world, surface, x as u32, y as u32),
    );
    let hit = presenter.hit_region_client(world, T, x, y);
    (alpha, hit.region.map(str::to_owned), hit.surface_point)
}

#[test]
fn writing_the_tag_scale_does_not_redraw_and_unattached_is_refused() {
    let (world, mut presenter) = shown(96, holed_assets());
    let before = layout_scale(&world, &presenter);

    assert!(presenter.set_target_tag_scale(T, tag(200.0, 50.0)));
    assert!(!presenter.set_target_tag_scale(T, tag(200.0, 50.0)));
    assert_eq!(presenter.target_tag_scale(T), tag(200.0, 50.0));
    assert_eq!(layout_scale(&world, &presenter), before);
    assert_eq!(presenter.target_physical_size(T), Some((80, 16)));
    assert!(presenter.take_scale_changes().is_empty());

    assert!(!presenter.set_target_tag_scale(TargetId(9), tag(50.0, 50.0)));
    assert_eq!(presenter.target_tag_scale(TargetId(9)), TagScale::ONE);
}

#[test]
fn tag_scale_sizes_the_window_and_layout_per_axis_and_skips_the_same_redraw() {
    let (mut world, mut presenter) = shown(96, holed_assets());
    presenter.set_target_tag_scale(T, tag(200.0, 50.0));

    assert_eq!(presenter.refresh_scale(&mut world, T), Some((160, 8)));
    assert_eq!(presenter.target_physical_size(T), Some((160, 8)));
    assert_eq!(layout_scale(&world, &presenter), (2.0, 0.5));
    assert_eq!(
        presenter.take_scale_changes(),
        vec![ScaleChange {
            target: T,
            before: Some(AppliedScale {
                ratio: ScaleRatio::ONE,
                dpi_x: Some(96),
                tag: TagScale::ONE,
            }),
            after: AppliedScale {
                ratio: ScaleRatio::ONE,
                dpi_x: Some(96),
                tag: tag(200.0, 50.0),
            },
        }]
    );

    assert_eq!(presenter.refresh_scale(&mut world, T), None);
    assert!(presenter.take_scale_changes().is_empty());

    presenter.set_target_tag_scale(T, TagScale::ONE);
    assert_eq!(presenter.refresh_scale(&mut world, T), Some((80, 16)));
    assert_eq!(layout_scale(&world, &presenter), (1.0, 1.0));
}

#[test]
fn total_cap_lowers_the_drawn_tag_and_reports_both_values() {
    let (mut world, mut presenter) = shown(192, holed_assets());
    presenter.set_target_tag_scale(T, tag(300.0, 100.0));

    assert_eq!(presenter.refresh_scale(&mut world, T), Some((320, 32)));
    assert_eq!(
        presenter.tag_scale_capped(T),
        Some((tag(300.0, 100.0), tag(200.0, 100.0)))
    );
    assert_eq!(layout_scale(&world, &presenter), (4.0, 2.0));

    presenter.set_target_tag_scale(T, tag(150.0, 100.0));
    assert_eq!(presenter.refresh_scale(&mut world, T), Some((240, 32)));
    assert_eq!(presenter.tag_scale_capped(T), None);
}

#[test]
fn hidden_target_sizes_only_the_window_with_the_tag_scale() {
    let (mut world, mut presenter) = shown(96, holed_assets());
    hide_ok(&mut presenter, &mut world, T);
    presenter.set_target_tag_scale(T, tag(-200.0, 100.0));

    assert_eq!(presenter.resize_hidden(&world, T), Some((160, 16)));
    assert_eq!(presenter.target_physical_size(T), Some((160, 16)));
    assert_eq!(layout_scale(&world, &presenter), (1.0, 1.0));
}

#[test]
fn flipped_window_hits_the_same_part_of_the_picture_as_before_the_flip() {
    let (mut world, presenter) = shown(96, holed_assets());
    paint_screen(&mut world);
    let mut want = Vec::new();
    for y in 0..H {
        for x in 0..W {
            let (alpha, name, point) = probe(&world, &presenter, x, y);
            assert_eq!(point, (x, y));
            want.push((alpha, name));
        }
    }
    assert!(want.iter().any(|(a, _)| !a), "透明の画素がある");
    for name in ["R", "B", "E", "C", "P"] {
        assert!(
            want.iter().any(|(_, n)| n.as_deref() == Some(name)),
            "{name}"
        );
    }

    for (tx, ty) in [(-1_i64, 1_i64), (1, -1), (-2, -2)] {
        let (mut world, mut presenter) = shown(96, holed_assets());
        presenter.set_target_tag_scale(T, tag(100.0 * tx as f64, 100.0 * ty as f64));
        let (mx, my) = (tx.abs(), ty.abs());
        assert_eq!(
            presenter.refresh_scale(&mut world, T),
            (mx != 1 || my != 1).then_some(((W * mx) as u32, (H * my) as u32))
        );
        assert_eq!(
            presenter.target_physical_size(T),
            Some(((W * mx) as u32, (H * my) as u32))
        );
        paint_screen(&mut world);
        for cy in 0..H * my {
            for cx in 0..W * mx {
                let sx = if tx < 0 { W - 1 - cx / mx } else { cx / mx };
                let sy = if ty < 0 { H - 1 - cy / my } else { cy / my };
                let (alpha, name, point) = probe(&world, &presenter, cx, cy);
                let at = format!("tag ({tx},{ty}) client ({cx},{cy}) surface ({sx},{sy})");
                assert_eq!(point, (sx, sy), "{at}");
                assert_eq!((alpha, name), want[(sy * W + sx) as usize], "{at}");
            }
        }
    }
}

#[test]
fn hidden_target_reports_the_cap_with_the_window_size() {
    let (mut world, mut presenter) = shown(192, holed_assets());
    hide_ok(&mut presenter, &mut world, T);
    presenter.set_target_tag_scale(T, tag(300.0, 100.0));

    assert_eq!(presenter.resize_hidden(&world, T), Some((320, 32)));
    assert_eq!(
        presenter.tag_scale_capped(T),
        Some((tag(300.0, 100.0), tag(200.0, 100.0)))
    );

    presenter.set_target_tag_scale(T, tag(150.0, 100.0));
    assert_eq!(presenter.resize_hidden(&world, T), Some((240, 32)));
    assert_eq!(presenter.tag_scale_capped(T), None);
}

#[test]
fn text_slot_view_takes_a_uniform_tag_scale() {
    let (mut world, mut presenter) = shown(96, holed_assets());
    presenter.set_target_tag_scale(T, tag(150.0, 150.0));
    presenter.refresh_scale(&mut world, T);

    let view = presenter.text_slot_view(T).expect("表示が成立している");
    assert_eq!(view.scale(), 1.5);
    assert_eq!(view.physical_size(), (120, 24));
    assert_eq!(view.surface_size(), (80, 16));
}

/// 0 の軸の窓は文字も描かないので、文字の層へは 0 の倍率を渡さない（文字の層は 0 を警告して 1 へ戻す）。
#[test]
fn text_slot_view_keeps_k_while_an_axis_is_zero() {
    let (mut world, mut presenter) = shown(192, holed_assets());
    presenter.set_target_tag_scale(T, tag(0.0, 0.0));
    presenter.refresh_scale(&mut world, T);

    let view = presenter.text_slot_view(T).expect("表示が成立している");
    assert_eq!(view.scale(), 2.0);
    assert_eq!(view.physical_size(), (1, 1));
}
