//! 既定デコード腕＝WIC（COM 隔離・自分の束縛の WIC 型を生のまま利用）。
//!
//! `ElementDecoder` の既定実装。WIC で 1 枚目のコマを PBGRA（または BGRA）へ変換して読み、
//! 変換前の形式の情報とパレットから α 有無を `DecodedImage` へ確定する。COM 依存は本モジュールに隔離する。
//! 中身が WebP の 1 枚の絵は WIC でなく `image` で読む（名前の拡張子は見ない）。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use windows_core::{GUID, HRESULT, HSTRING, Interface};

use crate::bindings::{
    CLSCTX_INPROC_SERVER, CLSID_WICImagingFactory, CoCreateInstance, GENERIC_READ,
    GUID_WICPixelFormat1bppIndexed, GUID_WICPixelFormat2bppIndexed, GUID_WICPixelFormat4bppIndexed,
    GUID_WICPixelFormat8bppIndexed, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
    IWICBitmapSource, IWICImagingFactory2, IWICPalette, IWICPixelFormatInfo2,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};

use crate::decode::{
    AnimatedImage, AnimationInfo, DecodeError, DecodedImage, ElementDecoder, image_arm, pixel_len,
    sniff,
};

const E_POINTER: HRESULT = HRESULT(0x8000_4003_u32 as _);

/// 既定デコード腕（WIC 経由）。COM/unsafe をこの腕へ隔離する。
///
/// COM は呼び出しスレッドで**呼び出し側が**初期化済みであること（`CoInitializeEx`）が前提。
/// factory は構築時に一度生成して保持する。
pub struct WicDecoderArm {
    factory: IWICImagingFactory2,
}

impl WicDecoderArm {
    /// WIC ファクトリを生成して腕を組む。
    ///
    /// COM は呼び出しスレッドで初期化済みでなければならない（未初期化なら失敗）。
    /// ファクトリ生成失敗は COM/環境エラーゆえ `windows_core::Result` で返す
    /// （デコード個別の `DecodeError` とは別レイヤ）。
    pub fn new() -> windows_core::Result<Self> {
        let mut factory: Option<IWICImagingFactory2> = None;
        // SAFETY: 出の場所は `Option<IWICImagingFactory2>` で、渡す IID はその型の IID。
        // 成功時に COM が所有権つきのポインタを 1 つ書き、`Option` がそれを受けて解放を引き受ける。
        unsafe {
            CoCreateInstance(
                &CLSID_WICImagingFactory,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER as u32,
                &IWICImagingFactory2::IID,
                (&mut factory as *mut Option<IWICImagingFactory2>).cast(),
            )
            .ok()?;
        }
        let factory = factory.ok_or_else(|| windows_core::Error::from_hresult(E_POINTER))?;
        Ok(Self { factory })
    }

