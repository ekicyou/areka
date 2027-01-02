//! WinUI3 の土台とメニューの実機の走りが共有する補助（門・窓の列挙・入力の送出・記録の控えと写し）。
//!
//! `reactor_real_run` と `reactor_menu_real_run` が `#[path]` で取り込むので、使わない項目が出る。

#![allow(dead_code)]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::Run;
use windows_core::{BOOL, PWSTR};

use crate::bindings::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetMonitorInfoW, GetWindow,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HWND, INPUT, INPUT_0, INPUT_KEYBOARD,
    IsWindowVisible, KEYBDINPUT, KEYEVENTF_KEYUP, LPARAM, MONITOR_DEFAULTTONULL, MONITORINFO,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MonitorFromPoint, POINT, RECT, SendInput, WindowFromPoint,
};
use crate::common::{mouse, per_monitor, wait_new};

pub const REAL_RUN_ENV: &str = "AREKA_REACTOR_REAL_RUN";
pub const WAIT_SECS: u64 = 90;
/// 通知領域のアイコンの受け口の窓の題（`windows-reactor` 0.101.0 が `windows-window` の窓に付ける名）。
pub const NOTIFY_ICON_TITLE: &str = "windows-notifyicon";
/// XAML の土台の窓のクラス（`areka-reactor` の `CLASS_NAME`）。
pub const HOST_CLASS: &str = "areka-reactor-host";
/// Win32 のメニューの窓のクラス。
pub const MENU_CLASS: &str = "#32768";
const READY: &str = "event=\"reactor_ready\"";
const STEADY: &str = "event=\"steady_talk_done\"";
const CHARS_SECS: u64 = 30;
pub const KEY_GAP: Duration = Duration::from_millis(150);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 子の窓・前面の窓・マウスを読む走りを 1 本ずつにする。
pub static DESK: Mutex<()> = Mutex::new(());

pub fn gate_closed() -> bool {
    let closed = std::env::var(REAL_RUN_ENV)
        .map(|v| v.trim().is_empty())
        .unwrap_or(true);
    if closed {
        eprintln!("skip: {REAL_RUN_ENV} が無いので実機の確かめを飛ばす");
    }
    closed
}

/// 主のモニタ（原点を含む）の作業域の左上から 3 分の 1 の点と、その作業域。
pub fn trial_point() -> ((i32, i32), [i32; 4]) {
    per_monitor();
    // SAFETY: POINT を値で渡す照会。
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONULL as u32) };
    assert!(!monitor.is_null(), "原点を含むモニタがありません");
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info はローカルの MONITORINFO で、cbSize を埋めてから渡す。
    let ok = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    assert!(ok, "主のモニタの作業域を読めません");
    let w = info.rcWork;
    (
        (
            w.left + (w.right - w.left) / 3,
            w.top + (w.bottom - w.top) / 3,
        ),
        [w.left, w.top, w.right, w.bottom],
    )
}

/// 子のプロセスの最上位の窓 1 つ（隠れた窓も含む）。
pub struct Win {
    pub h: HWND,
    pub tid: u32,
    pub title: String,
    pub class: String,
    pub visible: bool,
    pub owned: bool,
    pub rect: [i32; 4],
}

/// 子のプロセスの最上位の窓（隠れた窓も含む）を重なりの順（手前から）に。
pub fn windows_of(pid: u32) -> Vec<Win> {
    struct Ctx {
        pid: u32,
        out: Vec<Win>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l は windows_of の中で生きる Ctx を指し、EnumWindows の間だけ使う。
        let ctx = unsafe { &mut *(l as *mut Ctx) };
        let mut pid = 0u32;
        // SAFETY: pid はローカルの u32 で、そこへ書くだけ。
        let tid = unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pid != ctx.pid {
            return BOOL(1);
        }
        let mut title = [0u16; 256];
        // SAFETY: title はローカルの配列で、長さはスライスから渡る。
        let n = unsafe { GetWindowTextW(h, PWSTR(title.as_mut_ptr()), title.len() as i32) }.max(0)
            as usize;
        let mut class = [0u16; 256];
        // SAFETY: class はローカルの配列で、長さはスライスから渡る。
        let c = unsafe { GetClassNameW(h, PWSTR(class.as_mut_ptr()), class.len() as i32) }.max(0)
            as usize;
        // SAFETY: 値だけを返す照会。
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        // SAFETY: 値だけを返す照会。持ち主が無ければ null を返すだけ。
        let owned = !unsafe { GetWindow(h, GW_OWNER as u32) }.is_null();
        let mut r = RECT::default();
        // SAFETY: r はローカルの RECT で、そこへ書くだけ。
        let _ = unsafe { GetWindowRect(h, &mut r) };
        ctx.out.push(Win {
            h,
            tid,
            title: String::from_utf16_lossy(&title[..n]),
            class: String::from_utf16_lossy(&class[..c]),
            visible,
            owned,
            rect: [r.left, r.top, r.right, r.bottom],
        });
        BOOL(1)
    }
    let mut ctx = Ctx {
        pid,
        out: Vec::new(),
    };
    // SAFETY: ctx は EnumWindows が戻るまで生きる。コールバックはそれを &mut で読む。
    let _ = unsafe { EnumWindows(Some(each), &raw mut ctx as LPARAM) };
    ctx.out
}

