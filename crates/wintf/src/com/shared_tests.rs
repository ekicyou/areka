use super::*;
use core::mem::size_of;

#[test]
fn wrappers_are_one_com_pointer_wide() {
    let pointer = size_of::<*mut core::ffi::c_void>();
    let sizes = [
        size_of::<D2D1Factory>(),
        size_of::<D2D1Device>(),
        size_of::<D2D1DeviceContext>(),
        size_of::<D2D1CommandList>(),
        size_of::<D2D1Bitmap1>(),
        size_of::<D2D1Image>(),
        size_of::<D2D1Geometry>(),
        size_of::<D2D1SolidColorBrush>(),
        size_of::<DWriteFactory2>(),
        size_of::<DWriteTextFormat>(),
        size_of::<DWriteTextLayout>(),
        size_of::<WICImagingFactory2>(),
        size_of::<WICBitmapSource>(),
        size_of::<D3D11Device>(),
        size_of::<D3D11DeviceContext>(),
        size_of::<DXGIDevice4>(),
        size_of::<Compositor>(),
        size_of::<Visual>(),
        size_of::<CompositionDrawingSurface>(),
        size_of::<CompositionSurfaceBrush>(),
        size_of::<CompositionGraphicsDevice>(),
        size_of::<DesktopWindowTarget>(),
        size_of::<DispatcherQueueController>(),
    ];
    assert_eq!(sizes.len(), 23);
    assert!(sizes.iter().all(|&s| s == pointer), "{sizes:?}");
}

/// `new`・`as_interface`・`from_ref`・`get` は同じ COM のポインタを指したまま行き来する。
#[test]
fn wrapper_entries_and_exits_keep_the_same_pointer() {
    let factory = crate::com::dwrite::dwrite_create_factory(bindings::DWRITE_FACTORY_TYPE_SHARED)
        .expect("DWriteCreateFactory");
    let raw = factory.get().as_raw();

    let inner: &bindings::IDWriteFactory2 = factory.as_interface();
    assert_eq!(inner.as_raw(), raw);

    let seen = DWriteFactory2::from_ref(inner);
    assert_eq!(seen.get().as_raw(), raw);
    assert_eq!(seen, &factory);

    let moved = DWriteFactory2::new(inner.clone());
    assert_eq!(moved.get().as_raw(), raw);
}
