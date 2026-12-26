//! `check_script` の段の行——読みの列から、演技を超えるタグの影響の段を台本の順に並べる。

use areka_mcp::tools::check_script::ImpactLine;
use areka_parsers::sakura::Read;
use areka_runtime::impact_table::{Impact, impact_of};
use areka_sakura::strict::CharCursor;

/// 読みの列から、中か高のタグの行を台本の順に作る。
pub(super) fn impact_lines(script: &str, reads: &[Read]) -> Vec<ImpactLine> {
    let mut cursor = CharCursor::new(script);
    reads
        .iter()
        .filter_map(|read| {
            let impact = impact_of(read).filter(|impact| *impact >= Impact::Medium)?;
            let place = cursor.place(read.span.clone());
            Some(ImpactLine {
                impact: impact.as_str(),
                start: place.start,
                end: place.end,
                text: place.text,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "check_script_impact_tests.rs"]
mod tests;
