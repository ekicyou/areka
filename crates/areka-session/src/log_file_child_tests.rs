//! 本番の初期化から書き終わりまでを、子のプロセスで通して確かめる試験。

use std::process::{Command, ExitStatus, Stdio};

use areka_user_data::{PROFILE_DIR_ENV, USER_ROOT_ENV};
use temp_path_kit::TempPath;

use super::*;
use crate::boot_config::default_app_profile_dir;
use crate::log_history;

const MODE_ENV: &str = "AREKA_LOG_FILE_CHILD";
const MODE_START: &str = "start";
const MODE_ABORT: &str = "abort";
const MODE_READONLY: &str = "readonly";
const MODE_DISCARD: &str = "discard";
const MODE_PANIC_IN_START: &str = "panic-in-start";
const MODE_PANIC_IN_LAYER: &str = "panic-in-layer";

const TARGET: &str = module_path!();
const CHILD_TIMEOUT: Duration = Duration::from_secs(120);
/// ファイルへ書くところで panic させる記録の文。
const TRIGGER: &str = "引き金の記録";
const PANIC_WRITING: &str = "書いている最中の panic";
const PANIC_OUTSIDE: &str = "層の外の panic";
const HOOK_RECORD: &str = "受け手の記録";
const PANIC_REPORT: &str = "panic-report.txt";
const OLD_LOGS: [&str; 2] = ["areka-2000-01-01.log", "areka-2000-01-02.log"];

/// [`TRIGGER`] の記録なら、書く直前で panic する。
pub(super) fn panic_on_trigger(record: &[u8]) {
    if String::from_utf8_lossy(record).contains(TRIGGER) {
        panic!("{PANIC_WRITING}");
    }
}

/// `areka` の本物の受け手と同じ決まりの受け手を据える。知らせのファイルを書き、記録の層の中で
/// なければ error の記録も出す。
fn install_panic_hook() {
    let path = default_app_profile_dir().with_file_name(PANIC_REPORT);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info.payload().downcast_ref::<String>();
        // 受け手の中の panic は abort になるので、書けない失敗は親がファイルの中身で見つける。
        let _ = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .and_then(|mut file| writeln!(file, "{}", text.map_or("?", String::as_str)));
        if !log_history::inside_layers() {
            tracing::error!("{HOOK_RECORD}");
        }
        previous(info);
    }));
}

/// `write` が書いている最中に panic し、その後の別のスレッドの panic は受け手が記録できる。
fn survive_panic(write: fn()) {
    assert!(
        std::panic::catch_unwind(write).is_err(),
        "書いている最中に panic していない"
    );
    assert!(!log_history::inside_layers(), "層の中の印が残っている");
    let outside = std::thread::spawn(|| panic!("{PANIC_OUTSIDE}")).join();
    assert!(outside.is_err());
}

#[test]
#[ignore = "親の試験が子のプロセスとして起こす"]
fn child_scene() {
    let Ok(mode) = std::env::var(MODE_ENV) else {
        return;
    };
    // libtest が改行せずに出す「test … ... 」に、最初の記録をつなげない。
    println!();
    log_history::init();
    tracing::info!("始める前");
    {
        let _span = tracing::info_span!("boot", step = 7).entered();
        tracing::info!(count = 3, "区間の中");
    }
    match mode.as_str() {
        MODE_START | MODE_ABORT => start(),
        MODE_READONLY => start_on(&DEST, true, default_app_profile_dir, clock, upkeep),
        MODE_DISCARD => {
            discard();
            // 捨てた後なら書き始めない。捨て損ねていれば、溜めた記録がここで書かれる。
            start();
        }
        MODE_PANIC_IN_START => {
            install_panic_hook();
            tracing::error!("{TRIGGER}");
            survive_panic(start);
        }
        MODE_PANIC_IN_LAYER => {
            install_panic_hook();
            start();
            survive_panic(|| tracing::error!("{TRIGGER}"));
        }
        other => panic!("{MODE_ENV} の値が知らないモード: {other}"),
    }
    tracing::trace!("trace の記録");
    tracing::debug!("debug の記録");
    tracing::warn!("warn の記録");
    tracing::error!("最後の記録");
    if mode == MODE_ABORT {
        std::process::abort();
    }
}

struct ChildRun {
    pid: u32,
    status: ExitStatus,
    stdout: String,
    outputs: String,
}

