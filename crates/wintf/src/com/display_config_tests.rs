use super::*;
use crate::bindings::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, POINT};

#[test]
fn sdr_white_level_1000_is_80_nits() {
    assert_eq!(sdr_white_nits(1000), 80.0);
    assert_eq!(sdr_white_nits(2500), 200.0);
    assert_eq!(sdr_white_nits(0), 0.0);
}

#[test]
fn advanced_color_enabled_is_bit_1() {
    assert!(!advanced_color_enabled(0b01));
    assert!(advanced_color_enabled(0b10));
    assert!(advanced_color_enabled(0b11));
    assert!(!advanced_color_enabled(0));
}

#[test]
fn device_names_compare_up_to_nul() {
    let a: Vec<u16> = "\\\\.\\DISPLAY1\0garbage".encode_utf16().collect();
    let b: Vec<u16> = "\\\\.\\DISPLAY1\0".encode_utf16().collect();
    let c: Vec<u16> = "\\\\.\\DISPLAY12\0".encode_utf16().collect();
    assert!(same_device_name(&a, &b));
    assert!(!same_device_name(&b, &c));
}

#[test]
fn primary_monitor_reads_positive_white() {
    // SAFETY: MonitorFromPoint は引数を読むだけで、主画面の HMONITOR を返す。
    let monitor =
        unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY as u32) };
    let out = read(MonitorHandle::from_raw(monitor as *mut core::ffi::c_void))
        .expect("primary monitor output");
    assert!(out.sdr_white_nits.is_finite() && out.sdr_white_nits > 0.0);
}

#[test]
fn invalid_monitor_is_err() {
    assert!(read(MonitorHandle::from_raw(std::ptr::null_mut())).is_err());
}
