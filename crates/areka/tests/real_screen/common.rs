//! 実画面の試験が共有する補助（入力の送出・画面が使えるか・他のアプリの窓・記録の待ち・判定の控え・写し）。
//!
//! 各試験が `#[path]` で取り込むので、使わない項目が出る。

#![allow(dead_code)]

use real_run_kit::Run;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_core::{BOOL, PCWSTR, w};

use crate::bindings::{
    CreateWindowExW, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DefWindowProcW, DispatchMessageW,
    GetForegroundWindow, GetMessageW, GetModuleHandleW, GetSystemMetrics, HWND, INPUT, INPUT_0,
    INPUT_MOUSE, LPARAM, LRESULT, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK,
    MOUSEINPUT, MSG, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SPI_GETSCREENSAVERRUNNING, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendInput, SetThreadDpiAwarenessContext, SetWindowPos, SystemParametersInfoW, TranslateMessage,
    WNDCLASSW, WPARAM,
};

/// 生の値から Win32 の取っ手を組む（実画面の試験で取っ手を組み直すのはここだけ）。
pub fn handle_from_raw<T>(raw: *mut std::ffi::c_void) -> *mut T {
    raw as *mut T
}

pub fn per_monitor() {
    // SAFETY: 呼ぶスレッドだけの DPI 認識を切り替える。ポインタを渡さず、前の値は使わない。
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// 仮想画面の絶対座標へカーソルを動かし、`flags` のボタン操作を送る。送れた入力の数を返す。
pub fn mouse(flags: i32, x: i32, y: i32) -> u32 {
    per_monitor();
    // SAFETY: 引数も出力のポインタも無い値取得で、いつ呼んでもよい。
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let mut input = INPUT {
        r#type: INPUT_MOUSE as u32,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: ((x - vx) as i64 * 65535 / (vw - 1) as i64) as i32,
                dy: ((y - vy) as i64 * 65535 / (vh - 1) as i64) as i32,
                mouseData: 0,
                dwFlags: (flags | MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)
                    as u32,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    // SAFETY: 初期化済みの INPUT 1 件を指し、件数は 1、大きさ引数は INPUT 自身の大きさ。
    unsafe { SendInput(1, &mut input, size_of::<INPUT>() as i32) }
}

/// 画面が使えない理由（スクリーンセーバーが動いている・入力先の窓が無い）。使えれば `None`。
/// shortcut: 入力の desktop の名は読まない（`Win32_System_StationsAndDesktops` が要る）。ロック中は
/// 入力先の窓が無いので、今はそれで拾う。拾えない形が出たら足す。
pub fn screen_unavailable() -> Option<String> {
    let mut running = BOOL(0);
    // SAFETY: running は呼び出しのあいだ生きる BOOL で、SPI_GETSCREENSAVERRUNNING はそれへ書く。
    let r = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING as u32,
            0,
            (&raw mut running).cast(),
            0,
        )
    };
    if !r.as_bool() || running.as_bool() {
        return Some(format!(
            "スクリーンセーバーが動いている（読みの返り {r:?}）"
        ));
    }
    // SAFETY: 引数もポインタも無い照会。
    if unsafe { GetForegroundWindow() }.is_null() {
        return Some("入力先の窓が無い（画面のロック中など）".into());
    }
    None
}

