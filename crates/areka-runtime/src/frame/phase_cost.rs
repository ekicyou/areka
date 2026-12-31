//! 毎フレームの処理の相別の所要——席ごとの 24 の相の壁時計を 1 秒の窓でまとめて 1 行にする（既定 OFF）。
//!
//! `RUST_LOG` に `areka_runtime::frame_cost=debug` を足したときだけ点く。点いていないとき、この観測の
//! ために時刻を 1 度も取らず、文字列も組まない（wintf の `tick_diag` と同じ前置きの判定）。
//!
//! 行の形（同じフィールド名は 1 行に 2 度出ない）:
//!
//! ```text
//! [frame_cost] kind=window t_ms=… runs=… total_us=… text_advance_us=… … scale_notice_us=…
//! ```
//!
//! `runs` は相を回した席の数の和（1 席なら tick の数）。値はすべて壁時計の窓内の和を µs で出したもの。
//! 和は ns で持つ（何もしない相は 1 µs に満たず、µs で足すと 0 に丸まって比率が偏るため）。

use std::cell::RefCell;
use std::time::{Duration, Instant};

/// 観測チャネル（`RUST_LOG` の target）。
pub(crate) const FRAME_COST_TARGET: &str = "areka_runtime::frame_cost";

/// 窓の長さ（ms）。
pub(crate) const FRAME_COST_WINDOW_MS: u64 = 1000;

/// 行に出る相の名前（`run_seat_phases` の実行順。フィールド名は `<名前>_us`）。
pub(crate) const PHASE_NAMES: [&str; 24] = [
    "text_advance",
    "attach",
    "scope_add",
    "device_refresh",
    "dpi",
    "display_scaling",
    "work_area_resnap",
    "drain",
    "switch",
    "balloon_visibility",
    "reconcile_sizes",
    "zorder_drain",
    "window_state",
    "resnap_shell",
    "move_drain",
    "timed_window",
    "move_shift",
    "finalize_chain",
    "realign_chain",
    "keyframe_motion",
    "text_scale",
    "text",
    "status_report",
    "scale_notice",
];

/// 観測チャネルが点いているか（席の相を回す前に 1 度だけ呼ぶ）。
#[inline]
pub(crate) fn is_enabled() -> bool {
    tracing::enabled!(target: FRAME_COST_TARGET, tracing::Level::DEBUG)
}

/// 相 1 つずつの区間を刻む計時器。OFF なら [`lap`](Self::lap) は何もしない。
#[derive(Debug)]
pub(crate) struct PhaseLaps {
    last: Option<Instant>,
    per_phase: [u64; 24],
    laps: usize,
}

impl PhaseLaps {
    #[inline]
    pub(crate) fn start(on: bool) -> Self {
        Self {
            last: on.then(Instant::now),
            per_phase: [0; 24],
            laps: 0,
        }
    }

    /// 相 1 つぶんの区間を閉じる。24 を超えた `lap` は配列へ書かない（数だけ進む）。
    #[inline]
    pub(crate) fn lap(&mut self) {
        if let Some(last) = self.last {
            let now = Instant::now();
            if let Some(slot) = self.per_phase.get_mut(self.laps) {
                *slot = now.saturating_duration_since(last).as_nanos() as u64;
            }
            self.laps += 1;
            self.last = Some(now);
        }
    }

    /// 点いていれば相ごとの所要（ns）を返す。
    fn measured(&self) -> Option<&[u64; 24]> {
        self.last.map(|_| &self.per_phase)
    }
}

/// 1 秒の窓の集計器。窓は最初の記録で開き、長さを跨いだ次の記録で閉じる。
#[derive(Debug, Default)]
pub(crate) struct FrameCostWindow {
    t0: Option<Instant>,
    runs: u32,
    per_phase: [u64; 24],
}

impl FrameCostWindow {
    /// 席 1 回ぶんを足し、窓が閉じていれば 1 行を返して窓を開き直す。
    pub(crate) fn record(&mut self, now: Instant, per_phase: &[u64; 24]) -> Option<String> {
        let t0 = *self.t0.get_or_insert(now);
        self.runs += 1;
        for (slot, add) in self.per_phase.iter_mut().zip(per_phase) {
            *slot += add;
        }
        let elapsed = now.saturating_duration_since(t0);
        if elapsed < Duration::from_millis(FRAME_COST_WINDOW_MS) {
            return None;
        }
        let line = format_window_line(elapsed.as_millis() as u64, self.runs, &self.per_phase);
        *self = Self {
            t0: Some(now),
            ..Self::default()
        };
        Some(line)
    }
}

/// 窓 1 つを 1 行へ組む（純関数・`per_phase_ns` は ns、行は µs・フィールドの並びと綴りはここが権威）。
pub(crate) fn format_window_line(t_ms: u64, runs: u32, per_phase_ns: &[u64; 24]) -> String {
    let total = per_phase_ns.iter().sum::<u64>() / 1000;
    let mut line = format!("[frame_cost] kind=window t_ms={t_ms} runs={runs} total_us={total}");
    for (name, ns) in PHASE_NAMES.iter().zip(per_phase_ns) {
        line.push_str(&format!(" {name}_us={}", ns / 1000));
    }
    line
}

thread_local! {
    // 相は UI スレッドの排他の系の中だけで回るので、窓はスレッドに 1 つでよい。
    static WINDOW: RefCell<FrameCostWindow> = RefCell::default();
}

/// 席 1 回ぶんを窓へ足し、窓が閉じたら 1 行出す。OFF の計時器なら何もしない。
pub(crate) fn finish(laps: &PhaseLaps) {
    let Some(per_phase) = laps.measured() else {
        return;
    };
    let line = WINDOW.with(|w| w.borrow_mut().record(Instant::now(), per_phase));
    if let Some(line) = line {
        tracing::debug!(target: FRAME_COST_TARGET, "{line}");
    }
}

#[cfg(test)]
#[path = "phase_cost_tests.rs"]
mod tests;
