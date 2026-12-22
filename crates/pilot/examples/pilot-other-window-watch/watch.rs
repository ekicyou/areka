//! 窓の知らせの登録と、届いた時の事実の控え。

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::bindings::*;
use super::win::{State, Win, last_error};

/// 届いた知らせ 1 件と、届いた時に読めた事実。
#[derive(Debug, Clone)]
pub struct Notice {
    pub at: Instant,
    /// 知らせの関数が事実を読み終えた時刻。
    pub done: Instant,
    pub kind: &'static str,
    pub thread_scope: bool,
    pub win: Win,
    pub object: i32,
    pub state: State,
    /// `win`（重なりの変化では前面の窓）の手前に在る、最前面でない見える窓の数。
    pub above: usize,
}

thread_local! {
    static NOTICES: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    static WATCHED: RefCell<Vec<Win>> = const { RefCell::new(Vec::new()) };
}

pub fn millis(at: Instant) -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    at.saturating_duration_since(*START.get_or_init(Instant::now))
        .as_secs_f64()
        * 1000.0
}

/// 登録する知らせの範囲。前面・題名・重なりは、いつも全体で登録する。
const GLOBAL_ONLY: [(i32, i32); 3] = [
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
    (EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER),
];
const BOTH: [(i32, i32); 4] = [
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

fn kind_name(event: i32) -> &'static str {
    match event {
        EVENT_SYSTEM_FOREGROUND => "FOREGROUND",
        EVENT_SYSTEM_MINIMIZESTART => "MINIMIZESTART",
        EVENT_SYSTEM_MINIMIZEEND => "MINIMIZEEND",
        EVENT_OBJECT_DESTROY => "DESTROY",
        EVENT_OBJECT_SHOW => "SHOW",
        EVENT_OBJECT_HIDE => "HIDE",
        EVENT_OBJECT_REORDER => "REORDER",
        EVENT_OBJECT_LOCATIONCHANGE => "LOCATIONCHANGE",
        EVENT_OBJECT_NAMECHANGE => "NAMECHANGE",
        EVENT_OBJECT_CLOAKED => "CLOAKED",
        EVENT_OBJECT_UNCLOAKED => "UNCLOAKED",
        _ => "OTHER",
    }
}

unsafe extern "system" fn on_event<const THREAD: bool>(
    _hook: HWINEVENTHOOK,
    event: DWORD,
    hwnd: HWND,
    object: LONG,
    child: LONG,
    _thread: DWORD,
    _time: DWORD,
) {
    let at = Instant::now();
    let Some(win) = Win::from_raw(hwnd) else {
        return;
    };
    let kind = kind_name(event as i32);
    let watched = WATCHED.with(|w| w.try_borrow().is_ok_and(|w| w.contains(&win)));
    let wanted = match kind {
        "FOREGROUND" => true,
        // トップレベルの重なりの変化は、デスクトップの窓の知らせとして届く見込み。
        "REORDER" => watched || win.class() == "#32769",
        _ => watched && object == OBJID_WINDOW && child == CHILDID_SELF,
    };
    if !wanted {
        return;
    }
    let ordered = if kind == "REORDER" {
        super::win::foreground().unwrap_or(win)
    } else {
        win
    };
    // 重なりは移り変わる途中なので、ほかの読みより先に測る。
    let above = ordered.above();
    let state = win.state();
    let notice = Notice {
        at,
        done: Instant::now(),
        kind,
        thread_scope: THREAD,
        win,
        object,
        state,
        above,
    };
    NOTICES.with(|n| {
        if let Ok(mut n) = n.try_borrow_mut() {
            n.push(notice);
        }
    });
}

/// 知らせの登録の一式。落とすと解く。
pub struct Hooks(Vec<HWINEVENTHOOK>);

impl Hooks {
    /// 全体の登録と、`targets` のスレッドに絞った登録を並べて行う。
    pub fn install(targets: &[Win]) -> Result<Self, String> {
        let (hooks, refused) = Self::install_allowing_refusal(targets)?;
        match refused.into_iter().next() {
            Some(e) => Err(e),
            None => Ok(hooks),
        }
    }

    /// `install` と同じ。絞った登録が断られても残りを続け、断られた訳を返す。
    pub fn install_allowing_refusal(targets: &[Win]) -> Result<(Self, Vec<String>), String> {
        WATCHED.with(|w| *w.borrow_mut() = targets.to_vec());
        take();
        let mut hooks = Self(Vec::new());
        for range in GLOBAL_ONLY.into_iter().chain(BOTH) {
            hooks.add(range, 0, Some(on_event::<false>))?;
        }
        let mut refused = Vec::new();
        for target in targets {
            let (thread, _) = target.thread_process();
            if thread == 0 {
                return Err("target window is gone".to_string());
            }
            for range in BOTH {
                refused.extend(hooks.add(range, thread, Some(on_event::<true>)).err());
            }
        }
        Ok((hooks, refused))
    }

    fn add(&mut self, (min, max): (i32, i32), thread: u32, f: WINEVENTPROC) -> Result<(), String> {
        // SAFETY: 知らせの関数は `'static`。このスレッドが `pump` でメッセージを回す。
        let hook = unsafe {
            SetWinEventHook(
                min as u32,
                max as u32,
                std::ptr::null_mut(),
                f,
                0,
                thread,
                WINEVENT_OUTOFCONTEXT as u32,
            )
        };
        if hook.is_null() {
            return Err(format!(
                "SetWinEventHook {} failed: {}",
                kind_name(min),
                last_error()
            ));
        }
        self.0.push(hook);
        Ok(())
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in &self.0 {
            // SAFETY: 登録したスレッドで 1 回だけ解く（生のポインタを持つので別のスレッドへ移らない）。
            if !unsafe { UnhookWinEvent(*hook) }.as_bool() {
                println!("warn unhook error={}", last_error());
            }
        }
    }
}

/// 溜まったメッセージを配る。知らせの関数はこの中で呼ばれる。
pub fn pump_once() {
    let mut msg = MSG::default();
    // SAFETY: 入れ物はループの間生きる。空の窓は「このスレッドの全部」。
    unsafe {
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE as u32).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

pub fn pump(length: Duration) {
    pump_until(length, || false);
}

/// `done` が真になるか `limit` が過ぎるまでメッセージを配る。真になったかを返す。
pub fn pump_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        pump_once();
        if done() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 控えた知らせを取り出す。
pub fn take() -> Vec<Notice> {
    NOTICES.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// 控えた知らせを取り出して 1 行ずつ出す。
pub fn take_and_print(item: u8, step: &str) -> Vec<Notice> {
    let notices = take();
    print(item, step, &notices);
    notices
}

pub fn print(item: u8, step: &str, notices: &[Notice]) {
    for n in notices {
        let scope = if n.thread_scope { "thread" } else { "global" };
        let class = if n.win.is_ours() {
            String::new()
        } else {
            format!(" class={}", n.win.class())
        };
        println!(
            "notice item={item} step={step} t={:.1} event={} scope={scope} hwnd={:#x} obj={} {} above={}{class}",
            millis(n.at),
            n.kind,
            n.win.0,
            n.object,
            n.state,
            n.above,
        );
    }
}
