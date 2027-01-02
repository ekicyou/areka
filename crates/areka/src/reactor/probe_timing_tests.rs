//! 通知領域の絵が読めるかの確かめ（`probe_icon`）に掛かる時間の計測。
//!
//! `AREKA_ICON_PROBE_TIMING` が無ければすぐ戻る。`samples` なら検体を作って中身を確かめるだけで終え、
//! ほかの値なら時間も測る。計測は必ず `--release` で走らせる。

use std::path::{Path, PathBuf};
use std::time::Instant;

use areka_emo_atlas::{ElementDecoder, WicDecoderArm};
use areka_reactor::probe_icon;
use image::ExtendedColorType::Rgba8;
use temp_path_kit::TempPath;

use super::icon_image::decode;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};

#[path = "../../../areka-emo-atlas/examples/common/riff.rs"]
mod riff;

use riff::{
    WEBP_DISPOSE_BACKGROUND, WEBP_FLAG_ALPHA, WEBP_FLAG_ANIMATION, WEBP_NO_BLEND, encode_vp8l,
    riff_chunk, u24,
};

const ENV: &str = "AREKA_ICON_PROBE_TIMING";
const WEBP_SIDE: u32 = 512;
const WEBP_FRAMES: u32 = 30;
const RUNS: usize = 5;

/// 透明な背景に、下位のビットを散らした色の変化で塗った円を置いた RGBA。
fn picture(side: u32, shift: u32) -> Vec<u8> {
    let half = i64::from(side / 2);
    let mut noise = 0x9E37_79B9u32 ^ shift;
    (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let (dx, dy) = (i64::from(x) - half, i64::from(y) - half);
            if dx * dx + dy * dy > half * half {
                return [0; 4];
            }
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let low = (noise & 7) as u8;
            let slope = |v: u32| (v * 240 / side) as u8 + low;
            [slope(x), slope(y), slope((x + shift) % side), 255]
        })
        .collect()
}

fn animated_webp() -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    let mut vp8x = vec![WEBP_FLAG_ANIMATION | WEBP_FLAG_ALPHA, 0, 0, 0];
    vp8x.extend_from_slice(&u24(WEBP_SIDE - 1).repeat(2));
    riff_chunk(&mut body, b"VP8X", &vp8x);
    riff_chunk(&mut body, b"ANIM", &[0; 6]);
    for frame in 0..WEBP_FRAMES {
        let mut anmf: Vec<u8> = [0, 0, WEBP_SIDE - 1, WEBP_SIDE - 1, 100]
            .into_iter()
            .flat_map(u24)
            .collect();
        anmf.push(WEBP_DISPOSE_BACKGROUND | WEBP_NO_BLEND);
        let pixels = picture(WEBP_SIDE, frame * 8);
        anmf.extend(encode_vp8l(&pixels, WEBP_SIDE, WEBP_SIDE, Rgba8));
        riff_chunk(&mut body, b"ANMF", &anmf);
    }
    let mut out = Vec::new();
    riff_chunk(&mut out, b"RIFF", &body);
    out
}

fn samples(dir: &TempPath) -> [(&'static str, PathBuf); 4] {
    let ico = dir.child("icon.ico");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(r"icon\app.ico"),
        &ico,
    )
    .unwrap();
    let png = |side: u32| {
        let path = dir.child(&format!("{side}.png"));
        image::save_buffer(&path, &picture(side, 0), side, side, Rgba8).unwrap();
        path
    };
    let webp = dir.child("animated.webp");
    std::fs::write(&webp, animated_webp()).unwrap();
    [
        ("ico", ico),
        ("png256", png(256)),
        ("webp", webp),
        ("png4096", png(4096)),
    ]
}

fn check_samples(samples: &[(&str, PathBuf); 4]) {
    let side = |path: &Path| {
        let image = decode(path).unwrap();
        (image.width, image.height)
    };
    assert_eq!(side(&samples[1].1), (256, 256));
    assert_eq!(side(&samples[2].1), (WEBP_SIDE, WEBP_SIDE));
    assert_eq!(side(&samples[3].1), (4096, 4096));
    let animation = WicDecoderArm::new()
        .unwrap()
        .probe_animation(&samples[2].1)
        .expect("the WebP sample does not animate");
    assert_eq!(animation.frame_count, WEBP_FRAMES);
}

#[test]
fn probe_time_of_four_pictures() {
    let Some(mode) = std::env::var_os(ENV).filter(|v| !v.is_empty()) else {
        return;
    };
    // SAFETY: このテストスレッドの COM の初期化。既に初期化済みでも読めるので結果は捨てる。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let dir = TempPath::under_target("icon-probe-timing");
    let samples = samples(&dir);
    for (name, path) in &samples {
        println!("{name} bytes={}", std::fs::metadata(path).unwrap().len());
    }
    if mode == "samples" {
        return check_samples(&samples);
    }
    for (name, path) in &samples {
        let runs: Vec<String> = (0..RUNS)
            .map(|_| {
                let start = Instant::now();
                let answer = probe_icon(path, decode);
                let elapsed = start.elapsed();
                answer.unwrap();
                format!("{:.3}", elapsed.as_secs_f64() * 1000.0)
            })
            .collect();
        println!("{name} ms={}", runs.join(","));
    }
}
