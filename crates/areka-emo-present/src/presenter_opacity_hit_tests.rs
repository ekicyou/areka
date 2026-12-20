//! 不透明度と 0 の軸のタグの倍率が当たりと見え方を切ることの檻（GPU）。
//!
//! | 檻 | 固定する性質 |
//! |---|---|
//! | 0 の軸 | 絵を描かず当たりを切る。戻すと今の当たりへ戻る |
//! | 不透明度 | 窓の `Visual.opacity` に書く。0.5% 未満で当たりを切り、それ以上は全画素で今の当たり |
//! | 隠すと入切 | 不透明度を戻しても隠した窓は見えない。隠している間に切った当たりは再表示でも切れたまま |
//! | 窓の他の子 | 文字の箱と同じ形の子も切る間は窓ごと当たらない（後から挿した子も）。戻すと今の当たり |

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::world::World;
use wintf::ecs::widget::bitmap_source::AlphaMask;
use wintf::ecs::{
    AlphaMaskResource, Arrangement, HitTest, HitTestMode, LayoutScale, Offset, Size, Visual,
    hit_test, hit_test_entity,
};

use super::test_support::{
    build_target_assets, hide_ok, make_world_with_gpu, mount_entities, paint_screen, screen_point,
    show_ok, spawn_window_with_dpi,
};
use super::*;

const T: TargetId = TargetId(0);
const W: u32 = 8;
const H: u32 = 6;
const S: u32 = 1000;

fn shown() -> (World, EmoPresenter, Entity) {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (emo_world, atlas, _) = build_target_assets(W, H, 0x21);
    presenter.attach_target(T, window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, T, S);
    paint_screen(&mut world);
    (world, presenter, window)
}

fn hits(world: &World, presenter: &EmoPresenter) -> Vec<bool> {
    let surface = mount_entities(presenter, T).0;
    let mut out = Vec::new();
    for y in 0..H {
        for x in 0..W {
            out.push(hit_test_entity(
                world,
                surface,
                screen_point(world, surface, x, y),
            ));
        }
    }
    out
}

fn surface_state(world: &World, presenter: &EmoPresenter) -> (bool, HitTestMode) {
    let surface = mount_entities(presenter, T).0;
    (
        world.get::<Visual>(surface).expect("Visual").is_visible,
        world.get::<HitTest>(surface).expect("HitTest").mode,
    )
}

fn window_opacity(world: &World, window: Entity) -> f32 {
    world.get::<Visual>(window).expect("窓の Visual").opacity
}

#[test]
fn zero_axis_hides_the_picture_and_cuts_the_hit() {
    let (mut world, mut presenter, _) = shown();
    let before = hits(&world, &presenter);
    assert!(before.iter().all(|&h| h), "不透明の絵は全画素で当たる");

    for (x, y) in [(0.0, 100.0), (100.0, 0.0)] {
        presenter.set_target_tag_scale(T, TagScale::from_percent(x, y).unwrap());
        presenter.refresh_scale(&mut world, T);
        assert_eq!(
            surface_state(&world, &presenter),
            (false, HitTestMode::None),
            "({x},{y})"
        );
        assert!(presenter.target_visible(T).unwrap(), "表示の入切は替えない");
    }

    presenter.set_target_tag_scale(T, TagScale::ONE);
    presenter.refresh_scale(&mut world, T);
    paint_screen(&mut world);
    assert_eq!(
        surface_state(&world, &presenter),
        (true, HitTestMode::SurfaceAlpha)
    );
    assert_eq!(hits(&world, &presenter), before);
}

#[test]
fn opacity_cuts_the_hit_only_below_half_a_percent() {
    let (mut world, mut presenter, window) = shown();
    let before = hits(&world, &presenter);
    assert_eq!(window_opacity(&world, window), 1.0);

    assert!(presenter.set_target_opacity(&mut world, T, 0.0));
    assert!(!presenter.set_target_opacity(&mut world, T, 0.0));
    assert_eq!(window_opacity(&world, window), 0.0);
    assert_eq!(
        surface_state(&world, &presenter),
        (false, HitTestMode::None)
    );
    assert!(hits(&world, &presenter).iter().all(|&h| !h));

    presenter.set_target_opacity(&mut world, T, 0.004);
    assert_eq!(surface_state(&world, &presenter).1, HitTestMode::None);

    for opacity in [0.005, 0.01, 0.5, 1.0] {
        presenter.set_target_opacity(&mut world, T, opacity);
        paint_screen(&mut world);
        assert_eq!(window_opacity(&world, window), opacity);
        assert_eq!(
            surface_state(&world, &presenter),
            (true, HitTestMode::SurfaceAlpha),
            "{opacity}"
        );
        assert_eq!(hits(&world, &presenter), before, "{opacity}");
    }

    assert!(!presenter.set_target_opacity(&mut world, TargetId(9), 0.0));
}

