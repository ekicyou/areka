//! 画面の並び（作業域・拡大率）と、画面に出ているカーソルの絵の範囲・大きさの設定の読み。

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_core::{BOOL, Interface};

use crate::bindings::{
    D3D_DRIVER_TYPE_HARDWARE, D3D11_SDK_VERSION, D3D11CreateDevice, DXGI_ERROR_WAIT_TIMEOUT,
    DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_POINTER_SHAPE_INFO,
    DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR,
    DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, DXGI_OUTPUT_DESC, EnumDisplayMonitors,
    GetDpiForMonitor, GetMonitorInfoW, GetSystemMetricsForDpi, HDC, HMONITOR, ID3D11Device,
    IDXGIDevice, IDXGIOutput1, LPARAM, MDT_EFFECTIVE_DPI, MONITORINFO, RECT, SM_CXCURSOR,
    SPI_GETMOUSEHOVERTIME, SPI_GETSCREENSAVERRUNNING, SystemParametersInfoW,
};
use crate::common::per_monitor;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 画面 1 枚。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Screen {
    pub(crate) work: [i32; 4],
    pub(crate) dpi: u32,
    pub(crate) primary: bool,
}

/// 今の画面（主画面が先頭）。
pub(crate) fn screens() -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        // SAFETY: l は screens の中で生きる Vec を指し、EnumDisplayMonitors の間だけ使う。
        unsafe { &mut *(l as *mut Vec<HMONITOR>) }.push(m);
        BOOL(1)
    }
    per_monitor();
    let mut monitors: Vec<HMONITOR> = Vec::new();
    // SAFETY: monitors は EnumDisplayMonitors が戻るまで生きる。コールバックはそれを &mut で読む。
    let listed = unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(each),
            &raw mut monitors as LPARAM,
        )
    };
    assert!(listed.as_bool(), "画面を並べられません");
    let mut screens: Vec<Screen> = monitors
        .into_iter()
        .map(|m| {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: info はローカルの MONITORINFO で、cbSize を埋めてから渡す。
            let ok = unsafe { GetMonitorInfoW(m, &mut info) }.as_bool();
            assert!(ok, "画面の作業域を読めません");
            let (mut dpi, mut same) = (0, 0);
            // SAFETY: dpi と same はローカルの u32 で、そこへ書くだけ。
            unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same) }
                .ok()
                .expect("画面の拡大率を読めません");
            let (w, r) = (info.rcWork, info.rcMonitor);
            Screen {
                work: [w.left, w.top, w.right, w.bottom],
                dpi,
                primary: (r.left, r.top) == (0, 0),
            }
        })
        .collect();
    screens.sort_by_key(|s| !s.primary);
    screens
}

/// 画面の拡大率での、標準のカーソルの大きさ。
pub(crate) fn cursor_extent(dpi: u32) -> i32 {
    // SAFETY: 系の値を読むだけ。
    unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, dpi) }
}

/// Windows の設定のカーソルの大きさ（96 DPI での画素・標準は 32）。設定の値が無ければ `None`。
pub(crate) fn cursor_setting() -> Option<u32> {
    let o = Command::new("reg")
        .args([
            "query",
            r"HKCU\Control Panel\Cursors",
            "/v",
            "CursorBaseSize",
        ])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    parse_dword(&String::from_utf8_lossy(&o.stdout))
}

/// 止まったとみなす時間（ミリ秒）。
pub(crate) fn hover_ms() -> u64 {
    let mut ms = 0u32;
    // SAFETY: SPI_GETMOUSEHOVERTIME は ms へ u32 を 1 つ書くだけ。
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETMOUSEHOVERTIME as u32, 0, (&raw mut ms).cast(), 0) };
    assert!(ok.as_bool(), "止まったとみなす時間を読めません");
    u64::from(ms)
}

/// 画面が使えるまで待つ。前の走りの窓が閉じた直後は、前面の窓がしばらく無い。
pub(crate) fn wait_desktop() {
    let until = Instant::now() + Duration::from_secs(10);
    while let Some(why) = desktop_away() {
        assert!(
            Instant::now() < until,
            "画面が 10 秒待っても使えない: {why}"
        );
        sleep(Duration::from_millis(50));
    }
}

/// 入力と写しが届かない画面なら、その理由。
fn desktop_away() -> Option<&'static str> {
    let mut saver = BOOL(0);
    // SAFETY: SPI_GETSCREENSAVERRUNNING は saver へ BOOL を 1 つ書くだけ。
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING as u32,
            0,
            (&raw mut saver).cast(),
            0,
        )
    };
    if !ok.as_bool() || saver.as_bool() {
        Some("スクリーンセーバーが動いている")
    } else if crate::desktop::foreground() == 0 {
        Some("前面の窓が無い（画面のロック中など）")
    } else {
        None
    }
}

/// `reg query` の出力の `0x..` の値。
pub(super) fn parse_dword(text: &str) -> Option<u32> {
    let digits = text.split_once("REG_DWORD")?.1.trim().strip_prefix("0x")?;
    let digits = digits.split_whitespace().next()?;
    u32::from_str_radix(digits, 16).ok()
}

/// 点の在る画面に出ているカーソルの絵。
#[derive(Debug, Clone)]
pub(crate) struct CursorPicture {
    pub(crate) kind: i32,
    pub(crate) size: (u32, u32),
    pub(crate) pitch: u32,
    pub(crate) hot: (i32, i32),
    pub(crate) bytes: Vec<u8>,
}