pub fn hwnds(wins: &[Win]) -> Vec<isize> {
    wins.iter().map(|w| w.h as isize).collect()
}

pub fn foreground() -> isize {
    // SAFETY: 引数もポインタも無い照会。
    unsafe { GetForegroundWindow() as isize }
}

/// 窓を持つスレッドの id（窓が無効なら 0）。
pub fn thread_of(h: isize) -> u32 {
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
    unsafe { GetWindowThreadProcessId(h as HWND, &mut pid) }
}

pub fn wait_line(run: &Run, needle: &str, count: usize) -> String {
    wait_new(run, needle, count, WAIT_SECS).unwrap_or_else(|| {
        panic!(
            "「{needle}」の {} 件目が {WAIT_SECS} 秒の内に出ませんでした。\n{}",
            count + 1,
            run.output()
        )
    })
}

/// `rect=Some([left, top, right, bottom])` を読む。
pub fn rect_of(line: &str) -> Option<[i32; 4]> {
    let inner = line.split_once("rect=Some([")?.1.split_once("])")?.0;
    let v: Vec<i32> = inner
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    v.try_into().ok()
}

/// `name=` の後の値を空白まで読む。
pub fn field_text<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split_once(&format!("{name}="))?
        .1
        .split_whitespace()
        .next()
}

/// 1 回の走りの記録の行。破棄で（落ちた回でも）`target\<dir>\<name>.txt` へ書く。
pub struct Records {
    name: &'static str,
    dir: PathBuf,
    lines: Vec<String>,
}

impl Records {
    pub fn new(dir: &str, name: &'static str) -> Self {
        let dir = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target"))
            .expect("target の絶対パス")
            .join(dir);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|e| panic!("{} を作れません: {e}", dir.display()));
        Self {
            name,
            dir,
            lines: Vec::new(),
        }
    }

    pub fn add(&mut self, line: String) {
        eprintln!("[{}] {line}", self.name);
        self.lines.push(line);
    }

    /// 答えが外れた行。
    pub fn missed(&self) -> Vec<&str> {
        let lines = self.lines.iter().map(String::as_str);
        lines.filter(|l| l.contains("answer=not_met")).collect()
    }

    /// 測れなかった行。
    pub fn unmeasured(&self) -> Vec<&str> {
        let lines = self.lines.iter().map(String::as_str);
        lines.filter(|l| l.contains("answer=unmeasured")).collect()
    }

    /// 走りの名を頭に付けたファイルへ、`text` をそのまま残す。
    pub fn save(&self, label: &str, text: &str) {
        let path = self.dir.join(format!("{}-{label}", self.name));
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("[{}] {} を書けません: {e}", self.name, path.display());
        }
    }

    /// 画面の矩形を PNG へ写す（`tools/mouse-input.ps1 -Action shot`・窓を出さずに起こす）。
    pub fn shot(&self, label: &str, r: [i32; 4]) -> Result<PathBuf, String> {
        let out = self.dir.join(format!("{}-{label}.png", self.name));
        let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\tools\mouse-input.ps1");
        let o = Command::new("pwsh")
            .args(["-NoProfile", "-File"])
            .arg(&tool)
            .args([
                "-Action",
                "shot",
                "-X",
                &r[0].to_string(),
                "-Y",
                &r[1].to_string(),
            ])
            .args(["-X2", &r[2].to_string(), "-Y2", &r[3].to_string(), "-Out"])
            .arg(&out)
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("pwsh: {e}"))?;
        if o.status.success() {
            Ok(out)
        } else {
            Err(String::from_utf8_lossy(&o.stdout).trim().replace(' ', "_"))
        }
    }
}

impl Drop for Records {
    fn drop(&mut self) {
        let path = self.dir.join(format!("{}.txt", self.name));
        if let Err(e) = std::fs::write(&path, self.lines.join("\n") + "\n") {
            eprintln!("[{}] {} を書けません: {e}", self.name, path.display());
        }
    }
}

pub fn key(vk: i32, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD as u32,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk as u16,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP as u32 } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn press(seq: &[(i32, bool)]) {
    let mut inputs: Vec<INPUT> = seq.iter().map(|&(vk, up)| key(vk, up)).collect();
    // SAFETY: 初期化済みの INPUT の列と件数と INPUT の大きさを渡す。
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    assert_eq!(sent as usize, inputs.len(), "キーの入力を送れません");
    sleep(KEY_GAP);
}

pub fn tap(vk: i32) {
    press(&[(vk, false), (vk, true)]);
}

pub fn click(x: i32, y: i32) {
    mouse(0, x, y);
    sleep(KEY_GAP);
    mouse(MOUSEEVENTF_LEFTDOWN, x, y);
    mouse(MOUSEEVENTF_LEFTUP, x, y);
}

