//! 起こす手順が呼び手に手を挟ませる時点のテスト。
//!
//! 窓は message-only だけ。HELLO を送らずに終わる OS の実行ファイル（`whoami.exe`）で、握手の 5 秒を 1 回待つ。

use std::cell::Cell;
use std::path::PathBuf;

use areka_shiori_client::{ExitKind, ParentMessageWindow};

use super::{HelperLaunch, LaunchError, launch_helper};

fn launch(exe: &str) -> (LaunchError, Option<u32>, bool) {
    let system32 =
        PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot が在る")).join("System32");
    let window = ParentMessageWindow::create().expect("親の窓を作れる");
    let spawned = Cell::new(None);
    let hello = Cell::new(false);
    let error = launch_helper(
        &window,
        HelperLaunch {
            helper_exe: &system32.join(exe),
            load_dir: &system32,
            dll_name: "whatever.dll",
            load_params: &[],
        },
        |helper| spawned.set(Some(helper.pid())),
        |_| hello.set(true),
    )
    .err()
    .expect("HELLO が来ないので失敗するはず");
    (error, spawned.get(), hello.get())
}

#[test]
fn failed_spawn_calls_neither_hook() {
    let (error, spawned, hello) = launch("areka-no-such-helper.exe");
    assert!(matches!(error, LaunchError::Spawn(_)));
    assert_eq!(spawned, None);
    assert!(!hello);
}

#[test]
fn handshake_timeout_reports_the_exit_after_the_spawned_hook() {
    let (error, spawned, hello) = launch("whoami.exe");
    assert!(matches!(
        error,
        LaunchError::Handshake {
            exit: Some(ExitKind::Abnormal(_))
        }
    ));
    assert!(spawned.is_some_and(|pid| pid != 0));
    assert!(!hello, "HELLO が来なければ呼ばない");
}
