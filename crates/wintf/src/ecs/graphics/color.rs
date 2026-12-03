//! 合成の色空間から引く途中の入れ物の形式と精度・描画面の形式・色の変換。

use bevy_ecs::prelude::Component;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_BUFFER_PRECISION_16BPC_FLOAT, D2D1_BUFFER_PRECISION_UNKNOWN, ID2D1DeviceContext,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, DXGI_COLOR_SPACE_TYPE, DXGI_FORMAT,
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};

/// 合成の色空間（描画面の木の根に付ける）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Component)]
pub enum ComposeMode {
    /// 8 ビット・α 掛け済み・ガンマの値で混ぜる。
    #[default]
    U8,
    /// f16・α 掛け済み・線形の値（scRGB）で混ぜる。
    F16,
}

/// 合成の色空間の途中の入れ物の形式。
pub const fn intermediate_format(mode: ComposeMode) -> DXGI_FORMAT {
    match mode {
        ComposeMode::U8 => DXGI_FORMAT_B8G8R8A8_UNORM,
        ComposeMode::F16 => DXGI_FORMAT_R16G16B16A16_FLOAT,
    }
}

/// 合成の色空間の途中の入れ物の 1 画素のバイト数。
pub const fn pixel_bytes(mode: ComposeMode) -> usize {
    match mode {
        ComposeMode::U8 => 4,
        ComposeMode::F16 => 8,
    }
}

/// 当たりの ID の描き先の形式（8 ビット）。
pub const ID_FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;

/// 描画面の形式と色の空間。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SurfaceFormat {
    pub dxgi: DXGI_FORMAT,
    pub wuc: DirectXPixelFormat,
    pub alpha: DirectXAlphaMode,
    pub color_space: DXGI_COLOR_SPACE_TYPE,
}

/// 描画面の形式（f16・α 掛け済み・scRGB）。
pub const SURFACE_FORMAT: SurfaceFormat = SurfaceFormat {
    dxgi: DXGI_FORMAT_R16G16B16A16_FLOAT,
    wuc: DirectXPixelFormat::R16G16B16A16Float,
    alpha: DirectXAlphaMode::Premultiplied,
    color_space: DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
};

/// scRGB の 1.0 の明るさ（nit）。
pub const SCENE_WHITE_NITS: f32 = 80.0;

/// 描画面ごとの合成の色空間と白の倍率。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SurfaceTone {
    pub mode: ComposeMode,
    pub white_scale: f32,
}

impl Default for SurfaceTone {
    fn default() -> Self {
        Self {
            mode: ComposeMode::U8,
            white_scale: 1.0,
        }
    }
}

/// sRGB のガンマの値を線形の値へ（IEC 61966-2-1 の区分の式）。
pub fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// 線形の値を sRGB のガンマの値へ（IEC 61966-2-1 の区分の式）。
pub fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// 写しで掛ける白の倍率（HDR でなければ 1.0）。
pub fn white_scale(hdr: bool, sdr_white_nits: f32) -> f32 {
    if hdr {
        sdr_white_nits / SCENE_WHITE_NITS
    } else {
        1.0
    }
}

/// f16 のビットを f32 へ読み解く。
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = (bits >> 10) & 0x1f;
    let mant = (bits & 0x3ff) as f32;
    sign * match exp {
        0 => mant * 2f32.powi(-24),
        0x1f if mant == 0.0 => f32::INFINITY,
        0x1f => f32::NAN,
        e => (1.0 + mant / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

fn unit_to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// f16 の線形の値（α 掛け済み）の画素を BGRA 8 ビットのガンマの値へ 1 回だけ丸めて直す。
pub fn to_bgra8(pixel: [u16; 4]) -> [u8; 4] {
    let [r, g, b, a] = pixel.map(f16_to_f32);
    let channel = |c: f32| {
        if a <= 0.0 {
            0
        } else {
            unit_to_byte(linear_to_srgb((c / a).clamp(0.0, 1.0)) * a)
        }
    };
    [channel(b), channel(g), channel(r), unit_to_byte(a)]
}

/// 写し先の行を 1 行＝幅×4 バイトの BGRA 8 ビットへ詰める（`F16` はガンマをかけて直す）。
pub fn rows_to_bgra8(mapped: &[u8], pitch: u32, size: (u32, u32), mode: ComposeMode) -> Vec<u8> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let rows = mapped.chunks(pitch as usize).take(h);
    match mode {
        ComposeMode::U8 => rows.flat_map(|row| &row[..w * 4]).copied().collect(),
        ComposeMode::F16 => rows
            .flat_map(|row| row[..w * 8].as_chunks::<8>().0)
            .flat_map(|px| {
                let c = |i: usize| u16::from_le_bytes([px[i], px[i + 1]]);
                to_bgra8([c(0), c(2), c(4), c(6)])
            })
            .collect(),
    }
}

/// 数で与える色（sRGB）を合成の色空間の筆の色にする（`F16` は r・g・b を線形へ・α はそのまま）。
pub fn brush_color(srgb: D2D1_COLOR_F, mode: ComposeMode) -> D2D1_COLOR_F {
    match mode {
        ComposeMode::U8 => srgb,
        ComposeMode::F16 => D2D1_COLOR_F {
            r: srgb_to_linear(srgb.r),
            g: srgb_to_linear(srgb.g),
            b: srgb_to_linear(srgb.b),
            a: srgb.a,
        },
    }
}

/// 描く回の始めに D2D の途中の精度を合成の色空間に合わせる（タイルの大きさは今のまま）。
pub fn prepare_dc(dc: &ID2D1DeviceContext, mode: ComposeMode) {
    // DC は前の回の設定を持ち越すので、U8 でも既定へ書き戻す。
    let precision = match mode {
        ComposeMode::U8 => D2D1_BUFFER_PRECISION_UNKNOWN,
        ComposeMode::F16 => D2D1_BUFFER_PRECISION_16BPC_FLOAT,
    };
    // SAFETY: dc は生きた device context で、controls は呼び出しの間だけ借りる。
    unsafe {
        let mut controls = dc.GetRenderingControls();
        controls.bufferPrecision = precision;
        dc.SetRenderingControls(&controls);
    }
}
