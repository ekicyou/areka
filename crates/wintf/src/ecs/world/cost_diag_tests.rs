//! `cost_diag` の決定論テスト（時刻とサイクルは注入し、実時間を待たない）。

use std::time::{Duration, Instant};

use super::*;
use crate::ecs::test_support::capture_under_filter;

fn mark(base: Instant, ms: u64, us: u64, cyc: u64) -> Mark {
    Mark {
        at: base + Duration::from_millis(ms) + Duration::from_micros(us),
        cyc,
    }
}

#[test]
fn window_line_matches_sample() {
    let stats = WindowStats {
        t_ms: 1003,
        n: 120,
        sum_us: 69360,
        p50_us: 541,
        p95_us: 812,
        max_us: 1904,
        cyc: 171840000,
        thread_cyc: 243600000,
    };
    assert_eq!(
        format_line("tick", CostLine::Window(&stats)),
        "[cost] kind=window cat=tick t_ms=1003 n=120 sum_us=69360 p50_us=541 p95_us=812 max_us=1904 cyc=171840000 thread_cyc=243600000"
    );
}

#[test]
fn slow_line_matches_sample() {
    assert_eq!(
        format_line("clickthrough", CostLine::Slow { dur_us: 17250 }),
        "[cost] kind=slow cat=clickthrough dur_us=17250"
    );
}

#[test]
fn window_closes_on_next_record_with_fixed_median_and_p95() {
    let base = Instant::now();
    let mut w = CostWindow::new("tick");
    // 所要 1..=20µs を順不同で入れる。各回の中のサイクルは所要の 1000 倍。
    let order = [
        7, 3, 20, 1, 15, 9, 12, 5, 18, 2, 11, 16, 4, 19, 8, 13, 6, 17, 10, 14,
    ];
    let cyc0 = 5_000_000;
    for (i, &d) in order.iter().enumerate() {
        let ms = i as u64 * 10;
        let b = mark(base, ms, 0, cyc0 + ms * 100_000);
        let e = mark(base, ms, d, cyc0 + ms * 100_000 + d * 1000);
        assert!(w.record(b, e).is_empty(), "窓は 1 秒経つまで閉じない");
    }
    let b = mark(base, 1003, 0, cyc0 + 120_000_000);
    let e = mark(base, 1003, 30, cyc0 + 120_030_000);
    let lines = w.record(b, e);
    assert_eq!(
        lines,
        vec![
            "[cost] kind=window cat=tick t_ms=1003 n=20 sum_us=210 p50_us=10 p95_us=19 max_us=20 cyc=210000 thread_cyc=120000000"
                .to_string()
        ]
    );

    // 閉じた記録が次の窓の最初の 1 件になる。
    let b = mark(base, 2003, 0, cyc0 + 220_000_000);
    let e = mark(base, 2003, 1, cyc0 + 220_001_000);
    assert_eq!(
        w.record(b, e),
        vec![
            "[cost] kind=window cat=tick t_ms=1000 n=1 sum_us=30 p50_us=30 p95_us=30 max_us=30 cyc=30000 thread_cyc=100000000"
                .to_string()
        ]
    );
}

#[test]
fn slow_line_at_threshold_and_not_below() {
    let base = Instant::now();
    let mut w = CostWindow::new("clickthrough");
    assert!(
        w.record(mark(base, 0, 0, 0), mark(base, 0, SLOW_THRESHOLD_US - 1, 1))
            .is_empty()
    );
    assert_eq!(
        w.record(
            mark(base, 100, 0, 10),
            mark(base, 100, SLOW_THRESHOLD_US, 20)
        ),
        vec!["[cost] kind=slow cat=clickthrough dur_us=16000".to_string()]
    );
}

#[test]
fn emits_on_cost_target_at_debug() {
    let base = Instant::now();
    let out = capture_under_filter("wintf::cost=debug", || {
        assert!(begin().is_some(), "点いているときは計りを始める");
        let mut w = CostWindow::new("tick");
        w.close(mark(base, 0, 0, 0), mark(base, 0, 17250, 1));
    });
    assert!(out.contains("DEBUG"), "{out}");
    assert!(out.contains("wintf::cost"), "{out}");
    assert!(
        out.contains("[cost] kind=slow cat=tick dur_us=17250"),
        "{out}"
    );
}

#[test]
fn guard_off_takes_no_mark_and_emits_nothing() {
    let out = capture_under_filter("info", || {
        assert!(!is_enabled());
        assert!(
            begin().is_none(),
            "消えているときは時刻もサイクルも取らない"
        );
    });
    assert!(!out.contains("[cost]"), "{out}");
}

#[test]
fn real_mark_reads_thread_cycles() {
    let a = Mark::now();
    let spin: u64 = (0..10_000u64).map(std::hint::black_box).sum();
    std::hint::black_box(spin);
    let b = Mark::now();
    assert!(a.cyc > 0, "QueryThreadCycleTime が 0 を返した");
    assert!(b.cyc > a.cyc && b.at >= a.at);
}
