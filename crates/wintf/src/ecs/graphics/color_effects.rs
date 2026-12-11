//! 写しの色の変換と、ガンマを外す・かける D2D の効果の列。

use super::color::{ComposeMode, SCENE_WHITE_NITS};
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

/// 描画面へ写す効果の列（U8 ならガンマを外して白の倍率を掛け、F16 なら白の倍率だけ）。
/// 効果は装置の資源で、作った DC と同じ装置のどの DC にも描ける。
pub(crate) struct PresentChain {
    /// 元の絵をつなぐ効果（U8 は色の変換、F16 は白の倍率）。
    head: ID2D1Effect,
    white: ID2D1Effect,
    image: ID2D1Image,
    /// 効果に置いてある白の倍率（無い＝まだ置いていない）。
    white_scale: Option<f32>,
}

impl PresentChain {
    /// `dc` の装置に、合成の色空間 `mode` の効果の列を作る（元の絵と白の倍率は [`Self::image`] で置く）。
    pub(crate) fn new(dc: &ID2D1DeviceContext, mode: ComposeMode) -> Result<Self> {
        // SAFETY: Windows API 境界。dc は生きている。
        let white = unsafe { dc.CreateEffect(&CLSID_D2D1WhiteLevelAdjustment) }?;
        #[cfg(test)]
        super::composite::made::add(|m| m.effects += 1);
        set_float(
            &white,
            D2D1_WHITELEVELADJUSTMENT_PROP_OUTPUT_WHITE_LEVEL,
            SCENE_WHITE_NITS,
        )?;
        let head = match mode {
            ComposeMode::U8 => {
                let cm = color_management(
                    dc,
                    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
                    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
                )?;
                // SAFETY: Windows API 境界。効果の出の絵は生きている。
                unsafe { white.SetInput(0, &output(&cm)?, false) };
                cm
            }
            ComposeMode::F16 => white.clone(),
        };
        let image = output(&white)?;
        Ok(Self {
            head,
            white,
            image,
            white_scale: None,
        })
    }

    /// 元の絵 `source` と白の倍率 `white_scale` を置いた、描画面へ写す絵。
    pub(crate) fn image(&mut self, source: &ID2D1Bitmap1, white_scale: f32) -> Result<&ID2D1Image> {
        // SAFETY: Windows API 境界。効果と source は生きている。
        unsafe { self.head.SetInput(0, source, false) };
        if self.white_scale.map(f32::to_bits) != Some(white_scale.to_bits()) {
            self.white_scale = None;
            // 出力＝入力×入力の白÷出力の白（WARP で測った向き）。
            set_float(
                &self.white,
                D2D1_WHITELEVELADJUSTMENT_PROP_INPUT_WHITE_LEVEL,
                SCENE_WHITE_NITS * white_scale,
            )?;
            self.white_scale = Some(white_scale);
        }
        Ok(&self.image)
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
    let cm = color_management(dc, from, to)?;
    // SAFETY: Windows API 境界。効果と image は生きている。
    unsafe { cm.SetInput(0, image, false) };
    output(&cm)
}

/// 色の空間 `from` から `to` へ変える効果（元の絵はまだつないでいない・α 掛け済み・品質 BEST）。
fn color_management(
    dc: &ID2D1DeviceContext,
    from: DXGI_COLOR_SPACE_TYPE,
    to: DXGI_COLOR_SPACE_TYPE,
) -> Result<ID2D1Effect> {
    let dc5: ID2D1DeviceContext5 = dc.cast()?;
    #[cfg(test)]
    super::composite::made::add(|m| {
        m.effects += 1;
        m.color_contexts += 2;
    });
    // SAFETY: Windows API 境界。dc5 は生きていて、SetValue は色の文脈を自分で AddRef する。
    unsafe {
        let src = dc5.CreateColorContextFromDxgiColorSpace(from)?;
        let dst = dc5.CreateColorContextFromDxgiColorSpace(to)?;
        let cm = dc.CreateEffect(&CLSID_D2D1ColorManagement)?;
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
        Ok(cm)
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
