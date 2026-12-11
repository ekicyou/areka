//! 筋書き `probe` で WinUI3 のメニューの実機の振る舞いを点ごとに測る走り。
//!
//! 点ごとの答えを 1 行（`P<n> <欄>=<値> ... answer=<答え>`）にして `target\reactor-probe\<走り>.txt`
//! へ書き、画面の写しも同じ所へ置く。答えは `met`・`not_met`・`unmeasured(<理由>)`・`visual`（写しを人が見る）。
//! 測ることが目的なので答えが外れても落とさず、子が起きない・開かないときだけ落とす。

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::Run;
use windows_core::{PCWSTR, w};

use super::{
    CLOSED, DESK, FAILURES, HOST_CLASS, NOTIFY_ICON_TITLE, OPENED, OUTCOME, Win,
    assert_started_present, field_u64, foreground, gate_closed, rect_of, spawn_logged, trial_point,
    wait_line, windows_of,
};
use crate::bindings::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GWL_EXSTYLE, GetDpiForWindow, GetMessageW,
    GetModuleHandleW, GetMonitorInfoW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowThreadProcessId, HWND, HWND_TOPMOST, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, LPARAM, LRESULT, MONITOR_DEFAULTTONULL, MONITORINFO, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MSG, MonitorFromPoint, POINT, PostMessageW, RegisterClassW,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SendInput, SetWindowPos, TranslateMessage, VK_ESCAPE, WM_CLOSE,
    WNDCLASSW, WPARAM, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WindowFromPoint,
};
use crate::common::{lines_with, mouse, per_monitor, wait_new};

/// SHIORI へ送る要求（`kanade` の trace）まで開ける。
const PROBE_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,kanade=trace";
const SHIORI_REQUEST: &str = "event=\"shiori_request\"";
const MOUSE_REQUESTS: [&str; 2] = ["id=OnMouseDown", "id=OnMouseClick"];
const OUT_DIR: &str = "reactor-probe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const VK_TAB: i32 = 0x09;
const VK_RETURN: i32 = 0x0D;
const VK_MENU: i32 = 0x12;
const VK_LEFT: i32 = 0x25;
const VK_RIGHT: i32 = 0x27;
const VK_DOWN: i32 = 0x28;
const VK_LWIN: i32 = 0x5B;
const KEY_H: i32 = b'H' as i32;
const KEY_S: i32 = b'S' as i32;

/// 筋書き `probe` のサブメニューの最初の子の id。
const CHILD_ITEM: u64 = 4;
/// 下を 1 回ずつ足して右を押す試しの上限（項目の数より多く、折り返しも越える）。
const SUBMENU_TRIES: usize = 6;
const ANSWER_SECS: u64 = 3;
const CHARS_SECS: u64 = 10;
const SETTLE: Duration = Duration::from_millis(600);
const KEY_GAP: Duration = Duration::from_millis(150);
const MENU_GAP: Duration = Duration::from_millis(500);
/// 明るいテーマのメニューの地の明るさの下限（0〜255 の中ほど）。
const LIGHT_LUMA: f64 = 128.0;

/// 1 回の走りの記録の行。破棄で（落ちた回でも）ファイルへ書く。
struct Records {
    name: &'static str,
    dir: PathBuf,
    lines: Vec<String>,
}

impl Records {
    fn new(name: &'static str) -> Self {
        let dir = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target"))
            .expect("target の絶対パス")
            .join(OUT_DIR);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|e| panic!("{} を作れません: {e}", dir.display()));
        Self {
            name,
            dir,
            lines: Vec::new(),
        }
    }

    fn add(&mut self, line: String) {
        eprintln!("[probe:{}] {line}", self.name);
        self.lines.push(line);
    }

    /// 画面の矩形を PNG へ写す（`tools/mouse-input.ps1 -Action shot`・窓を出さずに起こす）。
    fn shot(&self, label: &str, r: [i32; 4]) -> Result<PathBuf, String> {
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
            eprintln!("[probe:{}] {} を書けません: {e}", self.name, path.display());
        }
    }
}

fn verdict(ok: bool) -> &'static str {
    if ok { "met" } else { "not_met" }
}

