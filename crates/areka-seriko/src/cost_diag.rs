//! 区分ごとの 1 回の所要を 1 秒窓に集めて `[cost]` 行で出す時間の印（target `areka_seriko::cost`・既定 OFF）。
//!
//! 呼ぶ側は 1 回ごとに [`begin`] を呼び、`Some` のときだけ処理の後で
//! [`CostWindow::finish`] を呼ぶ。消えているときは時刻もサイクルも取らず、窓にも触らない。
//! 窓の状態は呼ぶ側が持つ（グローバルな状態もロックも持たない）。
//!
//! ```text
//! [cost] kind=window cat=seriko_tick t_ms=1003 n=120 sum_us=69360 p50_us=541 p95_us=812 max_us=1904 cyc=171840000 thread_cyc=243600000
//! [cost] kind=slow cat=seriko_tick dur_us=17250
//! ```
//!
//! `cyc` は窓の中で計った回のスレッドのサイクルの和、`thread_cyc` は窓のあいだの
//! そのスレッドの全サイクル。区分の CPU は `perf(thread)` の CPU × `cyc ÷ thread_cyc` で読む
//! （`GetThreadTimes` は 15.6ms 刻みで 1 回の所要に使えない）。

use std::time::{Duration, Instant};

use std::cell::RefCell;
use std::ffi::c_void;

use tracing::error;

/// 観測チャネル（`RUST_LOG` の target）。
pub const COST_TARGET: &str = "areka_seriko::cost";

/// 窓の長さ（ms・壁時計）。
pub const COST_WINDOW_MS: u64 = 1000;

/// これ以上の所要（µs）の 1 回は、窓とは別にその場で `kind=slow` の行を出す。
pub const SLOW_THRESHOLD_US: u64 = 16_000;

/// 観測チャネルが点いているか（前置ガード）。
#[inline]
pub fn is_enabled() -> bool {
    tracing::enabled!(target: COST_TARGET, tracing::Level::DEBUG)
}

/// 閉じた窓 1 つの集計値。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowStats {
    pub t_ms: u64,
    pub n: u64,
    pub sum_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub max_us: u64,
    pub cyc: u64,
    pub thread_cyc: u64,
}

/// `[cost]` 行の種類。
#[derive(Clone, Copy, Debug)]
pub enum CostLine<'a> {
    Window(&'a WindowStats),
    Slow { dur_us: u64 },
}

/// `[cost]` 行を 1 本組む（欄の名前と順はここが権威）。
pub fn format_line(cat: &str, line: CostLine<'_>) -> String {
    match line {
        CostLine::Window(w) => format!(
            "[cost] kind=window cat={cat} t_ms={} n={} sum_us={} p50_us={} p95_us={} max_us={} cyc={} thread_cyc={}",
            w.t_ms, w.n, w.sum_us, w.p50_us, w.p95_us, w.max_us, w.cyc, w.thread_cyc
        ),
        CostLine::Slow { dur_us } => format!("[cost] kind=slow cat={cat} dur_us={dur_us}"),
    }
}

/// 計りの区切り 1 つ（壁時計の時刻と今のスレッドのサイクル）。
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    at: Instant,
    cyc: u64,
}

impl Mark {
    fn now() -> Self {
        Self {
            at: Instant::now(),
            cyc: current_thread_cycles(),
        }
    }
}

/// 点いていれば 1 回の計りを始める。消えていれば時刻もサイクルも取らず `None`。
#[inline]
pub fn begin() -> Option<Mark> {
    is_enabled().then(Mark::now)
}

// windows クレートに依存しない crate なので、要る 2 本だけを直に宣言する。
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> *mut c_void;
    fn QueryThreadCycleTime(threadhandle: *mut c_void, cycletime: *mut u64) -> i32;
}

fn current_thread_cycles() -> u64 {
    let mut cycles = 0u64;
    // SAFETY: GetCurrentThread の擬似ハンドルは閉じる必要が無く常に有効で、出力先はスタック上の u64。
    let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
    if ok == 0 {
        let e = std::io::Error::last_os_error();
        error!(error = %e, "cost 観測: QueryThreadCycleTime に失敗（cyc は 0 で続行）");
        return 0;
    }
    cycles
}

