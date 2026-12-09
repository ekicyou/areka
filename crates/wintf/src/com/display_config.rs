//! 画面の SDR の白の明るさと HDR かどうかを OS の表示の構成から読む。

use std::sync::Once;

use tracing::{debug, info};
use windows_core::{Error, Result, WIN32_ERROR};

use crate::bindings::{
    ERROR_INSUFFICIENT_BUFFER, ERROR_NOT_FOUND, GetMonitorInfoW, HMONITOR, MONITORINFO,
    MONITORINFOEXW,
};
use crate::bindings_display_config::{
    DISPLAYCONFIG_ADVANCED_COLOR_MODE, DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR,
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2,
    DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE,
    DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL,
    DISPLAYCONFIG_SOURCE_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    LUID, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use crate::ecs::window::MonitorHandle;

/// 画面の出口の明るさの情報。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorOutput {
    pub hdr: bool,
    pub sdr_white_nits: f32,
}

/// 画面の HDR の状態と SDR の白の明るさ（nit）を読む。
///
/// 画面に合う有効な表示の経路が無いときは `ERROR_NOT_FOUND` の HRESULT を返す。
pub fn read(monitor: MonitorHandle) -> Result<MonitorOutput> {
    static FALLBACK_NOTED: Once = Once::new();
    let device = gdi_device_name(monitor.get())?;
    for path in active_paths()? {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(),
                path.sourceInfo.adapterId,
                path.sourceInfo.id,
            ),
            ..Default::default()
        };
        // SAFETY: header は source 自身を指し、size はその構造体の大きさ。呼び出しの間 source は生きている。
        check(unsafe { DisplayConfigGetDeviceInfo(&mut source.header) })?;
        if !same_device_name(&source.viewGdiDeviceName, &device) {
            continue;
        }

        let target = &path.targetInfo;
        let mut color2 = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2 {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO_2,
                size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2>(),
                target.adapterId,
                target.id,
            ),
            ..Default::default()
        };
        // SAFETY: header は color2 自身を指し、size はその構造体の大きさ。
        let status = unsafe { DisplayConfigGetDeviceInfo(&mut color2.header) };
        let color_mode = if status == 0 {
            Ok(color2.activeColorMode)
        } else {
            Err(status)
        };
        let hdr = decide_hdr(
            color_mode,
            || {
                let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
                    header: header(
                        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                        size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(),
                        target.adapterId,
                        target.id,
                    ),
                    ..Default::default()
                };
                // SAFETY: header は color 自身を指し、size はその構造体の大きさ。
                check(unsafe { DisplayConfigGetDeviceInfo(&mut color.header) })?;
                // SAFETY: 共用体の両方の枠は同じ u32 で、どちらで読んでも値は定まる。
                Ok(unsafe { color.Anonymous.value })
            },
            &FALLBACK_NOTED,
        )?;

        let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(),
                target.adapterId,
                target.id,
            ),
            SDRWhiteLevel: 0,
        };
        // SAFETY: header は white 自身を指し、size はその構造体の大きさ。
        check(unsafe { DisplayConfigGetDeviceInfo(&mut white.header) })?;

        return Ok(MonitorOutput {
            hdr,
            sdr_white_nits: sdr_white_nits(white.SDRWhiteLevel),
        });
    }
    Err(WIN32_ERROR(ERROR_NOT_FOUND as u32).into())
}

/// 第 2 版の色の出し方、断られたら第 1 版のビット欄から HDR かを決める。
fn decide_hdr(
    color_mode: core::result::Result<DISPLAYCONFIG_ADVANCED_COLOR_MODE, i32>,
    read_enabled_bits: impl FnOnce() -> Result<u32>,
    fallback_noted: &Once,
) -> Result<bool> {
    match color_mode {
        Ok(mode) => {
            let hdr = mode == DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR;
            debug!(
                color_info = "v2",
                active_color_mode = mode,
                hdr,
                "[display_config] hdr decided"
            );
            Ok(hdr)
        }
        Err(status) => {
            fallback_noted
                .call_once(|| info!(status, "[display_config] advanced color info 2 refused"));
            let hdr = advanced_color_enabled(read_enabled_bits()?);
            debug!(color_info = "v1", hdr, "[display_config] hdr decided");
            Ok(hdr)
        }
    }
}

/// `SDRWhiteLevel`（80 nit を 1000 とする値）を nit へ直す。
fn sdr_white_nits(level: u32) -> f32 {
    level as f32 / 1000.0 * 80.0
}

/// Advanced Color の情報のビット欄から「入っている」（ビット 1）を取る。
fn advanced_color_enabled(bits: u32) -> bool {
    bits & 0b10 != 0
}

/// NUL で終わる UTF-16 の 2 つの装置名が同じか。
fn same_device_name(a: &[u16], b: &[u16]) -> bool {
    fn trim(s: &[u16]) -> &[u16] {
        &s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]
    }
    trim(a) == trim(b)
}

fn gdi_device_name(monitor: HMONITOR) -> Result<[u16; 32]> {
    let mut info = MONITORINFOEXW {
        base: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: cbSize が MONITORINFOEXW を示すので、OS は info の全体へ書いてよい。
    if unsafe { GetMonitorInfoW(monitor, &mut info.base) }.as_bool() {
        Ok(info.szDevice)
    } else {
        Err(Error::from_thread())
    }
}

fn active_paths() -> Result<Vec<DISPLAYCONFIG_PATH_INFO>> {
    loop {
        let (mut n_paths, mut n_modes) = (0u32, 0u32);
        // SAFETY: 2 つの出力の引数は生きている u32 を指す。
        let sizes = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS as u32, &mut n_paths, &mut n_modes)
        };
        check(sizes)?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n_paths as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); n_modes as usize];
        // SAFETY: 配列の長さは渡した数と同じで、OS は数を書き戻す。
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS as u32,
                &mut n_paths,
                paths.as_mut_ptr(),
                &mut n_modes,
                modes.as_mut_ptr(),
                core::ptr::null_mut(),
            )
        };
        // 大きさを聞いた後に構成が変わると足りなくなる。聞き直す。
        if status == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        check(status)?;
        paths.truncate(n_paths as usize);
        return Ok(paths);
    }
}

fn header(
    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE,
    size: usize,
    adapter_id: LUID,
    id: u32,
) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type,
        size: size as u32,
        adapterId: adapter_id,
        id,
    }
}

fn check(code: i32) -> Result<()> {
    WIN32_ERROR(code as u32).ok()
}

#[cfg(test)]
#[path = "display_config_tests.rs"]
mod tests;
