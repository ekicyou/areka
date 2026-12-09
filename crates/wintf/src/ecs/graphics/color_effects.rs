//! 写しの色の変換と、ガンマを外す・かける D2D の効果の列。

use super::color::{ComposeMode, SCENE_WHITE_NITS, SurfaceTone};
use crate::bindings::{
    CLSID_D2D1ColorManagement, CLSID_D2D1WhiteLevelAdjustment,
    D2D1_COLORMANAGEMENT_ALPHA_MODE_PREMULTIPLIED, D2D1_COLORMANAGEMENT_PROP_ALPHA_MODE,
    D2D1_COLORMANAGEMENT_PROP_DESTINATION_COLOR_CONTEXT, D2D1_COLORMANAGEMENT_PROP_QUALITY,
    D2D1_COLORMANAGEMENT_PROP_SOURCE_COLOR_CONTEXT, D2D1_COLORMANAGEMENT_QUALITY_BEST,
    D2D1_PROPERTY_TYPE, D2D1_PROPERTY_TYPE_COLOR_CONTEXT, D2D1_PROPERTY_TYPE_ENUM,
    D2D1_PROPERTY_TYPE_FLOAT, D2D1_WHITELEVELADJUSTMENT_PROP_INPUT_WHITE_LEVEL,
    D2D1_WHITELEVELADJUSTMENT_PROP_OUTPUT_WHITE_LEVEL, DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_TYPE, E_POINTER, ID2D1Bitmap1,
    ID2D1ColorContext1, ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1Effect, ID2D1Image,
};
use crate::com::shared::D2D1Image;
use windows_core::{Error, Interface, Result};

/// 描画面へ写す絵（U8 ならガンマを外して白の倍率を掛け、F16 なら白の倍率だけ）。
pub(crate) fn present_image(
    dc: &ID2D1DeviceContext,
    source: &ID2D1Bitmap1,
    tone: SurfaceTone,
) -> Result<ID2D1Image> {
    let source: &ID2D1Image = source;
    let linear = match tone.mode {
        ComposeMode::U8 => color_managed(
            dc,
            source,
            DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
        )?,
        ComposeMode::F16 => source.clone(),
    };
    // SAFETY: Windows API 境界。dc と linear は生きている。
    unsafe {
        let white = dc.CreateEffect(&CLSID_D2D1WhiteLevelAdjustment)?;
        white.SetInput(0, &linear, false);
        // 出力＝入力×入力の白÷出力の白（WARP で測った向き）。
        set_float(
            &white,
            D2D1_WHITELEVELADJUSTMENT_PROP_INPUT_WHITE_LEVEL,
            SCENE_WHITE_NITS * tone.white_scale,
        )?;
        set_float(
            &white,
            D2D1_WHITELEVELADJUSTMENT_PROP_OUTPUT_WHITE_LEVEL,
            SCENE_WHITE_NITS,
        )?;
        output(&white)
    }
}

/// 元の絵の sRGB のガンマを外して線形の値にした絵（α 掛け済み・品質 BEST）。
pub fn degamma_image<T: Interface, U: Interface>(dc: &T, image: &U) -> Result<D2D1Image> {
    let image = image.as_interface::<ID2D1Image>();
    color_managed(
        dc.as_interface(),
        image,
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
        DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
    )
    .map(D2D1Image::new)
}

/// 線形の値に sRGB のガンマをかけた絵（α 掛け済み・品質 BEST）。
pub fn regamma_image<T: Interface, U: Interface>(dc: &T, image: &U) -> Result<D2D1Image> {
    let image = image.as_interface::<ID2D1Image>();
    color_managed(
        dc.as_interface(),
        image,
        DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
    )
    .map(D2D1Image::new)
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
        set_color_context(&cm, D2D1_COLORMANAGEMENT_PROP_SOURCE_COLOR_CONTEXT, &src)?;
        set_color_context(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_DESTINATION_COLOR_CONTEXT,
            &dst,
        )?;
        set_enum(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_QUALITY,
            D2D1_COLORMANAGEMENT_QUALITY_BEST,
        )?;
        set_enum(
            &cm,
            D2D1_COLORMANAGEMENT_PROP_ALPHA_MODE,
            D2D1_COLORMANAGEMENT_ALPHA_MODE_PREMULTIPLIED,
        )?;
        output(&cm)
    }
}

/// 効果の出の絵（`GetOutput` は出の場所へ書く）。
fn output(effect: &ID2D1Effect) -> Result<ID2D1Image> {
    let mut image = None;
    // SAFETY: Windows API 境界。出の場所は生きている `Option<ID2D1Image>` 1 つ。
    unsafe { effect.GetOutput(&mut image) };
    image.ok_or_else(|| Error::from_hresult(E_POINTER))
}

fn set_value(
    effect: &ID2D1Effect,
    index: i32,
    kind: D2D1_PROPERTY_TYPE,
    data: &[u8],
) -> Result<()> {
    // SAFETY: Windows API 境界。値は呼び出しの間だけ借りる。
    unsafe { effect.SetValue(index as u32, kind, data.as_ptr(), data.len() as u32) }.ok()
}

fn set_float(effect: &ID2D1Effect, index: i32, value: f32) -> Result<()> {
    set_value(
        effect,
        index,
        D2D1_PROPERTY_TYPE_FLOAT,
        &value.to_ne_bytes(),
    )
}

fn set_enum(effect: &ID2D1Effect, index: i32, value: i32) -> Result<()> {
    set_value(
        effect,
        index,
        D2D1_PROPERTY_TYPE_ENUM,
        &(value as u32).to_ne_bytes(),
    )
}

/// D2D は渡したポインタを自分で AddRef して持つ（ctx は呼び出しの間生きていればよい）。
fn set_color_context(effect: &ID2D1Effect, index: i32, ctx: &ID2D1ColorContext1) -> Result<()> {
    let ptr = ctx.as_raw() as usize;
    set_value(
        effect,
        index,
        D2D1_PROPERTY_TYPE_COLOR_CONTEXT,
        &ptr.to_ne_bytes(),
    )
}
