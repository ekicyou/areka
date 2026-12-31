//! # state_append — 追記の始まり（`\C`）の適用（純粋層）
//!
//! 前の台詞のうち、追記が始まる時刻までに現れた字だけを残し、続きの字をその直後から足せるように
//! する。切るのは字と、字にそろえた並び（時刻・現れ方・装飾の番号・範囲の列）だけで、装飾の状態と
//! 表・行き先・現れ方の指示・送りの位置・消した回数には触れない。
//! 境目を置く手は、パラレルの流れが続きの行き先を移したときにも使う（[`TextLayerState::pin_arrived_runs`]・`state_reroute.rs`）。

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand};

use super::{ActorTextState, TextItem, TextLayerState};
use crate::inline_marker::MARKER_GLYPH;
use crate::look::StyleId;
use crate::place::PlaceKey;

/// 追記の始まりの合図か。
pub(crate) fn is_append_carrier(command: &CueCommand) -> bool {
    matches!(command.as_command_carrier(), Some((APPEND_TAG_CARRIER, _)))
}

impl TextLayerState {
    /// 追記の始まりを全部の場所へ当てる。スコープごとの切る時刻 `at` より後に現れる字を切り、
    /// ちょうどの字は残す。
    ///
    /// `full` は、届いた内容で始まる区間の全文を場所ごとに答える。境目が持つ残りの字は、
    /// 全文があればそこから、無ければ届いた字から取る。
    pub(crate) fn apply_append<'a>(
        &mut self,
        at: impl Fn(&ActorKey) -> TimePoint,
        full: impl Fn(&PlaceKey) -> Option<&'a ActorTextState>,
    ) {
        for (key, state) in self.actors.iter_mut() {
            let cut = state.start_append(at(&key.actor), full(key));
            if cut > 0 {
                tracing::debug!(actor = %key.actor, place = ?key.place, kept = state.reveal.times.len(), cut, "追記の始まりで、まだ現れていない字を切った");
            }
        }
        self.cuts += 1;
    }

    /// 区間の全文が `old` から `new` に替わって、最後の字に続くひと続きが変わる場所に、`old` の続きを
    /// 持つ境目を置く（届いた字は前の折り返しのまま、後の字はその直後から足せる）。置いたら真。
    /// 全文の無い場所は、届いた字を全文とみなす。
    pub(crate) fn pin_arrived_runs<'a>(
        &mut self,
        old: &BTreeMap<PlaceKey, ActorTextState>,
        new: impl Fn(&PlaceKey, &ActorTextState) -> Option<&'a ActorTextState>,
    ) -> bool {
        let mut pinned = false;
        for (key, state) in self.actors.iter_mut() {
            let (end, glyphs) = (state.items.len(), state.reveal.times.len());
            let old = old.get(key);
            let tail = old.unwrap_or(state).rest_of_run(end, glyphs);
            if tail != new(key, state).unwrap_or(state).rest_of_run(end, glyphs) {
                pinned |= state.push_seam(old, tail);
            }
        }
        pinned
    }

    /// 画面へ見せ終えた字を [`Self::apply_append`] が切らないよう、`at` より後の時刻を `at` に合わせる。
    /// `seen` は、そのスコープをどの時刻まで見せたかを答える（見せていなければ `None`）。
    pub(crate) fn fit_to_seen(
        &mut self,
        at: TimePoint,
        seen: impl Fn(&ActorKey) -> Option<TimePoint>,
    ) {
        for (key, state) in self.actors.iter_mut() {
            let Some(seen) = seen(&key.actor) else {
                continue;
            };
            for t in &mut state.reveal.times {
                if *t > at && *t <= seen {
                    *t = at;
                }
            }
        }
    }
}

impl ActorTextState {
    /// この場所の追記を始め、切った字の数を返す。
    fn start_append(&mut self, at: TimePoint, full: Option<&ActorTextState>) -> usize {
        let keep = self.reveal.visible(at);
        let cut = self.reveal.times.len() - keep;
        let end = self.end_of_glyphs(keep);
        let tail = full.unwrap_or(self).rest_of_run(end, keep);
        if cut > 0 {
            self.items.truncate(end);
            self.glyph_styles.truncate(keep);
            self.reveal.times.truncate(keep);
            self.reveal.on_time.truncate(keep);
            self.reveal.fades.truncate(keep);
            self.trim_spans(keep);
        }
        self.reveal.restart_at = keep;
        // 追記の時刻ちょうどの字は、追記より後ろの `\s` では動かない。
        let kept_at = self.reveal.times.partition_point(|t| *t < at);
        self.reveal.on_time[kept_at..].fill(false);
        self.anchor_end();
        self.push_seam(full, tail);
        cut
    }

    /// 最後の項目が字なら、全文 `full` の続き `tail` を持つ境目を置く。置いたら真。
    pub(super) fn push_seam(
        &mut self,
        full: Option<&ActorTextState>,
        mut tail: Vec<(Arc<str>, StyleId)>,
    ) -> bool {
        if !matches!(self.items.last(), Some(TextItem::Glyph { .. })) {
            return false;
        }
        // 全文だけが持つ見た目の番号は、この後に足す字が別の見た目に使う。自分の表へ登録し直す。
        if let Some(full) = full {
            for (_, id) in &mut tail {
                *id = self.adopt_style(&full.styles, *id);
            }
        }
        self.items.push(TextItem::Seam { tail: tail.into() });
        true
    }

    /// 字を `keep` 個残すときの項目の数（`keep` 番目の字の位置。無ければ全部）。
    pub(super) fn end_of_glyphs(&self, keep: usize) -> usize {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, TextItem::Glyph { .. }))
            .nth(keep)
            .map_or(self.items.len(), |(i, _)| i)
    }

    /// 項目 `item`（字なら通し番号 `glyph`）から、ひと続きが終わるまでの字。
    pub(super) fn rest_of_run(&self, item: usize, glyph: usize) -> Vec<(Arc<str>, StyleId)> {
        let mut styles = self.glyph_styles.iter().skip(glyph);
        let mut rest = Vec::new();
        for item in self.items.iter().skip(item) {
            match item {
                TextItem::Glyph { text } => {
                    rest.extend(styles.next().map(|&id| (text.clone(), id)));
                }
                TextItem::Seam { tail } => {
                    rest.extend(tail.iter().cloned());
                    break;
                }
                TextItem::LineBreak { .. } | TextItem::CursorMove { .. } => break,
            }
        }
        rest
    }

    /// 範囲の列を、字を `keep` 個残した後の並びに合わせる（項目を切った後に呼ぶ）。
    fn trim_spans(&mut self, keep: usize) {
        let left = self
            .choices
            .partition_point(|span| span.glyph_range.start < keep);
        self.choices.truncate(left);
        self.settled = self.settled.min(left);
        for span in &mut self.choices {
            if span.glyph_range.end <= keep {
                continue;
            }
            span.glyph_range.end = keep;
            if span.kind == super::SpanKind::Anchor {
                span.label = self
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        TextItem::Glyph { text } => Some(&**text),
                        _ => None,
                    })
                    .skip(span.glyph_range.start)
                    .filter(|text| *text != MARKER_GLYPH)
                    .collect();
            }
        }
    }
}
