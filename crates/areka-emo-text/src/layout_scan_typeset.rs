//! 禁則の計画に従う配置の腕（`layout::scan` の子）: 字の手前で行を送るかを、文節・単位・1 字の順に決める。

use super::super::segment_advance_sum;
use super::Scan;
use crate::typeset_plan::TypesetPlan;

impl Scan<'_, '_> {
    /// 送り幅 `advance` の今の字の手前で行を送るか（文節か単位が入るときは、残りの字を先決めする）。
    pub(super) fn typeset_feed(&mut self, plan: &TypesetPlan, advance: f32) -> bool {
        if self.seg_remaining > 0 {
            self.seg_remaining -= 1;
            return false;
        }
        let limit = self.soft.min(self.hard);
        let can_feed = !self.current.is_empty();
        // 空白だけの単位は測る字を持たないので、1 字ずつ置く。
        let unit = plan.unit_at(self.placed).filter(|u| u.body > 0);
        for block in [plan.phrase_at(self.placed), unit].into_iter().flatten() {
            let feed = if self.far_end(block.body, self.inline_pos) <= limit {
                false
            } else if can_feed && self.far_end(block.body, self.inline_start) <= limit {
                true
            } else {
                continue;
            };
            self.seg_remaining = block.body - 1;
            return feed;
        }
        let starts_on_new_line = unit.is_some_and(|u| !u.run);
        can_feed && (starts_on_new_line || self.inline_pos + advance > limit)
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