/// `reg query` の出力から `AppsUseLightTheme` の値を読む。
fn parse_apps_light(reg: &str) -> Option<u32> {
    reg.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        if it.next()? != "AppsUseLightTheme" {
            return None;
        }
        let value = it.nth(1)?;
        u32::from_str_radix(value.strip_prefix("0x")?, 16).ok()
    })
}

/// 設定が明るいテーマか（0＝暗い・ほかは明るい・値が無ければ分からない）。
fn expected_light(value: Option<u32>) -> Option<bool> {
    value.map(|v| v != 0)
}

fn theme_answer(light: Option<bool>, luma: f64) -> String {
    match light {
        None => "unmeasured(no_setting)".into(),
        Some(light) => verdict(light == (luma >= LIGHT_LUMA)).into(),
    }
}

/// 写しの中ほど（縦横の半分）の明るさの平均（0〜255）と、黒に近い（各色 16 未満）画素の割合。
fn luma_black(img: &image::RgbImage) -> (f64, f64) {
    let (w, h) = img.dimensions();
    let (mut sum, mut black, mut n) = (0.0, 0u64, 0u64);
    for y in h / 4..h - h / 4 {
        for x in w / 4..w - w / 4 {
            let [r, g, b] = img.get_pixel(x, y).0;
            sum += 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
            black += u64::from(r < 16 && g < 16 && b < 16);
            n += 1;
        }
    }
    if n == 0 {
        return (0.0, 0.0);
    }
    (sum / n as f64, black as f64 / n as f64)
}

/// 走りの途中の切り替えは設定を変えないと測れないので、最初に開いたときだけでは満たしたとしない。
fn theme_point_answer(first_open: &str) -> String {
    if first_open == "not_met" {
        first_open.into()
    } else {
        "unmeasured(mid_run_switch)".into()
    }
}

/// 縦に並べた点ごとのサブメニューの窓の矩形を、続けて同じ矩形が出た帯（上の点・下の点・矩形）へまとめる。
fn submenu_bands(samples: &[(i32, Option<[i32; 4]>)]) -> Vec<(i32, i32, [i32; 4])> {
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

/// 左の列をなぞって開いた帯が本物のサブメニューの 1 つだけなら、子 0 の見出しは開かない。
fn heading_stays_shut(bands: usize) -> &'static str {
    match bands {
        0 => "unmeasured(no_submenu_by_hover)",
        1 => "met",
        _ => "not_met",
    }
}

/// 薄く出るかは写しを人が見るので、開かないを満たしても答えは `visual`。
fn heading_answer(stays_shut: &str) -> &str {
    if stays_shut == "met" {
        "visual"
    } else {
        stays_shut
    }
}

fn inside(r: [i32; 4], work: [i32; 4]) -> bool {
    r[0] >= work[0] && r[1] >= work[1] && r[2] <= work[2] && r[3] <= work[3]
}

/// 物理の画素の矩形の幅と高さを 96 DPI の論理の大きさへ。
fn logical(r: [i32; 4], dpi: u32) -> (i32, i32) {
    let dpi = dpi.max(1) as i32;
    ((r[2] - r[0]) * 96 / dpi, (r[3] - r[1]) * 96 / dpi)
}

/// 論理の大きさが 1 割の内でそろうか。
fn same_scale(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() <= a.0.max(b.0) / 10 && (a.1 - b.1).abs() <= a.1.max(b.1) / 10
}

/// 重なりの順（手前から）で、メニューの窓が全部ほかの窓より手前か。どちらかが無ければ分からない。
fn menus_above(order: &[isize], menus: &[isize], others: &[isize]) -> Option<bool> {
    let pos = |h: &isize| order.iter().position(|o| o == h);
    let deepest_menu = menus.iter().map(pos).max()??;
    let front_other = others.iter().filter_map(pos).min()?;
    Some(deepest_menu < front_other)
}

/// `reactor_trial_outcome` の行を `selected:<id>`・`dismissed` などの 1 語へ。
fn outcome_word(line: Option<&str>) -> String {
    let Some(line) = line else {
        return "none".into();
    };
    match line
        .split_once("outcome=\"")
        .and_then(|(_, r)| r.split_once('"'))
    {
        Some(("selected", _)) => format!("selected:{}", field_u64(line, " id").unwrap_or(0)),
        Some((word, _)) => word.into(),
        None => "unknown".into(),
    }
}

