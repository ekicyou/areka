//! アンカーの見た目の決め（台本の指定による上書き）。

use crate::color::{ChoiceMarkerOverride, ColorWords, MarkerItem, MarkerOverride, MarkerSet, Rgb};

/// アンカーの 3 つの状態の印の上書き（空が既定）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AnchorMarkerOverride {
    /// 選択中（`anchor…`）。
    pub selected: MarkerOverride,
    /// 非選択中（`anchornotselect…`）。
    pub not_selected: MarkerOverride,
    /// 訪問済み（`anchorvisited…`）。
    pub visited: MarkerOverride,
    /// `\f[anchor.font.color]`。
    pub font: Option<Rgb>,
}

/// 台本の印の上書きの一式（選択肢とアンカー）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerOverrides {
    /// 選択肢の上書き。
    pub choice: ChoiceMarkerOverride,
    /// アンカーの上書き。
    pub anchor: AnchorMarkerOverride,
}

impl MarkerOverrides {
    /// `\f` の 1 件を入れる。`cursor*` の 12 個と `anchor*` の 19 個のキーでなければ `None`。
    pub fn apply(
        &mut self,
        key: &str,
        values: &[&str],
        words: &ColorWords,
    ) -> Option<Result<MarkerSet, &'static str>> {
        if key == "anchor.font.color" {
            let mut over = MarkerOverride {
                font: self.anchor.font,
                ..Default::default()
            };
            let result = over.set(MarkerItem::Font, values, words);
            self.anchor.font = over.font;
            return Some(result);
        }
        let (state, suffix) = if let Some(suffix) = key.strip_prefix("anchornotselect") {
            (&mut self.anchor.not_selected, suffix)
        } else if let Some(suffix) = key.strip_prefix("anchorvisited") {
            (&mut self.anchor.visited, suffix)
        } else if let Some(suffix) = key.strip_prefix("anchor") {
            (&mut self.anchor.selected, suffix)
        } else {
            return self.choice.apply(key, values, words);
        };
        let item = MarkerItem::of_suffix(suffix)?;
        Some(state.set(item, values, words))
    }
}

#[cfg(test)]
#[path = "anchor_look_tests.rs"]
mod tests;
