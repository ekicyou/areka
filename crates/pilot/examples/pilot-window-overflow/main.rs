//! 先進坑: 透明な余白で広げた窓の見え方・倍率の知らせ・当たりを、本番の部品を使わずに測る検体。

mod capture;
mod frames;
mod geometry;
mod scene;
mod script;

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "例ごとに使う名が違い、束縛を共有するため"
)]
#[path = "../../tests/support/bindings.rs"]
mod bindings;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use event_listener::Event;
use wintf_winmsg_executor::block_on;
use wintf_winmsg_executor::util::{Window, WindowMessage, WindowType};

use bindings::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DragFinish, DragQueryFileW, DragQueryPoint,
    EnumDisplayMonitors, GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetDpiForMonitor, GetDpiForWindow,
    GetMonitorInfoW, GetWindowLongPtrW, GetWindowRect, HDC, HDROP, HMONITOR, HWND, LPARAM,
    MDT_EFFECTIVE_DPI, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, POINT, RECT,
    SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetProcessDpiAwarenessContext, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, VK_DOWN,
    VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_UP, WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_TIMER, WM_WINDOWPOSCHANGED, WS_EX_ACCEPTFILES, WS_EX_LAYERED,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use geometry::{View, contains, show};
use scene::Scene;
use script::Step;

const USAGE: &str = "usage: pilot-window-overflow [--script \"STEP;STEP;..\"] [--log FILE]";
const TICK_MS: u32 = 15;
/// キーで余白を切り替えるときの値（原寸 px）。
const MARGINS: [i32; 3] = [0, 30, 100];

static LOG: OnceLock<(Instant, Option<Mutex<File>>)> = OnceLock::new();

/// 始めからの経過（ms）を付けて 1 行出す。
fn log(line: &str) {
    let (start, file) = LOG.get_or_init(|| (Instant::now(), None));
    let line = format!("{:.3} {line}", start.elapsed().as_secs_f64() * 1000.0);
    println!("{line}");
    if let Some(file) = file {
        let mut file = file.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = writeln!(file, "{line}") {
            eprintln!("log write failed: {:?}", e.kind());
        }
    }
}

fn handle_from_raw<T>(raw: *mut c_void) -> *mut T {
    raw.cast()
}

fn low_high(v: usize) -> (i32, i32) {
    (i32::from(v as i16), i32::from((v >> 16) as i16))
}

fn monitor_dpi(monitor: HMONITOR) -> Option<u32> {
    let (mut x, mut y) = (0, 0);
    // SAFETY: 出の先は生きた変数。無効な取っ手なら失敗が返る。
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }
        .is_ok()
        .then_some(x)
}

fn monitor_of(r: &RECT) -> HMONITOR {
    // SAFETY: `r` は呼び出しの間生きている。
    unsafe { MonitorFromRect(r, MONITOR_DEFAULTTONEAREST as u32) }
}

fn monitor_text(monitor: HMONITOR) -> String {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `cbSize` を埋めた生きた書き込み先を渡す。
    let known = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    format!(
        "monitor={} monitor_dpi={}",
        if known {
            show(&info.rcMonitor)
        } else {
            "unknown".into()
        },
        monitor_dpi(monitor).map_or("unknown".into(), |d| d.to_string())
    )
}

unsafe extern "system" fn log_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    _: LPARAM,
) -> windows_core::BOOL {
    log(&format!("[monitor] {}", monitor_text(monitor)));
    true.into()
}

struct App {
    view: Cell<View>,
    /// 最後に窓と絵へ書いた値。
    applied: Cell<Option<View>>,
    follow: Cell<bool>,
    pass: Cell<bool>,
    transparent: Cell<bool>,
    last_rect: Cell<RECT>,
    scene: OnceCell<Scene>,
    steps: RefCell<VecDeque<Step>>,
    resume: Cell<Instant>,
    watch: RefCell<Option<JoinHandle<()>>>,
    done: Event,
}

impl App {
    fn new(steps: VecDeque<Step>) -> App {
        let mut view = View {
            at: (400, 300),
            margins: [0; 4],
            dpi: 96,
            centered: false,
        };
        view.dpi = monitor_dpi(monitor_of(&view.standing())).unwrap_or(96);
        App {
            view: Cell::new(view),
            applied: Cell::new(None),
            follow: Cell::new(true),
            pass: Cell::new(true),
            transparent: Cell::new(false),
            last_rect: Cell::default(),
            scene: OnceCell::new(),
            steps: RefCell::new(steps),
            resume: Cell::new(Instant::now()),
            watch: RefCell::new(None),
            done: Event::new(),
        }
    }