impl CursorPicture {
    fn shows(&self, x: u32, y: u32) -> bool {
        let row = |y: u32| (y * self.pitch) as usize;
        if self.kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME {
            // The AND mask is above the XOR mask; AND 1 with XOR 0 leaves the screen as it is.
            let bit = |y: u32| self.bytes[row(y) + x as usize / 8] >> (7 - x % 8) & 1;
            return !(bit(y) == 1 && bit(y + self.size.1 / 2) == 0);
        }
        let at = row(y) + x as usize * 4;
        let pixel = &self.bytes[at..at + 4];
        match self.kind {
            DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR => pixel[3] != 0,
            DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR => pixel != [0, 0, 0, 0xFF],
            kind => panic!("知らない種類のカーソルの絵: {kind}"),
        }
    }

    /// 指す点が `at` に在るときの、見える画素を囲む画面の矩形。1 画素も見えなければ `None`。
    pub(crate) fn on_screen(&self, (x, y): (i32, i32)) -> Option<[i32; 4]> {
        let height = if self.kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME {
            self.size.1 / 2
        } else {
            self.size.1
        };
        let seen: Vec<(i32, i32)> = (0..height)
            .flat_map(|py| (0..self.size.0).map(move |px| (px, py)))
            .filter(|&(px, py)| self.shows(px, py))
            .map(|(px, py)| (px as i32, py as i32))
            .collect();
        let (left, top) = (x - self.hot.0, y - self.hot.1);
        Some([
            left + seen.iter().map(|p| p.0).min()?,
            top + seen.iter().map(|p| p.1).min()?,
            left + seen.iter().map(|p| p.0).max()? + 1,
            top + seen.iter().map(|p| p.1).max()? + 1,
        ])
    }
}

/// 点の在る画面の、OS が画面に重ねているカーソルの絵を写す（Desktop Duplication）。
///
/// 画面の写しにはカーソルが入らず、カーソルの取っ手の絵の大きさは、大きくする設定が効いた後の大きさとは限らない。
pub(crate) fn cursor_picture((x, y): (i32, i32)) -> Result<CursorPicture, String> {
    let failed =
        |what: &'static str| move |e: windows_core::Error| format!("{what}_{:#010x}", e.code().0);
    per_monitor();
    let mut device: *mut c_void = std::ptr::null_mut();
    // SAFETY: 要らない出の先は null、device は生きた変数で、成功なら所有つきのポインタが入る。
    let device = unsafe {
        D3D11CreateDevice(
            std::ptr::null_mut(),
            D3D_DRIVER_TYPE_HARDWARE,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
            0,
            D3D11_SDK_VERSION as u32,
            &mut device,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
        .ok()
        .map_err(failed("D3D11CreateDevice"))?;
        ID3D11Device::from_raw(device)
    };
    // SAFETY: 生きた装置からの問い合わせ。
    let adapter = unsafe { device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()) }
        .map_err(failed("GetAdapter"))?;
    let mut index = 0;
    let output = loop {
        let mut desc = DXGI_OUTPUT_DESC::default();
        // SAFETY: 出力が尽きれば失敗が返り、`?` で抜ける。desc は生きた書き込み先。
        let output = unsafe {
            let output = adapter.EnumOutputs(index).map_err(failed("EnumOutputs"))?;
            output.GetDesc(&mut desc).ok().map_err(failed("GetDesc"))?;
            output
        };
        let r = desc.DesktopCoordinates;
        if (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y) {
            break output;
        }
        index += 1;
    };
    // SAFETY: 出力と装置は生きている。
    let dupl = unsafe {
        output
            .cast::<IDXGIOutput1>()
            .and_then(|o| o.DuplicateOutput(&device))
    }
    .map_err(failed("DuplicateOutput"))?;
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        // SAFETY: info は生きた書き込み先。受け取れたら、この回の中で 1 回だけ返す。
        match unsafe { dupl.AcquireNextFrame(100, &mut info) } {
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
            Err(e) => return Err(failed("AcquireNextFrame")(e)),
            Ok(_) => {}
        }
        let mut bytes = vec![0u8; info.PointerShapeBufferSize as usize];
        let mut shape = DXGI_OUTDUPL_POINTER_SHAPE_INFO::default();
        let mut needed = 0;
        let read = (!bytes.is_empty()).then(|| {
            // SAFETY: bytes は渡した長さを持ち、ほかの出の先も生きた変数。
            unsafe {
                dupl.GetFramePointerShape(
                    bytes.len() as u32,
                    bytes.as_mut_ptr().cast(),
                    &mut needed,
                    &mut shape,
                )
            }
        });
        // SAFETY: 上の AcquireNextFrame と対。
        unsafe { dupl.ReleaseFrame() }
            .ok()
            .map_err(failed("ReleaseFrame"))?;
        if let Some(read) = read {
            read.ok().map_err(failed("GetFramePointerShape"))?;
            return Ok(CursorPicture {
                kind: shape.Type as i32,
                size: (shape.Width, shape.Height),
                pitch: shape.Pitch,
                hot: (shape.HotSpot.x, shape.HotSpot.y),
                bytes,
            });
        }
    }
    Err("no_cursor_shape_arrived".to_owned())
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
