//! 通知領域のアイコンの絵の読み・寸法合わせ・アイコンの取っ手。

use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

use windows_core::{PCWSTR, w};

use tracing::warn;

use crate::api::IconPixels;
use crate::bindings::{
    CreateIconFromResourceEx, DestroyIcon, FindWindowW, GetDpiForMonitor, GetModuleHandleW,
    GetSystemMetrics, GetSystemMetricsForDpi, HICON, HINSTANCE, HMONITOR, IMAGE_ICON,
    LR_LOADFROMFILE, LoadImageW, MDT_EFFECTIVE_DPI, MONITOR_DEFAULTTOPRIMARY, MonitorFromWindow,
    SM_CXSMICON,
};

const ICON_RESOURCE_VERSION: u32 = 0x0003_0000;
const BITMAP_INFO_HEADER_LEN: u32 = 40;

/// 絵を縦横の比を保って一辺 `size` の正方形の中央に収め、α を掛けない BGRA8 で返す。
///
/// 余りは透明。色は α を掛けたまま面積平均し、最後に α で割り戻す。
pub(crate) fn fit(pixels: &IconPixels, size: u32) -> Result<Vec<u8>, String> {
    let (w, h) = (pixels.width, pixels.height);
    if w == 0 || h == 0 || size == 0 {
        return Err(format!("empty picture or square: {w}x{h} into {size}"));
    }
    if pixels.bgra.len() as u64 != u64::from(w) * u64::from(h) * 4 {
        return Err(format!(
            "pixel buffer is {} bytes, expected {w}x{h}x4",
            pixels.bgra.len()
        ));
    }
    let (fw, fh) = if w >= h {
        (size, scaled(h, size, w))
    } else {
        (scaled(w, size, h), size)
    };
    let (left, top) = ((size - fw) / 2, (size - fh) / 2);
    let columns: Vec<_> = (0..fw).map(|x| coverage(x, fw, w)).collect();
    let rows: Vec<_> = (0..fh).map(|y| coverage(y, fh, h)).collect();

    let mut out = vec![0u8; size as usize * size as usize * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, column) in columns.iter().enumerate() {
            let mut sum = [0f64; 4];
            let mut area = 0f64;
            for &(sy, wy) in row {
                for &(sx, wx) in column {
                    let i = (sy as usize * w as usize + sx as usize) * 4;
                    let weight = wx * wy;
                    for (s, &c) in sum.iter_mut().zip(&pixels.bgra[i..i + 4]) {
                        *s += f64::from(c) * weight;
                    }
                    area += weight;
                }
            }
            let alpha = sum[3] / area;
            let o = ((top as usize + y) * size as usize + left as usize + x) * 4;
            let a = alpha.round() as u8;
            if a == 0 {
                continue;
            }
            for k in 0..3 {
                out[o + k] = (sum[k] / area * 255.0 / alpha).round().min(255.0) as u8;
            }
            out[o + 3] = a;
        }
    }
    Ok(out)
}

fn scaled(short: u32, size: u32, long: u32) -> u32 {
    let n = (u64::from(short) * u64::from(size) + u64::from(long) / 2) / u64::from(long);
    (n as u32).max(1)
}

/// 出力の `i` 番目が覆う元の画素と、その覆う長さ。
fn coverage(i: u32, out_len: u32, src_len: u32) -> Vec<(u32, f64)> {
    let ratio = f64::from(src_len) / f64::from(out_len);
    let (lo, hi) = (f64::from(i) * ratio, f64::from(i + 1) * ratio);
    let last = (hi.ceil() as u32).min(src_len);
    (lo.floor() as u32..last)
        .map(|j| (j, hi.min(f64::from(j + 1)) - lo.max(f64::from(j))))
        .filter(|&(_, w)| w > 0.0)
        .collect()
}

/// 持ち主が落ちるときに壊すアイコンの取っ手。
pub(crate) struct OwnedIcon(HICON);

impl OwnedIcon {
    pub(crate) fn handle(&self) -> HICON {
        self.0
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: self.0 came from CreateIconFromResourceEx or LoadImageW without LR_SHARED, is owned
        // only here, and is destroyed once.
        if !unsafe { DestroyIcon(self.0) }.as_bool() {
            warn!(error = %windows_core::Error::from_thread(), "[tray_picture] DestroyIcon failed");
        }
    }
}

/// α を掛けない BGRA8 の一辺 `size` の正方形から、32 ビットのアイコンの取っ手を作る。
pub(crate) fn create_icon(bgra: &[u8], size: u32) -> Result<OwnedIcon, String> {
    if size == 0 || bgra.len() as u64 != u64::from(size) * u64::from(size) * 4 {
        return Err(format!(
            "icon pixels are {} bytes for a {size} square",
            bgra.len()
        ));
    }
    let mut bits = icon_resource_bits(bgra, size);
    let len =
        u32::try_from(bits.len()).map_err(|_| format!("icon of {size} square is too large"))?;
    let side = size as i32;
    // SAFETY: bits is a complete BITMAPINFOHEADER + 32-bit XOR image + AND mask of `len` bytes,
    // alive for the call; the function copies it and does not keep the pointer.
    let icon = unsafe {
        CreateIconFromResourceEx(
            bits.as_mut_ptr(),
            len,
            true.into(),
            ICON_RESOURCE_VERSION,
            side,
            side,
            0,
        )
    };
    if icon.is_null() {
        return Err(format!(
            "CreateIconFromResourceEx refused a {size} square: {}",
            windows_core::Error::from_thread()
        ));
    }
    Ok(OwnedIcon(icon))
}

