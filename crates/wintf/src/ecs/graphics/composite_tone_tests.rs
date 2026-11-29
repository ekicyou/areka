//! 入れ物の形式・尺度と白の倍率・色を変えない描き・8 ビットへの直し（WARP）。

use super::color::{BlendSpace, INTERMEDIATE_FORMAT, SurfaceTone};
use super::composite::SurfaceComposite;
use super::visual::emit_test_support::*;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows_numerics::Matrix3x2;

/// 半透明の緑（α 128/255・α 掛け済みで 128）を 2×2 の (1,1) に置く 4×4 の入れ物。
fn composed() -> SurfaceComposite {
    let dc = warp_dc();
    let mut comp = SurfaceComposite::new(&dc, (4, 4)).expect("入れ物");
    let list = solid(
        D2D_RECT_F {
            left: 1.0,
            top: 1.0,
            right: 3.0,
            bottom: 3.0,
        },
        [0, 255, 0, 128],
    )
    .command_list;
    comp.compose(&dc, Matrix3x2::identity(), Some(&list), &[])
        .expect("合成");
    comp
}

#[test]
fn container_is_intermediate_format() {
    let comp = composed();
    // SAFETY: 生きている絵の形式を読むだけ。
    let format = unsafe { comp.bitmap().GetPixelFormat() }.format;
    assert_eq!(format, INTERMEDIATE_FORMAT);
}

#[test]
fn reads_convert_f16_to_gamma_bytes() {
    let comp = composed();
    assert_eq!(comp.read_pixel(1, 1).unwrap(), [0, 128, 0, 128]);
    assert_eq!(comp.read_pixel(0, 0).unwrap(), CLEAR);
    let all = comp.read_all(warp_device()).unwrap();
    assert_eq!(all.len(), 4 * 4 * 4);
    for y in 0..4u32 {
        for x in 0..4u32 {
            let i = ((y * 4 + x) * 4) as usize;
            assert_eq!(all[i..i + 4], comp.read_pixel(x, y).unwrap(), "({x}, {y})");
        }
    }
}

#[test]
fn second_read_of_same_pixel_returns_cached_bytes() {
    let comp = composed();
    let first = comp.read_pixel(2, 2).unwrap();
    let reads = comp.gpu_reads();
    assert_eq!(comp.read_pixel(2, 2).unwrap(), first);
    assert_eq!(comp.gpu_reads(), reads);
}

#[test]
fn tone_defaults_to_srgb_and_follows_set_tone() {
    let mut comp = composed();
    assert_eq!(comp.tone(), SurfaceTone::default());
    let tone = SurfaceTone {
        blend: BlendSpace::Linear,
        white_scale: 2.5,
    };
    comp.set_tone(tone);
    assert_eq!(comp.tone(), tone);
}

#[test]
fn request_present_clears_presented() {
    let mut comp = composed();
    comp.mark_presented();
    assert!(comp.presented());
    comp.request_present();
    assert!(!comp.presented());
}

#[test]
fn white_scale_does_not_change_reads() {
    let mut comp = composed();
    let before = comp.read_all(warp_device()).unwrap();
    comp.set_tone(SurfaceTone {
        blend: BlendSpace::Srgb,
        white_scale: 3.0,
    });
    assert_eq!(comp.read_all(warp_device()).unwrap(), before);
}

#[test]
fn copy_to_8bit_target_gives_todays_gamma_bytes() {
    let comp = composed();
    let copied = draw_to_8bit_pixels(8, 8, |dst| comp.copy_to(dst, POINT { x: 2, y: 3 }));
    assert_eq!(copied.at(3, 4), [0, 128, 0, 128]);
    assert_eq!(copied.at(4, 5), [0, 128, 0, 128]);
    assert_eq!(copied.at(2, 3), CLEAR);
    assert_eq!(copied.at(0, 0), CLEAR);
}

#[test]
fn draw_intermediate_places_like_copy_to() {
    let comp = composed();
    let offset = POINT { x: 2, y: 3 };
    let copied = draw_to_pixels(8, 8, Matrix3x2::identity(), |dst| comp.copy_to(dst, offset));
    let drawn = draw_to_pixels(8, 8, Matrix3x2::identity(), |dst| {
        comp.draw_intermediate(dst, offset)
    });
    assert_eq!(copied.bytes, drawn.bytes);
    assert_eq!(drawn.at(3, 4), [0, 128, 0, 128]);
}
