use std::path::Path;

use windows_core::{BOOL, Error, GUID, HSTRING, Interface, PCWSTR, Param, Result};

use crate::bindings::{
    CLSCTX_INPROC_SERVER, CLSID_WICImagingFactory, CoCreateInstance, E_POINTER, GENERIC_READ,
    GUID_WICPixelFormat1bppIndexed, GUID_WICPixelFormat2bppIndexed, GUID_WICPixelFormat4bppIndexed,
    GUID_WICPixelFormat8bppIndexed, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder,
    IWICBitmapFrameDecode, IWICBitmapSource, IWICFormatConverter, IWICImagingFactory2, IWICPalette,
    IWICPixelFormatInfo2, WICBitmapDitherType, WICBitmapDitherTypeNone, WICBitmapPaletteType,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand, WICDecodeOptions, WICRect,
};
use crate::com::shared::{WICBitmapSource, WICImagingFactory2};

/// WIC の工場を作る（呼ぶスレッドは COM を初期化済み）。
pub fn wic_factory() -> Result<WICImagingFactory2> {
    create_instance().map(WICImagingFactory2::new)
}

fn create_instance() -> Result<IWICImagingFactory2> {
    let mut factory: Option<IWICImagingFactory2> = None;
    // SAFETY: 出の場所は `Option<IWICImagingFactory2>`（null の COM のポインタと同じ表現）で、渡す IID はその型の IID。
    // 成功なら COM が参照 1 つを書き、`Option` が解放を引き受ける。
    unsafe {
        CoCreateInstance(
            &CLSID_WICImagingFactory,
            core::ptr::null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IWICImagingFactory2::IID,
            (&mut factory as *mut Option<IWICImagingFactory2>).cast(),
        )
        .ok()?;
    }
    factory.ok_or_else(|| Error::from_hresult(E_POINTER))
}

/// WIC で画像を読み込み、PBGRA32 形式の `WICBitmapSource` と、
/// **変換前フレームの α 有無** (`has_alpha`) を返す。
///
/// `has_alpha` は PBGRA32 変換で失われるため（変換は α 無し画像も
/// 100% 不透明として PBGRA へ埋める）、**変換前フレームの
/// `GetPixelFormat` の GUID** から判定する。
///
/// # Arguments
/// * `factory` - WIC ファクトリ（受け手の束縛の `IWICImagingFactory2`）
/// * `path` - 画像ファイルパス
///
/// # Returns
/// `(PBGRA32 に変換した WICBitmapSource, 変換前フレームの α 有無)`。
/// α 有無は番号つきの形式ならパレットの透明度から、それ以外は WIC の形式の情報から取る。
/// パレットや形式の情報を読めないときは WIC のエラーを返す。
pub fn load_bitmap_source<F: Interface>(
    factory: &F,
    path: &Path,
) -> Result<(WICBitmapSource, bool)> {
    let factory: &IWICImagingFactory2 = factory.as_interface();
    // UTF-16 のまま渡す（`to_string_lossy` は対のないサロゲートを U+FFFD に化かし別の名を開く）
    let path_hstring = HSTRING::from(path);

    let decoder = factory.create_decoder_from_filename(
        &path_hstring,
        None,
        GENERIC_READ,
        WICDecodeMetadataCacheOnDemand,
    )?;

    let frame = decoder.frame(0)?;

    let mut pre_format = GUID::zeroed();
    // SAFETY: 出の先は生きている `GUID` 1 つ。
    unsafe { frame.GetPixelFormat(&mut pre_format) }.ok()?;
    // 番号つきの形式は形式の GUID に α が出ないので、パレットの透明度で決める。
    let has_alpha = if INDEXED_FORMATS.contains(&pre_format) {
        palette_has_alpha(factory, &frame.cast()?)?
    } else {
        pixel_format_has_alpha(factory, &pre_format)?
    };

    let converter = factory.create_format_converter()?;
    converter.init(
        &frame.cast::<IWICBitmapSource>()?,
        &GUID_WICPixelFormat32bppPBGRA,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeMedianCut,
    )?;

    Ok((
        WICBitmapSource::new(converter.cast::<IWICBitmapSource>()?),
        has_alpha,
    ))
}

/// 番号つきの形式（1・2・4・8 ビット）。この集合に入る形式だけパレットを読む。
const INDEXED_FORMATS: &[GUID] = &[
    GUID_WICPixelFormat1bppIndexed,
    GUID_WICPixelFormat2bppIndexed,
    GUID_WICPixelFormat4bppIndexed,
    GUID_WICPixelFormat8bppIndexed,
];

/// フレームのパレットに透明度 255 未満の色が 1 つでも在るか（`IWICPalette::HasAlpha`）。
/// `load_bitmap_source` が番号つきの形式のときに使う。パレットを持たない絵では
/// WIC のエラー（`WINCODEC_ERR_PALETTEUNAVAILABLE`）をそのまま返す。
fn palette_has_alpha(factory: &IWICImagingFactory2, source: &IWICBitmapSource) -> Result<bool> {
    // SAFETY: ファクトリ・ソースは生きていて、出の先は生きている `BOOL` 1 つ。
    unsafe {
        let palette = factory.CreatePalette()?;
        source.CopyPalette(&palette).ok()?;
        let mut has_alpha = BOOL::default();
        palette.HasAlpha(&mut has_alpha).ok()?;
        Ok(has_alpha.as_bool())
    }
}