/// 置き場を `root` の下の `profile` にして子を起こす。時間の上限を過ぎたら止めて落ちる。
fn run_child(root: &TempPath, mode: &str, rust_log: Option<&str>) -> ChildRun {
    let stdout_path = root.child("stdout.txt");
    let stderr_path = root.child("stderr.txt");
    let (_, module) = module_path!()
        .split_once("::")
        .expect("クレート名の後に道がある");
    let mut command = Command::new(std::env::current_exe().expect("試験の実行ファイルの道"));
    command
        .arg(format!("{module}::child_scene"))
        .args(["--exact", "--ignored", "--nocapture"])
        .env(MODE_ENV, mode)
        .env(PROFILE_DIR_ENV, root.child("profile"))
        .env_remove(USER_ROOT_ENV)
        .env_remove("RUST_LOG")
        // あると標準出力に色が付かず、色がファイルへ入る誤りを見落とす。
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path).expect("標準出力のファイル"))
        .stderr(File::create(&stderr_path).expect("標準エラーのファイル"));
    if let Some(rust_log) = rust_log {
        command.env("RUST_LOG", rust_log);
    }
    let mut child = command.spawn().expect("子を起こせる");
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
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |path| String::from_utf8_lossy(&fs::read(path).unwrap()).into_owned();
    let stdout = read(&stdout_path);
    let outputs = format!(
        "--- stdout ---\n{stdout}\n--- stderr ---\n{}",
        read(&stderr_path)
    );
    let Some(status) = status else {
        panic!("子（{mode}）が {CHILD_TIMEOUT:?} で終わらず止めた\n{outputs}");
    };
    ChildRun {
        pid: child.id(),
        status,
        stdout,
        outputs,
    }
}

impl ChildRun {
    fn assert_passed(&self) {
        assert!(
            self.status.success() && self.stdout.contains("test result: ok. 1 passed"),
            "子が 1 件だけ通って終わっていない: {}\n{}",
            self.status,
            self.outputs
        );
    }

    /// 標準出力の記録の、時刻の後ろ。色は除く。
    fn stdout_records(&self) -> Vec<String> {
        let plain: String = self
            .stdout
            .split("\x1b[")
            .enumerate()
            .map(|(i, part)| match part.split_once('m') {
                Some((_, rest)) if i > 0 => rest,
                _ => part,
            })
            .collect();
        plain
            .lines()
            .filter_map(|line| line.split_once("Z "))
            .map(|(_, record)| record.to_owned())
            .collect()
    }
}

fn log_names(root: &TempPath) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(root.child("profile").join(LOGS_DIR))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// ログのファイルの全部の行の、時刻とプロセスの番号の間で分けた 2 つ。日付をまたいでもつながる。
fn file_records(root: &TempPath, pid: u32) -> Vec<(String, String)> {
    let logs = root.child("profile").join(LOGS_DIR);
    let text: String = log_names(root)
        .iter()
        .map(|name| fs::read_to_string(logs.join(name)).expect("UTF-8 のログのファイル"))
        .collect();
    let mark = format!(" [{pid}] ");
    text.lines()
        .map(|line| {
            let (stamp, record) = line
                .split_once(&mark)
                .unwrap_or_else(|| panic!("プロセスの番号が無い行: {line:?}"));
            (stamp.to_owned(), record.to_owned())
        })
        .collect()
}

fn bodies(records: Vec<(String, String)>) -> Vec<String> {
    records.into_iter().map(|(_, body)| body).collect()
}

/// `log_file` の中から出た記録だけ。置き場を決める間に、ほかのクレートの行も入る。
fn own(records: Vec<String>) -> Vec<String> {
    records
        .into_iter()
        .filter(|record| record.contains(" areka_session::log_file::"))
        .collect()
}

fn put_old_logs(root: &TempPath) {
    let logs = root.child("profile").join(LOGS_DIR);
    fs::create_dir_all(&logs).unwrap();
    for name in OLD_LOGS {
        fs::write(logs.join(name), "古い記録\n").unwrap();
    }
}

fn stamp_now() -> String {
    let mut text = String::new();
    write_stamp(&mut Writer::new(&mut text)).unwrap();
    text.split_once(" [").unwrap().0.to_owned()
}

fn expected_records() -> Vec<String> {
    vec![
        format!(" INFO {TARGET}: 始める前"),
        format!(" INFO boot{{step=7}}: {TARGET}: 区間の中 count=3"),
        format!(" WARN {TARGET}: warn の記録"),
        format!("ERROR {TARGET}: 最後の記録"),
    ]
}

