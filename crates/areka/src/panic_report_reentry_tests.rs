//! 記録の層の中の panic で受け手が固まらず前の受け手まで進むことを、子のプロセスで確かめる試験。

use super::*;
use areka_session::log_history::{self, Kind};
use std::cell::Cell;
use std::fs::File;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use temp_path_kit::TempPath;
use tracing::Event;
use tracing_subscriber::Registry;
use tracing_subscriber::layer::{Context, Layer};

const MODE_ENV: &str = "AREKA_PANIC_REENTRY_CHILD";
const MODE_LOCK_HELD: &str = "lock-held";
const MODE_OUTSIDE_LOCK: &str = "outside-lock";
const MODE_ORDINARY: &str = "ordinary";

// error の水準なら全部の層のフィルタが通すので、巻き戻しの後に層ごとのフィルタの断った印が残らない。
const TRIGGER_TARGET: &str = "areka::panic_report::reentry_trigger";
const TRIGGER_PANIC: &str = "試験の層が引き金の出来事で panic した";
const ORDINARY_PANIC: &str = "層の外のふつうの panic";
const AFTER_UNWIND: &str = "巻き戻しの後の出来事";
const MARKER: &str = "panic-reentry-child-finished";
const RECORD_LINE: &str = "panic を知らせのファイルへ書いた";
const CHILD_TIMEOUT: Duration = Duration::from_secs(120);

static HELD: Mutex<()> = Mutex::new(());

thread_local! {
    static BROKEN: Cell<bool> = const { Cell::new(false) };
}

/// 試験だけの panic する層。
enum BrokenLayer {
    /// 出来事ごとに静的な錠を取り、引き金ならそれを持ったまま panic する。
    LockHeld,
    /// 引き金で壊れた印を立て、印が立っている間は全部の出来事で panic する。
    OutsideLock,
}

impl Layer<Registry> for BrokenLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, Registry>) {
        let trigger = event.metadata().target() == TRIGGER_TARGET;
        match self {
            BrokenLayer::LockHeld => {
                // 引き金の panic で毒になった後の出来事では panic させない。
                let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
                if trigger {
                    panic!("{TRIGGER_PANIC}");
                }
            }
            BrokenLayer::OutsideLock => {
                if trigger {
                    BROKEN.with(|b| b.set(true));
                }
                if BROKEN.with(Cell::get) {
                    panic!("{TRIGGER_PANIC}");
                }
            }
        }
    }
}

fn panic_records() -> Vec<log_history::Record> {
    log_history::snapshot(Kind::Error)
        .into_iter()
        .filter(|r| r.body.contains("event=\"panic\""))
        .collect()
}

#[test]
#[ignore = "親の試験が子のプロセスとして起こす"]
fn child_scene() {
    let Ok(mode) = std::env::var(MODE_ENV) else {
        return;
    };
    let layer = if mode == MODE_LOCK_HELD {
        BrokenLayer::LockHeld
    } else {
        BrokenLayer::OutsideLock
    };
    install();
    log_history::init_with_layer(layer);
    match mode.as_str() {
        MODE_LOCK_HELD | MODE_OUTSIDE_LOCK => {
            let caught = std::panic::catch_unwind(|| {
                tracing::error!(target: TRIGGER_TARGET, "引き金");
            });
            BROKEN.with(|b| b.set(false));
            assert!(caught.is_err(), "引き金の出来事で層が panic していない");
            assert!(
                !log_history::inside_layers(),
                "巻き戻しの後も印が立っている"
            );
            let records = panic_records();
            assert!(records.is_empty(), "受け手の記録が層へ入った: {records:?}");
            tracing::error!("{AFTER_UNWIND}");
            assert!(
                log_history::snapshot(Kind::Error)
                    .iter()
                    .any(|r| r.body.contains(AFTER_UNWIND)),
                "巻き戻しの後の出来事が履歴に届かない"
            );
        }
        MODE_ORDINARY => {
            let caught = std::panic::catch_unwind(|| panic!("{ORDINARY_PANIC}"));
            assert!(caught.is_err());
            let records = panic_records();
            assert_eq!(records.len(), 1, "{records:?}");
            assert!(records[0].body.contains(ORDINARY_PANIC), "{records:?}");
        }
        other => panic!("{MODE_ENV} の値が知らないモード: {other}"),
    }
    println!("{MARKER}");
}

