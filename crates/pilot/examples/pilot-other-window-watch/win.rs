//! ほかの窓を読む口と、自分たちの窓と入力を動かす口（OS の呼び出しの包み）。

use std::ffi::c_void;
use std::time::Duration;

use windows_core::{BOOL, PCWSTR, PWSTR, w};

use super::bindings::*;

/// 番号の値で持つ窓。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Win(pub isize);

pub const CLASS_PREFIX: &str = "PilotOtherWindow";
pub const CLASS_TARGET: PCWSTR = w!("PilotOtherWindowTarget");
pub const CLASS_ELEVATED: PCWSTR = w!("PilotOtherWindowElevated");
pub const CLASS_OWN: PCWSTR = w!("PilotOtherWindowOwn");

/// 窓の列を辿る上限（重なりが変わり続けても終わるため）。
const MAX_WALK: usize = 4096;

/// 読めた見た目の枠と見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub frame: Option<[i32; 4]>,
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: u32,
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.frame {
            Some([l, t, r, b]) => write!(f, "frame={l},{t},{r},{b}")?,
            None => write!(f, "frame=-")?,
        }
        write!(
            f,
            " vis={} min={} cloak={}",
            self.visible as u8, self.minimized as u8, self.cloaked
        )
    }
}

fn dwm<T: Copy + Default>(win: Win, attribute: u32) -> Option<T> {
    let mut value = T::default();
    // SAFETY: 入れ物は呼び出しの間だけ生きる `T` で、大きさをそのまま渡す。呼び手は属性に合う型を選ぶ。
    let hr = unsafe {
        DwmGetWindowAttribute(
            win.raw(),
            attribute as _,
            (&raw mut value).cast(),
            size_of::<T>() as u32,
        )
    };
    hr.is_ok().then_some(value)
}

pub fn last_error() -> u32 {
    // SAFETY: 引数の無い読み。
    unsafe { GetLastError() }
}

impl Win {
    pub fn raw(self) -> HWND {
        self.0 as HWND
    }