    /// 前に書いた値と違えば、絵 → 窓の順に同じ回の中で書く。
    fn apply(&self, hwnd: HWND) {
        let view = self.view.get();
        let old = self.applied.replace(Some(view));
        if old == Some(view) {
            return;
        }
        let moved_only = old.is_some_and(|o| View { at: view.at, ..o } == view);
        let start = Instant::now();
        let cost = match self.scene.get() {
            Some(scene) if !moved_only => match scene.apply(&view) {
                Ok(cost) => Some(cost),
                Err(e) => {
                    log(&format!("[error] scene: {:#010x}", e.code().0));
                    None
                }
            },
            _ => None,
        };
        let want = view.window();
        let before_window = start.elapsed();
        // SAFETY: `hwnd` はこのスレッドが持つ生きた窓。
        let written = unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                want.left,
                want.top,
                want.right - want.left,
                want.bottom - want.top,
                (SWP_NOZORDER | SWP_NOACTIVATE) as u32,
            )
        }
        .ok();
        let total = start.elapsed();
        if let Err(e) = written {
            log(&format!("[error] SetWindowPos: {:#010x}", e.code().0));
        }

        let got = window_rect(hwnd);
        let ((x, y), ratio) = view.root_offset();
        log(&format!(
            "[window] margins={:?} dpi={} standing={} requested={} actual={} as_requested={}",
            view.margins,
            view.dpi,
            show(&view.standing()),
            show(&want),
            show(&got),
            got == want
        ));
        log(&format!(
            "[root] offset=({x},{y}) relative=({ratio},{ratio}) insets={:?}",
            view.insets()
        ));
        let us = |d: Duration| d.as_micros();
        let scene = cost.map_or("scene=unchanged".into(), |c| {
            format!(
                "surface_us={} draw_us={} visuals_us={}",
                c.surface.map_or("reused".into(), |d| us(d).to_string()),
                us(c.draw),
                us(c.visuals)
            )
        });
        log(&format!(
            "[cost] {scene} window_us={} total_us={}",
            us(total - before_window),
            us(total)
        ));
    }

    fn run(&self, step: Step) {
        log(&format!("[step] {step:?}"));
        let mut view = self.view.get();
        match step {
            Step::Margin(m) => view.margins = m,
            Step::Move(x, y) => view.at = (x, y),
            Step::Center(on) => view.centered = on,
            Step::DpiFollow(on) => self.follow.set(on),
            Step::Pass(on) => self.pass.set(on),
            Step::Wait(ms) => self.resume.set(Instant::now() + Duration::from_millis(ms)),
            Step::Watch(ms) => {
                self.join_watch();
                let time = Duration::from_millis(ms);
                *self.watch.borrow_mut() = Some(frames::watch(&view, time));
            }
            Step::Shot(name) => {
                if let Err(e) = capture::shot(&view, &name) {
                    log(&format!("[error] shot: {e}"));
                }
            }
            Step::Quit => {
                self.join_watch();
                self.done.notify(usize::MAX);
            }
        }
        self.view.set(view);
    }

    fn join_watch(&self) {
        if let Some(thread) = self.watch.borrow_mut().take()
            && thread.join().is_err()
        {
            log("[error] watch thread panicked");
        }
    }

    /// 1 回に 1 段だけ進め、段ごとに別の回で合成へ渡す。
    fn tick(&self, hwnd: HWND) {
        if Instant::now() >= self.resume.get() {
            let step = self.steps.borrow_mut().pop_front();
            if let Some(step) = step {
                self.run(step);
            }
        }
        self.apply(hwnd);
        self.update_pass_through(hwnd);
    }

    fn update_pass_through(&self, hwnd: HWND) {
        let mut cursor = POINT::default();
        // SAFETY: 出の先は生きた変数。
        if !unsafe { GetCursorPos(&mut cursor) }.as_bool() {
            return;
        }
        let view = self.view.get();
        let want = self.pass.get()
            && contains(&view.window(), cursor.x, cursor.y)
            && !view.opaque_at(cursor.x - view.at.0, cursor.y - view.at.1);
        if self.transparent.replace(want) == want {
            return;
        }
        // SAFETY: `hwnd` はこのスレッドが持つ生きた窓。変えるのは透過の 1 ビットだけ。
        let written = unsafe {
            let bit = WS_EX_TRANSPARENT as isize;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let style = if want { style | bit } else { style & !bit };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            refresh_frame(hwnd)
        };
        log(&format!(
            "[pass] transparent={want} cursor=({},{})",
            cursor.x, cursor.y
        ));
        if let Err(e) = written {
            log(&format!("[error] pass-through: {:#010x}", e.code().0));
        }
    }

    /// 窓に届いた入力を、立つ矩形の左上から数えた位置で記録する。
    fn log_input(&self, what: &str, client: (i32, i32)) {
        let view = self.view.get();
        let [l, t, ..] = view.insets();
        let (x, y) = (client.0 - l, client.1 - t);
        log(&format!(
            "[{what}] standing_point=({x},{y}) opaque={}",
            view.opaque_at(x, y)
        ));
    }

    fn on_key(&self, key: i32) {
        let View {
            at: (x, y),
            mut margins,
            centered,
            ..
        } = self.view.get();
        let step = match key {
            VK_LEFT => Step::Move(x - 40, y),
            VK_RIGHT => Step::Move(x + 40, y),
            VK_UP => Step::Move(x, y - 40),
            VK_DOWN => Step::Move(x, y + 40),
            VK_ESCAPE => Step::Quit,
            _ => match u8::try_from(key).unwrap_or(0) {
                c @ b'1'..=b'4' => {
                    let m = &mut margins[usize::from(c - b'1')];
                    let next = MARGINS.iter().position(|v| v == m).map_or(0, |i| i + 1);
                    *m = MARGINS[next % MARGINS.len()];
                    Step::Margin(margins)
                }
                b'0' => Step::Margin([0; 4]),
                b'D' => Step::DpiFollow(!self.follow.get()),
                b'C' => Step::Center(!centered),
                b'P' => Step::Pass(!self.pass.get()),
                b'W' => Step::Watch(2000),
                b'S' => Step::Shot("key".into()),
                _ => return,
            },
        };
        self.steps.borrow_mut().push_back(step);
    }

    fn on_dpi_changed(&self, hwnd: HWND, msg: &WindowMessage) {
        let mut view = self.view.get();
        let dpi = (msg.wparam & 0xFFFF) as u32;
        // SAFETY: この知らせの `lparam` は、処理の間生きている提案の矩形を指す。
        let suggested = unsafe { *(msg.lparam as *const RECT) };
        // SAFETY: `hwnd` は生きた窓。
        let window_dpi = unsafe { GetDpiForWindow(hwnd) };
        log(&format!(
            "[notice] dpichanged dpi={dpi} suggested={} window_dpi={window_dpi} actual={} standing={} standing_{} follow={}",
            show(&suggested),
            show(&window_rect(hwnd)),
            show(&view.standing()),
            monitor_text(monitor_of(&view.standing())),
            self.follow.get()
        ));
        if self.follow.get() {
            view.dpi = dpi;
            self.view.set(view);
        }
    }

    fn on_message(&self, msg: &WindowMessage) -> Option<isize> {
        let hwnd: HWND = handle_from_raw(msg.hwnd);
        match msg.msg as i32 {
            WM_TIMER => self.tick(hwnd),
            WM_KEYDOWN => self.on_key(msg.wparam as i32),
            WM_LBUTTONDOWN => self.log_input("click", low_high(msg.lparam as usize)),
            WM_DROPFILES => {
                let drop: HDROP = handle_from_raw(msg.wparam as *mut c_void);
                let mut at = POINT::default();
                // SAFETY: `drop` はこの知らせが渡した取っ手で、ここで 1 回だけ返す。
                let files = unsafe {
                    let _ = DragQueryPoint(drop, &mut at);
                    let files = DragQueryFileW(drop, u32::MAX, windows_core::PWSTR::null(), 0);
                    DragFinish(drop);
                    files
                };
                self.log_input(&format!("drop files={files}"), (at.x, at.y));
            }
            WM_DPICHANGED => self.on_dpi_changed(hwnd, msg),
            WM_DISPLAYCHANGE => {
                let (w, h) = low_high(msg.lparam as usize);
                log(&format!("[notice] displaychange size=({w},{h})"));
            }
            WM_WINDOWPOSCHANGED => {
                let rect = window_rect(hwnd);
                if self.last_rect.replace(rect) != rect {
                    log(&format!("[notice] windowposchanged actual={}", show(&rect)));
                }
                return None;
            }
            WM_CLOSE => {
                self.done.notify(usize::MAX);
            }
            _ => return None,
        }
        Some(0)
    }
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: 出の先は生きた変数。無効な窓なら失敗が返り、矩形は 0 のまま残る。
    if let Err(e) = unsafe { GetWindowRect(hwnd, &mut rect) }.ok() {
        log(&format!("[error] GetWindowRect: {:#010x}", e.code().0));
    }
    rect
}