    /// WIC 経路で `target`（PBGRA か BGRA）への変換器と変換前 α 有無を作る（WIC のエラーをそのまま返す）。
    /// 画素は読まない（寸法の確かめと写しは `copy_checked`）。
    ///
    /// wintf `com/wic.rs::load_bitmap_source` の手順を raw COM で再現する。
    /// `has_alpha` は **変換前**フレームの `GetPixelFormat` と、
    /// 番号つきの形式ならパレットの α 有無から取る。
    fn open_source(
        &self,
        path: &Path,
        target: &GUID,
    ) -> windows_core::Result<(IWICBitmapSource, bool)> {
        // UTF-16 のまま渡す（`to_string_lossy` は対のないサロゲートを U+FFFD に化かし別の名を開く）
        let path_hstring = HSTRING::from(path);

        // SAFETY: 引数はこの呼び出しの間生きている値だけで、出の物は戻りの `Result` が所有する。
        let decoder = unsafe {
            self.factory.CreateDecoderFromFilename(
                &path_hstring,
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
        };

        // SAFETY: `decoder` は生きている WIC のデコーダー。
        let frame = unsafe { decoder.GetFrame(0)? };

        // PBGRA 変換後は必ず α 付きになり判別不能になるため、変換前の形式から α 有無を取る。
        let mut pre_format = GUID::zeroed();
        // SAFETY: 出の先は生きている `GUID` 1 つ。
        unsafe { frame.GetPixelFormat(&mut pre_format).ok()? };
        // 番号つきの形式は形式の GUID に α が出ないので、パレットの透明度で決める。
        let has_alpha = if INDEXED_FORMATS.contains(&pre_format) {
            palette_has_alpha(&self.factory, &frame)?
        } else {
            pixel_format_has_alpha(&self.factory, &pre_format)?
        };

        // α 無し画像も 100% 不透明として埋める
        // SAFETY: ファクトリは生きている。
        let converter = unsafe { self.factory.CreateFormatConverter()? };
        // SAFETY: 引数は呼び出しの間生きている WIC の物と `GUID` で、パレットは渡さない（`None`）。
        unsafe {
            converter
                .Initialize(
                    &frame.cast::<IWICBitmapSource>()?,
                    target,
                    WICBitmapDitherTypeNone,
                    None::<&IWICPalette>,
                    0.0,
                    WICBitmapPaletteTypeMedianCut,
                )
                .ok()?;
        }
        Ok((converter.cast()?, has_alpha))
    }

    /// `decode` と `decode_unmultiplied` の共通の道（変換先の形式だけが違う）。
    fn read(&self, path: &Path, target: &GUID) -> Result<DecodedImage, DecodeError> {
        if !path.exists() {
            return Err(DecodeError::NotFound {
                path: path.to_path_buf(),
            });
        }
        let premultiplied = *target == GUID_WICPixelFormat32bppPBGRA;
        if let Some(answer) = image_arm::read_still_webp(path, premultiplied) {
            return with_path(path, answer);
        }
        let (source, has_alpha) =
            self.open_source(path, target)
                .map_err(|e| DecodeError::Decode {
                    path: path.to_path_buf(),
                    source: e.to_string(),
                })?;
        copy_checked(&source, has_alpha).map_err(|source| DecodeError::Decode {
            path: path.to_path_buf(),
            source,
        })
    }
}

/// 変換器から寸法を聞き、一辺の上限（`pixel_len`）を通ったときだけ入れ物を確保して写す。
/// 越えたら確保せずに寸法と上限を書いた文を返す。WIC の失敗の文は `e.to_string()`。
fn copy_checked(source: &IWICBitmapSource, has_alpha: bool) -> Result<DecodedImage, String> {
    let mut width = 0u32;
    let mut height = 0u32;
    // SAFETY: 出の先は生きている `u32` 2 つ。
    unsafe { source.GetSize(&mut width, &mut height) }
        .ok()
        .map_err(|e| e.to_string())?;
    let len = pixel_len(width, height)?;

    let stride = width * 4;
    let mut bgra = vec![0u8; len];
    // SAFETY: `bgra` は `len`（一辺の上限で 2^30 以下＝`u32` に収まる）バイトの確保で、全域が書き込み先になる。
    unsafe { source.CopyPixels(None, stride, len as u32, bgra.as_mut_ptr()) }
        .ok()
        .map_err(|e| e.to_string())?;

    Ok(DecodedImage {
        width,
        height,
        stride,
        bgra,
        has_alpha,
    })
}

impl ElementDecoder for WicDecoderArm {
    fn decode(&self, path: &Path) -> Result<DecodedImage, DecodeError> {
        self.read(path, &GUID_WICPixelFormat32bppPBGRA)
    }

    fn decode_unmultiplied(&self, path: &Path) -> Result<DecodedImage, DecodeError> {
        self.read(path, &GUID_WICPixelFormat32bppBGRA)
    }

    fn probe_pna(&self, path: &Path) -> bool {
        // 同名 `.pna` の兄弟存在（emo2 は `.pna` を持たないため常に false）。
        path.with_extension("pna").exists()
    }

    fn probe_animation(&self, path: &Path) -> Option<AnimationInfo> {
        // 開けなければ無し（続く `decode` が `NotFound` を返す）。見出しだけを読むので静止画の
        // 全体の復号は増えない。チャンクごとに seek と小さい読みをするので BufReader で包む。
        let file = File::open(path).ok()?;
        sniff::sniff(&mut BufReader::new(file))
    }

    fn probe_animated_gif(&self, path: &Path) -> bool {
        File::open(path).is_ok_and(|file| sniff::is_animated_gif(&mut BufReader::new(file)))
    }

    fn decode_frames(
        &self,
        path: &Path,
        info: AnimationInfo,
    ) -> Result<AnimatedImage, DecodeError> {
        with_path(path, image_arm::read_frames(path, info, true))
    }

    fn decode_first_frame(
        &self,
        path: &Path,
        info: AnimationInfo,
    ) -> Result<DecodedImage, DecodeError> {
        with_path(path, image_arm::read_first_frame(path, info, true))
    }

    fn decode_frames_unmultiplied(
        &self,
        path: &Path,
        info: AnimationInfo,
    ) -> Result<AnimatedImage, DecodeError> {
        with_path(path, image_arm::read_frames(path, info, false))
    }

