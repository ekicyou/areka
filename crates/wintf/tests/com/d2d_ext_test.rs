//! `wintf::com::shared` の D2D の包む構造体の安全なメソッドのテスト。
//!
//! 描画コマンドは ID2D1CommandList に記録して閉じる。

use windows_core::{HSTRING, w};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1DeviceContext};
use wintf::com::wic::wic_factory;
use wintf::ecs::{ColorF, GraphicsCore};
use wintf::numerics::RectF;

use super::common::{test_asset_path, with_com_initialized};
use crate::bindings::{
    D2D_RECT_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_ROUNDED_RECT,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, GENERIC_READ, GUID_WICPixelFormat32bppPBGRA, ID2D1CommandList,
    ID2D1DeviceContext, ID2D1Factory, ID2D1SolidColorBrush, IDWriteFactory2, IWICImagingFactory2,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};

fn make_core() -> GraphicsCore {
    GraphicsCore::new().expect("GraphicsCore::new")
}

fn red() -> ColorF {
    ColorF {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }
}

fn unit_rect() -> RectF {
    RectF {
        left: 0.0,
        top: 0.0,
        right: 32.0,
        bottom: 32.0,
    }
}

fn unit_rect_raw() -> D2D_RECT_F {
    D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: 32.0,
        bottom: 32.0,
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn new_command_list(dc: &ID2D1DeviceContext) -> D2D1CommandList {
    // SAFETY: `dc` は生きているデバイスコンテキスト。
    D2D1CommandList::new(unsafe { dc.CreateCommandList() }.expect("command list"))
}

// ============================================================
// D2D1CommandList
// ============================================================

#[test]
fn command_list_close_succeeds_once_then_fails() {
    let core = make_core();
    let dc = core.device_context().expect("device context");
    let cl = new_command_list(dc.as_interface());

    cl.close().expect("first close");
    assert!(
        cl.close().is_err(),
        "second close should fail (wrong state)"
    );
}

// ============================================================
// D2D1Device / D2D1DeviceContext — 安全なメソッド一式を CommandList へ記録して閉じる統合テスト
// 確かめるのは D2D がエラーを返さないこと（EndDraw・close）だけ。包みは 1 行の素通しで、
// 何が記録されたかは見ない。
// ============================================================

#[test]
fn device_context_wrappers_record_into_command_list_without_d2d_error() {
    with_com_initialized(|| {
        let core = make_core();
        let device = core.d2d_device().expect("device");
        let dwrite: &IDWriteFactory2 = core
            .dwrite_factory()
            .expect("dwrite factory")
            .as_interface();

        let dc = device
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let raw: &ID2D1DeviceContext = dc.as_interface();
        let cl = new_command_list(raw);
        // SAFETY: 的は生きている命令の列。
        unsafe { raw.SetTarget(cl.as_interface::<ID2D1CommandList>()) };

        // DC と同一ファクトリからジオメトリを生成（factory 不一致を回避）
        let mut dc_factory: Option<ID2D1Factory> = None;
        // SAFETY: `raw` は生きているデバイスコンテキスト。
        unsafe { raw.GetFactory(&mut dc_factory) };
        let dc_factory = dc_factory.expect("GetFactory");
        let rounded = D2D1_ROUNDED_RECT {
            rect: unit_rect_raw(),
            radiusX: 4.0,
            radiusY: 4.0,
        };
        // SAFETY: 角の丸い矩形は生きている局所変数。
        let geometry =
            unsafe { dc_factory.CreateRoundedRectangleGeometry(&rounded) }.expect("geometry");

        let bitmap = load_test_bitmap(&dc);

        // SAFETY: 名前と地域の文字列は静的な NUL 終端の UTF-16。
        let format = unsafe {
            dwrite.CreateTextFormat(
                w!("Segoe UI").as_ptr(),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                16.0,
                w!("en-us").as_ptr(),
            )
        }
        .expect("text format");
        let layout_text = utf16("Layout");
        // SAFETY: 文字列は長さとともに渡し、呼び出しの間生きている。
        let layout = unsafe {
            dwrite.CreateTextLayout(
                layout_text.as_ptr(),
                layout_text.len() as u32,
                &format,
                200.0,
                50.0,
            )
        }
        .expect("text layout");

        // SAFETY: `raw` は生きているデバイスコンテキストで、的は上で置いた。
        unsafe { raw.BeginDraw() };

        dc.set_transform(&Matrix3x2::identity());
        dc.clear(Some(&red()));
        dc.clear(None);

        let brush = dc
            .create_solid_color_brush(&red())
            .expect("create_solid_color_brush");
        let raw_brush: &ID2D1SolidColorBrush = brush.as_interface();

        dc.fill_rectangle(&unit_rect(), &brush);
        dc.fill_ellipse(Vector2 { x: 16.0, y: 16.0 }, 8.0, 8.0, &brush);
        // SAFETY: 形と塗りは同じ工場の生きている資源。
        unsafe { raw.FillGeometry(&geometry, raw_brush, None) };
        dc.draw_bitmap(
            &bitmap,
            Some(&unit_rect()),
            1.0,
            D2D1_INTERPOLATION_MODE_LINEAR,
            None,
        );
        let hi = utf16("Hi");
        let rect = unit_rect_raw();
        // SAFETY: 文字列と矩形は呼び出しの間生きている局所変数。
        unsafe {
            raw.DrawText(
                hi.as_ptr(),
                hi.len() as u32,
                &format,
                &rect,
                raw_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        };
        // SAFETY: レイアウトと塗りは生きている資源。
        unsafe {
            raw.DrawTextLayout(
                Vector2 { x: 0.0, y: 0.0 },
                &layout,
                raw_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            )
        };

        // DrawImage: 閉じた空のコマンドリストは有効な ID2D1Image
        let empty_cl = new_command_list(raw);
        empty_cl.close().expect("close empty cl");
        // SAFETY: 絵は閉じた生きている命令の列。
        unsafe {
            raw.DrawImage(
                empty_cl.as_interface::<ID2D1CommandList>(),
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            )
        };

        // SAFETY: 上の BeginDraw と対になる。
        unsafe { raw.EndDraw(None, None) }.ok().expect("EndDraw");
        cl.close().expect("close");
    });
}

/// WIC ソース（PBGRA32 変換済み）から D2D ビットマップを生成する。
fn load_test_bitmap(dc: &D2D1DeviceContext) -> D2D1Bitmap1 {
    let factory = wic_factory().expect("wic_factory");
    let factory: &IWICImagingFactory2 = factory.as_interface();
    let path_h = HSTRING::from(test_asset_path("test_8x8_rgba.png").as_os_str());
    // SAFETY: 道は呼び出しの間生きている HSTRING。
    let decoder = unsafe {
        factory.CreateDecoderFromFilename(
            &path_h,
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )
    }
    .expect("decoder");
    // SAFETY: `decoder` は生きている復号器。
    let frame = unsafe { decoder.GetFrame(0) }.expect("frame");

    // SAFETY: `factory` は生きている WIC の工場。
    let converter = unsafe { factory.CreateFormatConverter() }.expect("converter");
    // SAFETY: 源と画素の形式の GUID は呼び出しの間生きている。
    unsafe {
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
    }
    .ok()
    .expect("converter init");

    let dc: &ID2D1DeviceContext = dc.as_interface();
    // SAFETY: 源は初期化済みの生きている変換器。
    D2D1Bitmap1::new(
        unsafe { dc.CreateBitmapFromWicBitmap(&converter, None) }
            .expect("CreateBitmapFromWicBitmap"),
    )
}
