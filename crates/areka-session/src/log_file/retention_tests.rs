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
