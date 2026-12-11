//! 写しの効果の列とガンマを外す・かける列を、全 256 段で color.rs の計算と比べる（WARP）。

use super::color::{
    ComposeMode, f16_to_f32, intermediate_format, linear_to_srgb, prepare_dc, srgb_to_linear,
};
use super::color_effects::{PresentChain, degamma_image, regamma_image};
use super::composite::create_bitmap;
use super::visual::emit_test_support::warp_dc;
use crate::bindings::*;
use crate::bindings::{D2D_RECT_F, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER};
use windows_core::Interface;

const W: u32 = 256;
const F16_FORMAT: crate::bindings::DXGI_FORMAT = intermediate_format(ComposeMode::F16);

fn f16_ulp(v: f32) -> f32 {
    let v = v.abs();
    if v < 2f32.powi(-14) {
        2f32.powi(-24)
    } else {
        2f32.powi(v.log2().floor() as i32 - 10)
    }
}

/// 画素 x にガンマの値 x/255 を α 掛け済みで置いた 256×1 の f16 の絵と、置かれた値。
fn gamma_strip(dc: &ID2D1DeviceContext, alpha: f32) -> (ID2D1Bitmap1, Vec<f32>) {
    value_strip(dc, alpha, |x| x as f32 / 255.0)
}

/// 画素 x に value(x) を α 掛け済みで置いた 256×1 の f16 の絵と、置かれた値。
fn value_strip(
    dc: &ID2D1DeviceContext,
    alpha: f32,
    value: impl Fn(u32) -> f32,
) -> (ID2D1Bitmap1, Vec<f32>) {
    let strip = create_bitmap(dc, (W, 1), F16_FORMAT, D2D1_BITMAP_OPTIONS_TARGET).unwrap();
    // SAFETY: Windows API 境界。dc と strip は生きている。
    unsafe {
        dc.SetTarget(&strip);
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        for x in 0..W {
            let v = value(x);
            let brush = dc
                .CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: v,
                        g: v,
                        b: v,
                        a: alpha,
                    },
                    None,
                )
                .unwrap();
            let r = D2D_RECT_F {
                left: x as f32,
                top: 0.0,
                right: x as f32 + 1.0,
                bottom: 1.0,
            };
            dc.FillRectangle(&r, &brush);
        }
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None::<&ID2D1Image>);
    }
    let image: ID2D1Image = strip.cast().unwrap();
    let values = draw_and_read(dc, &image).iter().map(|p| p[0]).collect();
    (strip, values)
}

