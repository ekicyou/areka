use super::*;
use crate::source_text_test_support::{code_only, index_of};

fn fields(line: &str) -> Vec<(&str, &str)> {
    line.split_whitespace()
        .filter_map(|tok| tok.split_once('='))
        .collect()
}

/// OFF の計時器は区間を刻まず、窓へも何も足さない。
#[test]
fn an_off_timer_measures_nothing() {
    let mut laps = PhaseLaps::start(false);
    for _ in 0..PHASE_NAMES.len() {
        laps.lap();
    }
    assert_eq!(laps.laps, 0);
    assert!(laps.measured().is_none());
}

/// ON の計時器は相の数だけ区間を刻む。
#[test]
fn an_on_timer_counts_each_phase() {
    let mut laps = PhaseLaps::start(true);
    for _ in 0..PHASE_NAMES.len() {
        laps.lap();
    }
    assert_eq!(laps.laps, PHASE_NAMES.len());
    assert!(laps.measured().is_some());
}

/// 窓は 1 秒を跨いだ記録で閉じ、それまでの和と回数を 1 行で返し、次の窓を空から始める。
#[test]
fn the_window_closes_after_one_second_with_the_sums() {
    let t0 = Instant::now();
    let mut window = FrameCostWindow::default();
    let mut one = [0u64; 21];
    one[0] = 3_000;
    one[18] = 40_000;

    assert!(window.record(t0, &one).is_none());
    assert!(
        window
            .record(t0 + Duration::from_millis(999), &one)
            .is_none()
    );
    let line = window
        .record(t0 + Duration::from_millis(1000), &one)
        .expect("1 秒で閉じる");

    let f = fields(&line);
    let get = |k: &str| f.iter().find(|(name, _)| *name == k).map(|(_, v)| *v);
    assert_eq!(get("t_ms"), Some("1000"));
    assert_eq!(get("runs"), Some("3"));
    assert_eq!(get("text_advance_us"), Some("9"));
    assert_eq!(get("text_us"), Some("120"));
    assert_eq!(get("total_us"), Some("129"));

    let next = window
        .record(t0 + Duration::from_millis(2000), &one)
        .expect("次の窓も 1 秒で閉じる");
    let f = fields(&next);
    assert!(f.contains(&("runs", "1")), "{next}");
}

/// 1 µs に満たない相も ns の和で積もり、窓の行に出る。
#[test]
fn sub_microsecond_phases_add_up_in_the_window() {
    let line = format_window_line(1000, 120, &[400; 21]);
    let f = fields(&line);
    assert!(f.contains(&("text_advance_us", "0")), "{line}");
    assert!(f.contains(&("total_us", "8")), "{line}");
    let mut window = FrameCostWindow::default();
    let t0 = Instant::now();
    let mut one = [0u64; 21];
    one[6] = 400;
    for i in 0..10 {
        let _ = window.record(t0 + Duration::from_millis(i), &one);
    }
    let line = window
        .record(t0 + Duration::from_millis(1000), &one)
        .expect("1 秒で閉じる");
    assert!(fields(&line).contains(&("drain_us", "4")), "{line}");
}

/// 行は `[frame_cost]` で始まり、相のフィールドは実行順に 1 度ずつ出る。
#[test]
fn the_line_names_every_phase_once_in_order() {
    let line = format_window_line(1000, 1, &[1_000; 21]);
    assert!(line.starts_with("[frame_cost] kind=window "), "{line}");
    let names: Vec<&str> = fields(&line).into_iter().map(|(k, _)| k).collect();
    let mut seen = std::collections::HashSet::new();
    assert!(names.iter().all(|n| seen.insert(*n)), "重複: {line}");
    let phases: Vec<String> = PHASE_NAMES.iter().map(|n| format!("{n}_us")).collect();
    let in_line: Vec<&str> = names
        .into_iter()
        .filter(|n| phases.iter().any(|p| p == n))
        .collect();
    assert_eq!(
        in_line,
        phases.iter().map(String::as_str).collect::<Vec<_>>()
    );
}

/// `run_seat_phases` は相の数だけ区間を閉じ、最後に窓へ渡す。
#[test]
fn run_seat_phases_laps_once_per_phase() {
    let code = code_only(include_str!("../frame.rs"));
    let start = index_of(&code, "fn run_seat_phases(");
    let body = &code[start..];
    let end = index_of(body, "\n}\n");
    let body = &body[..end];
    assert_eq!(body.matches("laps.lap();").count(), PHASE_NAMES.len());
    assert!(index_of(body, "phase_cost::finish(&laps)") > body.rfind("laps.lap();").unwrap());
}