/// 試験のプロセスの「他のアプリの窓」。専用のスレッドで作り、メッセージを回し続ける
/// （回さないと OS が応答なしの影の窓に差し替え、重なりの読みが狂う）。`style` は窓の型。
pub fn spawn_other_window(rect: [i32; 4], style: u32) -> isize {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        per_monitor();
        unsafe extern "system" fn proc_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // SAFETY: 窓手続きが受けた引数をそのまま既定の処理へ渡す。
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        // SAFETY: 自分のモジュールを引くだけで、ポインタを渡さない。
        let inst = unsafe { GetModuleHandleW(PCWSTR::null()) };
        assert!(!inst.is_null(), "{}", windows_core::Error::from_thread());
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc_),
            hInstance: inst,
            lpszClassName: w!("areka_test_other_app"),
            ..Default::default()
        };
        // SAFETY: class は呼び出しのあいだ生き、クラス名は 'static の w! 文字列。
        unsafe { RegisterClassW(&class) };
        // SAFETY: クラス名・題は 'static の w! 文字列で、親・メニュー・作成引数は渡さない。この窓はこのスレッドが持ち、下のループで回す。
        let h = unsafe {
            CreateWindowExW(
                0,
                w!("areka_test_other_app"),
                w!("areka test other app"),
                style,
                rect[0],
                rect[1],
                rect[2] - rect[0],
                rect[3] - rect[1],
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                inst,
                std::ptr::null_mut(),
            )
        };
        assert!(!h.is_null(), "{}", windows_core::Error::from_thread());
        tx.send(h as isize).unwrap();
        let mut msg = MSG::default();
        // SAFETY: msg は呼び出しのあいだ生きる自分のローカル変数。
        while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) }.as_bool() {
            // SAFETY: msg は GetMessageW が埋めた値で、呼び出しのあいだ生きる。
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
    rx.recv().unwrap()
}

/// 窓を（入力先を変えずに）その帯の最上へ。
pub fn place(h: isize, after: HWND) -> Result<(), String> {
    // SAFETY: 窓の重ね順だけを動かす。HWND が無効でも失敗を返すだけで、ポインタを渡さない。
    unsafe {
        SetWindowPos(
            handle_from_raw(h as *mut std::ffi::c_void),
            after,
            0,
            0,
            0,
            0,
            (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32,
        )
    }
    .ok()
    .map_err(|e| format!("{e:?}"))
}

/// 記録の中の `needle` の行（標準出力＋標準エラー）。
pub fn lines_with(run: &Run, needle: &str) -> Vec<String> {
    run.output()
        .lines()
        .filter(|l| l.contains(needle))
        .map(str::to_string)
        .collect()
}

/// `needle` を含む行が `count` 本を超えるまで待つ（新しく出た最初の行を返す）。
pub fn wait_new(run: &Run, needle: &str, count: usize, secs: u64) -> Option<String> {
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        let ls = lines_with(run, needle);
        if ls.len() > count {
            return ls.get(count).cloned();
        }
        sleep(Duration::from_millis(100));
    }
    None
}

/// JSON の文字列にする（逆斜線と引用符だけを逃がす）。
pub fn json(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `from` の中身を `to` へ再帰で写す（写せなければ場所と理由で落とす）。
pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap_or_else(|e| panic!("{} を作れません: {e}", to.display()));
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let path = entry.unwrap().path();
        let dest = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest)
                .unwrap_or_else(|e| panic!("{} を写せません: {e}", path.display()));
        }
    }
}

/// 判定と手順の控え。`tag` は標準エラーへ出す行の頭の印。
pub struct Notes {
    pub tag: &'static str,
    pub base: PathBuf,
    pub steps: String,
    pub judgments: Vec<(String, bool, String)>,
}

impl Notes {
    pub fn new(tag: &'static str, base: PathBuf) -> Self {
        Self {
            tag,
            base,
            steps: String::new(),
            judgments: Vec::new(),
        }
    }
    pub fn note(&mut self, s: impl AsRef<str>) {
        eprintln!("[{}] {}", self.tag, s.as_ref());
        let _ = writeln!(
            self.steps,
            "{:?} {}",
            std::time::SystemTime::now(),
            s.as_ref()
        );
    }
    pub fn judge(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        let detail = detail.into();
        self.note(format!(
            "JUDGE {} {name}: {detail}",
            if ok { "PASS" } else { "FAIL" }
        ));
        self.judgments.push((name.to_string(), ok, detail));
    }
    /// `steps.txt` と `judgments.txt` を `base` へ書く。
    pub fn save(&self) {
        let _ = std::fs::write(self.base.join("steps.txt"), &self.steps);
        let mut j = String::new();
        for (n, ok, d) in &self.judgments {
            let _ = writeln!(j, "{} {n}: {d}", if *ok { "PASS" } else { "FAIL" });
        }
        let _ = std::fs::write(self.base.join("judgments.txt"), j);
    }
}
