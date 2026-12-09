use core::ffi::c_void;
use core::ptr::{null, null_mut};

use windows_core::{Error, Result};

use crate::bindings::{D3D11CreateDevice, E_POINTER, ID3D11Device, ID3D11DeviceContext};
use crate::com::shared::{D3D11Device, D3D11DeviceContext};
use crate::ecs::window::ModuleHandle;

/// D3D11CreateDevice（既定のアダプター）
pub fn d3d11_create_device(
    drivertype: i32,
    software: ModuleHandle,
    flags: i32,
    pfeaturelevels: Option<&[i32]>,
    sdkversion: u32,
    featurelevel: Option<&mut i32>,
    immediatecontext: Option<&mut Option<D3D11DeviceContext>>,
) -> Result<D3D11Device> {
    let mut context: Option<ID3D11DeviceContext> = None;
    let device = create_device(
        drivertype,
        software,
        flags,
        pfeaturelevels.unwrap_or(&[]),
        sdkversion,
        featurelevel,
        immediatecontext.is_some().then_some(&mut context),
    )?;
    if let Some(out) = immediatecontext {
        *out = context.map(D3D11DeviceContext::new);
    }
    Ok(D3D11Device::new(device))
}

fn create_device(
    drivertype: i32,
    software: ModuleHandle,
    flags: i32,
    featurelevels: &[i32],
    sdkversion: u32,
    featurelevel: Option<&mut i32>,
    immediatecontext: Option<&mut Option<ID3D11DeviceContext>>,
) -> Result<ID3D11Device> {
    let mut device: Option<ID3D11Device> = None;
    // SAFETY: 出の場所はどれも `Option<I>`（null の COM のポインタと同じ表現）か生きている整数で、
    // 成功なら COM が参照 1 つずつを書き、`Option` が解放を引き受ける。機能の水準の配列は呼び出しの間生きている。
    unsafe {
        D3D11CreateDevice(
            null_mut(),
            drivertype,
            software.get(),
            flags as u32,
            if featurelevels.is_empty() {
                null()
            } else {
                featurelevels.as_ptr()
            },
            featurelevels.len() as u32,
            sdkversion,
            (&mut device as *mut Option<ID3D11Device>).cast::<*mut c_void>(),
            featurelevel.map_or(null_mut(), |v| v as *mut i32),
            immediatecontext.map_or(null_mut(), |v| {
                (v as *mut Option<ID3D11DeviceContext>).cast::<*mut c_void>()
            }),
        )
        .ok()?;
    }
    device.ok_or_else(|| Error::from_hresult(E_POINTER))
}
