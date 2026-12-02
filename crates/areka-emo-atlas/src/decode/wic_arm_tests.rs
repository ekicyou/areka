//! `WicDecoderArm` の兄弟テスト。
//!
//! - 動く絵の 3 メソッド: 見分けは `sniff`、
//!   コマの読みは `image_arm` の兄弟テストが検体（`testdata/animated/`）で見る。この腕は両方を包むだけ
//!   なので、ここでは読めないときのパス付きの `DecodeError::Decode` と、無いファイルの見分けだけを見る。
//! - α の有無を WIC に尋ねること（`pixel_format_has_alpha_asks_wic`）。
//! - 対になっていないサロゲートを含む名の絵を開けること（`decode_opens_name_with_lone_surrogate`）。
//! - 一辺の上限: 上限を超える絵は確保の前に断り、上限ちょうどは読めること。

use std::path::{Path, PathBuf};

use crate::decode::{DecodeError, ElementDecoder};
use crate::test_support::{animated_sample as sample, info, with_arm};

fn assert_decode_error(result: Result<impl std::fmt::Debug, DecodeError>, path: &Path) {
    match result {
        Err(DecodeError::Decode { path: p, source }) => {
            assert_eq!(p, path);
            assert!(!source.is_empty(), "decode error carries a source string");
        }
        other => panic!("expected Decode for {}, got {other:?}", path.display()),
    }
}

/// 開けないファイルは `File::open` の失敗で動く絵でない（続く `decode` が `NotFound` を返す）。
#[test]
fn probe_is_none_for_missing_file() {
    with_arm(|arm| {
        let missing = sample("does_not_exist_xyz.apng");
        assert!(!missing.exists());
        assert_eq!(arm.probe_animation(&missing), None);
    });
}

// 1 枚目の口がコマ 0 と同じこと・切れた絵の答えは `image_arm_tests.rs` の同じ 2 本が見る
// （WIC の腕は `image_arm` を 1 行で包むだけ）。ここではパス付きの包みだけを見る。
#[test]
fn deep16_fails_both_as_decode_error_with_path() {
    with_arm(|arm| {
        let path = sample("deep16.apng");
        assert_decode_error(arm.decode_frames(&path, info(2)), &path);
        assert_decode_error(arm.decode_first_frame(&path, info(2)), &path);
    });
}

/// 足した 3 メソッドは今の 1 枚読みと `.pna` の問い合わせを変えない。
#[test]
fn still_decode_and_probe_pna_unchanged_on_animated_file() {
    with_arm(|arm| {
        let path = sample("basic.apng");
        let still = arm.decode(&path).expect("WIC reads APNG as a still image");
        assert_eq!((still.width, still.height), (8, 8));
        assert!(!arm.probe_pna(&path));
    });
}