/// 番号つきでない形式が α を持つかを、WIC の形式の情報（`IWICPixelFormatInfo2::SupportsTransparency`）に聞く。
/// 形式の情報が取れないときは WIC のエラーを返す。番号つきの形式は TRUE を返さないので `palette_has_alpha` で決める。
fn pixel_format_has_alpha(factory: &IWICImagingFactory2, format: &GUID) -> Result<bool> {
    // SAFETY: ファクトリは生きていて、`format` は呼び出しの間生きている。出の先は生きている `BOOL` 1 つ。
    unsafe {
        let info: IWICPixelFormatInfo2 = factory.CreateComponentInfo(format)?.cast()?;
        let mut supports = BOOL::default();
        info.SupportsTransparency(&mut supports).ok()?;
        Ok(supports.as_bool())
    }
}

pub(crate) trait WICImagingFactoryExt {
    /// CreateDecoderFromFilename
    fn create_decoder_from_filename<P0>(
        &self,
        wzfilename: P0,
        pguidvendor: Option<&GUID>,
        dwdesiredaccess: u32,
        metadataoptions: WICDecodeOptions,
    ) -> Result<IWICBitmapDecoder>
    where
        P0: Param<PCWSTR>;

    /// CreateFormatConverter
    fn create_format_converter(&self) -> Result<IWICFormatConverter>;
}

impl WICImagingFactoryExt for IWICImagingFactory2 {
    #[inline(always)]
    fn create_decoder_from_filename<P0>(
        &self,
        wzfilename: P0,
        pguidvendor: Option<&GUID>,
        dwdesiredaccess: u32,
        metadataoptions: WICDecodeOptions,
    ) -> Result<IWICBitmapDecoder>
    where
        P0: Param<PCWSTR>,
    {
        // SAFETY: 名と GUID は呼び出しの間生きている引数で、作ったデコーダーは戻りの Result が持つ。
        unsafe {
            self.CreateDecoderFromFilename(
                wzfilename,
                pguidvendor.map(|guid| guid as *const GUID),
                dwdesiredaccess,
                metadataoptions,
            )
        }
    }

    #[inline(always)]
    fn create_format_converter(&self) -> Result<IWICFormatConverter> {
        // SAFETY: self は生きた WIC の工場で、作った変換器は戻りの Result が持つ。
        unsafe { self.CreateFormatConverter() }
    }
}

pub(crate) trait WICBitmapDecoderExt {
    /// GetFrame
    fn frame(&self, index: u32) -> Result<IWICBitmapFrameDecode>;
}

impl WICBitmapDecoderExt for IWICBitmapDecoder {
    #[inline(always)]
    fn frame(&self, index: u32) -> Result<IWICBitmapFrameDecode> {
        // SAFETY: self は生きた WIC のデコーダーで、取ったフレームは戻りの Result が持つ。
        unsafe { self.GetFrame(index) }
    }
}

pub(crate) trait WICFormatConverterExt {
    /// Initialize
    fn init(
        &self,
        pisource: &IWICBitmapSource,
        dstformat: &GUID,
        dither: WICBitmapDitherType,
        pipalette: Option<&IWICPalette>,
        alpha_threshold_percent: f64,
        palette_translate: WICBitmapPaletteType,
    ) -> Result<()>;
}

impl WICFormatConverterExt for IWICFormatConverter {
    #[inline(always)]
    fn init(
        &self,
        pisource: &IWICBitmapSource,
        dstformat: &GUID,
        dither: WICBitmapDitherType,
        pipalette: Option<&IWICPalette>,
        alpha_threshold_percent: f64,
        palette_translate: WICBitmapPaletteType,
    ) -> Result<()> {
        // SAFETY: 源・形式・パレットは呼び出しの間生きている引数。
        unsafe {
            self.Initialize(
                pisource,
                dstformat as *const GUID,
                dither,
                pipalette,
                alpha_threshold_percent,
                palette_translate,
            )
        }
        .ok()
    }
}

/// IWICBitmapSource 拡張トレイト
pub(crate) trait WICBitmapSourceExt {
    /// 画像サイズを取得
    fn get_size(&self) -> Result<(u32, u32)>;

    /// ピクセルデータをバッファにコピー
    ///
    /// # Arguments
    /// - `rect`: コピー対象の矩形（Noneで全体）
    /// - `stride`: 行あたりのバイト数
    /// - `buffer`: 出力バッファ
    fn copy_pixels(&self, rect: Option<&WICRect>, stride: u32, buffer: &mut [u8]) -> Result<()>;
}

impl WICBitmapSourceExt for IWICBitmapSource {
    #[inline(always)]
    fn get_size(&self) -> Result<(u32, u32)> {
        let mut width = 0u32;
        let mut height = 0u32;
        // SAFETY: 出の先は生きている `u32` 2 つ。
        unsafe { self.GetSize(&mut width, &mut height) }.ok()?;
        Ok((width, height))
    }

    #[inline(always)]
    fn copy_pixels(&self, rect: Option<&WICRect>, stride: u32, buffer: &mut [u8]) -> Result<()> {
        // SAFETY: 書き込み先は `buffer` の全域で、その長さを大きさとして渡す。矩形は None か生きている値を指す。
        unsafe {
            self.CopyPixels(
                rect.map(|r| r as *const WICRect),
                stride,
                buffer.len() as u32,
                buffer.as_mut_ptr(),
            )
        }
        .ok()
    }
}

#[cfg(test)]
#[path = "wic_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "wic_ext_tests.rs"]
mod ext_tests;
