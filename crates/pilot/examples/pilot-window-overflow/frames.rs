//! 画面の更新を 1 回ずつ受け取り（Desktop Duplication）、印の動きを記録する。

use std::ffi::c_void;
use std::sync::{LazyLock, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_core::{Error, Interface};

use crate::bindings::{
    D3D_DRIVER_TYPE_HARDWARE, D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_FORMAT_B8G8R8A8_UNORM,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED,
    DXGI_OUTDUPL_DESC, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTPUT_DESC, DXGI_SAMPLE_DESC, ID3D11Device,
    ID3D11DeviceContext, ID3D11Texture2D, IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication,
    IDXGIResource, QueryPerformanceCounter, QueryPerformanceFrequency, RECT,
};
use crate::capture::{Marks, expected, find};
use crate::geometry::{STRIPES, View, contains, shift, show, square};
use crate::log;

/// 印のまわりを見張る幅。これより遠くへずれた印は `none` になる。
const REACH: i32 = 300;
const ACQUIRE_MS: u32 = 16;

struct Screen {
    dupl: IDXGIOutputDuplication,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    /// 画面の形式と、同じ形式の読み取り用の写し先。形式は見張りの途中でも替わる。
    staging: Option<(i32, ID3D11Texture2D)>,
    /// 読む範囲（画面の座標）と、同じ範囲の出力の中の箱。
    area: RECT,
    region: D3D11_BOX,
}

/// 1 回の更新。画素の調べは受け取りを待たせないよう別のスレッドでするので、写したままを持つ。
struct Frame {
    number: u32,
    format: i32,
    bytes: Vec<u8>,
    area: RECT,
    /// 前に受け取ってからの更新の数。2 以上なら、間の更新は読めていない。
    accumulated: u32,
    /// 画面に出た時刻（`QueryPerformanceCounter` の値）。分からなければ `None`。
    presented: Option<i64>,
}

enum Next {
    Frame(Frame),
    Idle,
    /// OS が受け取りを打ち切った。作り直せば続けられる。
    Lost,
}

#[derive(Default)]
struct Count {
    frames: u32,
    missed: u32,
    restarts: u32,
}

/// 失敗を、した事の名前と番号で表す。OS の文は表示の言語で変わるので使わない。
fn failed(what: &str) -> impl Fn(Error) -> String {
    move |e| format!("{what} {:#010x}", e.code().0)
}

/// scRGB の半精度の値を 0〜255 に直す。1.0 は 80 nit の白で、HDR の画面の白はこれより大きい。
/// 印の色は混じりけが無いので、1.0 で切れば白の明るさに依らず同じ値になる。
fn channel(bits: u16) -> u8 {
    if bits & 0x8000 != 0 {
        return 0;
    }
    let fraction = f32::from(bits & 0x3FF) / 1024.0;
    let value = (1.0 + fraction) * 2f32.powi(i32::from(bits >> 10) - 15);
    (value.min(1.0) * 255.0).round() as u8
}

/// 全部の半精度の値の [`channel`]。1 画素ずつ計算すると 1 フレームに収まらない。
static CHANNELS: LazyLock<Vec<u8>> = LazyLock::new(|| (0..=u16::MAX).map(channel).collect());

/// 画面から写したバイト列を 0x00RRGGBB へ直す。
fn convert(format: i32, bytes: &[u8]) -> Vec<u32> {
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
        let table = &*CHANNELS;
        let pixels = bytes.as_chunks::<8>().0.iter();
        pixels
            .map(|p| {
                let [r, g, b] = [[p[0], p[1]], [p[2], p[3]], [p[4], p[5]]]
                    .map(|half| u32::from(table[usize::from(u16::from_le_bytes(half))]));
                r << 16 | g << 8 | b
            })
            .collect()
    } else {
        let pixels = bytes.as_chunks::<4>().0.iter();
        pixels.map(|p| u32::from_le_bytes(*p) & 0xFF_FFFF).collect()
    }
}

