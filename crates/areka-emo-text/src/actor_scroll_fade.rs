//! 押し出された行の薄れの結線層（押し出しの許しと送りの段の入力）

use std::ops::Range;

use dola::time::{TimePoint, TimeSpan};

use crate::cursor_tag::CursorWarnGuard;
use crate::layout::{GlyphMetrics, LayoutEngine, VisibleWindow};
use crate::lookahead::TalkLookahead;
use crate::place::PlaceKey;
use crate::region::ScaleContract;
use crate::reveal_fade::RevealMode;
use crate::scroll_fade::{PushPermit, PushStep, ScrollOutFrame};
use crate::state::TextLayerState;
use crate::viewbox::ScrollPlanner;

use super::super::{ActorRender, ResolvedBalloonText};
use super::{BreakMemo, FrameMemo, arrange_lines};

/// 配置の覚えを取り出す前に控える、前のフレームの事実。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PreviousFrame {
    pub visible: usize,
    pub clears: u64,
    pub same_input: bool,
}

pub(super) fn previous(
    memo: Option<&FrameMemo>,
    input: &ResolvedBalloonText,
) -> Option<PreviousFrame> {
    memo.map(|memo| PreviousFrame {
        visible: memo.key.visible,
        clears: memo.key.clears,
        same_input: memo.input == *input,
    })
}

/// 全部の放しと押し出しの許しを決める、1 フレームの事実。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Facts {
    /// 場所の押し出しの薄れの長さ（無効なら `None`）。
    pub length: Option<TimeSpan>,
    pub previous: Option<PreviousFrame>,
    pub visible: usize,
    pub clears: u64,
    /// 提示の始めに手動の位置が在ったか。
    pub manual: bool,
    /// 描き手の消去の要求が立っているか。
    pub cleared: bool,
}

impl Facts {
    /// 台帳の行を全部このフレームで消すか（消去の要求・手動の位置・置き直し）。
    pub(super) fn drop_all(&self) -> bool {
        self.cleared
            || self.manual
            || self
                .previous
                .is_some_and(|p| !p.same_input || p.clears != self.clears)
    }

    /// 押し出しを薄れさせてよいなら（前のフレームの見える字の数, 薄れの長さ）。送りの位置が動いたかは段の表が見る。
    pub(super) fn permit(&self) -> Option<(usize, TimeSpan)> {
        let previous = self.previous?;
        let length = self.length?;
        (previous.same_input
            && previous.clears == self.clears
            && self.visible > previous.visible
            && !self.manual)
            .then_some((previous.visible, length))
    }
}

/// 1 フレームの入力を組み、行の節の同期へ渡す。場所の薄れが無効で台帳も空なら何もしない。
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(
    state: &TextLayerState,
    lookahead: &mut TalkLookahead,
    cursor_warn: &mut CursorWarnGuard,
    render: &mut ActorRender,
    place: &PlaceKey,
    resolved: &ResolvedBalloonText,
    contract: &ScaleContract,
    previous: Option<PreviousFrame>,
    key_visible: usize,
    key_clears: u64,
    manual_at_start: bool,
    window: &VisibleWindow,
    frame_now: TimePoint,
) {
    let length = match resolved.scroll_out {
        RevealMode::Fade(length) => Some(length),
        RevealMode::Instant => None,
    };
    if length.is_none() && !render.surface.lines_mut().is_fading() {
        return;
    }
    let Some(times) = state.place_state(place).map(|s| s.reveal().times()) else {
        return;
    };
    let facts = Facts {
        length,
        previous,
        visible: key_visible,
        clears: key_clears,
        manual: manual_at_start,
        cleared: render.executor.clear_requested(),
    };
    let before = render.executor.scroll_state().committed;
    let push = facts.permit().and_then(|(shown_before, length)| {
        let steps = push_steps(
            times,
            shown_before..key_visible,
            before,
            scroll_position(window, contract),
            |at| {
                position_at(
                    state,
                    lookahead,
                    cursor_warn,
                    place,
                    resolved,
                    &render.metrics,
                    &mut render.break_memo,
                    contract,
                    at,
                )
            },
        )?;
        Some(PushPermit {
            first_visible_line: window.first_visible_line,
            before,
            steps,
            length,
        })
    });
    let size = render.surface.size();
    let lines = render.surface.lines_mut();
    lines.retime_fades(|ordinal| times.get(ordinal).copied());
    lines.set_scroll_out(ScrollOutFrame {
        frame_now,
        mode: resolved.mode,
        size,
        drop_all: facts.drop_all(),
        push,
    });
}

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