/// アイコンのリソースの形（下の行から並ぶ色と、透明を 1 とする AND の面）。
fn icon_resource_bits(bgra: &[u8], size: u32) -> Vec<u8> {
    let side = size as usize;
    let mask_stride = side.div_ceil(32) * 4;
    let mut bits = Vec::with_capacity(40 + side * side * 4 + mask_stride * side);
    for v in [BITMAP_INFO_HEADER_LEN, size, size * 2] {
        bits.extend_from_slice(&v.to_le_bytes());
    }
    bits.extend_from_slice(&1u16.to_le_bytes());
    bits.extend_from_slice(&32u16.to_le_bytes());
    bits.extend_from_slice(&[0; 24]);
    for row in bgra.chunks_exact(side * 4).rev() {
        bits.extend_from_slice(row);
    }
    for row in bgra.chunks_exact(side * 4).rev() {
        let mut mask = vec![0u8; mask_stride];
        for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
            if px[3] == 0 {
                mask[x / 8] |= 0x80 >> (x % 8);
            }
        }
        bits.extend_from_slice(&mask);
    }
    bits
}

/// 通知領域のアイコンの一辺（タスクバーの在るモニターの DPI・タスクバーが無ければ主モニター）。
pub(crate) fn tray_icon_side() -> u32 {
    // SAFETY: both arguments are a static NUL-terminated string or null.
    let tray = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) };
    // The monitor's DPI changes on a scale change before Explorer updates its taskbar window.
    // SAFETY: MonitorFromWindow only reads the window; a null or gone window gives the primary monitor.
    let monitor = unsafe { MonitorFromWindow(tray, MONITOR_DEFAULTTOPRIMARY as u32) };
    icon_side_at(monitor_dpi(monitor).unwrap_or(0))
}

/// モニターの拡大率に合わせた DPI。取れなければ `None`。
pub(crate) fn monitor_dpi(monitor: HMONITOR) -> Option<u32> {
    let (mut x, mut y) = (0, 0);
    // SAFETY: x and y are locals written by the call; a bad monitor handle only fails.
    let known = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok();
    known.then_some(x)
}

fn icon_side_at(dpi: u32) -> u32 {
    // SAFETY: both functions only read a system value.
    let side = unsafe {
        if dpi == 0 {
            GetSystemMetrics(SM_CXSMICON)
        } else {
            GetSystemMetricsForDpi(SM_CXSMICON, dpi)
        }
    };
    side.max(1) as u32
}

/// exe のリソースの組 `group` の標準のアイコンを、一辺 `size` で読む。
pub(crate) fn load_standard(group: u16, size: u32) -> Result<OwnedIcon, String> {
    // SAFETY: a null name gives this exe's module handle, which is never freed.
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) };
    // An integer resource id travels in the low word of the name pointer (MAKEINTRESOURCEW).
    let name = PCWSTR(usize::from(group) as *const u16);
    load_image(module, name, size, 0)
        .map_err(|e| format!("standard icon group {group} at {size}: {e}"))
}

/// ファイルから読んだ絵。通知領域は取っ手に、一覧は画素に直して使う。
pub(crate) enum FilePicture {
    Icon(OwnedIcon),
    /// `fit` が返した、α を掛けない BGRA8 の正方形。
    Pixels(Vec<u8>),
}

/// ファイルを通知領域のアイコンの取っ手にする。
pub(crate) fn load_file(
    path: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
    size: u32,
) -> Result<OwnedIcon, String> {
    match read_file(path, decode, size)? {
        FilePicture::Icon(icon) => Ok(icon),
        FilePicture::Pixels(pixels) => create_icon(&pixels, size),
    }
}

/// 通知領域へ当てるときと同じ読み方で、絵のファイルが読めるかを答える。
///
/// どのスレッドからでも呼べる。呼ぶスレッドの COM は、`decode` が要る形で初期化しておく。
pub fn probe_icon(
    file: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
) -> Result<(), String> {
    load_file(file, decode, tray_icon_side()).map(drop)
}

/// ファイルをアイコンとして読み、断られたら `decode` の絵を一辺 `size` に収める。
pub(crate) fn read_file(
    path: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
    size: u32,
) -> Result<FilePicture, String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(once(0)).collect();
    let refused = match load_image(
        null_mut(),
        PCWSTR(wide.as_ptr()),
        size,
        LR_LOADFROMFILE as u32,
    ) {
        Ok(icon) => return Ok(FilePicture::Icon(icon)),
        Err(e) => e,
    };
    let pixels = decode(path).map_err(|e| {
        format!("not a Windows icon ({refused}) and the picture reader refused it: {e}")
    })?;
    fit(&pixels, size).map(FilePicture::Pixels)
}

fn load_image(module: HINSTANCE, name: PCWSTR, size: u32, flags: u32) -> Result<OwnedIcon, String> {
    let side = size as i32;
    // SAFETY: `name` is a NUL-terminated path that outlives the call (LR_LOADFROMFILE) or an
    // integer resource id in `module`; without LR_SHARED the returned icon is owned by the caller.
    let icon = unsafe { LoadImageW(module, name, IMAGE_ICON as u32, side, side, flags) };
    if icon.is_null() {
        let e = windows_core::Error::from_thread();
        // LoadImageW leaves the last error at 0 when it refuses a readable file that is no icon.
        return Err(if e.code().is_ok() {
            "no error code".into()
        } else {
            e.to_string()
        });
    }
    Ok(OwnedIcon(icon.cast()))
}

#[cfg(test)]
#[path = "tray_picture_tests.rs"]
pub(crate) mod tests;