/// スタイルの変更を窓に反映する。
///
/// # Safety
/// `hwnd` は呼び出しのスレッドが持つ生きた窓。
unsafe fn refresh_frame(hwnd: HWND) -> windows_core::Result<()> {
    // SAFETY: この関数の約束のとおり。位置・大きさ・重なりは変えない。
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            (SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) as u32,
        )
    }
    .ok()
}

/// 枠なしの窓と絵を、見せずに作る。
fn open(steps: VecDeque<Step>) -> windows_core::Result<(Window<Rc<App>>, Rc<App>)> {
    let app = Rc::new(App::new(steps));
    let ex_style = WS_EX_NOREDIRECTIONBITMAP
        | WS_EX_TOPMOST
        | WS_EX_TOOLWINDOW
        | WS_EX_LAYERED
        | WS_EX_ACCEPTFILES;
    let window = Window::new_ex(
        WindowType::TopLevel,
        ex_style as u32,
        app.clone(),
        |app: Pin<&Rc<App>>, msg: WindowMessage| app.on_message(&msg),
    )
    .map_err(|_| windows_core::Error::from_thread())?;
    let hwnd: HWND = handle_from_raw(window.hwnd());
    // SAFETY: `hwnd` は今このスレッドが作った窓。
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, WS_POPUP as isize);
        refresh_frame(hwnd)?;
    }
    let _ = app.scene.set(Scene::new(hwnd)?);
    app.apply(hwnd);
    Ok((window, app))
}

