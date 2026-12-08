//! SHIORI DLL を別プロセスで抱える helper の本体（窓・SHIORI DLL の中継。x86・x64・arm64 で建つ）。試験のプロセスからも `run` で回せる。
//!
//! 起動時に親へ HELLO を送り、LOAD・REQUEST・UNLOAD を message-only 窓で受けて UNLOAD まで輪を回す。
//! 親とは WM_COPYDATA だけでつながり、`areka-shiori-client` へは依存しない。

// unsafe な FFI は `shiori_proxy` と各モジュールの境界に集約する。
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
mod discover;
mod engine;
mod log;
mod relay_host;
mod shiori_proxy;
mod uplink;
mod window;

#[cfg(test)]
mod proxy_test_support;

use log::helper_log;
#[cfg(all(test, target_arch = "x86"))]
use log::take_helper_log;
use window::HelperMessageWindow;

use std::path::PathBuf;
use std::time::Duration;

use areka_shiori_host_ipc::frames::QUERY_TIMEOUT;
use wintf_winmsg_executor::{FilterResult, MessageLoop};

/// helper の起動引数。
pub struct HelperParams {
    pub parent_hwnd: u32,
    pub load_dir: PathBuf,
    pub shiori_name: String,
    /// 同期の問い合わせ 1 つの上限。製品は `frames::QUERY_TIMEOUT`、試験は短い値を渡せる。
    pub query_timeout: Duration,
}

/// 窓を作り HELLO を送り、UNLOAD まで輪を回す。戻りはプロセスの終了コード。
pub fn run(params: HelperParams) -> i32 {
    let win = match HelperMessageWindow::create(
        params.parent_hwnd,
        params.load_dir,
        params.shiori_name,
        params.query_timeout,
    ) {
        Ok(w) => w,
        Err(e) => {
            helper_log(&format!("[helper] 窓生成/HELLO 失敗: {e}"));
            return 2;
        }
    };

    // 終了は UNLOAD の腕（またはパニックの後の REQUEST の腕）が quit_requested を立てて自窓を起こし、
    // このフィルタが `msg_loop.quit()` する道で行う。SHIORI と送りの列はその腕で外し済みで、`win` の Drop が
    // 後始末するのはそれを経ない道だけ。
    MessageLoop::run(|msg_loop, _msg| {
        if win.quit_requested() {
            msg_loop.quit();
        }
        FilterResult::Forward
    });
    win.exit_code()
}

/// 引数と環境から `HelperParams` を作る。欠落は `[helper]` の行で書いて `None`（呼び手が exit(2)）。
pub fn params_from_args_env() -> Option<HelperParams> {
    let Some(parent_hwnd) = parent_hwnd_arg_env() else {
        helper_log(
            "[helper] 親 HWND（u32 ワイヤ値）が未指定です。arg1 または env AREKA_SHIORI_PARENT_HWND で渡してください。",
        );
        return None;
    };
    let Some(load_dir) = load_dir_arg_env() else {
        helper_log(
            "[helper] load_dir が未指定です。arg2 または env AREKA_SHIORI_LOAD_DIR で渡してください。",
        );
        return None;
    };
    let Some(shiori_name) = shiori_name_arg_env() else {
        helper_log(
            "[helper] SHIORI 名が未指定です。arg3 または env AREKA_SHIORI_NAME で渡してください。",
        );
        return None;
    };
    Some(HelperParams {
        parent_hwnd,
        load_dir: PathBuf::from(load_dir),
        shiori_name,
        query_timeout: QUERY_TIMEOUT,
    })
}

/// arg 優先・env fallback の純関数（`std::env` を直接読まないので単体テストできる）。
///
/// それぞれ `trim` して空でない最初の値を採り、両方空／不在なら `None`（呼び手が `exit(2)` にする）。
/// 値は arg/env からだけ取り、cwd からは推測しない。
fn resolve_param(arg: Option<String>, env: Option<String>) -> Option<String> {
    let pick = |v: Option<String>| -> Option<String> {
        v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    pick(arg).or_else(|| pick(env))
}

/// 親 HWND の u32 ワイヤ値を arg1 優先・env `AREKA_SHIORI_PARENT_HWND` fallback で取り、10 進で parse する
/// （parse 不能は `None`）。
fn parent_hwnd_arg_env() -> Option<u32> {
    resolve_param(
        std::env::args().nth(1),
        std::env::var("AREKA_SHIORI_PARENT_HWND").ok(),
    )
    .and_then(|s| s.parse::<u32>().ok())
}

/// `load_dir` を arg2 優先・env `AREKA_SHIORI_LOAD_DIR` fallback で取る。env キー名は host 側と厳密に一致させる。
fn load_dir_arg_env() -> Option<String> {
    resolve_param(
        std::env::args().nth(2),
        std::env::var("AREKA_SHIORI_LOAD_DIR").ok(),
    )
}

/// SHIORI 名を arg3 優先・env `AREKA_SHIORI_NAME` fallback で取る。env キー名は host 側と厳密に一致させる。
fn shiori_name_arg_env() -> Option<String> {
    resolve_param(
        std::env::args().nth(3),
        std::env::var("AREKA_SHIORI_NAME").ok(),
    )
}

/// 生の値から Win32 の取っ手を組む（この crate で取っ手を組み直すのはここだけ）。
fn handle_from_raw<T>(raw: *mut std::ffi::c_void) -> *mut T {
    raw as *mut T
}

/// 自分の標準入力・標準出力・標準エラーの取っ手から受け継ぎの印を落とす。
///
/// 親は helper の標準エラーを管にして読み手のスレッドで記録へ回す。SHIORI が取っ手を受け継ぐ形で
/// 起こしたプロセスが管の書き口を持ったまま残ると、ゴーストを閉じるたびに親の Drop が読み手を待って
/// 止まるため、その道をここで断つ。取っ手が無い・失敗は `[helper]` の行で書いて続ける。
pub fn disinherit_std_handles() {
    use crate::bindings::{
        GetStdHandle, HANDLE_FLAG_INHERIT, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        SetHandleInformation,
    };
    for (name, which) in [
        ("標準入力", STD_INPUT_HANDLE),
        ("標準出力", STD_OUTPUT_HANDLE),
        ("標準エラー", STD_ERROR_HANDLE),
    ] {
        // SAFETY: Win32 境界。自分の標準の取っ手を取るだけ。
        let h = unsafe { GetStdHandle(which) };
        if h as isize == -1 {
            let e = windows_core::Error::from_thread();
            helper_log(&format!("[helper] {name}の取っ手を取れない: {e}"));
        } else if h.is_null() {
            helper_log(&format!(
                "[helper] {name}の取っ手が無い（受け継ぎの印は落とさない）"
            ));
        } else if let Err(e) =
            // SAFETY: Win32 境界。自分の取っ手の受け継ぎの印を落とすだけ。
            unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT as u32, 0) }.ok()
        {
            helper_log(&format!(
                "[helper] {name}の取っ手の受け継ぎの印を落とせない: {e}"
            ));
        }
    }
}

#[cfg(test)]
#[path = "lib_resolve_param_tests.rs"]
mod resolve_param_tests;
