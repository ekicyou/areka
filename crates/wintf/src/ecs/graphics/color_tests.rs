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
fn srgb_bytes_written_as_f16_come_back_unchanged() {
    for v in 0..=255u8 {
        let h = byte_in_f16(v);
        let a = byte_in_f16(255 - v);
        assert_eq!(
            to_bgra8(
                [h, byte_in_f16(v / 2), byte_in_f16(v / 3), a],
                BlendSpace::Srgb
            ),
            [v / 3, v / 2, v, 255 - v]
        );
    }
}

#[test]
fn srgb_clamps_out_of_range_values() {
    let over = f32_to_f16(1.5);
    let under = f32_to_f16(-0.25);
    assert_eq!(
        to_bgra8([over, under, 0, f32_to_f16(1.0)], BlendSpace::Srgb),
        [0, 0, 255, 255]
    );
}

#[test]
fn linear_regammas_before_rounding_and_keeps_alpha() {
    for v in 0..=255u8 {
        let lin = f32_to_f16(srgb_to_linear(v as f32 / 255.0));
        let out = to_bgra8([lin, lin, lin, f32_to_f16(1.0)], BlendSpace::Linear);
        assert_eq!(out, [v, v, v, 255], "step {v}");
    }
    for a in 0..=255u8 {
        let px = [f32_to_f16(0.1), 0, 0, byte_in_f16(a)];
        assert_eq!(
            to_bgra8(px, BlendSpace::Linear)[3],
            to_bgra8(px, BlendSpace::Srgb)[3]
        );
        assert_eq!(to_bgra8(px, BlendSpace::Linear)[3], a);
    }
}

#[test]
fn linear_keeps_premultiplied_relation() {
    let a = 0.5;
    let c = srgb_to_linear(0.4) * a;
    let out = to_bgra8([f32_to_f16(c), 0, 0, f32_to_f16(a)], BlendSpace::Linear);
    assert_eq!(out, [0, 0, (0.4f32 * a * 255.0).round() as u8, 128]);
    assert_eq!(
        to_bgra8([f32_to_f16(0.3), 0, 0, 0], BlendSpace::Linear),
        [0, 0, 0, 0]
    );
}

#[test]
fn rows_pack_to_width_times_four_and_skip_pitch_padding() {
    let pitch = 3 * 8 + 5;
    let mut mapped = vec![0xeeu8; pitch * 2];
    let px = |r: u8, a: u8| {
        let mut b = Vec::new();
        for c in [byte_in_f16(r), 0, 0, byte_in_f16(a)] {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b
    };
    for row in 0..2 {
        for col in 0..3 {
            let off = row * pitch + col * 8;
            mapped[off..off + 8].copy_from_slice(&px((row * 3 + col) as u8 * 10, 255));
        }
    }
    let out = rows_to_bgra8(&mapped, pitch as u32, (3, 2), BlendSpace::Srgb);
    assert_eq!(out.len(), 3 * 2 * 4);
    for i in 0..6 {
        assert_eq!(&out[i * 4..i * 4 + 4], &[0, 0, i as u8 * 10, 255]);
    }
}

#[test]
fn defaults_are_srgb_at_white_one() {
    assert_eq!(BlendSpace::default(), BlendSpace::Srgb);
    assert_eq!(
        SurfaceTone::default(),
        SurfaceTone {
            blend: BlendSpace::Srgb,
            white_scale: 1.0
        }
    );
    assert_eq!(SCENE_WHITE_NITS, 80.0);
    assert_eq!(crate::ecs::color::INTERMEDIATE_FORMAT, INTERMEDIATE_FORMAT);
    let _: fn(&_) = crate::ecs::color::prepare_dc;
}