fn intersect(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

impl Screen {
    /// `block` の左上が載る出力を読む準備をする。
    fn new(block: RECT) -> Result<Screen, String> {
        let (mut device, mut context): (*mut c_void, *mut c_void) =
            (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: 要らない出の先は null、ほかは生きた変数で、成功なら所有つきのポインタが入る。
        let (device, context) = unsafe {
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
                &mut context,
            )
            .ok()
            .map_err(failed("D3D11CreateDevice"))?;
            (
                ID3D11Device::from_raw(device),
                ID3D11DeviceContext::from_raw(context),
            )
        };
        // SAFETY: 生きた装置からの問い合わせ。
        let adapter = unsafe { device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()) }
            .map_err(failed("GetAdapter"))?;
        let mut index = 0;
        let (output, desktop) = loop {
            // SAFETY: 出力が尽きれば失敗が返り、`?` で抜ける。`desc` は生きた書き込み先。
            let (output, desc) = unsafe {
                let output = adapter.EnumOutputs(index).map_err(failed("EnumOutputs"))?;
                let mut desc = DXGI_OUTPUT_DESC::default();
                output
                    .GetDesc(&mut desc)
                    .ok()
                    .map_err(failed("output GetDesc"))?;
                (output, desc)
            };
            if contains(&desc.DesktopCoordinates, block.left, block.top) {
                break (output, desc.DesktopCoordinates);
            }
            index += 1;
        };
        let mut desc = DXGI_OUTDUPL_DESC::default();
        // SAFETY: 出力と装置は生きていて、`desc` は生きた書き込み先。
        let dupl = unsafe {
            let dupl = output
                .cast::<IDXGIOutput1>()
                .and_then(|o| o.DuplicateOutput(&device))
                .map_err(failed("DuplicateOutput"))?;
            dupl.GetDesc(&mut desc);
            dupl
        };
        if ![DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED].contains(&desc.Rotation) {
            return Err(format!("rotated screen {}", desc.Rotation));
        }

        let reach = RECT {
            left: block.left - REACH,
            top: block.top - REACH,
            right: block.right + REACH,
            bottom: block.bottom + REACH,
        };
        let area = intersect(reach, desktop);
        let local = shift(area, -desktop.left, -desktop.top);
        Ok(Screen {
            dupl,
            device,
            context,
            staging: None,
            area,
            region: D3D11_BOX {
                left: local.left as u32,
                top: local.top as u32,
                front: 0,
                right: local.right as u32,
                bottom: local.bottom as u32,
                back: 1,
            },
        })
    }

    fn next(&mut self, number: u32) -> Result<Next, String> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        // SAFETY: 出の先は生きた変数。受け取れたら、この関数の中で 1 回だけ返す。
        let resource = match unsafe { self.dupl.AcquireNextFrame(ACQUIRE_MS, &mut info) } {
            Ok(resource) => resource,
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(Next::Idle),
            Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => return Ok(Next::Lost),
            Err(e) => return Err(failed("AcquireNextFrame")(e)),
        };
        let read = self.read(&resource);
        // SAFETY: 上の `AcquireNextFrame` と対。
        match unsafe { self.dupl.ReleaseFrame() }.ok() {
            // 写した絵は使える。打ち切りは次の `AcquireNextFrame` が答える。
            Err(e) if e.code() != DXGI_ERROR_ACCESS_LOST => {
                return Err(failed("ReleaseFrame")(e));
            }
            _ => {}
        }
        let (format, bytes) = read?;
        // SAFETY: どのメンバーも同じ 8 バイトで、`QuadPart` はその全体の読み。
        let presented = unsafe { info.LastPresentTime.QuadPart };
        Ok(Next::Frame(Frame {
            number,
            format,
            bytes,
            area: self.area,
            accumulated: info.AccumulatedFrames,
            presented: (presented != 0).then_some(presented),
        }))
    }

    fn read(&mut self, resource: &IDXGIResource) -> Result<(i32, Vec<u8>), String> {
        let texture: ID3D11Texture2D = resource.cast().map_err(failed("screen texture"))?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: 出の先は生きた変数。
        unsafe { texture.GetDesc(&mut desc) };
        let per_pixel = match desc.Format {
            DXGI_FORMAT_B8G8R8A8_UNORM => 4,
            DXGI_FORMAT_R16G16B16A16_FLOAT => 8,
            other => return Err(format!("unsupported screen format {other}")),
        };
        if desc.Width < self.region.right || desc.Height < self.region.bottom {
            return Err(format!("screen shrank to {}x{}", desc.Width, desc.Height));
        }
        let (w, h) = (
            self.region.right - self.region.left,
            self.region.bottom - self.region.top,
        );
        let staging = match &self.staging {
            Some((format, staging)) if *format == desc.Format => staging.clone(),
            _ => {
                let made = self.make_staging(desc.Format, w, h)?;
                log(&format!("[watch] screen format={}", desc.Format));
                self.staging.insert((desc.Format, made)).1.clone()
            }
        };
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        let line = w as usize * per_pixel;
        let mut bytes = Vec::with_capacity(line * h as usize);
        // SAFETY: 箱は画面の内側（上で確かめた）で、写し先は同じ大きさと形式。`Map` した h 行
        // （1 行 `RowPitch` バイト）の各行の先頭 w 画素だけを、`Unmap` の前に読む。
        unsafe {
            self.context.CopySubresourceRegion(
                &staging,
                0,
                0,
                0,
                0,
                &texture,
                0,
                Some(&self.region),
            );
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))
                .ok()
                .map_err(failed("Map"))?;
            for y in 0..h as usize {
                let row = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                bytes.extend_from_slice(std::slice::from_raw_parts(row, line));
            }
            self.context.Unmap(&staging, 0);
        }
        Ok((desc.Format, bytes))
    }

    fn make_staging(&self, format: i32, w: u32, h: u32) -> Result<ID3D11Texture2D, String> {
        let mut made = None;
        // SAFETY: 設定と出の先は呼び出しの間生きている。
        unsafe {
            self.device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ as u32,
                    MiscFlags: 0,
                },
                None,
                Some(&mut made),
            )
        }
        .ok()
        .map_err(failed("CreateTexture2D"))?;
        made.ok_or_else(|| "CreateTexture2D returned nothing".into())
    }
}