/// 番号つきでない形式の α の有無は WIC の形式の情報で決まり、
/// wintf の `pixel_format_has_alpha` と同じ答えを返す。
#[test]
fn pixel_format_has_alpha_asks_wic() {
    use super::pixel_format_has_alpha;
    use windows::Win32::Graphics::Imaging::*;
    use windows::core::GUID;
    with_arm(|arm| {
        let with_alpha = [
            ("32bppBGRA", GUID_WICPixelFormat32bppBGRA),
            ("32bppPBGRA", GUID_WICPixelFormat32bppPBGRA),
            ("32bppRGBA", GUID_WICPixelFormat32bppRGBA),
            ("32bppPRGBA", GUID_WICPixelFormat32bppPRGBA),
            ("64bppRGBA", GUID_WICPixelFormat64bppRGBA),
            ("64bppPRGBA", GUID_WICPixelFormat64bppPRGBA),
            ("64bppBGRA", GUID_WICPixelFormat64bppBGRA),
            ("64bppPBGRA", GUID_WICPixelFormat64bppPBGRA),
            ("32bppRGBA1010102", GUID_WICPixelFormat32bppRGBA1010102),
            ("32bppRGBA1010102XR", GUID_WICPixelFormat32bppRGBA1010102XR),
            ("128bppRGBAFloat", GUID_WICPixelFormat128bppRGBAFloat),
            ("128bppPRGBAFloat", GUID_WICPixelFormat128bppPRGBAFloat),
            ("16bppBGRA5551", GUID_WICPixelFormat16bppBGRA5551),
            ("64bppRGBAHalf", GUID_WICPixelFormat64bppRGBAHalf),
            ("40bppCMYKAlpha", GUID_WICPixelFormat40bppCMYKAlpha),
        ];
        let without_alpha = [
            ("24bppBGR", GUID_WICPixelFormat24bppBGR),
            ("32bppBGR", GUID_WICPixelFormat32bppBGR),
            ("8bppGray", GUID_WICPixelFormat8bppGray),
            ("48bppRGB", GUID_WICPixelFormat48bppRGB),
        ];
        for (name, format) in with_alpha {
            assert!(
                pixel_format_has_alpha(&arm.factory, &format).unwrap(),
                "{name}"
            );
        }
        for (name, format) in without_alpha {
            assert!(
                !pixel_format_has_alpha(&arm.factory, &format).unwrap(),
                "{name}"
            );
        }
        // 形式の情報が取れない GUID は推測で答えず WIC のエラーを返す。
        assert!(pixel_format_has_alpha(&arm.factory, &GUID::zeroed()).is_err());
    });
}

/// 対のないサロゲートを含む名のファイルも開ける
/// （wintf の `load_bitmap_source` と同じく名を UTF-16 のまま渡す）。置き場はワークツリーの `target` の下。
#[test]
fn decode_opens_name_with_lone_surrogate() {
    use std::os::windows::ffi::OsStringExt;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/emo_atlas_lone_surrogate_test");
    std::fs::create_dir_all(&dir).unwrap();
    let name: Vec<u16> = [0xD800].into_iter().chain("a.png".encode_utf16()).collect();
    let path = dir.join(std::ffi::OsString::from_wide(&name));
    std::fs::copy(sample("single.apng"), &path).unwrap();
    with_arm(|arm| {
        let decoded = arm.decode(&path);
        let _ = std::fs::remove_file(&path);
        assert!(decoded.is_ok(), "{:?}", decoded.err());
    });
}

/// 幅 `width`・高さ 1 の本物の PNG をワークツリーの `target` の下に作ってパスを返す。
fn wide_png(width: u32) -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/emo_atlas_side_limit_test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{width}x1.png"));
    image::RgbaImage::new(width, 1).save(&path).unwrap();
    path
}

/// 一辺が上限（16,384）を越える絵は、画素の入れ物を確保する前に読めなかった絵になり、文に寸法と上限が出る。
#[test]
fn decode_refuses_side_over_max_before_alloc() {
    let path = wide_png(16_385);
    with_arm(
        |arm| match arm.decode(&path).map(|img| (img.width, img.height)) {
            Err(DecodeError::Decode { path: p, source }) => {
                assert_eq!(p, path);
                assert!(
                    source.contains("16385") && source.contains("16384"),
                    "{source}"
                );
            }
            other => panic!("expected Decode, got {other:?}"),
        },
    );
}

/// 一辺がちょうど上限の絵は今までどおり読める。
#[test]
fn decode_reads_side_at_max() {
    let path = wide_png(16_384);
    with_arm(|arm| {
        let img = arm.decode(&path).expect("16384x1 reads");
        assert_eq!((img.width, img.height, img.stride), (16_384, 1, 16_384 * 4));
        assert_eq!(img.bgra.len(), 16_384 * 4);
    });
}

/// 動く GIF の問いは見出しの見分けを包む: 2 コマの GIF は true・APNG と無いファイルは false。
#[test]
fn probe_animated_gif_reads_the_header() {
    with_arm(|arm| {
        assert!(arm.probe_animated_gif(&sample("two_frames.gif")));
        assert!(!arm.probe_animated_gif(&sample("basic.apng")));
        assert!(!arm.probe_animated_gif(&sample("does_not_exist_xyz.gif")));
    });
}
