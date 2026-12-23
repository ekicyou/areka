use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, save_scope};
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;

fn day(year: u16, month: u16, day: u16) -> Day {
    Day { year, month, day }
}

#[test]
fn keeps_the_last_days_counting_today_as_the_first() {
    let today = day(2026, 12, 22);
    assert!(!is_expired(today, today, 7));
    assert!(!is_expired(day(2026, 12, 16), today, 7));
    assert!(is_expired(day(2026, 12, 15), today, 7));
}

#[test]
fn counts_across_years_and_leap_days() {
    assert!(!is_expired(day(2026, 12, 31), day(2027, 1, 1), 2));
    assert!(is_expired(day(2026, 12, 30), day(2027, 1, 1), 2));
    assert!(!is_expired(day(2028, 2, 28), day(2028, 3, 1), 3));
    assert!(is_expired(day(2028, 2, 28), day(2028, 3, 1), 2));
    assert!(!is_expired(day(2027, 2, 28), day(2027, 3, 1), 2));
    assert!(!is_expired(day(2000, 2, 29), day(2000, 3, 1), 2));
    assert!(is_expired(day(2100, 2, 28), day(2100, 3, 1), 1));
    assert!(!is_expired(day(2100, 2, 28), day(2100, 3, 1), 2));
}

#[test]
fn never_expires_a_future_date() {
    let today = day(2026, 12, 22);
    assert!(!is_expired(day(2026, 12, 23), today, 1));
    assert!(!is_expired(day(9999, 12, 31), today, 1));
}

#[test]
fn handles_the_smallest_and_largest_keep_days() {
    let today = day(2026, 12, 22);
    assert!(!is_expired(today, today, 1));
    assert!(is_expired(day(2026, 12, 21), today, 1));
    assert!(!is_expired(day(0, 1, 1), day(9999, 12, 31), MAX_KEEP_DAYS));
}

#[test]
fn file_name_and_date_round_trip() {
    assert_eq!(file_name(day(2026, 1, 5)), "areka-2026-01-05.log");
    for d in [day(2026, 1, 5), day(2028, 2, 29), day(9999, 12, 31)] {
        assert_eq!(day_of_file_name(&file_name(d)), Some(d));
    }
}

#[test]
fn rejects_names_that_are_not_a_log_file() {
    for name in [
        "areka-2026-13-40.log",
        "areka-2026-00-10.log",
        "areka-2026-12-00.log",
        "areka-2026-04-31.log",
        "areka-2027-02-29.log",
        "areka-2100-02-29.log",
        "areka-226-12-22.log",
        "areka-02026-12-22.log",
        "areka-2026-1-22.log",
        "areka-2026-12-2.log",
        "areka-2026-12-022.log",
        "areka-2026_12-22.log",
        "areka-2026-12_22.log",
        "areka-+026-12-22.log",
        "areka-2026-+1-22.log",
        "areka-2026--1-22.log",
        "areka-２０２６-12-22.log",
        "areka-2026-1é-2.log",
        "areka-ああa-1.log",
        "areka-2026-12-22 .log",
        "areka-2026-12-22.log.bak",
        "areka-2026-12-22 (1).log",
        "areka-2026-12-22.txt",
        "areka-2026-12-22.LOG",
        "areka-2026-12-22",
        "Areka-2026-12-22.log",
        "xareka-2026-12-22.log",
        "areka.log",
        "",
    ] {
        assert_eq!(day_of_file_name(name), None, "{name}");
    }
}

#[test]
fn parses_only_a_plain_integer_in_range() {
    assert_eq!(parse_keep_days("1"), Some(1));
    assert_eq!(parse_keep_days("7"), Some(DEFAULT_KEEP_DAYS));
    assert_eq!(parse_keep_days("9999999999"), Some(MAX_KEEP_DAYS));
    for text in [
        "0",
        "-1",
        "1.5",
        "7.0",
        "abc",
        "７",
        "10000000000",
        "18446744073709551616",
        "+7",
        "007",
        " 7",
        "7 ",
        "7\n",
        "",
    ] {
        assert_eq!(parse_keep_days(text), None, "{text:?}");
    }
}