/// `QueryPerformanceCounter` の値からの経過。
fn since(counter: i64) -> Duration {
    let (mut now, mut per_second) = (Default::default(), Default::default());
    // SAFETY: 出の先は生きた変数で、`QuadPart` は 8 バイト全体の読み。
    let (now, per_second) = unsafe {
        let _ = QueryPerformanceCounter(&mut now);
        let _ = QueryPerformanceFrequency(&mut per_second);
        (now.QuadPart, per_second.QuadPart)
    };
    Duration::from_secs_f64((now - counter).max(0) as f64 / per_second as f64)
}

/// 裏で `time` の間見張り、印が変わるたびに 1 行出す。受け取る準備ができてから戻る。
pub fn watch(view: &View, time: Duration) -> JoinHandle<()> {
    let expected = expected(view);
    let block = shift(square(STRIPES), view.at.0, view.at.1);
    let (ready, wait) = mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        LazyLock::force(&CHANNELS);
        let screen = Screen::new(block);
        if let Ok(screen) = &screen {
            log(&format!(
                "[watch] start area={} expected {}",
                show(&screen.area),
                expected.text()
            ));
        }
        drop(ready);
        match screen {
            Ok(screen) => run(screen, block, time, &expected),
            Err(e) => log(&format!("[error] watch: {e}; nothing was measured")),
        }
    });
    // 送り手が落ちた時が準備の終わりなので、値は届かない。
    let _ = wait.recv();
    thread
}

fn run(screen: Screen, block: RECT, time: Duration, expected: &Marks) {
    let start = Instant::now();
    let mut count = Count::default();
    let (send, frames) = mpsc::channel();
    let received = std::thread::scope(|scope| {
        scope.spawn(move || report(frames, expected));
        receive(screen, block, start + time, &mut count, send).map_err(|e| {
            format!(
                "{e}; stopped at {} of {} ms, the rest was not measured",
                start.elapsed().as_millis(),
                time.as_millis()
            )
        })
    });
    if let Err(e) = received {
        log(&format!("[error] watch: {e}"));
    }
    log(&format!(
        "[watch] end frames={} missed={} restarts={}",
        count.frames, count.missed, count.restarts
    ));
}

