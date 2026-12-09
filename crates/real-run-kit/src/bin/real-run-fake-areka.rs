//! 窓口自身の試験が使う偽の子。
//!
//! 振る舞いは環境変数 `REAL_RUN_FAKE_STEPS` の手順（`;` 区切り・左から順）で選ぶ。
//! 手順が尽きたら終了コード 0 で終わる。知らない手順は標準エラーに書いて終了コード 64。
//!
//! - `out:<文>`: 標準出力へ 1 行。
//! - `flood:<KiB>`: 標準出力へその量（64 バイトの行の並び）を書く。
//! - `env`: 受け取った環境変数（[`ENV_NAMES`]）と位置の引数を 1 行ずつ出す
//!   （`env <名>=<値>`・無ければ `env <名> 無い`・引数は `arg <番号>=<値>`）。
//! - `listen`: `AREKA_MCP_PORT` の値で本物の `areka_mcp::start` を呼び、ツール `echo` を載せて立てたまま次へ。
//! - `listen-taken`: `AREKA_MCP_PORT` の番号（無ければ空き番号）を先に自分で束ねてから `start`
//!   （本物の「束ねられなかった」の行）。束ねた口と取っ手は立てたまま次へ。
//! - `listen-off`: `start(&[])`（本物の「待ち受けない」の行）。
//! - `listen-drop`: `start` の直後に取っ手を捨てて受け口を閉じ、次へ。
//! - `window`: 表示しない最上位の窓を 1 枚作って知らせを待つ。閉じる知らせで、本物の areka と同じ形の
//!   受け取りの行（`event="os_close_request"`）と終わり方の行（`event="app_exit" origin=KanadeStopped(Quit)`）を
//!   出所 `areka_session::app_exit` で出し、`REAL_RUN_FAKE_MARK` があればそのパスへ `closed` を書いて 0 で終わる。
//! - `window-deaf`: 同じ窓を作るが、閉じる知らせを無視する。
//! - `window-linger:<ms>`: 同じ窓を作り、閉じる知らせで受け取りの行だけを出し、最初の知らせから `<ms>` 後に
//!   終わり方の行を出して 0 で終わる（その間の閉じる知らせにも受け取りの行を出す＝送り直しを数えられる）。
//! - `sleep:<ms>`: その時間だけ待ってから次へ（窓ができる前に届く閉じる知らせを作る）。
//! - `smoke`: `AREKA_APP_SMOKE_EXIT_MS` の時間の後に `event="app_exit" origin=Smoke` の行を出して 0 で終わる。
//! - `exit:<N>`: 終了コード N で終わる。`hang`: 何もせず生き続ける。
//!
//! 記録は areka と同じ `tracing-subscriber` の `fmt`（標準出力・着色なし・`RUST_LOG` で絞れる・既定 info）。
//! 窓口のライブラリは使わない（本物の受け口・窓の API・記録の部品だけ）。

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use areka_mcp::{McpServer, ToolContent, ToolOutcome, ToolRegistry, ToolSpec};
use tracing_subscriber::EnvFilter;
use windows_core::w;

#[path = "../bindings.rs"]
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
use bindings::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetModuleHandleW, HWND,
    KillTimer, LPARAM, LRESULT, MSG, PostQuitMessage, RegisterClassW, SetTimer, WM_CLOSE, WM_TIMER,
    WNDCLASSW, WPARAM, WS_OVERLAPPEDWINDOW,
};

/// `env` の手順で書き出す環境変数（窓口が子へ渡す名前）。
const ENV_NAMES: [&str; 9] = [
    "AREKA_ROOT",
    "AREKA_USER_ROOT",
    "AREKA_PROFILE_DIR",
    "AREKA_MCP_PORT",
    "AREKA_NO_ALERT",
    "NO_COLOR",
    "AREKA_APP_SMOKE_EXIT_MS",
    "RUST_LOG",
    "PASTA_DEBUG",
];

/// 終わり方の行の出所（本物の `quit_app`・`on_ghost_os_close` と同じ）。
const EXIT_TARGET: &str = "areka_session::app_exit";

/// `window-deaf` のとき真（窓の手続きが閉じる知らせを無視する）。
static DEAF: AtomicBool = AtomicBool::new(false);

