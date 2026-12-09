pub type DWRITE_GLYPH_IMAGE_FORMATS = i32;
windows_core::imp::define_interface!(
    IDWriteFontFace,
    IDWriteFontFace_Vtbl,
    0x5f49804d_7024_4d43_bfa9_d25984f53849
);
windows_core::imp::interface_hierarchy!(IDWriteFontFace, windows_core::IUnknown);
#[repr(C)]
pub struct IDWriteFontFace_Vtbl {
    pub base__: windows_core::IUnknown_Vtbl,
    GetType: usize,
    GetFiles: usize,
    GetIndex: usize,
    GetSimulations: usize,
    IsSymbolFont: usize,
    GetMetrics: usize,
    GetGlyphCount: usize,
    GetDesignGlyphMetrics: usize,
    GetGlyphIndices: usize,
    TryGetFontTable: usize,
    ReleaseFontTable: usize,
    GetGlyphRunOutline: usize,
    GetRecommendedRenderingMode: usize,
    GetGdiCompatibleMetrics: usize,
    GetGdiCompatibleGlyphMetrics: usize,
}
windows_core::imp::define_interface!(
    IDWriteFontFace1,
    IDWriteFontFace1_Vtbl,
    0xa71efdb4_9fdb_4838_ad90_cfc3be8c3daf
);
impl core::ops::Deref for IDWriteFontFace1 {
    type Target = IDWriteFontFace;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(IDWriteFontFace1, windows_core::IUnknown, IDWriteFontFace);
#[repr(C)]
pub struct IDWriteFontFace1_Vtbl {
    pub base__: IDWriteFontFace_Vtbl,
    GetMetrics: usize,
    GetGdiCompatibleMetrics: usize,
    GetCaretMetrics: usize,
    GetUnicodeRanges: usize,
    IsMonospacedFont: usize,
    GetDesignGlyphAdvances: usize,
    GetGdiCompatibleGlyphAdvances: usize,
    GetKerningPairAdjustments: usize,
    HasKerningPairs: usize,
    GetRecommendedRenderingMode: usize,
    GetVerticalGlyphVariants: usize,
    HasVerticalGlyphVariants: usize,
}
windows_core::imp::define_interface!(
    IDWriteFontFace2,
    IDWriteFontFace2_Vtbl,
    0xd8b768ff_64bc_4e66_982b_ec8e87f693f7
);
impl core::ops::Deref for IDWriteFontFace2 {
    type Target = IDWriteFontFace1;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IDWriteFontFace2,
    windows_core::IUnknown,
    IDWriteFontFace,
    IDWriteFontFace1
);
#[repr(C)]
pub struct IDWriteFontFace2_Vtbl {
    pub base__: IDWriteFontFace1_Vtbl,
    IsColorFont: usize,
    GetColorPaletteCount: usize,
    GetPaletteEntryCount: usize,
    GetPaletteEntries: usize,
    GetRecommendedRenderingMode: usize,
}
windows_core::imp::define_interface!(
    IDWriteFontFace3,
    IDWriteFontFace3_Vtbl,
    0xd37d7598_09be_4222_a236_2081341cc1f2
);
impl core::ops::Deref for IDWriteFontFace3 {
    type Target = IDWriteFontFace2;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IDWriteFontFace3,
    windows_core::IUnknown,
    IDWriteFontFace,
    IDWriteFontFace1,
    IDWriteFontFace2
);
#[repr(C)]
pub struct IDWriteFontFace3_Vtbl {
    pub base__: IDWriteFontFace2_Vtbl,
    GetFontFaceReference: usize,
    GetPanose: usize,
    GetWeight: usize,
    GetStretch: usize,
    GetStyle: usize,
    GetFamilyNames: usize,
    GetFaceNames: usize,
    GetInformationalStrings: usize,
    HasCharacter: usize,
    GetRecommendedRenderingMode: usize,
    IsCharacterLocal: usize,
    IsGlyphLocal: usize,
    AreCharactersLocal: usize,
    AreGlyphsLocal: usize,
}
windows_core::imp::define_interface!(
    IDWriteFontFace4,
    IDWriteFontFace4_Vtbl,
    0x27f2a904_4eb8_441d_9678_0563f53e3e2f
);
impl core::ops::Deref for IDWriteFontFace4 {
    type Target = IDWriteFontFace3;
    fn deref(&self) -> &Self::Target {
        unsafe { core::mem::transmute(self) }
    }
}
windows_core::imp::interface_hierarchy!(
    IDWriteFontFace4,
    windows_core::IUnknown,
    IDWriteFontFace,
    IDWriteFontFace1,
    IDWriteFontFace2,
    IDWriteFontFace3
);
impl IDWriteFontFace4 {
    pub(crate) unsafe fn GetGlyphImageFormats(
        &self,
        glyphid: UINT16,
        pixelsperemfirst: UINT32,
        pixelsperemlast: UINT32,
        glyphimageformats: *mut DWRITE_GLYPH_IMAGE_FORMATS,
    ) -> windows_core::HRESULT {
        unsafe {
            (windows_core::Interface::vtable(self).GetGlyphImageFormats)(
                windows_core::Interface::as_raw(self),
                glyphid,
                pixelsperemfirst,
                pixelsperemlast,
                glyphimageformats as _,
            )
        }
    }
    pub(crate) unsafe fn GetGlyphImageFormats2(&self) -> DWRITE_GLYPH_IMAGE_FORMATS {
        unsafe {
            (windows_core::Interface::vtable(self).GetGlyphImageFormats2)(
                windows_core::Interface::as_raw(self),
            )
        }
    }
}
#[repr(C)]
pub struct IDWriteFontFace4_Vtbl {
    pub base__: IDWriteFontFace3_Vtbl,
    pub GetGlyphImageFormats: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        UINT16,
        UINT32,
        UINT32,
        *mut DWRITE_GLYPH_IMAGE_FORMATS,
    ) -> windows_core::HRESULT,
    pub GetGlyphImageFormats2:
        unsafe extern "system" fn(*mut core::ffi::c_void) -> DWRITE_GLYPH_IMAGE_FORMATS,
    GetGlyphImageData: usize,
    ReleaseGlyphImageData: usize,
}
pub type UINT16 = u16;
pub type UINT32 = u32;