/// `name=` の後の値を空白まで読む。
fn field_text<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split_once(&format!("{name}="))?
        .1
        .split_whitespace()
        .next()
}

fn key(vk: i32, up: bool) -> INPUT {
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

fn press(seq: &[(i32, bool)]) {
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

fn tap(vk: i32) {
    press(&[(vk, false), (vk, true)]);
}

fn click(x: i32, y: i32) {
    mouse(0, x, y);
    sleep(KEY_GAP);
    mouse(MOUSEEVENTF_LEFTDOWN, x, y);
    mouse(MOUSEEVENTF_LEFTUP, x, y);
}

/// 開いたメニューに触れないよう、カーソルを作業域の左上の隅へ。
fn park_cursor(work: [i32; 4]) {
    mouse(0, work[0] + 8, work[1] + 8);
}

fn topmost(h: HWND) -> bool {
    // SAFETY: 値だけを返す照会。窓が無効なら 0 を返すだけ。
    (unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as i64 & i64::from(WS_EX_TOPMOST)) != 0
}

fn dpi_of(h: HWND) -> u32 {
    // SAFETY: 値だけを返す照会。窓が無効なら 0 を返すだけ。
    unsafe { GetDpiForWindow(h) }
}

/// 矩形の格子の点のうち、窓の当たりがその窓に来る点（中ほどから）。
fn hit_point(h: HWND, rect: [i32; 4]) -> Option<(i32, i32)> {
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

fn apps_use_light() -> Option<u32> {
    let o = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    parse_apps_light(&String::from_utf8_lossy(&o.stdout))
}

/// 主でないモニタの作業域の左上から 3 分の 1 の点と、その作業域（仮想画面の 3×3 の点で探す）。
fn other_monitor_point() -> Option<((i32, i32), [i32; 4])> {
    per_monitor();
    // SAFETY: POINT を値で渡す照会。
    let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONULL as u32) };
    // SAFETY: 引数も出力のポインタも無い値取得。
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    [1, 3, 5].iter().find_map(|&i| {
        [1, 3, 5].iter().find_map(|&j| {
            let pt = POINT {
                x: vx + vw * i / 6,
                y: vy + vh * j / 6,
            };
            // SAFETY: POINT を値で渡す照会。
            let m = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONULL as u32) };
            if m.is_null() || m == primary {
                return None;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: info はローカルの MONITORINFO で、cbSize を埋めてから渡す。
            if !unsafe { GetMonitorInfoW(m, &mut info) }.as_bool() {
                return None;
            }
            let w = info.rcWork;
            Some((
                (
                    w.left + (w.right - w.left) / 3,
                    w.top + (w.bottom - w.top) / 3,
                ),
                [w.left, w.top, w.right, w.bottom],
            ))
        })
    })
}