/// 開いたメニューに触れないよう、カーソルを作業域の左上の隅へ。
pub fn park_cursor(work: [i32; 4]) {
    mouse(0, work[0] + 8, work[1] + 8);
}

/// 矩形の格子の点のうち、窓の当たりがその窓に来る点（中ほどから）。
pub fn hit_point(h: HWND, rect: [i32; 4]) -> Option<(i32, i32)> {
    let (w, ht) = (rect[2] - rect[0], rect[3] - rect[1]);
    let mut pts: Vec<(i32, i32)> = (1..10)
        .flat_map(|i| (1..10).map(move |j| (rect[0] + w * i / 10, rect[1] + ht * j / 10)))
        .collect();
    let (cx, cy) = (rect[0] + w / 2, rect[1] + ht / 2);
    pts.sort_by_key(|(x, y)| (x - cx).pow(2) + (y - cy).pow(2));
    pts.into_iter().find(|&(x, y)| {
        mouse(0, x, y);
        sleep(Duration::from_millis(100));
        // SAFETY: POINT を値で渡す照会。
        let under = unsafe { WindowFromPoint(POINT { x, y }) };
        under == h
    })
}

/// 縦に並べた点ごとのサブメニューの窓の矩形を、続けて同じ矩形が出た帯（上の点・下の点・矩形）へまとめる。
pub fn submenu_bands(samples: &[(i32, Option<[i32; 4]>)]) -> Vec<(i32, i32, [i32; 4])> {
    let mut bands: Vec<(i32, i32, [i32; 4])> = Vec::new();
    let mut prev = None;
    for &(y, sub) in samples {
        if let Some(r) = sub {
            match bands.last_mut() {
                Some(b) if prev == Some(r) => b.1 = y,
                _ => bands.push((y, y, r)),
            }
        }
        prev = sub;
    }
    bands
}

/// 子 1 回（土台のスレッドが在れば、その id）。
pub struct Child {
    pub run: Run,
    pub reactor_tid: Option<u32>,
}

impl Child {
    /// 起こした子の土台とキャラクターの話が落ち着くまで待つ。`present` は、本物の土台で起こしたか。
    pub fn ready(run: Run, present: bool) -> Child {
        let child = if present {
            Child::present(run)
        } else {
            Child {
                run,
                reactor_tid: None,
            }
        };
        let _ = wait_new(&child.run, STEADY, 0, CHARS_SECS);
        child
    }

    /// 本物の土台で起こした子の、土台だけを待つ（話が落ち着くのは待たない）。
    pub fn present(run: Run) -> Child {
        wait_line(&run, READY, 0);
        let tid = windows_of(run.pid())
            .into_iter()
            .find(|w| w.class == HOST_CLASS)
            .unwrap_or_else(|| panic!("土台の窓（{HOST_CLASS}）が無い。\n{}", run.output()))
            .tid;
        Child {
            run,
            reactor_tid: Some(tid),
        }
    }

    /// 見えている土台の外の窓（キャラクターとバルーン）を重なりの順に。
    pub fn others(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| {
                w.visible
                    && Some(w.tid) != self.reactor_tid
                    && w.title != NOTIFY_ICON_TITLE
                    && w.class != MENU_CLASS
            })
            .collect()
    }

    /// 見えている土台のスレッドの窓のうち、土台の窓でないもの（WinUI3 のメニューの窓）。
    pub fn menus(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| w.visible && Some(w.tid) == self.reactor_tid && w.class != HOST_CLASS)
            .collect()
    }

    /// いちばん大きいキャラクターの窓（持ち主の無い外の窓）が出るまで待つ。
    pub fn character(&self) -> Win {
        let until = Instant::now() + Duration::from_secs(CHARS_SECS);
        loop {
            let area =
                |w: &Win| i64::from(w.rect[2] - w.rect[0]) * i64::from(w.rect[3] - w.rect[1]);
            if let Some(c) = self
                .others()
                .into_iter()
                .filter(|w| !w.owned)
                .max_by_key(area)
            {
                return c;
            }
            assert!(
                Instant::now() < until,
                "キャラクターの窓が {CHARS_SECS} 秒の内に出ません。\n{}",
                self.run.output()
            );
            sleep(Duration::from_millis(200));
        }
    }

    /// キャラクターの窓を右クリックし、その窓と押した点を返す。
    pub fn right_click_character(&self) -> (Win, (i32, i32)) {
        let c = self.character();
        let (x, y) = hit_point(c.h, c.rect).unwrap_or_else(|| {
            panic!(
                "キャラクターの窓の上に押せる点が無い: {:?}\n{}",
                c.rect,
                self.run.output()
            )
        });
        mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
        mouse(MOUSEEVENTF_RIGHTUP, x, y);
        (c, (x, y))
    }

    pub fn end(mut self, rec: &mut Records) {
        let ended = self.run.close();
        rec.add(format!("# end exit={:?}", ended.status.code()));
    }
}