struct ChildRun {
    stdout: String,
    stderr: String,
    /// 一時フォルダの `areka-panic-*.txt` の中身（無いフォルダなら空）。
    reports: Vec<String>,
}

fn run_child(mode: &str, temp_exists: bool) -> ChildRun {
    let root = TempPath::under_target("panic-reentry");
    let temp = root.child("temp");
    if temp_exists {
        std::fs::create_dir(&temp).expect("一時フォルダを作れる");
    }
    let stdout_path = root.child("stdout.txt");
    let stderr_path = root.child("stderr.txt");
    let child_name = format!(
        "{}::child_scene",
        module_path!()
            .split_once("::")
            .expect("クレート名の後に道がある")
            .1
    );
    let mut child = Command::new(std::env::current_exe().expect("試験の実行ファイルの道"))
        // --nocapture でないと libtest が前の受け手の文を写しに吸い、標準エラーに出ない。
        .args([child_name.as_str(), "--exact", "--ignored", "--nocapture"])
        .env(MODE_ENV, mode)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .env_remove("RUST_LOG")
        .env("RUST_BACKTRACE", "0")
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path).expect("標準出力のファイル"))
        .stderr(File::create(&stderr_path).expect("標準エラーのファイル"))
        .spawn()
        .expect("子を起こせる");
    let deadline = Instant::now() + CHILD_TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().expect("子の終わりを問える") {
            break Some(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let read = |p: &std::path::Path| {
        String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned()
    };
    let stdout = read(&stdout_path);
    let stderr = read(&stderr_path);
    let outputs = format!("--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}");
    let status = status.unwrap_or_else(|| {
        panic!(
            "子（{mode}）が {} 秒で終わらず止めた（受け手が固まった）\n{outputs}",
            CHILD_TIMEOUT.as_secs()
        )
    });
    assert!(
        status.success(),
        "子（{mode}）が成功で終わらなかった: {status}\n{outputs}"
    );
    assert!(
        stdout.contains("test result: ok. 1 passed"),
        "子（{mode}）が 1 件だけ通っていない\n{outputs}"
    );
    assert!(
        stdout.contains(MARKER),
        "子（{mode}）が目印の行を出していない\n{outputs}"
    );
    let reports = match std::fs::read_dir(&temp) {
        Ok(entries) => entries
            .map(|e| e.expect("項目").path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("areka-panic-") && n.ends_with(".txt"))
            })
            .map(|p| read(&p))
            .collect(),
        Err(_) => Vec::new(),
    };
    ChildRun {
        stdout,
        stderr,
        reports,
    }
}

fn assert_reached_previous_hook(run: &ChildRun, message: &str) {
    assert!(
        run.stderr.contains("panicked at") && run.stderr.contains(message),
        "前の受け手の標準の panic の文が無い\n--- stderr ---\n{}",
        run.stderr
    );
}

fn assert_one_report(run: &ChildRun, message: &str) {
    assert_eq!(run.reports.len(), 1, "{:?}", run.reports);
    let report = &run.reports[0];
    assert!(report.starts_with("areka panic report\n"), "{report}");
    assert!(
        report.contains(&format!("\nmessage: {message}\n")),
        "{report}"
    );
}

#[test]
fn panic_holding_layer_lock_still_reaches_previous_hook() {
    let run = run_child(MODE_LOCK_HELD, true);
    assert_reached_previous_hook(&run, TRIGGER_PANIC);
    assert_one_report(&run, TRIGGER_PANIC);
}

#[test]
fn panic_outside_layer_lock_does_not_panic_twice() {
    let run = run_child(MODE_OUTSIDE_LOCK, true);
    assert_reached_previous_hook(&run, TRIGGER_PANIC);
    assert_one_report(&run, TRIGGER_PANIC);
}

#[test]
fn panic_in_layer_reaches_previous_hook_without_temp_dir() {
    let run = run_child(MODE_OUTSIDE_LOCK, false);
    assert_reached_previous_hook(&run, TRIGGER_PANIC);
    assert!(run.reports.is_empty(), "{:?}", run.reports);
}

#[test]
fn ordinary_panic_is_kept_in_history_and_stdout() {
    let run = run_child(MODE_ORDINARY, true);
    assert_reached_previous_hook(&run, ORDINARY_PANIC);
    assert_one_report(&run, ORDINARY_PANIC);
    assert!(
        run.stdout.contains(RECORD_LINE),
        "標準出力に panic の記録が無い\n{}",
        run.stdout
    );
}