/// `window-linger` の残る時間（ミリ秒・0 なら残らない）。
static LINGER_MS: AtomicU64 = AtomicU64::new(0);

/// `window-linger` の終わりのタイマーを掛けたら真。
static LINGER_ARMED: AtomicBool = AtomicBool::new(false);

/// `window-linger` の終わりのタイマーの番号。
const LINGER_TIMER: usize = 1;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_ansi(false)
        .with_writer(std::io::stdout)
        .init();

    let steps = std::env::var("REAL_RUN_FAKE_STEPS").unwrap_or_default();
    // 立てた受け口（と先に束ねた口）は終わるまで持つ。
    let mut _alive: Vec<McpServer> = Vec::new();
    let mut _taken: Vec<std::net::TcpListener> = Vec::new();
    for step in steps.split(';').filter(|s| !s.is_empty()) {
        let (name, arg) = step.split_once(':').unwrap_or((step, ""));
        match name {
            "out" => println!("{arg}"),
            "flood" => flood(arg.parse().unwrap_or_else(|_| bad(step))),
            "env" => print_env(),
            "listen" => _alive.push(areka_mcp::start(
                &areka_mcp::read_port_candidates(),
                registry(),
                None,
            )),
            "listen-taken" => {
                let want = std::env::var(areka_mcp::PORT_ENV)
                    .ok()
                    .and_then(|v| v.trim().parse::<u16>().ok())
                    .unwrap_or(0);
                let taken = std::net::TcpListener::bind(("127.0.0.1", want))
                    .unwrap_or_else(|e| panic!("番号 {want} を先に束ねられなかった: {e}"));
                let port = taken.local_addr().expect("束ねた口の番地").port();
                _taken.push(taken);
                _alive.push(areka_mcp::start(&[port], registry(), None));
            }
            "listen-off" => _alive.push(areka_mcp::start(&[], registry(), None)),
            "listen-drop" => drop(areka_mcp::start(
                &areka_mcp::read_port_candidates(),
                registry(),
                None,
            )),
            "window" => window(false, 0),
            "window-deaf" => window(true, 0),
            "window-linger" => window(false, arg.parse().unwrap_or_else(|_| bad(step))),
            "sleep" => std::thread::sleep(Duration::from_millis(
                arg.parse().unwrap_or_else(|_| bad(step)),
            )),
            "smoke" => {
                let ms = std::env::var("AREKA_APP_SMOKE_EXIT_MS")
                    .ok()
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                std::thread::sleep(Duration::from_millis(ms));
                tracing::info!(
                    target: EXIT_TARGET,
                    event = "app_exit",
                    origin = %"Smoke",
                    closed = 0usize,
                    "[quit_app] 全窓を閉じ、終了を指示した"
                );
                quit(0);
            }
            "exit" => quit(arg.parse().unwrap_or_else(|_| bad(step))),
            "hang" => hang(),
            _ => bad(step),
        }
    }
    quit(0);
}

/// 知らない（読めない）手順: 標準エラーに ASCII の 1 行を書いて 64 で終わる。
fn bad(step: &str) -> ! {
    eprintln!(
        "real-run-fake-areka: unknown step {}",
        step.escape_default()
    );
    quit(64);
}

/// 出力を流してから終わる（`process::exit` は破棄を走らせない）。
fn quit(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code);
}

fn hang() -> ! {
    loop {
        std::thread::park();
    }
}

fn flood(kib: usize) {
    let line = [b'x'; 63];
    let mut out = std::io::stdout().lock();
    for _ in 0..kib * 16 {
        out.write_all(&line).expect("標準出力へ書けない");
        out.write_all(b"\n").expect("標準出力へ書けない");
    }
}

fn print_env() {
    for name in ENV_NAMES {
        match std::env::var_os(name) {
            Some(v) => println!("env {name}={}", v.to_string_lossy()),
            None => println!("env {name} 無い"),
        }
    }
    for (i, a) in std::env::args_os().enumerate().skip(1) {
        println!("arg {i}={}", a.to_string_lossy());
    }
}

