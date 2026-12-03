//! `image_arm` の兄弟テスト。
//!
//! 検体（`testdata/animated/`・中身は同じフォルダの README）を本物の `image` で読み、枚数・決め手の
//! 画素・待ち時間・繰り返し回数・透明度の有無を判定する。「重ねる」指定のコマの不透明な画素だけ
//! 色 ±1 を許す（`image-webp` の重ね算の丸め）。α と「重ねない」指定のコマは完全一致。

use std::num::NonZeroU32;

use super::{delay_ms, premultiply, read_first_frame, read_frames, read_still_webp};
use crate::decode::{AnimatedImage, AnimationInfo, DecodedImage};
use crate::table::LoopCount;
use crate::test_support::{animated_sample as sample, info, pixel};

fn frames(name: &str, frame_count: u32) -> AnimatedImage {
    read_frames(&sample(name), info(frame_count), true)
        .unwrap_or_else(|e| panic!("{name} should decode: {e}"))
}

fn finite(n: u32) -> LoopCount {
    LoopCount::Finite(NonZeroU32::new(n).unwrap())
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// (x, y) の乗算済み BGRA を RGBA の順で返す。
fn rgba(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
    let [b, g, r, a] = pixel(&img.bgra, img.stride, x, y);
    [r, g, b, a]
}

/// 決め手の画素。`tol` は色だけに効く（α は完全一致）。
fn assert_px(img: &DecodedImage, x: u32, y: u32, want: [u8; 4], tol: u8, what: &str) {
    let got = rgba(img, x, y);
    let ok = got[3] == want[3] && (0..3).all(|c| got[c].abs_diff(want[c]) <= tol);
    assert!(ok, "{what} ({x},{y}): got {got:?}, want {want:?} ±{tol}");
}

fn assert_shape(anim: &AnimatedImage, count: usize, has_alpha: bool) {
    assert_eq!(anim.frames.len(), count);
    for f in &anim.frames {
        let img = &f.image;
        assert_eq!((img.width, img.height, img.stride), (8, 8, 32));
        assert_eq!(img.bgra.len(), (img.stride * img.height) as usize);
        assert_eq!(img.has_alpha, has_alpha, "all frames share has_alpha");
    }
}

fn delays(anim: &AnimatedImage) -> Vec<u32> {
    anim.frames.iter().map(|f| f.delay_ms).collect()
}

// ---- 2 形式の中身 ----

#[test]
fn basic_apng_frames_delays_loop_and_pixels() {
    let anim = frames("basic.apng", 4);
    assert_shape(&anim, 4, true);
    assert_eq!(delays(&anim), [333, 0, 70, 1]);
    assert_eq!(anim.loop_count, finite(2));

    let f = |n: usize| &anim.frames[n].image;
    // 0 番: 置き換え
    assert_px(f(0), 0, 0, RED, 0, "f0");
    assert_px(f(0), 2, 2, RED, 0, "f0");
    assert_px(f(0), 4, 0, CLEAR, 0, "f0");
    assert_px(f(0), 7, 7, CLEAR, 0, "f0");
    // 1 番: 重ねる
    assert_px(f(1), 0, 0, RED, 1, "f1");
    for (x, y) in [(4, 0), (5, 1), (7, 3)] {
        assert_px(f(1), x, y, GREEN, 1, "f1");
    }
    assert_px(f(1), 4, 4, CLEAR, 0, "f1");
    assert_px(f(1), 7, 7, CLEAR, 0, "f1");
    // 2 番: 重ねる（1 番の緑は背景へ戻った）
    assert_px(f(2), 2, 2, BLUE, 1, "f2");
    assert_px(f(2), 3, 3, BLUE, 1, "f2");
    assert_px(f(2), 0, 0, RED, 1, "f2");
    assert_px(f(2), 4, 0, CLEAR, 0, "f2");
    assert_px(f(2), 5, 1, CLEAR, 0, "f2");
    // 3 番: 置き換えで全部透明
    assert!(f(3).bgra.iter().all(|&b| b == 0), "f3 is fully clear");
}

#[test]
fn alpha_webp_frames_delays_loop_and_pixels() {
    let anim = frames("alpha.webp", 3);
    assert_shape(&anim, 3, true);
    assert_eq!(delays(&anim), [100, 0, 70]);
    assert_eq!(anim.loop_count, finite(3));

    let f = |n: usize| &anim.frames[n].image;
    // 0 番: 重ねない
    assert_px(f(0), 0, 0, RED, 0, "f0");
    assert_px(f(0), 2, 2, RED, 0, "f0");
    assert_px(f(0), 4, 0, CLEAR, 0, "f0");
    assert_px(f(0), 7, 7, CLEAR, 0, "f0");
    // 1 番: 左半分が全部透明（0 番が背景へ戻った。公開版 0.2.4 ではここが赤）
    for y in 0..8 {
        for x in 0..4 {
            assert_px(f(1), x, y, CLEAR, 0, "f1 left half");
        }
    }
    assert_px(f(1), 4, 0, CLEAR, 0, "f1");
    for (x, y) in [(4, 1), (5, 1), (7, 7)] {
        assert_px(f(1), x, y, GREEN, 1, "f1");
    }
    // 2 番
    assert_px(f(2), 2, 2, BLUE, 1, "f2");
    assert_px(f(2), 3, 3, BLUE, 1, "f2");
    assert_px(f(2), 0, 0, CLEAR, 0, "f2");
    assert_px(f(2), 4, 0, CLEAR, 0, "f2");
    assert_px(f(2), 4, 1, GREEN, 1, "f2");
    assert_px(f(2), 7, 7, GREEN, 1, "f2");
}

#[test]
fn default_image_apng_starts_with_first_animation_frame() {
    let anim = frames("default_image.apng", 2);
    assert_shape(&anim, 2, true);
    assert_eq!(delays(&anim), [100, 100]);
    assert_eq!(anim.loop_count, LoopCount::Infinite);
    assert_px(
        &anim.frames[0].image,
        0,
        0,
        RED,
        0,
        "f0 (not the black default image)",
    );
    assert_px(&anim.frames[1].image, 0, 0, GREEN, 0, "f1");
}

// ---- 透明度の有無 ----

#[test]
fn rgb_samples_have_no_alpha() {
    for name in ["rgb.apng", "rgb.webp"] {
        let anim = frames(name, 2);
        assert_shape(&anim, 2, false);
        assert_eq!(delays(&anim), [100, 100], "{name}");
        assert_eq!(anim.loop_count, LoopCount::Infinite, "{name}");
        assert_px(&anim.frames[0].image, 0, 0, WHITE, 0, name);
        assert_px(&anim.frames[0].image, 7, 7, RED, 0, name);
        assert_px(&anim.frames[1].image, 0, 0, WHITE, 0, name);
        assert_px(&anim.frames[1].image, 7, 7, BLUE, 0, name);
    }
}

#[test]
fn trns_apng_has_alpha_and_premultiplies_the_key() {
    let anim = frames("trns.apng", 2);
    assert_shape(&anim, 2, true);
    // (255,255,255,0) は乗算すると (0,0,0,0)
    assert_px(&anim.frames[0].image, 0, 0, CLEAR, 0, "f0");
    assert_px(&anim.frames[0].image, 7, 7, RED, 0, "f0");
    assert_px(&anim.frames[1].image, 7, 7, BLUE, 0, "f1");
}

// ---- 失敗 ----

#[test]
fn truncated_apng_fails_all_frames_but_reads_first() {
    let err = read_frames(&sample("truncated.apng"), info(4), true).unwrap_err();
    assert!(err.contains("frame 1"), "{err}");
    // 1 枚目だけの口は 2 枚目以降を解かないので読める
    let first = read_first_frame(&sample("truncated.apng"), info(4), true).unwrap();
    assert_px(&first, 0, 0, RED, 0, "first");
}

#[test]
fn deep16_apng_fails_both_entrances() {
    // image の APNG の読み手は 16 ビットを 1 枚目で断る。image の文言は版で変わるので、こちらの文（コマの番号）だけを見る
    for err in [
        read_frames(&sample("deep16.apng"), info(2), true).unwrap_err(),
        read_first_frame(&sample("deep16.apng"), info(2), true).unwrap_err(),
    ] {
        assert!(err.starts_with("frame 0: "), "{err}");
    }
}

#[test]
fn header_mismatch_fails() {
    let basic = sample("basic.apng");
    // 見出しより多い（4 枚目が出た）・少ない
    let more = read_frames(&basic, info(3), true).unwrap_err();
    assert!(more.contains("more frames"), "{more}");
    let fewer = read_frames(&basic, info(5), true).unwrap_err();
    assert!(fewer.contains("4 frames"), "{fewer}");
    // 寸法が違う
    let wide = AnimationInfo {
        width: 9,
        ..info(4)
    };
    for err in [
        read_frames(&basic, wide, true).unwrap_err(),
        read_first_frame(&basic, wide, true).unwrap_err(),
    ] {
        assert!(err.contains("8x8"), "{err}");
    }
}

#[test]
fn header_one_over_max_side_is_refused_before_the_first_frame() {
    // 見出しだけが正しい APNG（幅が上限 + 1・画素のデータは無い）。1 枚目を読む前に断るので、
    // 中身が読めなくても文は上限の値を書く。両方の入口が通る `open` の 1 か所で断る。
    fn crc32(bytes: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in bytes {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let body = [&kind[..], data].concat();
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    let over = crate::decode::MAX_SIDE + 1;
    let w = over.to_be_bytes();
    let mut bytes = [137u8, 80, 78, 71, 13, 10, 26, 10].to_vec();
    chunk(
        &mut bytes,
        b"IHDR",
        &[&w[..], &1u32.to_be_bytes(), &[8, 6, 0, 0, 0]].concat(),
    );
    chunk(&mut bytes, b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]);
    let fctl = [
        &[0u8; 4][..],
        &w,
        &1u32.to_be_bytes(),
        &[0; 8],
        &[0, 1, 0, 1, 0, 0],
    ]
    .concat();
    chunk(&mut bytes, b"fcTL", &fctl);
    chunk(&mut bytes, b"IDAT", &[0]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/oversize_header_{}.apng",
        std::process::id()
    ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    let wide = AnimationInfo {
        width: over,
        height: 1,
        frame_count: 2,
    };
    let errs = [
        read_frames(&path, wide, true).unwrap_err(),
        read_first_frame(&path, wide, true).unwrap_err(),
    ];
    let _ = std::fs::remove_file(&path);
    for err in errs {
        assert!(err.contains("16384"), "{err}");
    }
}

#[test]
fn non_apng_webp_and_missing_files_fail() {
    for err in [
        read_frames(&sample("two_frames.gif"), info(2), true).unwrap_err(),
        read_first_frame(&sample("two_frames.gif"), info(2), true).unwrap_err(),
    ] {
        assert!(err.contains("not an APNG or WebP"), "{err}");
    }
    assert!(read_frames(&sample("no_such_file.apng"), info(2), true).is_err());
}

// ---- 同じ答え ----

fn same(a: &DecodedImage, b: &DecodedImage) -> bool {
    (a.width, a.height, a.stride, a.has_alpha, &a.bgra)
        == (b.width, b.height, b.stride, b.has_alpha, &b.bgra)
}

#[test]
fn reading_twice_gives_the_same_answer() {
    for (name, n) in [("basic.apng", 4), ("alpha.webp", 3)] {
        let (a, b) = (frames(name, n), frames(name, n));
        assert_eq!(a.loop_count, b.loop_count, "{name}");
        assert_eq!(delays(&a), delays(&b), "{name}");
        for (fa, fb) in a.frames.iter().zip(&b.frames) {
            assert!(same(&fa.image, &fb.image), "{name}");
        }
    }
}

#[test]
fn first_frame_matches_frame_zero() {
    let cases = [
        ("basic.apng", 4),
        ("alpha.webp", 3),
        ("default_image.apng", 2),
        ("rgb.apng", 2),
        ("rgb.webp", 2),
        ("trns.apng", 2),
    ];
    for (name, n) in cases {
        let all = frames(name, n);
        let first = read_first_frame(&sample(name), info(n), true).unwrap();
        assert!(same(&first, &all.frames[0].image), "{name}");
    }
}

// ---- 換算 ----

#[test]
fn delay_rounds_half_up_and_never_panics() {
    assert_eq!(delay_ms(1000, 3), 333);
    assert_eq!(delay_ms(2000, 3), 667);
    assert_eq!(delay_ms(1, 2), 1);
    assert_eq!(delay_ms(0, 1), 0);
    assert_eq!(delay_ms(70, 1), 70);
    assert_eq!(delay_ms(5, 0), 0);
    // 分子が `u32` の上限でも答えは分子を超えない（飽和は届かない）。
    assert_eq!(delay_ms(u32::MAX, 1), u32::MAX);
}

#[test]
fn premultiply_uses_wic_rounding() {
    assert_eq!(premultiply(255, 255), 255);
    assert_eq!(premultiply(255, 0), 0);
    assert_eq!(premultiply(255, 128), 128);
    assert_eq!(premultiply(1, 127), 0);
    assert_eq!(premultiply(1, 128), 1);
    assert_eq!(premultiply(200, 100), 78);
}

/// 乗算しない読みは透明な画素の色を残す（乗算済みの読みでは 0 になる）。全コマと 1 枚目で同じ。
#[test]
fn unmultiplied_read_keeps_the_colour_of_transparent_pixels() {
    let path = sample("trns.apng");
    let straight = read_frames(&path, info(2), false).unwrap();
    for (n, f) in straight.frames.iter().enumerate() {
        assert_px(&f.image, 0, 0, [255, 255, 255, 0], 0, &format!("f{n}"));
        assert_px(&f.image, 7, 7, [RED, BLUE][n], 0, &format!("f{n}"));
    }
    let first = read_first_frame(&path, info(2), false).unwrap();
    assert_eq!(first.bgra, straight.frames[0].image.bgra);
    let premultiplied = read_frames(&path, info(2), true).unwrap();
    assert_px(
        &premultiplied.frames[1].image,
        0,
        0,
        CLEAR,
        0,
        "premultiplied f1",
    );
}

// ---- 動かない WebP ----

fn still(name: &str, premultiplied: bool) -> DecodedImage {
    read_still_webp(&sample(name), premultiplied)
        .unwrap_or_else(|| panic!("{name} is WebP"))
        .unwrap_or_else(|e| panic!("{name} should decode: {e}"))
}

#[test]
fn still_webp_reader_ignores_non_webp_contents() {
    // 名前が .png でも .webp でも、中身が WebP でなければ見ない
    for name in [
        "still_alpha.png",
        "basic.apng",
        "two_frames.gif",
        "no_such_file.webp",
    ] {
        assert!(read_still_webp(&sample(name), true).is_none(), "{name}");
    }
}

#[test]
fn still_alpha_webp_has_alpha_and_both_multiplications() {
    let img = still("still_alpha.webp", true);
    assert_eq!((img.width, img.height, img.stride), (8, 8, 32));
    assert_eq!(img.bgra.len(), 8 * 32);
    assert!(img.has_alpha);
    assert_px(&img, 0, 0, RED, 0, "premultiplied");
    assert_px(&img, 7, 0, [0, 128, 0, 128], 0, "premultiplied");
    assert_px(&img, 7, 7, CLEAR, 0, "premultiplied");

    let straight = still("still_alpha.webp", false);
    assert!(straight.has_alpha);
    assert_px(&straight, 0, 0, RED, 0, "straight");
    assert_px(&straight, 7, 0, [0, 255, 0, 128], 0, "straight");
    assert_px(&straight, 7, 7, CLEAR, 0, "straight");
}

#[test]
fn still_rgb_webp_has_no_alpha_and_is_opaque() {
    let img = still("still_rgb.webp", true);
    assert!(!img.has_alpha);
    assert!(img.bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
    assert_px(&img, 0, 0, WHITE, 0, "rgb");
    assert_px(&img, 7, 7, BLUE, 0, "rgb");
}

#[test]
fn animated_webp_gives_its_first_frame() {
    let img = still("single.webp", true);
    assert_eq!((img.width, img.height), (8, 8));
    assert_px(&img, 0, 0, RED, 0, "single");
    let first = read_first_frame(&sample("alpha.webp"), info(3), true).unwrap();
    assert!(same(&still("alpha.webp", true), &first));
}

#[test]
fn still_webp_over_max_side_is_refused_before_reading() {
    // VP8X の画面の寸法だけが上限を越え、中身の VP8L は見出しだけ。読む前に断れば文は上限の文になる
    let over = crate::decode::MAX_SIDE + 1;
    let mut vp8x = vec![0u8; 4];
    vp8x.extend_from_slice(&(over - 1).to_le_bytes()[..3]);
    vp8x.extend_from_slice(&[0, 0, 0]);
    let vp8l = [0x2f, 0, 0, 0, 0, 0];
    let mut body = b"WEBP".to_vec();
    for (kind, data, len) in [(b"VP8X", &vp8x[..], 10u32), (b"VP8L", &vp8l[..], 5)] {
        body.extend_from_slice(kind);
        body.extend_from_slice(&len.to_le_bytes());
        body.extend_from_slice(data);
    }
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&body);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/oversize_header_{}.webp",
        std::process::id()
    ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    let answer = read_still_webp(&path, true);
    let _ = std::fs::remove_file(&path);
    let err = answer.expect("WebP").unwrap_err();
    assert_eq!(err, crate::decode::pixel_len(over, 1).unwrap_err());
}
