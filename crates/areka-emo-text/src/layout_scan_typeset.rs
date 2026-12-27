//! 禁則の計画に従う配置の腕（`layout::scan` の子）: 字を置くか・行を送ってから置くか・表示しないかを決める。

use std::sync::Arc;

use super::super::{UnitExtent, unit_extent};
use super::{PositionedGlyph, Scan};
use crate::kinsoku::traits_of;
use crate::look::StyleId;
use crate::typeset_plan::{TypesetPlan, Unit};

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
        let can_feed = !self.current.is_empty();
        self.line_full &= can_feed;
        if plan.drop_spaces && traits_of(text).is_space() {
            self.line_full |= can_feed && self.inline_pos + advance > self.limit();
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
            let feed = if self.block_fits(block, start) {
                line_full
            } else if can_feed && self.block_fits(block, self.inline_start) {
                true
            } else {
                continue;
            };
            self.seg_remaining = block.body - 1;
            return Placement::feed_if(feed);
        }
        let starts_on_new_line = unit.is_some_and(|u| !u.run);
        let glyph = UnitExtent {
            before_last: self.inline_pos,
            end: self.inline_pos + advance,
        };
        let over = !self.fits(glyph, plan.may_hang(self.placed));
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

    /// 行を分ける位置（折り返し基準と絶対上限の近い方）。
    fn limit(&self) -> f32 {
        self.soft.min(self.hard)
    }

    /// 遠端が行に入るか。`hang` なら、最後の 1 字だけは絶対上限まで許す。
    fn fits(&self, extent: UnitExtent, hang: bool) -> bool {
        extent.end <= self.limit()
            || hang && extent.before_last <= self.limit() && extent.end <= self.hard
    }

    /// 今の字で始まる `block` が、`start` から置いて行に入るか（配置と同じ順の足し算で測る）。
    fn block_fits(&self, block: Unit, start: f32) -> bool {
        let extent = unit_extent(
            &self.items[self.item_cursor..],
            block.body,
            self.placed,
            start,
            self.font_height,
            self.metrics,
            self.styles.as_ref(),
        );
        self.fits(extent, block.hang)
    }
}