fn parse_args() -> Result<(VecDeque<Step>, Option<File>), String> {
    let (mut steps, mut file) = (VecDeque::new(), None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match arg.as_str() {
            "--script" => {
                steps = script::parse(&value)?.into();
                steps.push_back(Step::Quit);
            }
            "--log" => {
                file = Some(File::create(&value).map_err(|e| format!("{value}: {:?}", e.kind()))?)
            }
            _ => return Err(USAGE.into()),
        }
    }
    Ok((steps, file))
}

fn main() {
    let (steps, file) = parse_args().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let _ = LOG.set((Instant::now(), file.map(Mutex::new)));
    if let Err(e) = run(steps) {
        log(&format!("[error] start: {:#010x}", e.code().0));
        std::process::exit(1);
    }
    log("[end]");
}

fn run(steps: VecDeque<Step>) -> windows_core::Result<()> {
    // SAFETY: 窓を作る前に 1 度だけ呼ぶ。
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.ok()?;
    // SAFETY: 受け手は `'static` の関数で、渡す値を使わない。
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(log_monitor), 0) }
        .ok()?;

    let (window, app) = open(steps)?;
    let hwnd: HWND = handle_from_raw(window.hwnd());
    let done = app.done.listen();
    // SAFETY: `hwnd` はこのスレッドが持つ生きた窓。
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        if SetTimer(hwnd, 1, TICK_MS, None) == 0 {
            return Err(windows_core::Error::from_thread());
        }
    }
    block_on(done);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_window_takes_each_margin_change() {
        let (window, app) = open(VecDeque::new()).expect("window");
        let hwnd: HWND = handle_from_raw(window.hwnd());
        assert!(app.scene.get().is_some());
        for margins in [[0; 4], [30, 0, 0, 0], [30, 41, 5, 7], [0; 4]] {
            app.run(Step::Margin(margins));
            app.apply(hwnd);
            assert_eq!(window_rect(hwnd), app.view.get().window());
        }
    }

    #[test]
    fn a_margin_key_cycles_only_its_own_side() {
        let app = App::new(VecDeque::new());
        for want in [30, 100, 0] {
            app.on_key(i32::from(b'2'));
            let step = app.steps.borrow_mut().pop_front().expect("step");
            assert_eq!(step, Step::Margin([0, want, 0, 0]));
            app.run(step);
        }
    }
}
