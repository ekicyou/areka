use super::*;
use crate::bindings::{
    E_FAIL, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, OSVERSIONINFOW, POINT, RtlGetVersion,
};
use crate::bindings_display_config::{
    DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR, DISPLAYCONFIG_ADVANCED_COLOR_MODE_SDR,
    DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG,
};
use log_capture_kit::{ExpectField, capture, expect_one};
use std::cell::Cell;
use std::sync::Once;

fn decide_v2(mode: i32, bits: u32) -> (Result<bool>, bool) {
    let called = Cell::new(false);
    let hdr = decide_hdr(
        Ok(mode),
        || {
            called.set(true);
            Ok(bits)
        },
        &Once::new(),
    );
    (hdr, called.get())
}

#[test]
fn color_mode_hdr_is_hdr() {
    let (hdr, called) = decide_v2(DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR, 0);
    assert!(hdr.unwrap());
    assert!(!called);
}

#[test]
fn color_mode_wcg_is_not_hdr_even_if_enabled_bit_is_set() {
    let (hdr, called) = decide_v2(DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG, 0b10);
    assert!(!hdr.unwrap());
    assert!(!called);
}

#[test]
fn color_mode_sdr_is_not_hdr() {
    let (hdr, called) = decide_v2(DISPLAYCONFIG_ADVANCED_COLOR_MODE_SDR, 0b10);
    assert!(!hdr.unwrap());
    assert!(!called);
}

#[test]
fn unknown_color_mode_is_not_hdr_without_fallback() {
    for mode in [3, -1] {
        let (hdr, called) = decide_v2(mode, 0b10);
        assert!(!hdr.unwrap(), "mode {mode}");
        assert!(!called, "mode {mode}");
    }
}

#[test]
fn refused_color_info_2_falls_back_to_enabled_bit() {
    for status in [87, 50, 5, 31] {
        for (bits, expected) in [
            (0b10, true),
            (0b11, true),
            (0, false),
            (0b01, false),
            (0b101, false),
        ] {
            let called = Cell::new(false);
            let hdr = decide_hdr(
                Err(status),
                || {
                    called.set(true);
                    Ok(bits)
                },
                &Once::new(),
            );
            assert_eq!(hdr.unwrap(), expected, "status {status} bits {bits:#b}");
            assert!(called.get(), "status {status}");
        }
    }
}

#[test]
fn refused_color_info_2_and_failed_v1_is_err() {
    let hdr = decide_hdr(Err(87), || Err(E_FAIL.into()), &Once::new());
    assert_eq!(hdr.unwrap_err().code(), E_FAIL);
}

#[test]
fn first_fallback_is_noted_once_with_status() {
    let noted = Once::new();
    let (_, events) = capture(|| {
        decide_hdr(Err(87), || Ok(0), &noted).unwrap();
        decide_hdr(Err(87), || Ok(0), &noted).unwrap();
    });
    let refused = expect_one(&events, "advanced color info 2 refused");
    assert_eq!(refused.level, tracing::Level::INFO);
    assert_eq!(refused.expect_field("status"), "87");
    let v1 = events
        .iter()
        .filter(|e| e.message().contains("hdr decided"))
        .collect::<Vec<_>>();
    assert_eq!(v1.len(), 2, "{events:?}");
    assert!(v1.iter().all(|e| e.level == tracing::Level::DEBUG));
    assert_eq!(v1[0].field_str("color_info"), Some("v1"));
    assert_eq!(v1[0].expect_field("hdr"), "false");

    let (_, events) = capture(|| {
        decide_hdr(
            Ok(DISPLAYCONFIG_ADVANCED_COLOR_MODE_WCG),
            || Ok(0),
            &Once::new(),
        )
        .unwrap()
    });
    assert!(
        !events
            .iter()
            .any(|e| e.message().contains("advanced color info 2 refused")),
        "{events:?}"
    );
    let v2 = expect_one(&events, "hdr decided");
    assert_eq!(v2.field_str("color_info"), Some("v2"));
    assert_eq!(v2.expect_field("active_color_mode"), "1");
    assert_eq!(v2.expect_field("hdr"), "false");
}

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
fn primary_monitor_answers_color_info_2() {
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: dwOSVersionInfoSize が v の大きさを示し、v は呼び出しの間生きている。
    assert_eq!(unsafe { RtlGetVersion(&mut v) }.0, 0);
    let expected = if v.dwBuildNumber >= 26100 { "v2" } else { "v1" };

    // SAFETY: MonitorFromPoint は引数を読むだけで、主画面の HMONITOR を返す。
    let monitor =
        unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY as u32) };
    let (out, events) =
        capture(|| read(MonitorHandle::from_raw(monitor as *mut core::ffi::c_void)));
    out.expect("primary monitor output");
    let decided = expect_one(&events, "hdr decided");
    assert_eq!(
        decided.field_str("color_info"),
        Some(expected),
        "build {} {events:?}",
        v.dwBuildNumber
    );
}

#[test]
fn invalid_monitor_is_err() {
    assert!(read(MonitorHandle::from_raw(std::ptr::null_mut())).is_err());
}