    fn decode_first_frame_unmultiplied(
        &self,
        path: &Path,
        info: AnimationInfo,
    ) -> Result<DecodedImage, DecodeError> {
        with_path(path, image_arm::read_first_frame(path, info, false))
    }
}

fn with_path<T>(path: &Path, answer: Result<T, String>) -> Result<T, DecodeError> {
    answer.map_err(|source| DecodeError::Decode {
        path: path.to_path_buf(),
        source,
    })
}

/// 番号つきの形式（1・2・4・8 ビット）。この集合に入る形式だけパレットを読む。
const INDEXED_FORMATS: &[GUID] = &[
    GUID_WICPixelFormat1bppIndexed,
    GUID_WICPixelFormat2bppIndexed,
    GUID_WICPixelFormat4bppIndexed,
    GUID_WICPixelFormat8bppIndexed,
];

/// フレームのパレットに透明度 255 未満の色が 1 つでも在るか（`IWICPalette::HasAlpha`）。
/// パレットを作れない・写せない・聞けないときは WIC のエラーをそのまま返す。
fn palette_has_alpha(
    factory: &IWICImagingFactory2,
    source: &IWICBitmapSource,
) -> windows_core::Result<bool> {
    // SAFETY: ファクトリ・ソースは生きていて、出の先は生きている `BOOL` 1 つ。
    unsafe {
        let palette = factory.CreatePalette()?;
        source.CopyPalette(&palette).ok()?;
        let mut has_alpha = windows_core::BOOL::default();
        palette.HasAlpha(&mut has_alpha).ok()?;
        Ok(has_alpha.as_bool())
    }
}

/// 番号つきでない形式が α を持つかを、WIC の形式の情報（`IWICPixelFormatInfo2::SupportsTransparency`）に聞く。
/// wintf `com/wic.rs` の `pixel_format_has_alpha` と同じ判定（emo-atlas は境界制約で wintf を import しない）。
/// 形式の情報が取れないときは WIC のエラーを返す。番号つきの形式は TRUE を返さないので `palette_has_alpha` で決める。
fn pixel_format_has_alpha(
    factory: &IWICImagingFactory2,
    format: &GUID,
) -> windows_core::Result<bool> {
    // SAFETY: ファクトリは生きていて、`format` は呼び出しの間生きている。出の先は生きている `BOOL` 1 つ。
    unsafe {
        let info: IWICPixelFormatInfo2 = factory.CreateComponentInfo(format)?.cast()?;
        let mut supports = windows_core::BOOL::default();
        info.SupportsTransparency(&mut supports).ok()?;
        Ok(supports.as_bool())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::with_arm;
    use std::path::PathBuf;

    /// emo2 が同梱するバルーンの実資産のパスを組む（在処は窓口 `sample-ghost-kit` が持つ）。
    /// 本モジュールの檻が指す実資産（`online0.png`・`descript.txt`）は全てこのフォルダ直下に在る。
    fn balloon_path(rel: &str) -> PathBuf {
        crate::sample_test_support::emo2_balloon_root().join(rel)
    }

    /// 実 emo2 element PNG（α 付き）を復号し、契約（寸法・stride・長さ・has_alpha）を確認。
    #[test]
    fn decode_real_emo2_png_satisfies_contract() {
        with_arm(|arm| {
            let png = balloon_path("online0.png");
            assert!(png.exists(), "fixture must exist: {}", png.display());

            let img = arm.decode(&png).expect("real emo2 PNG decodes");
            assert!(img.width > 0 && img.height > 0, "non-empty dimensions");
            assert_eq!(img.stride, img.width * 4, "PBGRA stride == width*4");
            assert_eq!(img.bgra.len(), (img.stride * img.height) as usize);
            // emo2 は use_self_alpha=1 かつ α 付き PNG（color type 6）→ has_alpha=true。
            assert!(img.has_alpha, "emo2 online0.png is RGBA → has_alpha");
        });
    }

    /// 不在パスは NotFound（パス付き）で返す（panic しない）。
    #[test]
    fn missing_path_yields_not_found() {
        with_arm(|arm| {
            let missing = balloon_path("does_not_exist_xyz.png");
            assert!(!missing.exists());
            match arm.decode(&missing) {
                Err(DecodeError::NotFound { path }) => assert_eq!(path, missing),
                other => panic!("expected NotFound, got {other:?}"),
            }
        });
    }

    /// 実在するが画像でないファイルは Decode（パス＋source 付き）で返す（panic しない）。
    #[test]
    fn non_image_file_yields_decode_error() {
        with_arm(|arm| {
            let not_image = balloon_path("descript.txt");
            assert!(
                not_image.exists(),
                "fixture must exist: {}",
                not_image.display()
            );
            match arm.decode(&not_image) {
                Err(DecodeError::Decode { path, source }) => {
                    assert_eq!(path, not_image);
                    assert!(!source.is_empty(), "decode error carries a source string");
                }
                other => panic!("expected Decode, got {other:?}"),
            }
        });
    }

    /// emo2 の PNG には `.pna` 兄弟が無いため probe_pna は false。
    #[test]
    fn probe_pna_false_for_emo2() {
        with_arm(|arm| {
            let png = balloon_path("online0.png");
            assert!(png.exists());
            assert!(!balloon_path("online0.pna").exists());
            assert!(!arm.probe_pna(&png), "emo2 has no sibling .pna");
        });
    }
}

#[cfg(test)]
#[path = "wic_arm_tests.rs"]
mod animation_tests;

#[cfg(test)]
#[path = "wic_arm_palette_tests.rs"]
mod palette_tests;

#[cfg(test)]
#[path = "wic_arm_unmultiplied_tests.rs"]
mod unmultiplied_tests;

#[cfg(test)]
#[path = "wic_arm_webp_tests.rs"]
mod webp_tests;