const TODAY: Day = Day {
    year: 2026,
    month: 12,
    day: 22,
};

fn profile(label: &str, names: &[&str]) -> TempPath {
    let tmp = TempPath::under_target(label);
    fs::create_dir_all(tmp.child("logs")).unwrap();
    for name in names {
        fs::write(tmp.child("logs").join(name), "x").unwrap();
    }
    tmp
}

fn remember(tmp: &TempPath, days: &str) {
    assert_eq!(
        save_scope(
            PersistScope::App,
            &app_roots(tmp.path()),
            &fs_backend(),
            vec![(PersistKey::LogKeepDays, days.to_owned())],
        ),
        PersistOutcome::Saved
    );
}

fn break_memory(tmp: &TempPath) {
    fs::write(
        tmp.child("sylphya.sqlite"),
        "SQLite でない中身。".repeat(100),
    )
    .unwrap();
}

fn logs(tmp: &TempPath) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(tmp.child("logs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// `f` の間にこのモジュールが出した記録。
fn own_events<R>(f: impl FnOnce() -> R) -> (R, Vec<CapturedEvent>) {
    let (result, mut events) = capture(f);
    events.retain(|e| e.target.ends_with("log_file::retention"));
    (result, events)
}

fn assert_one(events: &[CapturedEvent], level: Level, name: &str) {
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, level);
    assert_eq!(events[0].field_str("event"), Some(name));
}

#[test]
fn keep_days_come_from_the_memory_file_each_time() {
    let tmp = profile("log-keep-days-read", &[]);
    let (days, events) = own_events(|| read_keep_days(tmp.path()));
    assert_eq!(days, Some(7));
    assert!(events.is_empty(), "{events:?}");

    for (text, days) in [("30", 30), ("9999999999", MAX_KEEP_DAYS)] {
        remember(&tmp, text);
        let (read, events) = own_events(|| read_keep_days(tmp.path()));
        assert_eq!(read, Some(days));
        assert!(events.is_empty(), "{events:?}");
    }
}

#[test]
fn a_damaged_value_counts_as_seven_and_is_logged() {
    let tmp = profile("log-keep-days-damaged", &[]);
    for text in ["0", "007", "たくさん", ""] {
        remember(&tmp, text);
        let (days, events) = own_events(|| read_keep_days(tmp.path()));
        assert_eq!(days, Some(7), "{text:?}");
        assert_one(&events, Level::WARN, "log_keep_days_invalid");
        assert_eq!(events[0].field_str("value"), Some(text));
    }
}

#[test]
fn an_unreadable_memory_gives_no_days() {
    let tmp = profile("log-keep-days-unreadable", &[]);
    break_memory(&tmp);
    assert_eq!(read_keep_days(tmp.path()), None);
}

#[test]
fn deletes_only_expired_log_files_and_logs_the_count_once() {
    let kept = [
        "areka-2026-12-16.log",
        "areka-2026-12-22.log",
        "areka-2026-12-23.log",
        "areka-2026-13-40.log",
        "areka-2026-12-01.log.bak",
        "memo.txt",
    ];
    let tmp = profile(
        "log-prune-only-expired",
        &["areka-2026-12-15.log", "areka-2025-01-01.log"],
    );
    for name in kept {
        fs::write(tmp.child("logs").join(name), "x").unwrap();
    }
    fs::create_dir(tmp.child("logs").join("areka-2026-12-02.log")).unwrap();
    fs::write(tmp.child("areka-2026-12-01.log"), "x").unwrap();

    let ((), events) = own_events(|| prune(tmp.path(), TODAY));

    let mut expected = kept.map(str::to_owned).to_vec();
    expected.push("areka-2026-12-02.log".to_owned());
    expected.sort();
    assert_eq!(logs(&tmp), expected);
    assert!(tmp.child("areka-2026-12-01.log").is_file());
    assert_one(&events, Level::INFO, "log_files_pruned");
    assert_eq!(events[0].field("count"), Some("2"));

    let ((), events) = own_events(|| prune(tmp.path(), TODAY));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn a_file_in_use_does_not_stop_the_others_and_is_retried_next_time() {
    let names = [
        "areka-2026-12-01.log",
        "areka-2026-12-02.log",
        "areka-2026-12-03.log",
        "areka-2026-12-04.log",
    ];
    let tmp = profile("log-prune-in-use", &names);
    let hold = |name: &str| {
        OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(tmp.child("logs").join(name))
            .unwrap()
    };
    let held = [hold(names[0]), hold(names[2])];

    let ((), events) = own_events(|| prune(tmp.path(), TODAY));
    assert_eq!(logs(&tmp), [names[0], names[2]]);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_one(&events[..1], Level::INFO, "log_files_pruned");
    assert_eq!(events[0].field("count"), Some("2"));
    assert_one(&events[1..], Level::WARN, "log_files_prune_failed");
    assert_eq!(events[1].field("count"), Some("2"));
    let reason = events[1].field_str("reason").unwrap();
    assert!(
        [names[0], names[2]].iter().any(|n| reason.contains(n)),
        "{reason}"
    );

    drop(held);
    let ((), events) = own_events(|| prune(tmp.path(), TODAY));
    assert!(logs(&tmp).is_empty());
    assert_one(&events, Level::INFO, "log_files_pruned");
}

#[test]
fn a_file_already_deleted_by_another_process_is_not_a_failure() {
    let tmp = profile(
        "log-prune-already-gone",
        &["areka-2026-12-01.log", "areka-2026-12-02.log"],
    );
    let ((), events) = own_events(|| {
        prune_with(tmp.path(), TODAY, |path| {
            if path.ends_with("areka-2026-12-01.log") {
                fs::remove_file(path)?;
            }
            fs::remove_file(path)
        })
    });
    assert!(logs(&tmp).is_empty());
    assert_one(&events, Level::INFO, "log_files_pruned");
    assert_eq!(events[0].field("count"), Some("1"));
}

#[test]
fn an_unreadable_memory_deletes_nothing() {
    let tmp = profile("log-prune-memory-broken", &["areka-2020-01-01.log"]);
    break_memory(&tmp);
    let ((), events) = own_events(|| prune(tmp.path(), TODAY));
    assert_eq!(logs(&tmp), ["areka-2020-01-01.log"]);
    assert_one(&events, Level::WARN, "log_keep_days_unread");
}

#[test]
fn a_damaged_value_deletes_by_seven_days() {
    let tmp = profile(
        "log-prune-value-damaged",
        &["areka-2026-12-15.log", "areka-2026-12-16.log"],
    );
    remember(&tmp, "0");
    let ((), events) = own_events(|| prune(tmp.path(), TODAY));
    assert_eq!(logs(&tmp), ["areka-2026-12-16.log"]);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_one(&events[..1], Level::WARN, "log_keep_days_invalid");
    assert_one(&events[1..], Level::INFO, "log_files_pruned");
}

#[test]
fn a_changed_value_is_used_from_the_next_prune() {
    let tmp = profile(
        "log-prune-value-changed",
        &[
            "areka-2026-12-12.log",
            "areka-2026-12-13.log",
            "areka-2026-12-21.log",
        ],
    );
    remember(&tmp, "10");
    prune(tmp.path(), TODAY);
    assert_eq!(logs(&tmp), ["areka-2026-12-13.log", "areka-2026-12-21.log"]);

    remember(&tmp, "1");
    assert_eq!(logs(&tmp).len(), 2);
    prune(tmp.path(), TODAY);
    assert!(logs(&tmp).is_empty());
}

#[test]
fn a_missing_folder_is_silent_and_an_unlistable_one_is_logged_once() {
    let tmp = TempPath::under_target("log-prune-no-folder");
    let missing = tmp.child("areka");
    let ((), events) = own_events(|| prune(&missing, TODAY));
    assert!(events.is_empty(), "{events:?}");
    assert!(!missing.exists());

    fs::create_dir(&missing).unwrap();
    fs::write(missing.join("logs"), "x").unwrap();
    let ((), events) = own_events(|| prune(&missing, TODAY));
    assert_one(&events, Level::WARN, "log_files_prune_failed");
}