/// SERIKO の刻みの区分の語。
pub const SERIKO_TICK_CAT: &str = "seriko_tick";

thread_local! {
    static SERIKO_TICK_WINDOW: RefCell<CostWindow> = RefCell::new(CostWindow::new(SERIKO_TICK_CAT));
}

/// `f` の 1 回の所要を、呼んだスレッドの `seriko_tick` の窓へ記録する。消えていれば `f` を呼ぶだけ。
pub fn measure_seriko_tick<R>(f: impl FnOnce() -> R) -> R {
    let Some(mark) = begin() else {
        return f();
    };
    let r = f();
    SERIKO_TICK_WINDOW.with_borrow_mut(|w| w.finish(mark));
    r
}

#[cfg(test)]
pub(crate) fn seriko_tick_recorded() -> usize {
    SERIKO_TICK_WINDOW.with_borrow(|w| w.durs_us.len())
}

/// 1 区分の 1 秒窓（呼ぶ側の局所に 1 つ持つ）。
#[derive(Debug)]
pub struct CostWindow {
    cat: &'static str,
    start: Option<Mark>,
    durs_us: Vec<u64>,
    cyc_sum: u64,
}

impl CostWindow {
    pub fn new(cat: &'static str) -> Self {
        Self {
            cat,
            start: None,
            durs_us: Vec::new(),
            cyc_sum: 0,
        }
    }

    /// [`begin`] で始めた計りを今で閉じ、出る行を出す。
    pub fn finish(&mut self, begin: Mark) {
        self.close(begin, Mark::now());
    }

    fn close(&mut self, begin: Mark, end: Mark) {
        for line in self.record(begin, end) {
            tracing::debug!(target: COST_TARGET, "{line}");
        }
    }

    /// 1 回を記録し、この記録で出る行（閉じた窓・`kind=slow`）を返す。
    ///
    /// 窓は 1 秒を過ぎた後の次の記録で、その記録の始まりの時点で閉じる。
    /// 閉じた記録は次の窓の最初の 1 件になる。
    fn record(&mut self, begin: Mark, end: Mark) -> Vec<String> {
        let mut lines = Vec::new();
        match self.start {
            None => self.start = Some(begin),
            Some(start)
                if begin.at.saturating_duration_since(start.at)
                    >= Duration::from_millis(COST_WINDOW_MS) =>
            {
                let stats = self.take(start, begin);
                lines.push(format_line(self.cat, CostLine::Window(&stats)));
                self.start = Some(begin);
            }
            Some(_) => {}
        }
        let dur_us = end.at.saturating_duration_since(begin.at).as_micros() as u64;
        self.durs_us.push(dur_us);
        self.cyc_sum += end.cyc.saturating_sub(begin.cyc);
        if dur_us >= SLOW_THRESHOLD_US {
            lines.push(format_line(self.cat, CostLine::Slow { dur_us }));
        }
        lines
    }

    fn take(&mut self, start: Mark, end: Mark) -> WindowStats {
        self.durs_us.sort_unstable();
        let d = &self.durs_us;
        let stats = WindowStats {
            t_ms: end.at.saturating_duration_since(start.at).as_millis() as u64,
            n: d.len() as u64,
            sum_us: d.iter().sum(),
            p50_us: nearest_rank(d, 50),
            p95_us: nearest_rank(d, 95),
            max_us: d.last().copied().unwrap_or(0),
            cyc: self.cyc_sum,
            thread_cyc: end.cyc.saturating_sub(start.cyc),
        };
        self.durs_us.clear();
        self.cyc_sum = 0;
        stats
    }
}

/// 昇順の列の最近順位法の百分位（空なら 0）。
fn nearest_rank(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (pct * sorted.len()).div_ceil(100).max(1);
    sorted[rank - 1]
}

#[cfg(test)]
#[path = "cost_diag_tests.rs"]
mod tests;