/// ツール `echo`: `text` を返す・`error` が真なら失敗の印・`die` が真なら答える前に 9 で終わる・
/// `after` が N なら N 回目の呼び出しから `text` を返し、それまでは空の文を返す。
fn registry() -> ToolRegistry {
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "text": { "type": "string" },
            "error": { "type": "boolean" },
            "die": { "type": "boolean" },
            "after": { "type": "integer", "minimum": 1 }
        }
    });
    let spec = ToolSpec {
        name: "echo".to_owned(),
        title: Some("Echo".to_owned()),
        description: Some("returns text (fake areka for real-run-kit tests)".to_owned()),
        input_schema: schema.as_object().expect("object").clone(),
    };
    let calls = Arc::new(AtomicU64::new(0));
    let mut registry = ToolRegistry::default();
    registry.register(
        spec,
        Arc::new(move |args| {
            let n = calls.fetch_add(1, Ordering::SeqCst) + 1;
            Box::pin(async move {
                if args["die"].as_bool() == Some(true) {
                    quit(9);
                }
                let after = args["after"].as_u64().unwrap_or(1);
                let text = if n >= after {
                    args["text"].as_str().unwrap_or_default().to_owned()
                } else {
                    String::new()
                };
                ToolOutcome {
                    content: vec![ToolContent::Text(text)],
                    is_error: args["error"].as_bool() == Some(true),
                }
            })
        }),
    );
    registry
}

/// 表示しない最上位の窓を作り、知らせを回す。閉じる知らせを受けたら（`deaf` でなければ・`linger_ms` が
/// 0 でなければその後に）0 で終わる。
fn window(deaf: bool, linger_ms: u64) {
    DEAF.store(deaf, Ordering::SeqCst);
    LINGER_MS.store(linger_ms, Ordering::SeqCst);
    // SAFETY: この関数のスレッドだけが窓を作って回す。引数はすべてこの場で作った有効な値。
    unsafe {
        let instance = GetModuleHandleW(windows_core::PCWSTR::null());
        assert!(!instance.is_null(), "自分のモジュールの取っ手");
        let class = w!("RealRunFakeAreka");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            panic!("窓の種類を登録できなかった");
        }
        // ShowWindow を呼ばないので表示されない。
        let created = CreateWindowExW(
            0,
            class,
            w!("real-run-fake-areka"),
            WS_OVERLAPPEDWINDOW as u32,
            0,
            0,
            100,
            100,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            instance,
            core::ptr::null_mut(),
        );
        assert!(!created.is_null(), "窓を作れなかった");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, core::ptr::null_mut(), 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
    quit(0);
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_CLOSE as u32 {
        if DEAF.load(Ordering::SeqCst) {
            return 0;
        }
        tracing::info!(
            target: EXIT_TARGET,
            event = "os_close_request",
            scope = 0u32,
            kind = "ghost",
            "[os_close] OS の閉鎖要求をメニューの「終了」と同じ終了要求として kanade へ送る"
        );
        let linger = LINGER_MS.load(Ordering::SeqCst);
        if linger == 0 {
            exit_window();
        } else if !LINGER_ARMED.swap(true, Ordering::SeqCst) {
            // 最初の知らせでだけタイマーを掛ける（残る間の知らせは上の受け取りの行だけ）。
            let ms = u32::try_from(linger).unwrap_or(u32::MAX);
            // SAFETY: 窓を回しているスレッドの中から、その窓へ掛ける。
            unsafe { SetTimer(hwnd, LINGER_TIMER, ms, None) };
        }
        return 0;
    }
    if msg == WM_TIMER as u32 && wparam == LINGER_TIMER {
        // SAFETY: 窓を回しているスレッドの中から、掛けたタイマーを外す。
        let _ = unsafe { KillTimer(hwnd, LINGER_TIMER) };
        exit_window();
        return 0;
    }
    // SAFETY: 受けた引数をそのまま既定の手続きへ渡す。
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 終わり方の行を出し、目印を書き、知らせの輪を終える（`window`・`window-linger` の終わり）。
fn exit_window() {
    tracing::info!(
        target: EXIT_TARGET,
        event = "app_exit",
        origin = %"KanadeStopped(Quit)",
        closed = 1usize,
        "[quit_app] 全窓を閉じ、終了を指示した"
    );
    if let Some(mark) = std::env::var_os("REAL_RUN_FAKE_MARK") {
        std::fs::write(&mark, "closed").expect("目印のファイルを書けなかった");
    }
    // SAFETY: 窓を回しているスレッドの中から呼ぶ。
    unsafe { PostQuitMessage(0) };
}
