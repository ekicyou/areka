//! typeset_plan — 禁則とぶら下げの折り返しの計画（字の列から単位と文節の列を作る・純粋層）。

use std::ops::Range;

use crate::kinsoku::{CharTraits, is_hanging_mark, may_break, traits_of};
use crate::state::TextItem;
use crate::wrap::{HangingPunctuation, LineBreakRule, Typesetting, WrapMode};

/// 折り返しの計画を決める設定の組（計画を覚えるときの鍵）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TypesetRule {
    /// 折り返しの単位（1 字ずつか、文節か）。
    pub wrap: WrapMode,
    /// 禁則とぶら下げの値。
    pub typesetting: Typesetting,
}

/// 切れ目から次の切れ目までの、ひとまとまりに置く字。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Unit {
    /// 先頭の字の通し番号。
    pub(crate) start: usize,
    /// 末尾の空白を除いた字数（つなぎ目で切られた残りの字も数える。0 は空白だけの単位）。
    pub(crate) body: usize,
    /// `body` の最後の字をぶら下げてよいか。
    pub(crate) hang: bool,
    /// `body` に英数字の並びの字があるか。
    pub(crate) run: bool,
}

/// 単位と文節の列（どちらも `start` の狭義の昇順）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypesetPlan {
    phrases: Vec<Unit>,
    units: Vec<Unit>,
    /// 切れ目の空白を表示しないか。
    pub(crate) drop_spaces: bool,
}

/// 字の列と設定から、単位と文節の列を作る（同じ入力なら同じ計画になる）。
pub fn typeset_plan(items: &[TextItem], rule: TypesetRule) -> TypesetPlan {
    let anywhere = rule.typesetting.line_break == LineBreakRule::Anywhere;
    let mut plan = TypesetPlan {
        phrases: Vec::new(),
        units: Vec::new(),
        drop_spaces: !anywhere,
    };
    let mut items = items.iter();
    let mut start = 0;
    while !items.as_slice().is_empty() {
        let run = collect_run(&mut items, start);
        let end = run.traits.len();
        let mut from = 0;
        for at in 1..=end {
            if at < end && !anywhere && !may_break(&run.traits, at, rule.typesetting.line_break) {
                continue;
            }
            if from < run.placed {
                plan.units.push(run.unit(from..at, rule.typesetting));
            }
            from = at;
        }
        start += run.placed;
    }
    plan
}

/// 改行・カーソル指定・つなぎ目で区切られた、ひと続きの字（つなぎ目で切られた残りの字を含む）。
struct GlyphRun<'a> {
    /// 先頭の字の通し番号。
    start: usize,
    /// 通し番号を持つ字の数（後ろの残りの字は持たない）。
    placed: usize,
    clusters: Vec<&'a str>,
    traits: Vec<CharTraits>,
}

/// 次のひと続きを取り出し、項目を字の分類へ写す（項目の種類ごとの扱いを決める唯一の場所）。
fn collect_run<'a>(items: &mut std::slice::Iter<'a, TextItem>, start: usize) -> GlyphRun<'a> {
    let mut clusters: Vec<&str> = Vec::new();
    let mut tail: &[_] = &[];
    for item in items {
        match item {
            TextItem::Glyph { text } => clusters.push(text),
            TextItem::LineBreak { .. } | TextItem::CursorMove { .. } => break,
            TextItem::Seam { tail: rest } => {
                tail = rest;
                break;
            }
        }
    }
    let placed = clusters.len();
    clusters.extend(tail.iter().map(|(text, _)| &**text));
    let traits = clusters.iter().map(|c| traits_of(c)).collect();
    GlyphRun {
        start,
        placed,
        clusters,
        traits,
    }
}

impl GlyphRun<'_> {
    fn unit(&self, range: Range<usize>, typesetting: Typesetting) -> Unit {
        let traits = &self.traits[range.clone()];
        let body = if typesetting.line_break == LineBreakRule::Anywhere {
            traits.len()
        } else {
            traits
                .iter()
                .rposition(|t| !t.is_space())
                .map_or(0, |last| last + 1)
        };
        Unit {
            start: self.start + range.start,
            body,
            hang: typesetting.hanging == HangingPunctuation::AllowEnd
                && body > 0
                && is_hanging_mark(self.clusters[range.start + body - 1]),
            run: traits[..body].iter().any(|t| t.in_run()),
        }
    }
}

impl TypesetPlan {
    /// `serial` の字で始まる文節。
    pub(crate) fn phrase_at(&self, serial: usize) -> Option<Unit> {
        starting_at(&self.phrases, serial)
    }

    /// `serial` の字で始まる単位。
    pub(crate) fn unit_at(&self, serial: usize) -> Option<Unit> {
        starting_at(&self.units, serial)
    }

    /// `serial` の字をぶら下げてよいか（ぶら下げてよい単位の、空白を除いた最後の字か）。
    pub(crate) fn may_hang(&self, serial: usize) -> bool {
        // つなぎ目で切られた単位の終わりは、次の単位の番号と重なりうる。`serial` を持つのは
        // `serial` 以前で始まる最後の単位である。
        let after = self.units.partition_point(|u| u.start <= serial);
        after > 0 && {
            let unit = self.units[after - 1];
            unit.hang && unit.start + unit.body == serial + 1
        }
    }
}

fn starting_at(units: &[Unit], serial: usize) -> Option<Unit> {
    let at = units.binary_search_by_key(&serial, |u| u.start).ok()?;
    Some(units[at])
}

#[cfg(test)]
#[path = "typeset_plan_tests.rs"]
mod tests;
