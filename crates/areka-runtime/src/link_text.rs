//! リンクの行き先と、コピーする文字列の決め方（純粋）。

use std::collections::HashSet;

use areka_emo_text::actor::ChoiceHitRow;
use areka_emo_text::state::SpanKind;
use areka_kanade::script_body;

use crate::link_destination::{Target, link_destinations, strip_prefix_ci};

/// 引数の値を行き先とみなす前置き（大文字小文字を区別しない）。
const TARGET_PREFIXES: [&str; 4] = ["http://", "https://", "file:///", "mailto:"];

/// リンクの行き先。書かれた綴りのまま、重なりを除いて順に返す。無ければ空。
///
/// 選択肢の ID が台本なら、中の開く系のタグの行き先（名前で開くフォルダを除く）。
/// それが無ければ、ID・引数のうち URL の前置きで始まる値。アンカーの ID は台本として読まない。
pub fn link_targets(kind: SpanKind, id: &str, references: &[String]) -> Vec<String> {
    let script = match kind {
        SpanKind::Choice => script_body(id),
        SpanKind::Anchor => None,
    };
    let mut targets: Vec<String> = script
        .map(link_destinations)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !matches!(d.target, Target::NamedFolder { .. }))
        .map(|d| d.written)
        .collect();
    if targets.is_empty() {
        targets = std::iter::once(id)
            .chain(references.iter().map(String::as_str))
            .filter(|v| {
                TARGET_PREFIXES
                    .iter()
                    .any(|p| strip_prefix_ci(v, p).is_some())
            })
            .map(str::to_owned)
            .collect();
    }
    let mut seen = HashSet::new();
    targets.retain(|t| seen.insert(t.clone()));
    targets
}

/// コピーの候補。行き先が無ければ題。題も空か空白だけなら空。
pub fn copy_candidates(row: &ChoiceHitRow) -> Vec<String> {
    let targets = link_targets(row.kind, &row.id, &row.references);
    if targets.is_empty() && !row.label.trim().is_empty() {
        return vec![row.label.clone()];
    }
    targets
}

#[cfg(test)]
#[path = "link_text_tests.rs"]
mod tests;
