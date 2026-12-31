//! パラレルの流れの `\s` で行き先が替わったとき、まだ現れていない字を新しい行き先へ移す（純粋層）。
//!
//! 残る字と移る字の分かれ目は、主のトークが同じ時刻に書いた `\s` と同じ。移る字の時刻は変えない。

use areka_sakura::cluster::clusters;
use dola::TimePoint;
use dola::cue::ActorKey;

use super::{ActorTextState, ChoiceSpan, RevealSchedule, SpanKind, TextItem, TextLayerState};
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::RevealMode;

impl RevealSchedule {
    /// 時刻 `at` の `\s` より前に在る字の数。ちょうど `at` に現れる最後の字は、時刻どおりに 1 字ずつ現れる塊の字なら
    /// 後ろに在る。ほかのちょうどの字は、合図が `\s` より前に在るので、前に在る。
    fn before(&self, at: TimePoint) -> usize {
        let shown = self.visible(at);
        let behind = shown > 0 && self.on_time[shown - 1] && self.times[shown - 1] == at;
        shown - usize::from(behind)
    }
}

impl TextLayerState {
    /// 場所に、時刻 `at` の `\s` より後ろの字が在るか。
    pub(crate) fn has_rest_after(&self, place: &PlaceKey, at: TimePoint) -> bool {
        self.actors
            .get(place)
            .is_some_and(|state| state.reveal.before(at) < state.reveal.times.len())
    }

    /// 時刻 `at` の `\s` より後ろの字を、場所 `from` から今の行き先へ移す。`full` は今の行き先の区間の全文
    /// （もう在る字の後ろに置く境目の続きを取る）。
    pub(crate) fn move_rest(
        &mut self,
        actor: &ActorKey,
        from: &TextPlace,
        at: TimePoint,
        full: Option<&ActorTextState>,
    ) {
        let [from, to] = [from.clone(), self.destination(actor)].map(|place| PlaceKey {
            actor: actor.clone(),
            place,
        });
        let Some(state) = self.actors.get_mut(&from) else {
            return;
        };
        let mut source = std::mem::take(state);
        let keep = source.reveal.before(at);
        let moved = source.reveal.times.len() - keep;
        self.place_entry(&to).take_rest(&mut source, keep, full);
        *self.place_entry(&from) = source;
        self.cuts += 1;
        tracing::debug!(actor = %actor, from = ?from.place, to = ?to.place, kept = keep, moved, "流れの \\s で、まだ現れていない字を新しい行き先へ移した");
    }
}

impl ActorTextState {
    /// `from` の `keep` 番目から後ろの字を、項目・時刻・現れ方・範囲・見た目ごと自分の後ろへ移す。
    fn take_rest(&mut self, from: &mut ActorTextState, keep: usize, full: Option<&ActorTextState>) {
        let tail = full
            .unwrap_or(self)
            .rest_of_run(self.items.len(), self.reveal.times.len());
        self.push_seam(full, tail);

        let base = self.reveal.times.len();
        let rest = from.items.split_off(from.end_of_glyphs(keep));
        self.items.extend(
            rest.into_iter()
                .filter(|item| !matches!(item, TextItem::Seam { .. })),
        );
        from.reveal.move_to(keep, &mut self.reveal);

        let written = from.decor.look_to_push(from.anchor_is_open()).into_owned();
        self.take_spans(from, keep, base);
        // 今の見た目で足された字は、こちらの場所の今の見た目で足し直す（箱の既定の見た目に従う）。
        let current = self.intern_current_look();
        for id in from.glyph_styles.split_off(keep) {
            let look = from.styles.resolve(id, &from.look_layers().default);
            let id = if *look == written {
                current
            } else {
                self.adopt_look(look)
            };
            self.glyph_styles.push(id);
        }
    }

    /// `keep` より後ろの範囲を、字 `keep` が `base` へ移る分だけずらして移す。分かれ目をまたぐ範囲は両方に残す。
    /// 元の場所の今の印の上書きを持つ範囲は、字の見た目と同じく、こちらの場所の今の上書きに替える。上書きは種類ごとの
    /// 欄だけを比べる（丸ごと比べると、足した後に書いたほかの種類の指定で、移る範囲の印が変わる）。
    fn take_spans(&mut self, from: &mut ActorTextState, keep: usize, base: usize) {
        let first = from.choices.partition_point(|s| s.glyph_range.start < keep);
        let open = from.anchor_open;
        let was_settled = from.settled;
        let written = from.current_look().marker;
        let current = self.current_look().marker;
        let mut moved: Vec<(usize, ChoiceSpan)> = Vec::new();
        for (i, span) in from.choices[..first].iter_mut().enumerate() {
            if span.glyph_range.end > keep {
                let mut rest = span.clone();
                rest.glyph_range.start = keep;
                span.glyph_range.end = keep;
                moved.push((i, rest));
            }
        }
        moved.extend((first..).zip(from.choices.split_off(first)));
        from.settled = was_settled.min(first);
        for (i, mut span) in moved {
            span.glyph_range =
                span.glyph_range.start - keep + base..span.glyph_range.end - keep + base;
            match span.kind {
                SpanKind::Choice if span.marker.choice == written.choice => {
                    span.marker.choice = current.choice;
                }
                SpanKind::Anchor if span.marker.anchor == written.anchor => {
                    span.marker.anchor = current.anchor;
                }
                SpanKind::Choice | SpanKind::Anchor => {}
            }
            let at = self.place_span(span, i < was_settled);
            if open == Some(i) {
                from.anchor_open = None;
                self.anchor_open = Some(at);
            }
        }
    }

    /// 範囲を足し、その添字を返す。行って戻った続きなら、前に残した範囲へつなぐ。
    fn place_span(&mut self, mut span: ChoiceSpan, settled: bool) -> usize {
        let before = self.choices.iter().position(|s| {
            s.glyph_range.end == span.glyph_range.start
                && (s.kind, &s.id, &s.references) == (span.kind, &span.id, &span.references)
                && match s.kind {
                    SpanKind::Choice => is_rest_of_choice(s, &span),
                    SpanKind::Anchor => s.marker.anchor == span.marker.anchor,
                }
        });
        if let Some(i) = before {
            self.choices[i].glyph_range.end = span.glyph_range.end;
            self.choices[i].label = span.label;
            return i;
        }
        span.ordinal = self.choices.len();
        if settled && self.settled == span.ordinal {
            self.settled += 1;
        }
        self.choices.push(span);
        self.choices.len() - 1
    }
}

/// `rest` が、途中で切れた選択肢 `kept` の続きか。題の字がもうそろっている（題が空のときも）なら、同じ ID の別の
/// 選択肢である。
fn is_rest_of_choice(kept: &ChoiceSpan, rest: &ChoiceSpan) -> bool {
    kept.label == rest.label
        && !kept.glyph_range.is_empty()
        && kept.glyph_range.len() + rest.glyph_range.len() <= clusters(&kept.label).count()
}

impl RevealSchedule {
    /// 字 `keep` から後ろの時刻と現れ方を `to` の後ろへ移す。
    fn move_to(&mut self, keep: usize, to: &mut RevealSchedule) {
        for i in keep..self.times.len() {
            let directive = if i < self.fades.opaque_until {
                Some(RevealMode::default())
            } else {
                self.fades.directive_at(i)
            };
            to.push_directive(1, directive);
            to.times.push(self.times[i]);
        }
        self.times.truncate(keep);
        self.fades.truncate(keep);
        to.on_time.extend(self.on_time.drain(keep..));
    }
}
