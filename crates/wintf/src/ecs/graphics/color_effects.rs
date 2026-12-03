//! 写しの色の変換と、ガンマを外す・かける D2D の効果の列。

use super::color::{ComposeMode, SCENE_WHITE_NITS, SurfaceTone};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
    DXGI_COLOR_SPACE_TYPE,
};
use windows::core::{Interface, Result};

/// 描画面へ写す絵（U8 ならガンマを外して白の倍率を掛け、F16 なら白の倍率だけ）。
pub(crate) fn present_image(
    dc: &ID2D1DeviceContext,
    source: &ID2D1Bitmap1,
    tone: SurfaceTone,
) -> Result<ID2D1Image> {
    let source: ID2D1Image = source.cast()?;
    let linear = match tone.mode {
        ComposeMode::U8 => degamma_image(dc, &source)?,
        ComposeMode::F16 => source,
    };
    // SAFETY: Windows API 境界。dc と linear は生きている。
    unsafe {
        let white = dc.CreateEffect(&CLSID_D2D1WhiteLevelAdjustment)?;
        white.SetInput(0, &linear, false);
        // 出力＝入力×入力の白÷出力の白（WARP で測った向き）。
        set_float(
            &white,
            D2D1_WHITELEVELADJUSTMENT_PROP_INPUT_WHITE_LEVEL.0,
            SCENE_WHITE_NITS * tone.white_scale,
        )?;
        set_float(
            &white,
            D2D1_WHITELEVELADJUSTMENT_PROP_OUTPUT_WHITE_LEVEL.0,
            SCENE_WHITE_NITS,
        )?;
        white.GetOutput()
    }
}

/// 元の絵の sRGB のガンマを外して線形の値にした絵（α 掛け済み・品質 BEST）。
pub fn degamma_image(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image> {
    color_managed(
        dc,
        image,
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
        DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
    )
}

/// 線形の値に sRGB のガンマをかけた絵（α 掛け済み・品質 BEST）。
pub fn regamma_image(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image> {
    color_managed(
        dc,
        image,
        DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
    )
}

fn color_managed(
    dc: &ID2D1DeviceContext,
    image: &ID2D1Image,
    from: DXGI_COLOR_SPACE_TYPE,
    to: DXGI_COLOR_SPACE_TYPE,
) -> Result<ID2D1Image> {
    let dc5: ID2D1DeviceContext5 = dc.cast()?;
    // SAFETY: Windows API 境界。dc5 と image は生きていて、SetValue は色の文脈を自分で AddRef する。
    unsafe {
        let src = dc5.CreateColorContextFromDxgiColorSpace(from)?;
        let dst = dc5.CreateColorContextFromDxgiColorSpace(to)?;
        let cm = dc.CreateEffect(&CLSID_D2D1ColorManagement)?;
        cm.SetInput(0, image, false);
        set_color_context(&cm, D2D1_COLORMANAGEMENT_PROP_SOURCE_COLOR_CONTEXT.0, &src)?;
        set_color_context(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_DESTINATION_COLOR_CONTEXT.0,
            &dst,
        )?;
        set_enum(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_QUALITY.0,
            D2D1_COLORMANAGEMENT_QUALITY_BEST.0,
        )?;
        set_enum(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_ALPHA_MODE.0,
            D2D1_COLORMANAGEMENT_ALPHA_MODE_PREMULTIPLIED.0,
        )?;
        cm.GetOutput()
    }
}

fn set_float(effect: &ID2D1Effect, index: i32, value: f32) -> Result<()> {
    // SAFETY: Windows API 境界。値は呼び出しの間だけ借りる。
    unsafe { effect.SetValue(index as u32, D2D1_PROPERTY_TYPE_FLOAT, &value.to_ne_bytes()) }
}

fn set_enum(effect: &ID2D1Effect, index: i32, value: i32) -> Result<()> {
    // SAFETY: Windows API 境界。値は呼び出しの間だけ借りる。
    unsafe {
        effect.SetValue(
            index as u32,
            D2D1_PROPERTY_TYPE_ENUM,
            &(value as u32).to_ne_bytes(),
        )
    }
}

fn set_color_context(effect: &ID2D1Effect, index: i32, ctx: &ID2D1ColorContext1) -> Result<()> {
    let ptr = ctx.as_raw() as usize;
    // SAFETY: Windows API 境界。ctx は呼び出しの間生きていて、D2D は渡したポインタを自分で AddRef して持つ。
    unsafe {
        effect.SetValue(
            index as u32,
            D2D1_PROPERTY_TYPE_COLOR_CONTEXT,
            &ptr.to_ne_bytes(),
        )
    }
}