/// 押されるための別のアプリの窓（既定の窓手続きだけ）を自分のスレッドで出す。
fn spawn_other_window(rect: [i32; 4]) -> isize {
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
            lpszClassName: w!("areka_reactor_probe_other"),
            ..Default::default()
        };
        // SAFETY: class は呼び出しのあいだ生き、クラス名は 'static の w! 文字列。
        unsafe { RegisterClassW(&class) };
        // SAFETY: クラス名・題は 'static の w! 文字列で、親・メニュー・作成引数は渡さない。この窓はこのスレッドが持ち、下のループで回す。
        let h = unsafe {
            CreateWindowExW(
                0,
                w!("areka_reactor_probe_other"),
                w!("reactor probe other app"),
                (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as u32,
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

/// 筋書き `probe` の子 1 回（開いた直後の根のメニューの窓と、reactor のスレッド）。
struct Probe {
    run: Run,
    rect: [i32; 4],
    host: HWND,
    tid: u32,
    root: Option<HWND>,
    closed_early: bool,
}

impl Probe {
    fn start(point: (i32, i32)) -> Probe {
        let run = spawn_logged("probe", point, true, PROBE_LOG);
        assert_started_present(&run);
        let opened = wait_line(&run, OPENED, 0);
        let rect = rect_of(&opened).unwrap_or_else(|| panic!("出た矩形が無い: {opened}"));
        let host = windows_of(run.pid())
            .into_iter()
            .find(|w| w.class == HOST_CLASS)
            .unwrap_or_else(|| panic!("土台の窓（{HOST_CLASS}）が無い。\n{}", run.output()));
        sleep(SETTLE);
        let mut p = Probe {
            closed_early: !lines_with(&run, OUTCOME).is_empty(),
            run,
            rect,
            host: host.h,
            tid: host.tid,
            root: None,
        };
        p.root = p.menus().first().map(|w| w.h);
        p
    }

    /// 見えている reactor のスレッドの窓（土台の窓を除く＝メニューの窓）。
    fn menus(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| w.visible && w.tid == self.tid && w.h != self.host)
            .collect()
    }

    /// 見えている reactor のスレッドの外の窓（キャラクターとバルーン）を重なりの順に。
    fn others(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| w.visible && w.tid != self.tid && w.title != NOTIFY_ICON_TITLE)
            .collect()
    }

    /// キャラクターの窓（持ち主の無い外の窓）が出るまで待つ。
    fn wait_chars(&self) -> Vec<Win> {
        let until = Instant::now() + Duration::from_secs(CHARS_SECS);
        loop {
            let chars: Vec<Win> = self.others().into_iter().filter(|w| !w.owned).collect();
            if !chars.is_empty() || Instant::now() >= until {
                return chars;
            }
            sleep(Duration::from_millis(200));
        }
    }

    fn outcome(&self, secs: u64) -> Option<String> {
        wait_new(&self.run, OUTCOME, 0, secs)
    }

    /// 根のほかに出ているメニューの窓（サブメニュー）。
    fn submenu(&self) -> Option<Win> {
        self.menus().into_iter().find(|w| Some(w.h) != self.root)
    }

    /// 下を 1 回ずつ足しながら右を押し、サブメニューの窓が出たら下の回数を返す。
    fn open_submenu_by_keys(&self) -> Option<usize> {
        (1..=SUBMENU_TRIES).find(|_| {
            tap(VK_DOWN);
            tap(VK_RIGHT);
            sleep(MENU_GAP);
            self.submenu().is_some()
        })
    }

    /// 入れる前に閉じていたら、点ごとに測れなかった行を足して真を返す。
    fn closed_before_input(&self, rec: &mut Records, points: &[&str]) -> bool {
        if self.closed_early {
            for p in points {
                rec.add(format!("{p} answer=unmeasured(closed_before_input)"));
            }
        }
        self.closed_early
    }

    /// 答えが無ければ Esc で閉じ、子を閉じて失敗の記録の有無を残す。
    fn end(mut self, rec: &mut Records) {
        if lines_with(&self.run, OUTCOME).is_empty() {
            tap(VK_ESCAPE);
            tap(VK_ESCAPE);
            let _ = self.outcome(ANSWER_SECS);
        }
        let ended = self.run.close();
        let all = self.run.output();
        let failures: Vec<&str> = FAILURES
            .iter()
            .filter(|f| all.contains(**f))
            .copied()
            .collect();
        rec.add(format!(
            "# end exit={:?} failures={failures:?}",
            ended.status.code()
        ));
    }
}

fn hwnds(wins: &[Win]) -> Vec<isize> {
    wins.iter().map(|w| w.h as isize).collect()
}

#[test]
fn probe_keys_theme_stacking_and_submenu_choice() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("keys");
    let (point, work) = trial_point();
    park_cursor(work);
    let light = expected_light(apps_use_light());
    let p = Probe::start(point);
    rec.add(format!("# point={point:?} work={work:?} root={:?}", p.rect));
    if p.closed_before_input(&mut rec, &["P1", "P7", "P8", "P10"]) {
        return p.end(&mut rec);
    }

    match rec.shot("open", p.rect) {
        Ok(path) => {
            let read = image::open(&path).map(|i| luma_black(&i.to_rgb8()));
            let first = match &read {
                Ok((luma, _)) => theme_answer(light, *luma),
                Err(_) => "unmeasured(shot_unreadable)".into(),
            };
            rec.add(format!(
                "P7 light_setting={light:?} luma_black={read:?} shot={} answer_first_open={first} \
                 mid_run_switch=unmeasured(needs_setting_change) answer={}",
                path.display(),
                theme_point_answer(&first)
            ));
        }
        Err(e) => rec.add(format!(
            "P7 shot_error={e} mid_run_switch=unmeasured(needs_setting_change) answer=unmeasured(shot_failed)"
        )),
    }

    let chars = p.wait_chars();
    let order = |p: &Probe| hwnds(&windows_of(p.run.pid()));
    let menus = hwnds(&p.menus());
    let others = hwnds(&p.others());
    let open = menus_above(&order(&p), &menus, &others);
    for c in &chars {
        // SAFETY: 列挙で得た子の窓を重なりの順だけ動かす。窓が無効なら失敗を返すだけ。
        let _ = unsafe {
            SetWindowPos(
                c.h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) as u32,
            )
        };
    }
    sleep(MENU_GAP);
    let raised = menus_above(&order(&p), &menus, &others);
    let topmost_menus = p.menus().iter().all(|w| topmost(w.h));
    let answer = match (open, raised) {
        (Some(a), Some(b)) => verdict(a && b).to_owned(),
        _ => "unmeasured(no_character_window)".into(),
    };
    rec.add(format!(
        "P8 chars={} menu_topmost={topmost_menus} above_open={open:?} above_after_raise={raised:?} answer={answer}",
        chars.len()
    ));

    let downs = p.open_submenu_by_keys();
    let sub_rect = p.submenu().map(|w| w.rect);
    let (left, right_again) = if downs.is_some() {
        tap(VK_LEFT);
        sleep(MENU_GAP);
        let left = p.submenu().is_none();
        tap(VK_RIGHT);
        sleep(MENU_GAP);
        (Some(left), Some(p.submenu().is_some()))
    } else {
        (None, None)
    };
    tap(VK_RETURN);
    let out = p.outcome(ANSWER_SECS);
    let word = outcome_word(out.as_deref());
    let keys_ok = downs.is_some() && left == Some(true) && right_again == Some(true);
    rec.add(format!(
        "P1 run=keys downs={downs:?} sub={sub_rect:?} left_closes_sub={left:?} right_reopens_sub={right_again:?} enter={word} answer={}",
        verdict(keys_ok && word.starts_with("selected"))
    ));
    let p10 = if right_again == Some(true) {
        verdict(word == format!("selected:{CHILD_ITEM}")).to_owned()
    } else {
        "unmeasured(submenu_not_open)".into()
    };
    rec.add(format!("P10 via=keyboard outcome={word} answer={p10}"));
    p.end(&mut rec);
}

