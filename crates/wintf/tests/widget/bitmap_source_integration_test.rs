//! BitmapSource 画像読み込み統合テスト
//!
//! - test_8x8_rgba.png（αチャネル付き）の正常読み込み確認
//! - test_8x8_rgb.bmp（αなし）のPBGRA32変換確認
//! - invalid.binのエラーハンドリング確認

use std::path::Path;

use windows_core::{GUID, Result};
use wintf::com::shared::WICBitmapSource;
use wintf::ecs::widget::bitmap_source::WicCore;

use super::common::{test_asset_path, with_com_initialized};
use crate::bindings::{IWICBitmapSource, IWICImagingFactory2};

fn load_bitmap_source(wic_core: &WicCore, path: &Path) -> Result<(WICBitmapSource, bool)> {
    wintf::ecs::widget::bitmap_source::systems::load_bitmap_source(
        wic_core.factory().as_interface::<IWICImagingFactory2>(),
        path,
    )
}

// ============================================================
// PNG画像読み込みテスト（αチャネル付き）
// ============================================================

#[test]
fn test_load_png_with_alpha() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("test_8x8_rgba.png");

        let result = load_bitmap_source(&wic_core, &path);
        assert!(
            result.is_ok(),
            "PNG loading should succeed: {:?}",
            result.err()
        );

        let (source, _has_alpha) = result.unwrap();

        let (width, height) = get_bitmap_size(&source);
        assert_eq!(width, 8, "width should be 8");
        assert_eq!(height, 8, "height should be 8");
    });
}

#[test]
fn test_load_png_16x16() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("test_16x16_rgba.png");

        let result = load_bitmap_source(&wic_core, &path);
        assert!(
            result.is_ok(),
            "16x16 PNG loading should succeed: {:?}",
            result.err()
        );

        let (source, _has_alpha) = result.unwrap();

        let (width, height) = get_bitmap_size(&source);
        assert_eq!(width, 16, "width should be 16");
        assert_eq!(height, 16, "height should be 16");
    });
}

// ============================================================
// BMP画像読み込みテスト（αなし→PBGRA32変換）
// ============================================================

#[test]
fn test_load_bmp_without_alpha() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("test_8x8_rgb.bmp");

        let result = load_bitmap_source(&wic_core, &path);
        assert!(
            result.is_ok(),
            "BMP loading should succeed (PBGRA32 conversion): {:?}",
            result.err()
        );

        let (source, _has_alpha) = result.unwrap();

        let (width, height) = get_bitmap_size(&source);
        assert_eq!(width, 8, "width should be 8");
        assert_eq!(height, 8, "height should be 8");

        let format = get_pixel_format(&source);
        // GUID_WICPixelFormat32bppPBGRA = 6fddc324-4e03-4bfe-b185-3d77768dc910
        let expected_format = GUID::from_u128(0x6fddc324_4e03_4bfe_b185_3d77768dc910);
        assert_eq!(format, expected_format, "pixel format should be PBGRA32");
    });
}

// ============================================================
// has_alpha 判定テスト（変換前フレームの α 有無取得）
// ============================================================

#[test]
fn test_has_alpha_true_for_rgba_png() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("test_16x16_rgba.png");

        let (_source, has_alpha) =
            load_bitmap_source(&wic_core, &path).expect("RGBA PNG loading should succeed");

        assert!(
            has_alpha,
            "RGBA PNG should be detected as having an alpha channel"
        );
    });
}

#[test]
fn test_has_alpha_false_for_rgb_bmp() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("test_8x8_rgb.bmp");

        let (_source, has_alpha) =
            load_bitmap_source(&wic_core, &path).expect("RGB BMP loading should succeed");

        assert!(
            !has_alpha,
            "RGB BMP (no alpha) should be detected as NOT having an alpha channel"
        );
    });
}

// ============================================================
// 無効ファイルのエラーハンドリングテスト
// ============================================================

#[test]
fn test_load_invalid_file() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("invalid.bin");

        let result = load_bitmap_source(&wic_core, &path);
        assert!(result.is_err(), "Invalid file should fail to load");
    });
}

#[test]
fn test_load_nonexistent_file() {
    with_com_initialized(|| {
        let wic_core = WicCore::new().expect("WicCore creation failed");
        let path = test_asset_path("nonexistent_file.png");

        let result = load_bitmap_source(&wic_core, &path);
        assert!(result.is_err(), "Nonexistent file should fail to load");
    });
}

// ============================================================
// ヘルパー関数
// ============================================================

/// IWICBitmapSourceから画像サイズを取得
fn get_bitmap_size(source: &WICBitmapSource) -> (u32, u32) {
    let source: &IWICBitmapSource = source.as_interface();
    let mut width = 0u32;
    let mut height = 0u32;
    // SAFETY: 出力先は生きている局所変数。
    unsafe { source.GetSize(&mut width, &mut height) }
        .ok()
        .expect("GetSize failed");
    (width, height)
}

/// IWICBitmapSourceからピクセル形式を取得
fn get_pixel_format(source: &WICBitmapSource) -> GUID {
    let source: &IWICBitmapSource = source.as_interface();
    let mut format = GUID::zeroed();
    // SAFETY: 出力先は生きている局所変数。
    unsafe { source.GetPixelFormat(&mut format) }
        .ok()
        .expect("GetPixelFormat failed");
    format
}