#[test]
fn hiding_and_opacity_do_not_overwrite_each_other() {
    let (mut world, mut presenter, _) = shown();

    hide_ok(&mut presenter, &mut world, T);
    presenter.set_target_opacity(&mut world, T, 0.0);
    presenter.set_target_opacity(&mut world, T, 1.0);
    assert_eq!(
        surface_state(&world, &presenter),
        (false, HitTestMode::None),
        "不透明度を戻しても隠したまま"
    );

    presenter.set_target_opacity(&mut world, T, 0.0);
    show_ok(&mut presenter, &mut world, T, S);
    assert_eq!(
        surface_state(&world, &presenter),
        (false, HitTestMode::None),
        "再表示しても当たりは切れたまま"
    );

    presenter.set_target_opacity(&mut world, T, 1.0);
    assert_eq!(
        surface_state(&world, &presenter),
        (true, HitTestMode::SurfaceAlpha)
    );
}

#[test]
fn opacity_set_before_the_first_show_reaches_the_window() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (emo_world, atlas, _) = build_target_assets(W, H, 0x21);
    presenter.attach_target(T, window, emo_world, atlas, 96);

    assert!(presenter.set_target_opacity(&mut world, T, 0.0));
    show_ok(&mut presenter, &mut world, T, S);
    assert_eq!(window_opacity(&world, window), 0.0);
    assert_eq!(
        surface_state(&world, &presenter),
        (false, HitTestMode::None)
    );
}

const BOX: u32 = 4;

/// シェルの文字の箱と同じ形（窓の直接の子・全面で当たるマスク）の子を、絵の右に挿す。
fn spawn_text_box_like_child(world: &mut World, window: Entity) -> Entity {
    let mut mask = AlphaMaskResource::new();
    mask.set(AlphaMask::from_pbgra32(
        &[255; (BOX * BOX * 4) as usize],
        BOX,
        BOX,
        BOX * 4,
    ));
    let child = world
        .spawn((
            Visual::default(),
            Arrangement {
                offset: Offset {
                    x: (W + 2) as f32,
                    y: 0.0,
                },
                scale: LayoutScale::default(),
                size: Size {
                    width: BOX as f32,
                    height: BOX as f32,
                },
            },
            HitTest::alpha_mask(),
            mask,
            ChildOf(window),
        ))
        .id();
    world.flush();
    paint_screen(world);
    child
}

fn window_hit(world: &World, window: Entity, child: Entity) -> Option<Entity> {
    hit_test(world, window, screen_point(world, child, 1, 1))
}

#[test]
fn other_window_children_follow_the_hit_cut() {
    let (mut world, mut presenter, window) = shown();
    let text_box = spawn_text_box_like_child(&mut world, window);
    assert_eq!(window_hit(&world, window, text_box), Some(text_box));

    presenter.set_target_opacity(&mut world, T, 0.0);
    assert_eq!(window_hit(&world, window, text_box), None);
    assert!(!world.get::<Visual>(window).expect("窓の Visual").is_visible);

    presenter.set_target_opacity(&mut world, T, 1.0);
    assert_eq!(window_hit(&world, window, text_box), Some(text_box));

    presenter.set_target_tag_scale(T, TagScale::from_percent(0.0, 100.0).unwrap());
    presenter.refresh_scale(&mut world, T);
    assert_eq!(window_hit(&world, window, text_box), None);
    assert!(
        !world.get::<Visual>(window).expect("窓の Visual").is_visible,
        "0 の軸は窓ごと描かない"
    );

    presenter.set_target_tag_scale(T, TagScale::ONE);
    presenter.refresh_scale(&mut world, T);
    assert_eq!(window_hit(&world, window, text_box), Some(text_box));
}

#[test]
fn a_window_child_added_while_cut_stays_cut() {
    let (mut world, mut presenter, window) = shown();
    presenter.set_target_opacity(&mut world, T, 0.0);
    let text_box = spawn_text_box_like_child(&mut world, window);
    assert_eq!(window_hit(&world, window, text_box), None);

    presenter.set_target_opacity(&mut world, T, 1.0);
    assert_eq!(window_hit(&world, window, text_box), Some(text_box));
}
