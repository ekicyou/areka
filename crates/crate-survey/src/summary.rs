//! 端末へ出す要約の文。

use crate::ascii::to_ascii;
use crate::gate::{RowResult, Verdict};
use crate::report::Report;

const NAME_WIDTH: usize = 22;
const MIN_NUMBER_WIDTH: usize = 9;

/// 計測の要約。前の値との差が在るときだけ `before` と `diff` の欄を出す。
pub fn render_measure(report: &Report, detail: &str) -> String {
    let entries = report.totals.entries();
    let mut header = vec!["now"];
    let mut rows: Vec<Vec<String>> = entries.map(|(_, now)| vec![now.to_string()]).into();
    let mut counts = "no baseline".to_owned();
    if let Some(diff) = &report.diff {
        header.extend(["before", "diff"]);
        for (row, total) in rows.iter_mut().zip(&diff.totals) {
            row.extend([total.before.to_string(), total.change.to_string()]);
        }
        counts = format!(
            "{} changed, {} added, {} removed, {} moved",
            diff.changed.len(),
            diff.added.len(),
            diff.removed.len(),
            diff.moved.len()
        );
    }
    // 大きい数でも、隣の欄との間に空白を 1 つ残す。
    let widths: Vec<usize> = (0..header.len())
        .map(|column| {
            let longest = rows.iter().map(|row| row[column].len()).max();
            MIN_NUMBER_WIDTH.max(longest.unwrap_or(0) + 1)
        })
        .collect();
    let line = |name: &str, cells: &mut dyn Iterator<Item = &str>| {
        let cells: String = (cells.zip(&widths))
            .map(|(cell, &width)| format!("{cell:>width$}"))
            .collect();
        format!("{name:<NAME_WIDTH$}{cells}\n")
    };

    let mut text = format!("crate-survey: format {}\n", report.format_version);
    text += &line("metric", &mut header.iter().copied());
    for ((name, _), row) in entries.iter().zip(&rows) {
        text += &line(name, &mut row.iter().map(String::as_str));
    }
    text += &format!("diff entries: {counts}\ndetail: {detail}\n");
    to_ascii(&text)
}

/// 門の結果。超えた行・下げられる行・名前がソースに無い行の順に、中は表の順で並べる。
pub fn render_gate(results: &[RowResult<'_>]) -> String {
    let mut text = String::new();
    let mut list = |label: &str, belongs: fn(&RowResult<'_>) -> bool| {
        let rows: Vec<_> = results.iter().filter(|result| belongs(result)).collect();
        for result in &rows {
            let metric = &result.row.metric;
            text += &format!("{label:<6} {}", metric.name());
            for (key, value) in metric.keys() {
                text += &format!(" {key}={value}");
            }
            text += &format!(" max={} now={}\n", result.row.max, result.now);
        }
        rows.len()
    };
    let over = list("OVER", |result| result.verdict == Verdict::Over);
    let lower = list("LOWER", |result| result.verdict == Verdict::Lower);
    let absent = list("ABSENT", |result| !result.in_source);
    let limits = results.len();
    text += &format!(
        "gate: {limits} limits, {over} over, {lower} can be lowered, {absent} not in source\n"
    );
    to_ascii(&text)
}

#[cfg(test)]
#[path = "summary_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "summary_gate_tests.rs"]
mod gate_tests;
