//! 試験の側の束縛の COM を `wintf` の包む構造体・借りの受け口・`from_ref` へ渡す前と後で、参照の数が変わらないこと。
//!
//! 数は `AddRef` の戻りから読む。COM の約束では数は目安だが、DirectWrite と D2D は実の数を返す。

use bevy_ecs::world::World;
use windows_core::{IUnknown_Vtbl, Interface, w};
use windows_numerics::Matrix3x2;
use wintf::com::dwrite::dwrite_create_factory;
use wintf::com::shared::{
    D2D1Bitmap1, D2D1Device, D2D1DeviceContext, DWriteTextFormat, DWriteTextLayout,
};
use wintf::ecs::layout::Arrangement;
use wintf::ecs::{GraphicsCore, Size, Visual, render_tree_offscreen};
use wintf::numerics::RectF;

use super::common::with_com_initialized;
use crate::bindings::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PIXEL_FORMAT, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DXGI_FORMAT_B8G8R8A8_UNORM, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, IDWriteFactory2,
    IDWriteTextFormat, IDWriteTextLayout,
};

/// `object` の今の参照の数。
fn ref_count<T: Interface>(object: &T) -> u32 {
    let raw = object.as_raw();
    // SAFETY: `raw` は生きている COM のポインタで、先頭は `IUnknown` の vtable を指す。足した 1 つはすぐ返す。
    unsafe {
        let vtable = &**(raw as *const *const IUnknown_Vtbl);
        let count = (vtable.AddRef)(raw) - 1;
        (vtable.Release)(raw);
        count
    }
}

fn text_format(factory: &IDWriteFactory2) -> IDWriteTextFormat {
    // SAFETY: 名前と地域の文字列は静的な NUL 終端の UTF-16。
    unsafe {
        factory.CreateTextFormat(
            w!("Segoe UI").as_ptr(),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            16.0,
            w!("en-us").as_ptr(),
        )
    }
    .expect("text format")
}

fn text_layout(factory: &IDWriteFactory2, format: &IDWriteTextFormat) -> IDWriteTextLayout {
    let text: Vec<u16> = "Layout".encode_utf16().collect();
    // SAFETY: 文字列は長さとともに渡し、呼び出しの間生きている。
    unsafe { factory.CreateTextLayout(text.as_ptr(), text.len() as u32, format, 200.0, 50.0) }
        .expect("text layout")
}

/// 外の crate の借りの受け口と同じ形で、受けた COM を自分の束縛の型として借りて読む。
fn layout_max_width<T: Interface>(layout: &T) -> f32 {
    let layout: &IDWriteTextLayout = layout.as_interface();
    // SAFETY: `layout` は生きているレイアウト。
    unsafe { layout.GetMaxWidth() }
}

fn bitmap(dc: &ID2D1DeviceContext, options: i32) -> ID2D1Bitmap1 {
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    };
    // SAFETY: 中身は渡さず、性質は呼び出しの間生きている局所変数。
    unsafe {
        dc.CreateBitmap(
            D2D_SIZE_U {
                width: 8,
                height: 8,
            },
            None,
            0,
            &properties,
        )
    }
    .expect("CreateBitmap")
}

fn real_gpu_device() -> (GraphicsCore, ID2D1Device) {
    let core = GraphicsCore::new().expect("GraphicsCore::new");
    let device = core
        .d2d_device()
        .expect("device")
        .as_interface::<ID2D1Device>()
        .clone();
    (core, device)
}

#[test]
fn ref_count_sees_a_clone_and_its_drop() {
    with_com_initialized(|| {
        let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
        let format = text_format(factory.as_interface());
        let before = ref_count(&format);

        let held = format.clone();
        assert_eq!(ref_count(&format), before + 1);
        drop(held);
        assert_eq!(ref_count(&format), before);
    });
}

// ============================================================
// 包む構造体
// ============================================================

