//! panic の知らせ（error の記録と一時フォルダのファイル）

use std::any::Any;
use std::fmt::Display;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// panic の受け手を据え、知らせを残してから前の受け手を呼ぶ。
pub(crate) fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = report_from_hook(info);
        let backtrace = std::backtrace::Backtrace::force_capture();
        record_panic(&std::env::temp_dir(), &report, &backtrace);
        previous(info);
    }));
}

/// panic 1 つの知らせの中身。
pub(crate) struct PanicReport {
    pub version: &'static str,
    pub time_unix_ms: u128,
    pub pid: u32,
    pub thread: String,
    pub location: Option<String>,
    pub message: String,
}

/// 受け手に渡った panic から知らせの中身を組む。
pub(crate) fn report_from_hook(info: &std::panic::PanicHookInfo<'_>) -> PanicReport {
    PanicReport {
        version: env!("CARGO_PKG_VERSION"),
        time_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis()),
        pid: std::process::id(),
        thread: thread_label(&std::thread::current()),
        location: info.location().map(ToString::to_string),
        message: message_from_payload(info.payload()),
    }
}

/// スレッドの名前（無ければ `<unnamed>`）と ThreadId。
pub(crate) fn thread_label(thread: &std::thread::Thread) -> String {
    format!(
        "{} ({:?})",
        thread.name().unwrap_or("<unnamed>"),
        thread.id()
    )
}

/// panic の payload の文を写す。文でなければ `<non-string payload>`。
pub(crate) fn message_from_payload(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string payload>".to_string()
    }
}

/// 知らせのファイルの要の行（積み上げの前まで）。
pub(crate) fn format_header(report: &PanicReport) -> String {
    format!(
        "areka panic report\nversion: {}\ntime_unix_ms: {}\npid: {}\nthread: {}\nlocation: {}\nmessage: {}\n",
        report.version,
        report.time_unix_ms,
        report.pid,
        report.thread,
        report.location.as_deref().unwrap_or("<unknown>"),
        report.message,
    )
}

/// `dir` の下に `areka-panic-<unix ミリ秒>-<pid>-<連番>.txt` を `create_new` で作り、要の行を書いて flush してから積み上げを足す。
pub(crate) fn write_report(
    dir: &Path,
    report: &PanicReport,
    backtrace: &dyn Display,
) -> std::io::Result<PathBuf> {
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!(
        "areka-panic-{}-{}-{sequence}.txt",
        report.time_unix_ms, report.pid
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(format_header(report).as_bytes())?;
    file.flush()?;
    write!(file, "\nbacktrace:\n{backtrace}\n")?;
    file.flush()?;
    Ok(path)
}

/// ファイルを書き、error の記録を残す（受け手の本体・試験からも呼ぶ）。
pub(crate) fn record_panic(dir: &Path, report: &PanicReport, backtrace: &dyn Display) {
    if areka_session::log_history::inside_layers() {
        // 層の中で error! を出すと同じ層へ再入するので、知らせのファイルだけ残す。
        let _ = write_report(dir, report, backtrace);
        return;
    }
    let location = report.location.as_deref().unwrap_or("<unknown>");
    match write_report(dir, report, backtrace) {
        Ok(path) => tracing::error!(
            event = "panic",
            thread = report.thread.as_str(),
            location,
            message = report.message.as_str(),
            report = path.to_string_lossy().as_ref(),
            "panic を知らせのファイルへ書いた"
        ),
        Err(err) => tracing::error!(
            event = "panic",
            thread = report.thread.as_str(),
            location,
            message = report.message.as_str(),
            report_error = err.to_string().as_str(),
            "panic の知らせのファイルを書けなかった"
        ),
    }
}

#[cfg(test)]
#[path = "panic_report_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "panic_report_reentry_tests.rs"]
mod reentry_tests;