    pub fn from_raw(raw: HWND) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw as isize))
    }

    pub fn exists(self) -> bool {
        // SAFETY: 番号を渡すだけの読み。消えた番号には偽が返る。
        unsafe { IsWindow(self.raw()).as_bool() }
    }

    pub fn state(self) -> State {
        let frame = dwm::<RECT>(self, DWMWA_EXTENDED_FRAME_BOUNDS as u32)
            .map(|r| [r.left, r.top, r.right, r.bottom]);
        State {
            frame,
            // SAFETY: 番号を渡すだけの読み。消えた番号には偽が返る。
            visible: unsafe { IsWindowVisible(self.raw()).as_bool() },
            // SAFETY: 同上。
            minimized: unsafe { IsIconic(self.raw()).as_bool() },
            cloaked: dwm(self, DWMWA_CLOAKED as u32).unwrap_or(0),
        }
    }

    pub fn topmost(self) -> bool {
        // SAFETY: 番号を渡すだけの読み。消えた番号には 0 が返る。
        let ex = unsafe { GetWindowLongPtrW(self.raw(), GWL_EXSTYLE) };
        ex as i64 & i64::from(WS_EX_TOPMOST) != 0
    }

    fn relative(self, which: i32) -> Option<Self> {
        // SAFETY: 番号を渡すだけの読み。消えた番号には空が返る。
        Self::from_raw(unsafe { GetWindow(self.raw(), which as u32) })
    }

    /// 1 つ手前の窓（見えない窓も数える）。
    pub fn prev(self) -> Option<Self> {
        self.relative(GW_HWNDPREV)
    }

    pub fn behind(self) -> impl Iterator<Item = Self> {
        std::iter::successors(self.relative(GW_HWNDNEXT), |w| w.relative(GW_HWNDNEXT))
            .take(MAX_WALK)
    }

    pub fn in_front(self) -> impl Iterator<Item = Self> {
        std::iter::successors(self.prev(), |w| w.prev()).take(MAX_WALK)
    }

    /// 重なりを隠しうる窓か。最前面の帯と、`except` が持ち主の窓は除く。
    fn covers(self, except: Self) -> bool {
        // SAFETY: 番号を渡すだけの読み。消えた番号には偽が返る。
        let shown =
            unsafe { IsWindowVisible(self.raw()).as_bool() && !IsIconic(self.raw()).as_bool() };
        // DWM の読みは遅く、重なりを短い間隔で測れなくなるので、ほかの条件で残った窓にだけ行う。
        shown
            && !self.topmost()
            && self.relative(GW_OWNER) != Some(except)
            && dwm::<u32>(self, DWMWA_CLOAKED as u32).unwrap_or(0) == 0
            && self
                .state()
                .frame
                .is_some_and(|[l, t, r, b]| l < r && t < b)
    }

    /// 手前に在る、最前面でない見える窓の数。0 なら最上に居る。
    pub fn above(self) -> usize {
        self.in_front().filter(|w| w.covers(self)).count()
    }

    /// `self` が `back` より手前に在り、間に見える窓が無いか。
    pub fn directly_over(self, back: Self) -> bool {
        let mut between = back.in_front().take_while(|w| *w != self);
        back.in_front().any(|w| w == self) && !between.any(|w| w.covers(back))
    }

    pub fn class(self) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: 渡す長さは入れ物の長さ。消えた番号には 0 が返る。
        let len = unsafe { GetClassNameW(self.raw(), PWSTR(buf.as_mut_ptr()), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    pub fn is_ours(self) -> bool {
        self.class().starts_with(CLASS_PREFIX)
    }

    /// 窓のスレッドとプロセスの番号。消えていれば 0。
    pub fn thread_process(self) -> (u32, u32) {
        let mut process = 0;
        // SAFETY: 入れ物は呼び出しの間だけ生きる u32。
        let thread = unsafe { GetWindowThreadProcessId(self.raw(), &mut process) };
        (thread, process)
    }

    /// 実行ファイルの名（フォルダなし）。読めなければ `?`。
    pub fn exe(self) -> String {
        let (_, process) = self.thread_process();
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: 取っ手は開けた時だけ使い、この中で 1 回だけ閉じる。長さは入れ物の長さ。
        let ok = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION as u32, BOOL(0), process);
            if handle.is_null() {
                return "?".to_string();
            }
            let ok = QueryFullProcessImageNameW(handle, 0, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(handle);
            ok.as_bool()
        };
        if !ok {
            return "?".to_string();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().unwrap_or("?").to_string()
    }

    /// 自分たちの窓だけを `after` の直後へ置く。失敗はエラーの番号。
    pub fn place_after(self, after: HWND) -> Result<(), u32> {
        assert!(self.is_ours());
        let flags = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32;
        // SAFETY: 書く先は自分たちの窓。挿入位置が消えていれば OS が失敗を返す。
        let ok = unsafe { SetWindowPos(self.raw(), after, 0, 0, 0, 0, flags) };
        if ok.as_bool() {
            Ok(())
        } else {
            Err(last_error())
        }
    }

    /// 自分たちの窓だけを、前面にせずに最上へ上げる。最前面へ上げてから戻す。
    ///
    /// `HWND_TOP` では上がらない。窓の持ち主のプロセスに前面になる許可が要る（Learn の `SetWindowPos`）。
    pub fn raise_through_topmost(self) -> Result<(), u32> {
        self.place_after(HWND_TOPMOST)?;
        self.place_after(HWND_NOTOPMOST)
    }

    /// 自分たちの窓だけを、位置と大きさの差の分だけ動かす。
    pub fn shift(self, dx: i32, dy: i32, dw: i32, dh: i32) {
        assert!(self.is_ours());
        let mut r = RECT::default();
        // SAFETY: 入れ物は呼び出しの間だけ生きる RECT。書く先は自分たちの窓。
        unsafe {
            if GetWindowRect(self.raw(), &mut r).as_bool() {
                let (w, h) = (r.right - r.left + dw, r.bottom - r.top + dh);
                let flags = (SWP_NOZORDER | SWP_NOACTIVATE) as u32;
                let _ = SetWindowPos(self.raw(), HWND_TOP, r.left + dx, r.top + dy, w, h, flags);
            }
        }
    }

    pub fn show(self, how: i32) {
        assert!(self.is_ours());
        // SAFETY: 書く先は自分たちの窓。
        let _ = unsafe { ShowWindow(self.raw(), how) };
    }

    /// 自分たちの窓を前面にする。空のマウス入力で「最後に入力を受けたプロセス」になり、
    /// 裏のプロセスに掛かる前面の制限を外す。
    pub fn take_foreground(self) {
        assert!(self.is_ours());
        send(&[mouse(0)]);
        // SAFETY: 番号を渡すだけ。断られたかどうかは前面の窓を読んで確かめる。
        let _ = unsafe { SetForegroundWindow(self.raw()) };
    }
}

pub fn foreground() -> Option<Win> {
    // SAFETY: 引数の無い読み。
    Win::from_raw(unsafe { GetForegroundWindow() })
}

pub fn find(class: PCWSTR) -> Option<Win> {
    // SAFETY: クラス名は `'static` の 0 で終わる文字列。
    Win::from_raw(unsafe { FindWindowW(class, PCWSTR::null()) })
}

/// 手前から奥への、全部のトップレベルの窓。
pub fn top_level() -> impl Iterator<Item = Win> {
    // SAFETY: 空の親はデスクトップを意味する読み。
    let top = Win::from_raw(unsafe { GetTopWindow(std::ptr::null_mut()) });
    std::iter::successors(top, |w| w.relative(GW_HWNDNEXT)).take(MAX_WALK)
}

pub fn is_admin() -> bool {
    // SAFETY: 引数の無い読み。
    unsafe { IsUserAnAdmin().as_bool() }
}

pub fn per_monitor_dpi() {
    // SAFETY: 窓を作る前に 1 回だけ呼ぶ。
    let ok = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if !ok.as_bool() {
        eprintln!("warn dpi_awareness error={}", last_error());
    }
}

/// クラスを登録して窓を 1 枚作る（まだ見せない）。
pub fn create(class: PCWSTR, wndproc: WNDPROC, style: u32, ex: u32, rect: [i32; 4]) -> Win {
    let [x, y, w, h] = rect;
    // SAFETY: クラス名は `'static`。背景は「システムの色の番号 + 1」の決まりの値（窓の色 = 5）。
    // 窓の関数は `'static` の関数で、窓は作ったスレッドがメッセージを回す。
    let raw = unsafe {
        let instance = GetModuleHandleW(PCWSTR::null());
        let info = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: wndproc,
            hInstance: instance as _,
            hbrBackground: 6 as _,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&info);
        CreateWindowExW(
            ex,
            class,
            w!("pilot-other-window-watch"),
            style,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance as _,
            std::ptr::null_mut::<c_void>(),
        )
    };
    Win::from_raw(raw).unwrap_or_else(|| panic!("CreateWindowExW failed: {}", last_error()))
}