/// 時間まで更新を受け取り、写したままを送る。
fn receive(
    mut screen: Screen,
    block: RECT,
    until: Instant,
    count: &mut Count,
    send: mpsc::Sender<Frame>,
) -> Result<(), String> {
    let mut fresh = true;
    while Instant::now() < until {
        match screen.next(count.frames + 1)? {
            Next::Idle => {}
            // 絵の更新の無い知らせ（マウスだけ）は数えない。作った直後の 1 回は数えるが、まだ真っ黒のことがある。
            Next::Frame(frame) if frame.presented.is_none() && !fresh => {}
            Next::Frame(frame) => {
                fresh = false;
                count.frames += 1;
                count.missed += frame.accumulated.saturating_sub(1);
                let _ = send.send(frame);
            }
            Next::Lost => {
                let lost = Instant::now();
                drop(screen);
                screen = loop {
                    match Screen::new(block) {
                        Ok(screen) => break screen,
                        Err(e) if Instant::now() >= until => return Err(e),
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                };
                fresh = true;
                count.restarts += 1;
                log(&format!(
                    "[watch] restarted, not measured for {} us",
                    lost.elapsed().as_micros()
                ));
            }
        }
    }
    Ok(())
}

/// 届いた順に印を調べ、印が変わった回と、間の更新を読めなかった回を 1 行ずつ出す。
fn report(frames: mpsc::Receiver<Frame>, expected: &Marks) {
    let mut last = None;
    for frame in frames {
        let marks = find(&convert(frame.format, &frame.bytes), &frame.area);
        if last != Some(marks) || frame.accumulated > 1 {
            log(&format!(
                "[watch] frame={} format={} age_us={} accumulated={} {} as_expected={}",
                frame.number,
                frame.format,
                frame
                    .presented
                    .map_or("unknown".into(), |p| since(p).as_micros().to_string()),
                frame.accumulated,
                marks.text(),
                marks == *expected
            ));
            last = Some(marks);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: u16 = 0x3C00;
    const AREA: RECT = RECT {
        left: 100,
        top: 200,
        right: 180,
        bottom: 270,
    };

    /// 縞と緑の 1 点。`pixel` は赤・緑・青の有無から 1 画素のバイト列を作る。
    fn screen(pixel: impl Fn([bool; 3]) -> Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..70 {
            for x in 0..80 {
                let stripe = (3..68).contains(&x) && (2..67).contains(&y) && x % 2 == 1;
                out.extend(pixel([stripe, (x, y) == (75, 69), stripe]));
            }
        }
        out
    }

    fn marks(format: i32, bytes: &[u8]) -> Marks {
        find(&convert(format, bytes), &AREA)
    }

    #[test]
    fn both_screen_formats_give_the_same_marks_at_any_white_level() {
        let want = Marks {
            stripes: Some(square((103, 202, STRIPES.2))),
            child: Some(square((175, 269, 1))),
            crisp: true,
        };
        let bgra = screen(|[r, g, b]| [b, g, r, true].map(|on| if on { 255 } else { 0 }).into());
        assert_eq!(marks(DXGI_FORMAT_B8G8R8A8_UNORM, &bgra), want);
        // 白が 1.0・2.5・6.0 の画面。
        for white in [ONE, 0x4100, 0x4600] {
            let float = screen(|[r, g, b]| {
                [(r, white), (g, white), (b, white), (true, ONE)]
                    .iter()
                    .flat_map(|(on, v)| if *on { *v } else { 0 }.to_le_bytes())
                    .collect()
            });
            assert_eq!(marks(DXGI_FORMAT_R16G16B16A16_FLOAT, &float), want);
        }
    }

    #[test]
    fn half_floats_are_scaled_and_clamped() {
        // 0・−1.0・0.25・0.75・1.0・6.0。
        let got = [0, 0xBC00, 0x3400, 0x3A00, ONE, 0x4600].map(channel);
        assert_eq!(got, [0, 0, 64, 191, 255, 255]);
    }
}
