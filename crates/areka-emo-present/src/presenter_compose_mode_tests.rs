//! 世界の合成の色空間が描画面の根と画面の外の読みに届き、着せ替えで素材の色空間の宣言が届くこと（実 GPU）。

use super::*;

use areka_actor::reply_channel;
use areka_emo_compose::{AssetColorSpace, ComposeMode};
use bevy_ecs::system::SystemState;
use wintf::ecs::color::ComposeMode as RootMode;
use wintf::ecs::{SurfaceImage, SurfaceReadback};

use super::test_support::{
    bake_world, elem, gradient, make_world_with_gpu, mount_entities, paint_screen, shell_of,
    show_ok, spawn_window_with_dpi, surface,
};
use crate::gpu_atlas::tests::{gamma_step, linear_step, map_rgb};

const TARGET: TargetId = TargetId(0);
const FACE: u32 = 1000;
const SIZE: (u32, u32) = (6, 4);

fn assets(compose: ComposeMode, asset: AssetColorSpace) -> (EmoWorld, AtlasTable, Vec<u8>) {
    let page = gradient(SIZE.0, SIZE.1, 40);
    let (mut world, atlas) = bake_world(
        shell_of(vec![surface(FACE, vec![elem("p.png", 0, 0)])]),
        vec![("p.png", SIZE.0, SIZE.1, page.clone())],
    );
    world.set_compose_mode(compose);
    world.set_asset_space(asset);
    (world, atlas, page)
}

fn read_container(world: &mut World, presenter: &EmoPresenter) -> Vec<u8> {
    let (surface_entity, _) = mount_entities(presenter, TARGET);
    let mut state = SystemState::<SurfaceReadback>::new(world);
    match state
        .get(world)
        .expect("SurfaceReadback")
        .read_all(surface_entity)
    {
        SurfaceImage::Pixels { bytes, .. } => bytes,
        SurfaceImage::Unreadable => panic!("画面の入れ物が読めない"),
    }
}

fn last_shown(presenter: &EmoPresenter) -> Vec<u8> {
    let (_, picture) = presenter.last_shown(TARGET).expect("表示済み");
    picture.expect("書き出しが描ける").bytes().to_vec()
}

fn assert_within_one(got: &[u8], want: &[u8], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(g.abs_diff(*w) <= 1, "{what}: byte {i}: got {g} want {w}");
    }
}

fn shown(compose: ComposeMode, asset: AssetColorSpace) -> (World, EmoPresenter, Entity, Vec<u8>) {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (emo_world, atlas, page) = assets(compose, asset);
    presenter.attach_target(TARGET, window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, TARGET, FACE);
    paint_screen(&mut world);
    (world, presenter, window, page)
}

#[test]
fn an_f16_world_puts_f16_on_the_surface_root_only_and_draws_into_f16_containers() {
    let (mut world, presenter, window, page) = shown(ComposeMode::F16, AssetColorSpace::Srgb);
    let (surface_entity, slot) = mount_entities(&presenter, TARGET);
    assert_eq!(
        world.get::<RootMode>(surface_entity),
        Some(&RootMode::F16),
        "描画面の根"
    );
    assert_eq!(world.get::<RootMode>(window), None, "窓には付けない");
    assert_eq!(world.get::<RootMode>(slot), None, "文字層の席には付けない");

    assert!(
        map_rgb(&page, linear_step)
            .iter()
            .zip(&page)
            .any(|(a, b)| a.abs_diff(*b) > 1),
        "場面が 8 ビットの入れ物に描いたガンマを外した葉を見分ける"
    );
    assert_within_one(
        &read_container(&mut world, &presenter),
        &page,
        "画面の入れ物",
    );
    assert_within_one(&last_shown(&presenter), &page, "画面の外の読み");
}

#[test]
fn a_u8_world_puts_u8_on_the_surface_root_and_keeps_the_page_bytes() {
    let (mut world, presenter, _, page) = shown(ComposeMode::U8, AssetColorSpace::Srgb);
    let (surface_entity, _) = mount_entities(&presenter, TARGET);
    assert_eq!(world.get::<RootMode>(surface_entity), Some(&RootMode::U8));
    assert_eq!(read_container(&mut world, &presenter), page, "画面の入れ物");
    assert_eq!(last_shown(&presenter), page, "画面の外の読み");
}

#[test]
fn replacing_the_shell_carries_the_new_asset_space_to_the_new_root() {
    let (mut world, mut presenter, _, _) = shown(ComposeMode::F16, AssetColorSpace::Srgb);
    let (emo_world, atlas, page) = assets(ComposeMode::U8, AssetColorSpace::Linear);
    let (tx, rx) = reply_channel::<PresentOutcome>();
    presenter.apply(
        &mut world,
        PresentCommand::ReplaceTarget {
            target: TARGET,
            emo_world: Box::new(emo_world),
            atlas,
            author_dpi: 96,
            show: Some((FACE, BindSet::default())),
            reply: Some(tx),
        },
    );
    assert!(
        matches!(
            rx.recv_timeout(std::time::Duration::from_secs(10)),
            Ok(Ok(()))
        ),
        "置き換えは Ok を返す"
    );
    paint_screen(&mut world);

    let (surface_entity, _) = mount_entities(&presenter, TARGET);
    assert_eq!(world.get::<RootMode>(surface_entity), Some(&RootMode::U8));
    let regammaed = map_rgb(&page, gamma_step);
    assert_within_one(
        &read_container(&mut world, &presenter),
        &regammaed,
        "画面の入れ物",
    );
    assert_within_one(&last_shown(&presenter), &regammaed, "画面の外の読み");
}

fn balloon_container(compose: ComposeMode) -> (RootMode, Vec<u8>, Vec<u8>) {
    use crate::balloon::test_support::TempDir;
    use crate::shell_target::test_support::insert_solid;

    let dir = TempDir::new();
    dir.write(crate::balloon::DESCRIPT_TXT, "use_self_alpha,1\n");
    dir.touch("balloons0.png");
    let mut dec = areka_emo_atlas::MemoryDecoder::new();
    insert_solid(
        &mut dec,
        dir.path(),
        "balloons0.png",
        (3, 2),
        [10, 20, 30, 255],
    );
    let (emo_world, atlas) =
        crate::build_balloon_target(dir.path(), &dec, 0, compose).expect("バルーンを組める");

    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    presenter.attach_target(TARGET, window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, TARGET, 0);
    paint_screen(&mut world);
    let (surface_entity, _) = mount_entities(&presenter, TARGET);
    (
        *world.get::<RootMode>(surface_entity).expect("描画面の根"),
        read_container(&mut world, &presenter),
        last_shown(&presenter),
    )
}

#[test]
fn an_f16_balloon_is_drawn_into_f16_containers_on_screen_and_off_screen() {
    let (mode, u8_container, _) = balloon_container(ComposeMode::U8);
    assert_eq!(mode, RootMode::U8);
    assert!(
        map_rgb(&u8_container, linear_step)
            .iter()
            .zip(&u8_container)
            .any(|(a, b)| a.abs_diff(*b) > 1),
        "場面が 8 ビットの入れ物に描いたガンマを外した葉を見分ける"
    );

    let (mode, container, export) = balloon_container(ComposeMode::F16);
    assert_eq!(mode, RootMode::F16, "バルーンの描画面の根");
    assert_within_one(&container, &u8_container, "バルーンの画面の入れ物");
    assert_within_one(&export, &u8_container, "バルーンの画面の外の読み");
}
