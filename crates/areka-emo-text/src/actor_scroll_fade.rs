//! 押し出された行の薄れの結線層（押し出しの許しと送りの段の入力）

use std::ops::Range;

use dola::time::TimePoint;

use crate::cursor_tag::CursorWarnGuard;
use crate::layout::{GlyphMetrics, LayoutEngine, VisibleWindow};
use crate::lookahead::TalkLookahead;
use crate::place::PlaceKey;
use crate::region::ScaleContract;
use crate::scroll_fade::PushStep;
use crate::state::TextLayerState;
use crate::viewbox::ScrollPlanner;

use super::super::ResolvedBalloonText;
use super::{BreakMemo, arrange_lines};

/// 見える窓の送りの位置（整数の物理ピクセル・ブロック軸のスカラ）。
pub(super) fn scroll_position(window: &VisibleWindow, contract: &ScaleContract) -> i32 {
    ScrollPlanner::new()
        .resolve_position(window.block_offset, contract)
        .committed
}

/// 時刻 `at` までに現れた字で配置し直したときの自動の送りの位置。状態を引けなければ `None`。
#[allow(clippy::too_many_arguments)]
pub(super) fn position_at(
    state: &TextLayerState,
    lookahead: &mut TalkLookahead,
    cursor_warn: &mut CursorWarnGuard,
    place: &PlaceKey,
    resolved: &ResolvedBalloonText,
    metrics: &dyn GlyphMetrics,
    breaks: &mut BreakMemo,
    contract: &ScaleContract,
    at: TimePoint,
) -> Option<i32> {
    let lines = arrange_lines(
        state,
        lookahead,
        cursor_warn,
        place,
        resolved,
        metrics,
        breaks,
        at,
    )?;
    let window =
        LayoutEngine::visible_window_scaled(&lines, &resolved.region, resolved.mode, contract);
    Some(scroll_position(&window, contract))
}

/// 新しく現れた字（序数 `shown`）の送りの段の表。送りの位置が前のフレームの `before` から今の `current` へ
/// 動いていなければ、または配置が答えを返さなければ `None`。
///
/// `position_at` は塊の時刻までの字で配置し直した送りの位置を返す。最後の塊は `current` を使い、
/// 同じ塊を 2 度は聞かない。
pub(super) fn push_steps(
    times: &[TimePoint],
    shown: Range<usize>,
    before: i32,
    current: i32,
    position_at: impl FnMut(TimePoint) -> Option<i32>,
) -> Option<Vec<PushStep>> {
    if current == before {
        return None;
    }
    let shown_times = times.get(shown.clone())?;
    let groups: Vec<(usize, TimePoint)> = shown_times
        .iter()
        .enumerate()
        .filter(|&(i, t)| i == 0 || shown_times[i - 1] != *t)
        .map(|(i, &t)| (shown.start + i, t))
        .collect();
    let mut known = vec![None; groups.len()];
    *known.last_mut()? = Some(current);
    let mut table = StepTable {
        groups,
        known,
        position_at,
    };
    table.search(before, current).or_else(|| table.each(before))
}

/// 1 フレームの塊と、そのフレームの中で求めた塊の位置。
struct StepTable<F> {
    /// 塊の先頭の字の序数と時刻。
    groups: Vec<(usize, TimePoint)>,
    known: Vec<Option<i32>>,
    position_at: F,
}

impl<F: FnMut(TimePoint) -> Option<i32>> StepTable<F> {
    fn position(&mut self, group: usize) -> Option<i32> {
        if let Some(position) = self.known[group] {
            return Some(position);
        }
        let position = (self.position_at)(self.groups[group].1)?;
        self.known[group] = Some(position);
        Some(position)
    }

    fn step(&self, group: usize, committed: i32) -> PushStep {
        let (ordinal, at) = self.groups[group];
        PushStep {
            ordinal,
            at,
            committed,
        }
    }

    /// 送りの位置が前の段から変わる最初の塊を二分探索で順に求める。自動の送りは字を足しても戻らないので
    /// 境の前後で答えが分かれる。送りが戻る塊を見たか、配置が答えを返さなければ `None`。
    fn search(&mut self, before: i32, current: i32) -> Option<Vec<PushStep>> {
        let direction = (i64::from(current) - i64::from(before)).signum();
        let backward = |from: i32, to: i32| (i64::from(to) - i64::from(from)) * direction < 0;
        let last = self.groups.len() - 1;
        let mut steps = Vec::new();
        let (mut low, mut previous) = (0, before);
        while previous != current {
            let mut high = last;
            while low < high {
                let middle = low + (high - low) / 2;
                let position = self.position(middle)?;
                if backward(previous, position) || backward(position, current) {
                    return None;
                }
                if position == previous {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            previous = self.position(low)?;
            steps.push(self.step(low, previous));
            low += 1;
        }
        Some(steps)
    }

    /// 塊を 1 つずつ配置し直し、送りの位置が変わった塊を段に残す。
    fn each(&mut self, before: i32) -> Option<Vec<PushStep>> {
        let mut steps = Vec::new();
        let mut previous = before;
        for group in 0..self.groups.len() {
            let position = self.position(group)?;
            if position != previous {
                steps.push(self.step(group, position));
                previous = position;
            }
        }
        Some(steps)
    }
}
