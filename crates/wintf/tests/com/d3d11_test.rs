//! `src/com/d3d11.rs` の D3D11 ラッパーのテスト。
//!
//! 生成パラメータは src/ecs/graphics/core.rs::create_device_3d を踏襲する。

use core::ptr::null_mut;

use crate::bindings::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_9_1, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use wintf::com::d3d11::*;
use wintf::com::shared::D3D11DeviceContext;
use wintf::ecs::window::ModuleHandle;

// ============================================================
// d3d11_create_device
// ============================================================

/// featurelevel / immediatecontext の出力パラメータ（Option → 生ポインタ
/// 変換ロジック）が双方とも書き込まれることを検証する。
#[test]
fn create_device_fills_optional_out_params() {
    let mut feature_level = 0;
    let mut context: Option<D3D11DeviceContext> = None;

    let _device = d3d11_create_device(
        D3D_DRIVER_TYPE_HARDWARE,
        ModuleHandle::from_raw(null_mut()),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION as u32,
        Some(&mut feature_level),
        Some(&mut context),
    )
    .expect("d3d11_create_device with out params");

    assert!(
        feature_level >= D3D_FEATURE_LEVEL_9_1,
        "feature level should be written: {:?}",
        feature_level
    );
    assert!(context.is_some(), "immediate context should be written");
}