#[test]
fn a_start_writes_every_record_in_order_without_colors() {
    let root = TempPath::under_target("log-child-start");
    let before = stamp_now();
    let run = run_child(&root, MODE_START, None);
    let after = stamp_now();
    run.assert_passed();

    let records = file_records(&root, run.pid);
    for (stamp, body) in &records {
        assert!(!body.contains('\u{1b}'), "色の制御文字がある: {body:?}");
        assert!(
            stamp.len() == before.len() && (&before..=&after).contains(&stamp),
            "{stamp} が現地の時刻の {before} から {after} の間に無い"
        );
    }
    assert_eq!(own(bodies(records)), expected_records());
    assert!(
        run.stdout.contains("\x1b["),
        "標準出力に色が無く、ファイルに色が入らないことの証拠にならない\n{}",
        run.outputs
    );
}

#[test]
fn a_start_removes_the_old_files_and_records_how_many() {
    let root = TempPath::under_target("log-child-prune");
    put_old_logs(&root);
    let run = run_child(&root, MODE_START, None);
    run.assert_passed();

    let names = log_names(&root);
    assert!(
        OLD_LOGS.iter().all(|old| !names.iter().any(|n| n == old)),
        "{names:?}"
    );
    let mut expected = expected_records();
    expected.insert(
        2,
        format!(
            " INFO {}: [log_file] 古いログのファイルを消しました event=\"log_files_pruned\" count=2 keep_days=7",
            TARGET.replace("child_tests", "retention")
        ),
    );
    assert_eq!(own(bodies(file_records(&root, run.pid))), expected);
}

#[test]
fn rust_log_changes_the_file_and_the_stdout_alike() {
    let info = ["始める前", "区間の中 count=3", "warn の記録", "最後の記録"];
    for (rust_log, expected) in [
        (None, &info[..]),
        (Some("areka_session=not-a-level"), &info[..]),
        (Some("warn"), &info[2..]),
        (
            Some("trace"),
            &[
                info[0],
                info[1],
                "trace の記録",
                "debug の記録",
                info[2],
                info[3],
            ],
        ),
    ] {
        let root = TempPath::under_target("log-child-rust-log");
        let run = run_child(&root, MODE_START, rust_log);
        run.assert_passed();

        let in_file = bodies(file_records(&root, run.pid));
        assert_eq!(in_file, run.stdout_records(), "RUST_LOG={rust_log:?}");
        let target = format!("{TARGET}: ");
        let texts: Vec<_> = in_file
            .iter()
            .filter_map(|record| record.split_once(&target))
            .map(|(_, text)| text)
            .collect();
        assert_eq!(texts, expected, "RUST_LOG={rust_log:?}");
    }
}

#[test]
fn a_readonly_start_and_a_discard_leave_the_profile_as_it_was() {
    for mode in [MODE_READONLY, MODE_DISCARD] {
        let root = TempPath::under_target("log-child-off");
        let run = run_child(&root, mode, None);
        run.assert_passed();
        assert_eq!(own(run.stdout_records()), expected_records(), "{mode}");
        assert!(!root.child("profile").exists(), "{mode}");

        put_old_logs(&root);
        run_child(&root, mode, None).assert_passed();
        assert_eq!(log_names(&root), OLD_LOGS, "{mode}");
    }
}

#[test]
fn an_abort_right_after_a_record_keeps_that_record() {
    let root = TempPath::under_target("log-child-abort");
    let run = run_child(&root, MODE_ABORT, None);
    assert!(
        !run.status.success() && !run.stdout.contains("test result:"),
        "子が abort で終わっていない: {}\n{}",
        run.status,
        run.outputs
    );
    assert_eq!(
        own(bodies(file_records(&root, run.pid))),
        expected_records()
    );
}

fn assert_survives_panic(mode: &str) {
    let root = TempPath::under_target("log-child-panic");
    let run = run_child(&root, mode, None);
    run.assert_passed();

    assert_eq!(
        fs::read_to_string(root.child(PANIC_REPORT)).expect("panic の知らせのファイル"),
        format!("{PANIC_WRITING}\n{PANIC_OUTSIDE}\n")
    );
    let mut expected = expected_records();
    expected.insert(2, format!("ERROR {TARGET}: {HOOK_RECORD}"));
    assert_eq!(own(bodies(file_records(&root, run.pid))), expected);
}

#[test]
fn a_panic_while_start_writes_the_pending_records_does_not_hang() {
    assert_survives_panic(MODE_PANIC_IN_START);
}

#[test]
fn a_panic_while_the_layer_writes_a_record_does_not_hang() {
    assert_survives_panic(MODE_PANIC_IN_LAYER);
}