#[test]
fn probe_escape_returns_foreground_and_keeps_the_stacking() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("escape");
    let (point, work) = trial_point();
    park_cursor(work);
    let before = foreground();
    let p = Probe::start(point);
    rec.add(format!("# point={point:?} root={:?}", p.rect));
    if p.closed_before_input(&mut rec, &["P1", "P11"]) {
        rec.add("P11 issue12_closed_unseen=true".into());
        return p.end(&mut rec);
    }
    let chars = p.wait_chars();
    let shade = |label: &str, rec: &Records| {
        rec.shot(label, p.rect).ok().and_then(|path| {
            image::open(&path)
                .ok()
                .map(|i| (path, luma_black(&i.to_rgb8()).1))
        })
    };
    let open_shot = shade("open", &rec);
    let order_open = hwnds(&p.others());

    tap(VK_ESCAPE);
    let out = p.outcome(ANSWER_SECS);
    let word = outcome_word(out.as_deref());
    rec.add(format!(
        "P1 run=escape outcome={word} answer={}",
        verdict(word == "dismissed")
    ));
    let closed = wait_new(&p.run, CLOSED, 0, ANSWER_SECS);
    sleep(MENU_GAP);
    let after = foreground();
    let order_after = hwnds(&p.others());
    let closed_shot = shade("closed", &rec);
    let restored = closed
        .as_deref()
        .and_then(|l| field_text(l, "foreground_restored"))
        .unwrap_or("none")
        .to_owned();
    let (fg_back, kept) = (before == after, order_open == order_after);
    rec.add(format!(
        "P11 chars={} fg_before={before:#x} fg_after={after:#x} fg_back={fg_back} restored={restored} \
         order_kept={kept} issue11_black_open={:?} issue11_black_closed={:?} issue12_closed_unseen=false answer={}",
        chars.len(),
        open_shot,
        closed_shot,
        verdict(fg_back && kept)
    ));
    p.end(&mut rec);
}

