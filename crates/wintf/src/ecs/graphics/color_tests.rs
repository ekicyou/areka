//! 色の変換・白の倍率・f16 の読み解き・8 ビットへの直し（GPU なし）。

use super::color::*;

fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x7f_ffff;
    if v == 0.0 {
        return sign;
    }
    if exp <= 0 {
        let m = (mant | 0x80_0000) >> (14 - exp);
        let round = ((mant | 0x80_0000) >> (13 - exp)) & 1;
        return sign | (m + round) as u16;
    }
    let m = mant >> 13;
    let round = (mant >> 12) & 1;
    sign | (((exp as u32) << 10 | m) + round) as u16
}

fn byte_in_f16(v: u8) -> u16 {
    f32_to_f16(v as f32 / 255.0)
}

#[test]
fn every_8bit_step_survives_the_srgb_linear_round_trip() {
    for v in 0..=255u8 {
        let back = linear_to_srgb(srgb_to_linear(v as f32 / 255.0));
        assert_eq!((back * 255.0).round() as u8, v, "step {v}");
    }
}

#[test]
fn srgb_to_linear_follows_the_piecewise_curve() {
    assert_eq!(srgb_to_linear(0.0), 0.0);
    assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    assert!((srgb_to_linear(0.04045) - 0.04045 / 12.92).abs() < 1e-7);
    assert!((srgb_to_linear(0.5) - 0.214_041).abs() < 1e-5);
}

#[test]
fn white_scale_is_one_off_hdr_and_nits_over_80_on_hdr() {
    assert_eq!(white_scale(false, 240.0), 1.0);
    assert_eq!(white_scale(true, 80.0), 1.0);
    assert_eq!(white_scale(true, 240.0), 3.0);
}

#[test]
fn f16_representative_values_decode() {
    assert_eq!(f16_to_f32(0x0000), 0.0);
    assert_eq!(f16_to_f32(0x8000), -0.0);
    assert_eq!(f16_to_f32(0x3c00), 1.0);
    assert_eq!(f16_to_f32(0x3800), 0.5);
    assert_eq!(f16_to_f32(0xc000), -2.0);
    assert_eq!(f16_to_f32(0x0001), 2f32.powi(-24));
    assert_eq!(f16_to_f32(0x03ff), 1023.0 * 2f32.powi(-24));
    assert_eq!(f16_to_f32(0x7bff), 65504.0);
    assert_eq!(f16_to_f32(0x7c00), f32::INFINITY);
    for v in 0..=255u8 {
        let x = v as f32 / 255.0;
        let decoded = f16_to_f32(byte_in_f16(v));
        assert!(
            (decoded - x).abs() <= x.max(2f32.powi(-14)) * 2f32.powi(-11),
            "step {v}"
        );
    }
}

#[test]
fn intermediate_format_is_8bit_for_u8_and_f16_for_f16() {
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
    };
    assert_eq!(
        intermediate_format(ComposeMode::U8),
        DXGI_FORMAT_B8G8R8A8_UNORM
    );
    assert_eq!(
        intermediate_format(ComposeMode::F16),
        DXGI_FORMAT_R16G16B16A16_FLOAT
    );
}

#[test]
fn f16_regammas_before_rounding() {
    for v in 0..=255u8 {
        let lin = f32_to_f16(srgb_to_linear(v as f32 / 255.0));
        assert_eq!(
            to_bgra8([lin, lin, lin, f32_to_f16(1.0)]),
            [v, v, v, 255],
            "step {v}"
        );
    }
}

#[test]
fn f16_alpha_is_round_alpha_whatever_the_colour() {
    for a in 0..=255u8 {
        for c in [0.0, 0.1, 0.5, 1.0, 2.0] {
            let px = [f32_to_f16(c), f32_to_f16(c), 0, byte_in_f16(a)];
            assert_eq!(to_bgra8(px)[3], a, "alpha {a} colour {c}");
        }
    }
}

#[test]
fn f16_keeps_premultiplied_relation() {
    let a = 0.5;
    let c = srgb_to_linear(0.4) * a;
    let out = to_bgra8([f32_to_f16(c), 0, 0, f32_to_f16(a)]);
    assert_eq!(out, [0, 0, (0.4f32 * a * 255.0).round() as u8, 128]);
    assert_eq!(to_bgra8([f32_to_f16(0.3), 0, 0, 0]), [0, 0, 0, 0]);
}

#[test]
fn u8_rows_pack_bytes_unchanged_and_skip_pitch_padding() {
    let pitch = 3 * 4 + 5;
    let mut mapped = vec![0xeeu8; pitch * 2];
    for row in 0..2 {
        for col in 0..3 {
            let off = row * pitch + col * 4;
            let v = (row * 3 + col) as u8;
            mapped[off..off + 4].copy_from_slice(&[v, v + 40, v + 80, v + 120]);
        }
    }
    let out = rows_to_bgra8(&mapped, pitch as u32, (3, 2), ComposeMode::U8);
    assert_eq!(out.len(), 3 * 2 * 4);
    for i in 0..6u8 {
        let i4 = i as usize * 4;
        assert_eq!(&out[i4..i4 + 4], &[i, i + 40, i + 80, i + 120]);
    }
}

#[test]
fn f16_rows_pack_to_width_times_four_and_skip_pitch_padding() {
    let pitch = 3 * 8 + 5;
    let mut mapped = vec![0xeeu8; pitch * 2];
    let px = |v: u8| {
        let lin = f32_to_f16(srgb_to_linear(v as f32 / 255.0));
        let mut b = Vec::new();
        for c in [lin, 0, 0, f32_to_f16(1.0)] {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b
    };
    for row in 0..2 {
        for col in 0..3 {
            let off = row * pitch + col * 8;
            mapped[off..off + 8].copy_from_slice(&px((row * 3 + col) as u8 * 10));
        }
    }
    let out = rows_to_bgra8(&mapped, pitch as u32, (3, 2), ComposeMode::F16);
    assert_eq!(out.len(), 3 * 2 * 4);
    for i in 0..6 {
        assert_eq!(&out[i * 4..i * 4 + 4], &[0, 0, i as u8 * 10, 255]);
    }
}

#[test]
fn brush_color_is_as_is_for_u8_and_linear_rgb_for_f16() {
    use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
    let srgb = D2D1_COLOR_F {
        r: 0.5,
        g: 0.25,
        b: 1.0,
        a: 0.3,
    };
    assert_eq!(brush_color(srgb, ComposeMode::U8), srgb);
    assert_eq!(
        brush_color(srgb, ComposeMode::F16),
        D2D1_COLOR_F {
            r: srgb_to_linear(0.5),
            g: srgb_to_linear(0.25),
            b: srgb_to_linear(1.0),
            a: 0.3,
        }
    );
}

#[test]
fn defaults_are_u8_at_white_one() {
    assert_eq!(ComposeMode::default(), ComposeMode::U8);
    assert_eq!(
        SurfaceTone::default(),
        SurfaceTone {
            mode: ComposeMode::U8,
            white_scale: 1.0
        }
    );
    assert_eq!(SCENE_WHITE_NITS, 80.0);
    assert_eq!(crate::ecs::ComposeMode::default(), ComposeMode::U8);
    let _: fn(&_, ComposeMode) = crate::ecs::color::prepare_dc;
}