#[test]
fn text_format_keeps_its_count_through_new_and_as_interface() {
    with_com_initialized(|| {
        let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
        let format = text_format(factory.as_interface());
        let before = ref_count(&format);

        let wrapped = DWriteTextFormat::new(format);
        let borrowed: &IDWriteTextFormat = wrapped.as_interface();

        assert_eq!(ref_count(borrowed), before);
    });
}

#[test]
fn d2d_device_keeps_its_count_through_new_and_as_interface_on_real_gpu() {
    with_com_initialized(|| {
        let (_core, device) = real_gpu_device();
        let before = ref_count(&device);

        let wrapped = D2D1Device::new(device);
        let borrowed: &ID2D1Device = wrapped.as_interface();

        assert_eq!(ref_count(borrowed), before);
    });
}

// ============================================================
// 借りの受け口
// ============================================================

#[test]
fn text_layout_keeps_its_count_through_a_borrowing_receiver() {
    with_com_initialized(|| {
        let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
        let factory: &IDWriteFactory2 = factory.as_interface();
        let layout = DWriteTextLayout::new(text_layout(factory, &text_format(factory)));
        let before = ref_count(layout.as_interface::<IDWriteTextLayout>());

        let width = layout_max_width(layout.as_interface::<IDWriteTextLayout>());

        assert_eq!(width, 200.0);
        assert_eq!(
            ref_count(layout.as_interface::<IDWriteTextLayout>()),
            before
        );
    });
}

#[test]
fn d2d_device_keeps_its_count_through_render_tree_offscreen_on_real_gpu() {
    with_com_initialized(|| {
        let (_core, device) = real_gpu_device();
        let mut world = World::new();
        let root = world
            .spawn((
                Visual::default(),
                Arrangement {
                    size: Size {
                        width: 8.0,
                        height: 8.0,
                    },
                    ..Default::default()
                },
            ))
            .id();
        let before = ref_count(&device);

        render_tree_offscreen(&device, &mut world, root, (8, 8), Matrix3x2::identity())
            .expect("render_tree_offscreen");

        assert_eq!(ref_count(&device), before);
    });
}

// ============================================================
// from_ref
// ============================================================

#[test]
fn device_context_keeps_its_count_through_from_ref_set_transform_on_real_gpu() {
    with_com_initialized(|| {
        let (_core, device) = real_gpu_device();
        // SAFETY: `device` は生きている D2D のデバイス。
        let dc = unsafe { device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
            .expect("device context");
        let before = ref_count(&dc);

        D2D1DeviceContext::from_ref(&dc).set_transform(&Matrix3x2::translation(1.0, 2.0));

        assert_eq!(ref_count(&dc), before);
    });
}

#[test]
fn bitmap_keeps_its_count_through_from_ref_draw_bitmap_on_real_gpu() {
    with_com_initialized(|| {
        let (_core, device) = real_gpu_device();
        // SAFETY: `device` は生きている D2D のデバイス。
        let dc = unsafe { device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
            .expect("device context");
        let target = bitmap(&dc, D2D1_BITMAP_OPTIONS_TARGET);
        let source = bitmap(&dc, D2D1_BITMAP_OPTIONS_NONE);
        let before = ref_count(&source);

        // SAFETY: 的は同じデバイスの生きている的のビットマップ。
        unsafe {
            dc.SetTarget(&target);
            dc.BeginDraw();
        }
        D2D1DeviceContext::from_ref(&dc).draw_bitmap(
            D2D1Bitmap1::from_ref(&source),
            Some(&RectF {
                left: 0.0,
                top: 0.0,
                right: 8.0,
                bottom: 8.0,
            }),
            1.0,
            D2D1_INTERPOLATION_MODE_LINEAR,
            None,
        );
        // SAFETY: 上の BeginDraw と対になる。
        unsafe { dc.EndDraw(None, None) }.ok().expect("EndDraw");

        assert_eq!(ref_count(&source), before);
    });
}