fn send(inputs: &[INPUT]) {
    // SAFETY: 渡す数は列の長さ、大きさは 1 件の大きさ。OS は列を読むだけ。
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr().cast_mut(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != inputs.len() {
        println!("warn send_input sent={sent} error={}", last_error());
    }
}

fn mouse(flags: i32) -> INPUT {
    let mi = MOUSEINPUT {
        dwFlags: flags as u32,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_MOUSE as u32,
        Anonymous: INPUT_0 { mi },
    }
}

fn key(vk: i32, up: bool) -> INPUT {
    let extended = matches!(vk, VK_LWIN | VK_LEFT);
    let flags =
        if up { KEYEVENTF_KEYUP } else { 0 } | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let ki = KEYBDINPUT {
        wVk: vk as u16,
        dwFlags: flags as u32,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_KEYBOARD as u32,
        Anonymous: INPUT_0 { ki },
    }
}

/// 順に押し、逆の順に離す。
pub fn chord(keys: &[i32]) {
    let down = keys.iter().map(|k| key(*k, false));
    let up = keys.iter().rev().map(|k| key(*k, true));
    send(&down.chain(up).collect::<Vec<_>>());
}

/// Alt+Tab の一覧を `hold` の間だけ出す。`cancel` なら切り替えずに閉じる。
pub fn alt_tab(hold: Duration, cancel: bool) {
    send(&[key(VK_MENU, false), key(VK_TAB, false), key(VK_TAB, true)]);
    super::watch::pump(hold);
    if cancel {
        chord(&[VK_ESCAPE]);
        super::watch::pump(Duration::from_millis(100));
    }
    send(&[key(VK_MENU, true)]);
}

/// `win` が見えている点をクリックする。ほかの窓が覆っていれば何もせず偽を返す。
pub fn click(win: Win, x: i32, y: i32) -> bool {
    let point = POINT { x, y };
    let mut old = POINT::default();
    // SAFETY: 入れ物は呼び出しの間だけ生きる POINT。ほかは値を渡すだけ。
    unsafe {
        if WindowFromPoint(point) != win.raw() {
            return false;
        }
        let _ = GetCursorPos(&mut old);
        let _ = SetCursorPos(x, y);
    }
    send(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)]);
    super::watch::pump(Duration::from_millis(30));
    // SAFETY: 値を渡すだけ。
    let _ = unsafe { SetCursorPos(old.x, old.y) };
    true
}

/// 次の画面の更新まで待つ。
pub fn next_tick() {
    // SAFETY: 引数の無い待ち。
    if unsafe { DwmFlush() }.is_err() {
        std::thread::sleep(Duration::from_millis(16));
    }
}