#[test]
fn probe_outside_click_on_the_character() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("outside");
    let (point, work) = trial_point();
    park_cursor(work);
    let p = Probe::start(point);
    if p.closed_before_input(&mut rec, &["P2"]) {
        return p.end(&mut rec);
    }
    let chars = p.wait_chars();
    let area = |w: &&Win| i64::from(w.rect[2] - w.rect[0]) * i64::from(w.rect[3] - w.rect[1]);
    let Some((x, y)) = chars
        .iter()
        .max_by_key(area)
        .and_then(|c| hit_point(c.h, c.rect))
    else {
        rec.add("P2 answer=unmeasured(no_character_point)".into());
        return p.end(&mut rec);
    };
    let mouse_requests = |run: &Run| {
        lines_with(run, SHIORI_REQUEST)
            .iter()
            .filter(|l| MOUSE_REQUESTS.iter().any(|m| l.contains(m)))
            .count()
    };
    let before = mouse_requests(&p.run);
    click(x, y);
    let word = outcome_word(p.outcome(ANSWER_SECS).as_deref());
    sleep(Duration::from_millis(1500));
    let reached = mouse_requests(&p.run) > before;
    rec.add(format!(
        "P2 click=({x},{y}) outcome={word} reached_character={reached} answer={}",
        verdict(word == "dismissed")
    ));
    p.end(&mut rec);
}

#[test]
fn probe_alt_tab_windows_key_and_another_window_close_the_menu() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("leave");
    let (point, work) = trial_point();
    let other_rect = [work[2] - 360, work[1] + 40, work[2] - 40, work[1] + 260];
    let other = spawn_other_window(other_rect);
    let (ox, oy) = (
        (other_rect[0] + other_rect[2]) / 2,
        (other_rect[1] + other_rect[3]) / 2,
    );
    for via in ["alt_tab", "windows_key", "other_window"] {
        park_cursor(work);
        let p = Probe::start(point);
        if p.closed_before_input(&mut rec, &[&format!("P3 via={via}")]) {
            p.end(&mut rec);
            continue;
        }
        match via {
            "alt_tab" => press(&[
                (VK_MENU, false),
                (VK_TAB, false),
                (VK_TAB, true),
                (VK_MENU, true),
            ]),
            "windows_key" => tap(VK_LWIN),
            _ => {
                // SAFETY: POINT を値で渡す照会。
                let hit = unsafe { WindowFromPoint(POINT { x: ox, y: oy }) } as isize;
                if hit == other {
                    click(ox, oy);
                } else {
                    rec.add(format!("# other window not under ({ox},{oy}) hit={hit:#x}"));
                }
            }
        }
        let word = outcome_word(p.outcome(ANSWER_SECS).as_deref());
        let closed = wait_new(&p.run, CLOSED, 0, ANSWER_SECS);
        sleep(MENU_GAP);
        let fg = foreground();
        let mut fg_pid = 0u32;
        // SAFETY: fg_pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
        let fg_tid = unsafe { GetWindowThreadProcessId(fg as HWND, &mut fg_pid) };
        let reclaimed = fg_tid == p.tid;
        let restored = closed
            .as_deref()
            .and_then(|l| field_text(l, "foreground_restored"))
            .unwrap_or("none")
            .to_owned();
        if via == "windows_key" {
            tap(VK_ESCAPE);
            sleep(MENU_GAP);
        }
        rec.add(format!(
            "P3 via={via} outcome={word} restored={restored} fg_after={fg:#x} fg_on_reactor={reclaimed} answer={}",
            verdict(word == "dismissed" && !reclaimed)
        ));
        p.end(&mut rec);
    }
    // SAFETY: 自分が出した窓へ閉じる知らせを送るだけ。
    let _ = unsafe { PostMessageW(other as HWND, WM_CLOSE as u32, 0, 0) };
}

