//! `WicDecoderArm` の 1 枚読みに中身が WebP の絵を渡す兄弟テスト。
//!
//! 検体は `testdata/animated/`（中身は同じフォルダの README）。

use std::path::PathBuf;

use crate::decode::image_arm::read_still_webp;
use crate::decode::{DecodeError, DecodedImage, ElementDecoder};
use crate::normalize::{Normalizer, UseSelfAlpha};
use crate::test_support::{animated_sample as sample, params, pixel, with_arm};

fn same(a: &DecodedImage, b: &DecodedImage) -> bool {
    (a.width, a.height, a.stride, a.has_alpha, &a.bgra)
        == (b.width, b.height, b.stride, b.has_alpha, &b.bgra)
}

#[test]
fn still_webp_reads_the_same_as_its_png() {
    with_arm(|arm| {
        let webp = sample("still_alpha.webp");
        let png = sample("still_alpha.png");
        let from_webp = arm.decode(&webp).expect("webp");
        assert!(from_webp.has_alpha);
        assert!(same(&from_webp, &arm.decode(&png).expect("png")));
        assert!(same(
            &arm.decode_unmultiplied(&webp).expect("webp"),
            &arm.decode_unmultiplied(&png).expect("png")
        ));
    });
}

#[test]
fn still_webp_without_alpha_follows_use_self_alpha() {
    with_arm(|arm| {
        let path = sample("still_rgb.webp");
        let img = arm.decode(&path).expect("webp");
        assert!(!img.has_alpha);
        let on = Normalizer.normalize(img.clone(), params(UseSelfAlpha::On));
        assert_eq!(pixel(&on.pbgra, on.stride, 0, 0), [0, 0, 0, 0]);
        let full = Normalizer.normalize(img, params(UseSelfAlpha::Full));
        assert_eq!(pixel(&full.pbgra, full.stride, 0, 0), [255, 255, 255, 255]);
    });
}

#[test]
fn corrupt_webp_fails_with_the_webp_reader_reason() {
    let mut bytes = b"RIFF\x20\0\0\0WEBPVP8L\x10\0\0\0".to_vec();
    bytes.extend_from_slice(&[0xAB; 16]);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/corrupt_still_{}.webp",
        std::process::id()
    ));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    let mut answer = None;
    with_arm(|arm| answer = Some(arm.decode(&path)));
    let expected = read_still_webp(&path, true);
    let _ = std::fs::remove_file(&path);
    let expected = expected.expect("WebP head").expect_err("corrupt");
    match answer.unwrap() {
        Err(DecodeError::Decode { path: p, source }) => {
            assert_eq!(p, path);
            assert_eq!(source, expected);
        }
        other => panic!("expected Decode, got {other:?}"),
    }
}

#[test]
fn animated_webp_gives_its_first_frame_through_the_arm() {
    with_arm(|arm| {
        let img = arm.decode(&sample("single.webp")).expect("single.webp");
        assert_eq!((img.width, img.height), (8, 8));
        assert!(same(
            &img,
            &read_still_webp(&sample("single.webp"), true)
                .unwrap()
                .unwrap()
        ));
    });
}