/// 絵を 256×1 の f16 の的へそのまま描き、画素を f32 で読む。
fn draw_and_read(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Vec<[f32; 4]> {
    let target = create_bitmap(dc, (W, 1), F16_FORMAT, D2D1_BITMAP_OPTIONS_TARGET).unwrap();
    let staging = create_bitmap(
        dc,
        (W, 1),
        F16_FORMAT,
        D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    )
    .unwrap();
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は少なくとも 1 行＝幅×8 バイトを指す。
    unsafe {
        dc.SetTarget(&target);
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        dc.DrawImage(
            image,
            None,
            None,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        dc.EndDraw(None, None).ok().unwrap();
        dc.SetTarget(None::<&ID2D1Image>);
        staging.CopyFromBitmap(None, &target, None).ok().unwrap();
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging
            .Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
            .ok()
            .unwrap();
        let row = std::slice::from_raw_parts(mapped.bits, W as usize * 8);
        let px = row
            .as_chunks::<8>()
            .0
            .iter()
            .map(|p| [0, 2, 4, 6].map(|i| f16_to_f32(u16::from_le_bytes([p[i], p[i + 1]]))))
            .collect();
        staging.Unmap().ok().unwrap();
        px
    }
}

fn new_dc() -> ID2D1DeviceContext {
    let dc = warp_dc();
    prepare_dc(&dc, ComposeMode::F16);
    dc
}

fn assert_within_ulp(got: &[[f32; 4]], expected: impl Fn(usize) -> f32) {
    for (x, p) in got.iter().enumerate() {
        let e = expected(x);
        let tol = f16_ulp(e);
        for (c, &v) in p[..3].iter().enumerate() {
            assert!(
                (v - e).abs() <= tol,
                "x={x} c={c}: got {v}, expected {e} (tol {tol})"
            );
        }
        assert_eq!(p[3], 1.0, "x={x} α");
    }
}

/// α と倍率で割ってガンマをかけ 8 ビットへ丸めると全段が元の段（x）とバイトで同じで、
/// 置いた f16 の値（input）の srgb_to_linear×α×倍率 からの絶対差が bound 以下。
/// ColorManagement は WARP で表の近似のため f16 の 1 ULP より粗い（暗い段で最大 16 ULP）。
fn assert_steps_within_abs(
    name: &str,
    input: &[f32],
    got: &[[f32; 4]],
    alpha: f32,
    scale: f32,
    bound: f32,
) {
    let mut max = 0f32;
    for (x, p) in got.iter().enumerate() {
        let e = srgb_to_linear(input[x] / alpha) * alpha * scale;
        for (c, &v) in p[..3].iter().enumerate() {
            let back = (linear_to_srgb(v / (alpha * scale)).clamp(0.0, 1.0) * 255.0).round();
            assert_eq!(back as usize, x, "x={x} c={c}: got {v}");
            max = max.max((v - e).abs());
        }
        assert_eq!(p[3], alpha, "x={x} α");
    }
    println!("{name}: max abs diff {max:.3e} (bound {bound:.3e})");
    assert!(max <= bound, "{name}: max abs diff {max} > {bound}");
}

fn present_strip(mode: ComposeMode, white_scale: f32) -> (Vec<f32>, Vec<[f32; 4]>) {
    let dc = new_dc();
    let (strip, input) = gamma_strip(&dc, 1.0);
    let mut chain = PresentChain::new(&dc, mode).expect("写しの列");
    let out = chain.image(&strip, white_scale).expect("写しの絵");
    (input, draw_and_read(&dc, out))
}

#[test]
fn srgb_present_scale_one_round_trips_steps_within_abs_bound() {
    let (input, got) = present_strip(ComposeMode::U8, 1.0);
    assert_steps_within_abs("srgb_present_scale_one", &input, &got, 1.0, 1.0, 1e-3);
}

#[test]
fn srgb_present_scale_three_round_trips_steps_within_abs_bound() {
    let (input, got) = present_strip(ComposeMode::U8, 3.0);
    assert_steps_within_abs(
        "srgb_present_scale_three",
        &input,
        &got,
        1.0,
        3.0,
        1e-3 * 3.0,
    );
}

#[test]
fn linear_present_only_scales_white_within_one_ulp() {
    let (input, got) = present_strip(ComposeMode::F16, 3.0);
    assert_within_ulp(&got, |x| input[x] * 3.0);
}

fn degamma_strip(alpha: f32) -> (Vec<f32>, Vec<[f32; 4]>) {
    let dc = new_dc();
    let (strip, input) = gamma_strip(&dc, alpha);
    let image: ID2D1Image = strip.cast().unwrap();
    let out = degamma_image(&dc, &image).expect("ガンマを外す列");
    (input, draw_and_read(&dc, out.get()))
}

#[test]
fn degamma_round_trips_steps_within_abs_bound() {
    let (input, got) = degamma_strip(1.0);
    assert_steps_within_abs("degamma", &input, &got, 1.0, 1.0, 1e-3);
}

#[test]
fn degamma_keeps_premultiplied_half_alpha_band() {
    let (input, got) = degamma_strip(0.5);
    assert_steps_within_abs("degamma_half_alpha", &input, &got, 0.5, 1.0, 1e-3 * 0.5);
}

/// 線形の値 srgb_to_linear(x/255) にガンマをかけ、α で割って 8 ビットへ丸めた値が、
/// 置いた f16 の値の CPU の linear_to_srgb の丸めから 1 段以内で、α は変わらない。
fn assert_regamma_within_one_step(input: &[f32], got: &[[f32; 4]], alpha: f32) {
    for (x, p) in got.iter().enumerate() {
        let cpu = (linear_to_srgb(input[x] / alpha).clamp(0.0, 1.0) * 255.0).round();
        for (c, &v) in p[..3].iter().enumerate() {
            let gpu = ((v / alpha).clamp(0.0, 1.0) * 255.0).round();
            assert!(
                (gpu - cpu).abs() <= 1.0,
                "x={x} c={c}: gpu {gpu} cpu {cpu} (got {v})"
            );
        }
        assert_eq!(p[3], alpha, "x={x} α");
    }
}

fn regamma_strip(alpha: f32) -> (Vec<f32>, Vec<[f32; 4]>) {
    let dc = new_dc();
    let (strip, input) = value_strip(&dc, alpha, |x| srgb_to_linear(x as f32 / 255.0));
    let image: ID2D1Image = strip.cast().unwrap();
    let out = regamma_image(&dc, &image).expect("ガンマをかける列");
    (input, draw_and_read(&dc, out.get()))
}

#[test]
fn regamma_rounds_within_one_step_of_cpu() {
    let (input, got) = regamma_strip(1.0);
    assert_regamma_within_one_step(&input, &got, 1.0);
}

#[test]
fn regamma_keeps_premultiplied_half_alpha_band() {
    let (input, got) = regamma_strip(0.5);
    assert_regamma_within_one_step(&input, &got, 0.5);
}
