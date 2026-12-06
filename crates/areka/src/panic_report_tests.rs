//! panic の知らせの組み立て・書き出し・記録の決定論テスト。

use super::*;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

fn sample(location: Option<&str>, thread: &str) -> PanicReport {
    PanicReport {
        version: "9.9.9",
        time_unix_ms: 1_796_544_000_123,
        pid: 4242,
        thread: thread.to_string(),
        location: location.map(str::to_string),
        message: "index out of bounds".to_string(),
    }
}

#[test]
fn payload_str_and_string_are_copied_and_others_are_marked() {
    let s: Box<dyn std::any::Any + Send> = Box::new("borrowed");
    let owned: Box<dyn std::any::Any + Send> = Box::new(String::from("owned"));
    let other: Box<dyn std::any::Any + Send> = Box::new(7_u32);
    assert_eq!(message_from_payload(&*s), "borrowed");
    assert_eq!(message_from_payload(&*owned), "owned");
    assert_eq!(message_from_payload(&*other), "<non-string payload>");
}

#[test]
fn header_lines_are_in_fixed_order() {
    let header = format_header(&sample(Some("src/x.rs:42:9"), "areka-ui (ThreadId(1))"));
    assert_eq!(
        header,
        "areka panic report\n\
         version: 9.9.9\n\
         time_unix_ms: 1796544000123\n\
         pid: 4242\n\
         thread: areka-ui (ThreadId(1))\n\
         location: src/x.rs:42:9\n\
         message: index out of bounds\n"
    );
}

#[test]
fn missing_location_is_written_as_unknown() {
    let header = format_header(&sample(None, "t"));
    assert!(header.contains("\nlocation: <unknown>\n"), "{header}");
}

#[test]
fn unnamed_thread_is_labelled_unnamed_and_named_keeps_its_name() {
    let unnamed = std::thread::spawn(|| thread_label(&std::thread::current()))
        .join()
        .expect("走り終わる");
    assert!(unnamed.starts_with("<unnamed> (ThreadId("), "{unnamed}");
    let named = std::thread::Builder::new()
        .name("panic-label".to_string())
        .spawn(|| thread_label(&std::thread::current()))
        .expect("起こせる")
        .join()
        .expect("走り終わる");
    assert!(named.starts_with("panic-label (ThreadId("), "{named}");
}

#[test]
fn each_write_makes_one_new_file_with_header_then_backtrace() {
    let tmp = TempPath::under_target("panic-report-write");
    let report = sample(Some("src/x.rs:1:1"), "t");
    let first = write_report(tmp.path(), &report, &"FRAME-0").expect("書ける");
    let second = write_report(tmp.path(), &report, &"FRAME-0").expect("書ける");
    assert_ne!(first, second);
    let names: Vec<_> = std::fs::read_dir(tmp.path())
        .expect("読める")
        .map(|e| e.expect("項目").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    for name in &names {
        assert!(
            name.starts_with("areka-panic-1796544000123-4242-") && name.ends_with(".txt"),
            "{name}"
        );
    }
    let text = std::fs::read_to_string(&first).expect("読める");
    assert_eq!(
        text,
        format!("{}\nbacktrace:\nFRAME-0\n", format_header(&report))
    );
}

#[test]
fn missing_dir_is_err() {
    let tmp = TempPath::under_target("panic-report-missing");
    let missing = tmp.child("missing");
    assert!(write_report(&missing, &sample(None, "t"), &"x").is_err());
    assert!(!missing.exists());
}

#[test]
fn record_logs_panic_with_report_path() {
    let tmp = TempPath::under_target("panic-report-record");
    let report = sample(Some("src/x.rs:3:4"), "areka-ui (ThreadId(1))");
    let ((), events) = capture(|| record_panic(tmp.path(), &report, &"bt"));
    let panics: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("panic"))
        .collect();
    assert_eq!(panics.len(), 1);
    let e = panics[0];
    assert_eq!(e.level, tracing::Level::ERROR);
    assert_eq!(e.field_str("location"), Some("src/x.rs:3:4"));
    assert_eq!(e.field_str("message"), Some("index out of bounds"));
    assert_eq!(e.field_str("thread"), Some("areka-ui (ThreadId(1))"));
    let path = e.field_str("report").expect("道がある");
    assert!(std::path::Path::new(path).is_file(), "{path}");
    assert_eq!(e.field("report_error"), None);
}

#[test]
fn record_logs_reason_when_file_cannot_be_written() {
    let tmp = TempPath::under_target("panic-report-record-missing");
    let report = sample(None, "t");
    let ((), events) = capture(|| record_panic(&tmp.child("missing"), &report, &"bt"));
    let panics: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("panic"))
        .collect();
    assert_eq!(panics.len(), 1);
    let e = panics[0];
    assert_eq!(e.level, tracing::Level::ERROR);
    assert_eq!(e.field_str("location"), Some("<unknown>"));
    assert!(e.field_str("report_error").is_some_and(|r| !r.is_empty()));
    assert_eq!(e.field("report"), None);
}
