//! 相手の窓になる 2 つ目のプロセスと、それを起こして操作を頼む側。

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::bindings::*;
use super::win::{self, CLASS_ELEVATED, CLASS_TARGET, Win};

/// 操作の頼み。`wparam` が操作、`lparam` が操作する窓（0 なら自分）。
const MSG_COMMAND: u32 = WM_APP as u32 + 1;
/// `WM_ACTIVATE` で眠る長さ。
const SLOW: Duration = Duration::from_millis(200);
/// 管理者の相手が、頼みが来なくても自分で終わるまでの長さ。
const ELEVATED_LIFE_MS: u32 = 120_000;
const ELEVATED_HARD_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);
const LIFE_TIMER: usize = 1;

const ANSWER_DONE: usize = 1;
const ANSWER_ELEVATED: usize = 2;

static IS_SLOW: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Query,
    Move,
    Size,
    Maximize,
    Minimize,
    Restore,
    Hide,
    Show,
    Foreground,
    Close,
}

impl Cmd {
    const ALL: [Self; 10] = [
        Self::Query,
        Self::Move,
        Self::Size,
        Self::Maximize,
        Self::Minimize,
        Self::Restore,
        Self::Hide,
        Self::Show,
        Self::Foreground,
        Self::Close,
    ];

    /// `to` のプロセスに、`on` の窓の操作を頼む。
    pub fn post(self, to: Win, on: Win) {
        // SAFETY: 値だけを積む。消えた番号と権限の不足は失敗で返る。
        let ok = unsafe { PostMessageW(to.raw(), MSG_COMMAND, self as usize, on.0) };
        if !ok.as_bool() {
            println!("warn post cmd={self:?} error={}", win::last_error());
        }
    }
}

/// 相手のプロセスが管理者として動いているか。答えが無ければ `None`。
pub fn query_elevated(to: Win) -> Option<bool> {
    let mut answer = 0;
    // SAFETY: 入れ物は呼び出しの間だけ生きる。待ちには上限がある。
    let ok = unsafe {
        SendMessageTimeoutW(
            to.raw(),
            MSG_COMMAND,
            Cmd::Query as usize,
            0,
            SMTO_ABORTIFHUNG as u32,
            2_000,
            &mut answer,
        )
    };
    (ok != 0 && answer != 0).then_some(answer == ANSWER_ELEVATED)
}

/// 自分が起こした相手のプロセス。落とすと終わる。
pub struct Target {
    child: std::process::Child,
    pub win: Win,
}

impl Target {
    pub fn spawn(args: &[&str]) -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new(exe)
            .arg("target")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn target: {e}"))?;
        let mut line = String::new();
        let stdout = child.stdout.take().expect("stdout is piped");
        let read = BufReader::new(stdout).read_line(&mut line);
        match line.trim().parse::<isize>() {
            Ok(raw) => Ok(Self {
                child,
                win: Win(raw),
            }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(format!("target did not report its window: {e} {read:?}"))
            }
        }
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        self.kill();
    }
}

/// 自分で終わるまでの時間を、今から数え直す。
fn restart_life(own: Win) {
    // SAFETY: このスレッドが作った自分の窓。知らせの関数は渡さない。
    let timer = unsafe { SetTimer(own.raw(), LIFE_TIMER, ELEVATED_LIFE_MS, None) };
    assert!(timer != 0, "timer error={}", win::last_error());
}

fn run(cmd: Cmd, own: Win, on: Win) -> usize {
    match cmd {
        Cmd::Query if win::is_admin() => {
            restart_life(own);
            return ANSWER_ELEVATED;
        }
        Cmd::Query => {}
        Cmd::Move => on.shift(40, 30, 0, 0),
        Cmd::Size => on.shift(0, 0, 60, 40),
        Cmd::Maximize => on.show(SW_MAXIMIZE),
        Cmd::Minimize => on.show(SW_MINIMIZE),
        Cmd::Restore => on.show(SW_RESTORE),
        Cmd::Hide => on.show(SW_HIDE),
        Cmd::Show => on.show(SW_SHOWNOACTIVATE),
        Cmd::Foreground => on.take_foreground(),
        Cmd::Close => {
            if on == own {
                // SAFETY: 自分のスレッドが作った自分の窓。
                let _ = unsafe { DestroyWindow(own.raw()) };
            }
        }
    }
    ANSWER_DONE
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let own = Win(hwnd as isize);
    if msg == MSG_COMMAND {
        let on = if lparam == 0 { own } else { Win(lparam) };
        // 管理者として動く時も、頼みで動かせるのはこの道具の窓だけにする。
        return match Cmd::ALL.get(wparam) {
            Some(cmd) if on.is_ours() => run(*cmd, own, on) as LRESULT,
            _ => 0,
        };
    }
    if msg == WM_ACTIVATE as u32 && IS_SLOW.load(Ordering::Relaxed) {
        std::thread::sleep(SLOW);
    }
    if msg == WM_DESTROY as u32 || (msg == WM_TIMER as u32 && wparam == LIFE_TIMER) {
        // SAFETY: 値を渡すだけ。
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    // SAFETY: OS から受けた引数をそのまま渡す。
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 相手のプロセスの本体。
pub fn main(args: &[String]) {
    let has = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, default: i32| {
        args.iter()
            .find_map(|a| a.strip_prefix(name))
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let elevated = has("--elevated");
    IS_SLOW.store(has("--slow"), Ordering::Relaxed);
    let class = if elevated {
        CLASS_ELEVATED
    } else {
        CLASS_TARGET
    };
    let rect = [number("--x=", 200), number("--y=", 200), 500, 400];
    let own = win::create(class, Some(wndproc), WS_OVERLAPPEDWINDOW as u32, 0, rect);
    if elevated {
        // SAFETY: 自分の窓。通すのは操作の頼み 1 つだけで、動かせるのはこの道具の窓だけ。
        unsafe {
            let ok = ChangeWindowMessageFilterEx(
                own.raw(),
                MSG_COMMAND,
                MSGFLT_ALLOW as u32,
                std::ptr::null_mut(),
            );
            assert!(ok.as_bool(), "filter error={}", win::last_error());
        }
        restart_life(own);
        // 問い合わせのたびに延びる上のタイマーとは別の、延びない上限。
        std::thread::spawn(|| {
            std::thread::sleep(ELEVATED_HARD_LIMIT);
            std::process::exit(0);
        });
    }
    if !has("--hidden") {
        // 隠して起こされたプロセスでは最初の 1 回が起動の指定に置き換わるので、2 回呼ぶ。
        own.show(SW_SHOWNOACTIVATE);
        own.show(SW_SHOWNOACTIVATE);
    }
    if !elevated {
        println!("{}", own.0);
        // 起こした側が終わると標準入力が閉じる。窓を残さずに終わる。
        std::thread::spawn(|| {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            std::process::exit(0);
        });
    }
    let mut msg = MSG::default();
    // SAFETY: 入れ物はループの間生きる。空の窓は「このスレッドの全部」。終わりと失敗は 0 以下で抜ける。
    unsafe {
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    }
}
