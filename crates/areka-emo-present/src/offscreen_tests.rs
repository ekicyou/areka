use super::*;

use crate::bindings::{D2D1_DEVICE_CONTEXT_OPTIONS_NONE, ID2D1DeviceContext};
use areka_emo_compose::plan::Extent;

use areka_emo_compose::{AssetColorSpace, ComposeMode};

use crate::gpu_atlas::tests::{gamma_step, linear_step, map_rgb, two_picture_atlas, warp};
use crate::presenter::test_support::{bake_world, elem, shell_of, surface};

const SURFACE: u32 = 1000;

/// 乗算済みの `w×h`。α は `alpha(x, y)`、色は座標から作って α を掛ける。
fn picture(w: u32, h: u32, salt: u8, alpha: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let a = alpha(x, y);
            let pm = |c: u32| ((c % 256) * a as u32 / 255) as u8;
            out.extend_from_slice(&[
                pm(x * 29 + salt as u32),
                pm(y * 37 + salt as u32),
                pm((x + y) * 17 + salt as u32),
                a,
            ]);
        }
    }
    out
}

/// `overlay` だけの面: 透明・半透明・不透明の列のある土台に、半透明の段のある絵が重なる。
fn overlay_only() -> (EmoWorld, AtlasTable) {
    bake_world(
        shell_of(vec![surface(
            SURFACE,
            vec![elem("a.png", 0, 0), elem("b.png", 5, 3)],
        )]),
        vec![
            (
                "a.png",
                16,
                12,
                picture(16, 12, 11, |x, y| match (x, y) {
                    (_, 0) | (15, _) => 0,
                    (0..=3, _) => 100,
                    _ => 255,
                }),
            ),
            (
                "b.png",
                9,
                7,
                picture(9, 7, 90, |x, y| [255, 200, 128, 60][((x + y) % 4) as usize]),
            ),
        ],
    )
}

fn assert_within_one(got: &ComposedSurface, want: &ComposedSurface) {
    assert_eq!(
        (got.width(), got.height()),
        (want.width(), want.height()),
        "原寸"
    );
    for (i, (g, w)) in got.bytes().iter().zip(want.bytes()).enumerate() {
        let (px, ch) = (i / 4, i % 4);
        let (x, y) = (px as u32 % want.width(), px as u32 / want.width());
        assert!(
            g.abs_diff(*w) <= 1,
            "({x},{y}) 成分 {ch}: hardware {g}・WARP {w}"
        );
    }
}

fn render(
    renderer: &mut OffscreenRenderer,
    world: &EmoWorld,
    atlas: &AtlasTable,
) -> ComposedSurface {
    renderer
        .render(
            world,
            atlas,
            SURFACE,
            &BindSet::default(),
            &PatternState::default(),
        )
        .expect("画面の外へ描く")
}

#[test]
fn hardware_overlay_only_matches_warp_within_one() {
    let (world, atlas) = overlay_only();
    let want = render(
        &mut OffscreenRenderer::warp().expect("WARP の描き手"),
        &world,
        &atlas,
    );
    assert!(
        want.bytes().chunks(4).any(|p| p[3] != 0 && p[3] != 255),
        "見本に半透明の画素がある"
    );
    assert!(
        want.bytes().chunks(4).any(|p| p[3] == 0),
        "見本に透明の画素がある"
    );
    let got = render(
        &mut OffscreenRenderer::hardware().expect("hardware の描き手"),
        &world,
        &atlas,
    );
    assert_within_one(&got, &want);
}

#[test]
fn the_same_atlas_is_uploaded_once_across_renders() {
    let (world, atlas) = overlay_only();
    let mut renderer = OffscreenRenderer::warp().expect("WARP の描き手");
    for _ in 0..2 {
        renderer
            .render(
                &world,
                &atlas,
                SURFACE,
                &BindSet::default(),
                &PatternState::default(),
            )
            .expect("画面の外へ描く");
    }
    let gpu = renderer.gpu.as_ref().expect("控え");
    assert_eq!(
        (gpu.uploads(), gpu.recordings()),
        (1, 2),
        "頁 1 枚・葉 2 つ"
    );
}

#[test]
fn a_plan_that_cannot_be_drawn_is_a_render_error_of_its_surface() {
    let mut gpu = GpuAtlas::new(&warp(), &two_picture_atlas()).expect("GpuAtlas");
    let dc = warp()
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("DC");
    // SAFETY: Windows API 境界。生きている DC の上限を読むだけ。
    let max = unsafe {
        dc.as_interface::<ID2D1DeviceContext>()
            .GetMaximumBitmapSize()
    };
    let plan = DrawPlan {
        surface_id: 7,
        base_surface: 7,
        extent: Extent { w: max + 1, h: 1 },
        origins: Vec::new(),
        item_origins: Vec::new(),
        items: Vec::new(),
    };
    let err =
        OffscreenRenderer::render_plan(&mut gpu, &plan, ComposeMode::U8, AssetColorSpace::Srgb)
            .expect_err("描けない大きさ");
    assert!(
        matches!(
            err,
            PresentError::Compose(ComposeError::Render { surface: 7, .. })
        ),
        "{err:?}"
    );
}

/// 不透明な 1 枚の絵だけの面（重ならないので、どちらの合成の色空間でも頁の値に戻る）。
fn opaque_only() -> (EmoWorld, AtlasTable, Vec<u8>) {
    let page = picture(6, 4, 40, |_, _| 255);
    let (world, atlas) = bake_world(
        shell_of(vec![surface(SURFACE, vec![elem("a.png", 0, 0)])]),
        vec![("a.png", 6, 4, page.clone())],
    );
    (world, atlas, page)
}

fn assert_bytes_within_one(got: &[u8], want: &[u8], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(g.abs_diff(*w) <= 1, "{what}: byte {i}: got {g} want {w}");
    }
}

#[test]
fn an_f16_world_is_drawn_into_an_f16_container_and_read_back_as_the_page() {
    let (mut world, atlas, page) = opaque_only();
    world.set_compose_mode(ComposeMode::F16);
    let got = render(
        &mut OffscreenRenderer::warp().expect("WARP の描き手"),
        &world,
        &atlas,
    );
    assert_bytes_within_one(got.bytes(), &page, "F16 の世界の読み戻し");
    assert!(
        map_rgb(&page, linear_step)
            .iter()
            .zip(&page)
            .any(|(a, b)| a.abs_diff(*b) > 1),
        "場面が 8 ビットの入れ物に描いたガンマを外した葉を見分ける"
    );
}

#[test]
fn a_linear_asset_in_a_u8_world_is_regammaed_off_screen() {
    let (mut world, atlas, page) = opaque_only();
    world.set_asset_space(AssetColorSpace::Linear);
    let got = render(
        &mut OffscreenRenderer::warp().expect("WARP の描き手"),
        &world,
        &atlas,
    );
    assert_bytes_within_one(got.bytes(), &map_rgb(&page, gamma_step), "Linear・U8");
}
