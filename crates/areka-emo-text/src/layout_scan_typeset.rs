//! 禁則の計画に従う配置の腕（`layout::scan` の子）: 字を置くか・行を送ってから置くか・表示しないかを決める。

use std::sync::Arc;

use super::super::segment_advance_sum;
use super::{PositionedGlyph, Scan};
use crate::kinsoku::traits_of;
use crate::look::StyleId;
use crate::typeset_plan::TypesetPlan;

/// 今の字の扱い。
pub(super) enum Placement {
    /// 今の行に置く。
    Stay,
    /// 行を送ってから置く。
    Feed,
    /// 表示しない（切れ目の空白）。
    Drop,
}

impl Placement {
    fn feed_if(feed: bool) -> Placement {
        if feed {
            Placement::Feed
        } else {
            Placement::Stay
        }
    }
}

impl Scan<'_, '_> {
    /// 送り幅 `advance` の今の字 `text` の扱いを、文節・単位・1 字の順に決める
    /// （文節か単位が入るときは、残りの字を先決めする）。
    pub(super) fn typeset_placement(
        &mut self,
        plan: &TypesetPlan,
        text: &str,
        advance: f32,
    ) -> Placement {
        if self.seg_remaining > 0 {
            self.seg_remaining -= 1;
            return Placement::Stay;
        }
        let limit = self.soft.min(self.hard);
        let can_feed = !self.current.is_empty();
        self.line_full &= can_feed;
        if plan.drop_spaces && traits_of(text).is_space() {
            self.line_full |= can_feed && self.inline_pos + advance > limit;
            return if self.line_full {
                Placement::Drop
            } else {
                Placement::Stay
            };
        }
        let line_full = std::mem::take(&mut self.line_full);
        let start = if line_full {
            self.inline_start
        } else {
            self.inline_pos
        };
        let unit = plan.unit_at(self.placed);
        for block in [plan.phrase_at(self.placed), unit].into_iter().flatten() {
            let feed = if self.far_end(block.body, start) <= limit {
                line_full
            } else if can_feed && self.far_end(block.body, self.inline_start) <= limit {
                true
            } else {
                continue;
            };
            self.seg_remaining = block.body - 1;
            return Placement::feed_if(feed);
        }
        let starts_on_new_line = unit.is_some_and(|u| !u.run);
        let over = self.inline_pos + advance > limit;
        Placement::feed_if(can_feed && (line_full || starts_on_new_line || over))
    }

    /// 今の字を、空文字・送り幅 0 の字として行末に足す（通し番号だけ進め、行の丈には数えない）。
    pub(super) fn push_unshown(&mut self, style: StyleId) {
        self.current.push(PositionedGlyph {
            text: Arc::default(),
            inline_pos: self.inline_pos,
            advance: 0.0,
            style,
        });
        self.placed += 1;
    }

    /// 今の字から `len` 字を `start` から置いたときの遠端（配置と同じ順の足し算）。
    fn far_end(&self, len: usize, start: f32) -> f32 {
        segment_advance_sum(
            &self.items[self.item_cursor..],
            len,
            self.placed,
            start,
            self.font_height,
            self.metrics,
            self.styles.as_ref(),
        )
    }
}