#[test]
fn probe_access_keys_open_the_submenu_and_choose() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("access");
    let (point, work) = trial_point();
    park_cursor(work);
    let p = Probe::start(point);
    if p.closed_before_input(&mut rec, &["P4"]) {
        return p.end(&mut rec);
    }
    tap(VK_MENU);
    sleep(MENU_GAP);
    let alt_shot = rec
        .shot("alt", p.rect)
        .map(|path| path.display().to_string());
    tap(KEY_S);
    sleep(MENU_GAP);
    let sub = p.submenu().map(|w| w.rect);
    tap(KEY_H);
    let first = outcome_word(p.outcome(ANSWER_SECS).as_deref());
    let again = if first == "none" {
        tap(VK_MENU);
        tap(KEY_H);
        outcome_word(p.outcome(ANSWER_SECS).as_deref())
    } else {
        "not_tried".into()
    };
    rec.add(format!(
        "P4 alt_shot={alt_shot:?} labels=visual s_opens_sub={sub:?} h={first} h_after_alt_again={again} answer={}",
        verdict(sub.is_some() && first == format!("selected:{CHILD_ITEM}"))
    ));
    p.end(&mut rec);
}

#[test]
fn probe_work_area_corner_keeps_the_menu_and_submenu_inside() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("edge");
    let (_, work) = trial_point();
    let point = (work[2] - 4, work[3] - 4);
    park_cursor(work);
    let p = Probe::start(point);
    if p.closed_before_input(&mut rec, &["P5"]) {
        return p.end(&mut rec);
    }
    let downs = p.open_submenu_by_keys();
    let sub = p.submenu().map(|w| w.rect);
    let all = sub.map_or(p.rect, |s| {
        [
            p.rect[0].min(s[0]),
            p.rect[1].min(s[1]),
            p.rect[2].max(s[2]),
            p.rect[3].max(s[3]),
        ]
    });
    let shot = rec
        .shot("corner", all)
        .map(|path| path.display().to_string());
    let root_inside = inside(p.rect, work);
    let answer = match sub {
        Some(s) => verdict(root_inside && inside(s, work)).to_owned(),
        None if !root_inside => "not_met".into(),
        None => "unmeasured(submenu_not_open)".into(),
    };
    rec.add(format!(
        "P5 point={point:?} work={work:?} root={:?} root_inside={root_inside} downs={downs:?} sub={sub:?} \
         sub_inside={:?} shot={shot:?} answer={answer}",
        p.rect,
        sub.map(|s| inside(s, work))
    ));
    p.end(&mut rec);
}

#[test]
fn probe_menu_on_a_monitor_with_another_dpi() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new("dpi");
    let Some((other_point, other_work)) = other_monitor_point() else {
        rec.add("P6 answer=unmeasured(single_monitor)".into());
        return;
    };
    let (point, work) = trial_point();
    let mut measure = |point: (i32, i32), work: [i32; 4], label: &str| {
        park_cursor(work);
        let p = Probe::start(point);
        if p.closed_early {
            p.end(&mut rec);
            return None;
        }
        let dpi = p.root.map_or(0, dpi_of);
        let shot = rec
            .shot(label, p.rect)
            .map(|path| path.display().to_string());
        let got = (p.rect, dpi, shot);
        p.end(&mut rec);
        Some(got)
    };
    let primary = measure(point, work, "primary");
    let other = measure(other_point, other_work, "other");
    let line = match (primary, other) {
        (Some((ra, da, _)), Some((rb, db, shot))) => {
            let (la, lb) = (logical(ra, da), logical(rb, db));
            let answer = if da == db {
                "unmeasured(same_dpi)".to_owned()
            } else {
                verdict(same_scale(la, lb)).to_owned()
            };
            format!(
                "P6 primary_dpi={da} other_dpi={db} primary_logical={la:?} other_logical={lb:?} \
                 other_shot={shot:?} blur=visual answer={answer}"
            )
        }
        _ => "P6 answer=unmeasured(closed_before_input)".into(),
    };
    rec.add(line);
}

#[path = "probe_heading.rs"]
mod heading;

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
