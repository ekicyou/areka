//! 許す値の表の行ごとに、今の値を上限と比べる。

use std::cmp::Ordering;

use crate::limits::{ClassFilter, LimitRow, LimitTable, Metric};
use crate::modules::NameIndex;
use crate::report::{CrateRow, ItemRow, Report};

/// 今の値と上限の比べ方の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 上限を超えた。
    Over,
    /// 上限を下げられる。
    Lower,
    /// 上限と同じ。
    Met,
}

/// 表の行 1 つの結果。`in_source` は、行が名指す項目・束・木が今のソースに在るか。
#[derive(Debug)]
pub struct RowResult<'a> {
    pub row: &'a LimitRow,
    pub now: u64,
    pub verdict: Verdict,
    pub in_source: bool,
}

/// 表の行を全部、表の順に比べる。
pub fn judge<'a>(report: &Report, names: &NameIndex, table: &'a LimitTable) -> Vec<RowResult<'a>> {
    let judged = table.rows.iter().map(|row| {
        let (now, in_source) = look_up(report, names, &row.metric);
        let verdict = match now.cmp(&row.max) {
            Ordering::Greater => Verdict::Over,
            Ordering::Less => Verdict::Lower,
            Ordering::Equal => Verdict::Met,
        };
        RowResult {
            row,
            now,
            verdict,
            in_source,
        }
    });
    judged.collect()
}

/// 今の値と、名指す物が今のソースに在るか。
fn look_up(report: &Report, names: &NameIndex, metric: &Metric) -> (u64, bool) {
    match metric {
        Metric::InternalDeps { crate_name } => {
            let number = |row: &CrateRow| row.internal_deps.len() as u64;
            (over_crates(report, crate_name.as_deref(), number), true)
        }
        Metric::RedundantDeps { crate_name } => {
            let number = |row: &CrateRow| row.redundant_deps.len() as u64;
            (over_crates(report, crate_name.as_deref(), number), true)
        }
        Metric::DepLevel { crate_name } => {
            let level = over_crates(report, Some(crate_name), |row| row.dep_level);
            (level, true)
        }
        Metric::DepEdge { from, to, kind } => {
            // 依存が無いのは守れている状態なので、無くても知らせない。
            let mut rows = report.dependencies.iter();
            let found =
                rows.any(|row| row.from == *from && row.to == *to && row.kinds.contains(kind));
            (u64::from(found), true)
        }
        Metric::Reexports { crate_name, class } => {
            let number = |row: &CrateRow| match class {
                ClassFilter::Prod => row.reexports.prod,
                ClassFilter::Test => row.reexports.test,
                ClassFilter::All => row.reexports.prod + row.reexports.test,
            };
            (over_crates(report, crate_name.as_deref(), number), true)
        }
        Metric::NonOwnerRoutes { owner, item, class } => {
            let rows = report.items.iter();
            let rows: Vec<&ItemRow> = rows
                .filter(|row| row.owner == *owner && row.name == *item)
                .collect();
            let now = rows.iter().map(|row| non_owner_routes(row, *class)).sum();
            // 生成したソースの項目は、名前がソースに無くても、引く道があれば在る。
            (now, !rows.is_empty() || names.contains(owner, item))
        }
        Metric::Hooks {
            crate_name: Some(crate_name),
            bundle: Some(bundle),
        } => {
            let rows = report.hook_bundles.iter();
            let rows = rows.filter(|row| row.crate_name == *crate_name && row.name == *bundle);
            let now = rows.map(|row| row.hooks.len() as u64).sum();
            (now, names.contains(crate_name, bundle))
        }
        Metric::Hooks { crate_name, .. } => {
            let hooks = over_crates(report, crate_name.as_deref(), |row| row.hooks);
            (hooks, true)
        }
        Metric::TestTreeLines { tree: None } => (report.totals.test_tree_lines, true),
        Metric::TestTreeLines {
            tree: Some((crate_name, folder)),
        } => {
            let mut rows = report.test_trees.iter();
            let row = rows.find(|row| row.crate_name == *crate_name && row.folder == *folder);
            (row.map_or(0, |row| row.lines), row.is_some())
        }
        Metric::SrcRootFiles { crate_name } => {
            let files = over_crates(report, Some(crate_name), |row| row.src_root.total);
            (files, true)
        }
    }
}

/// クレートの行の数。名前が無ければ全部のクレートの和。
fn over_crates(report: &Report, name: Option<&str>, number: impl Fn(&CrateRow) -> u64) -> u64 {
    let rows = report.crates.iter();
    rows.filter(|row| name.is_none_or(|name| row.name == name))
        .map(number)
        .sum()
}

fn non_owner_routes(item: &ItemRow, class: ClassFilter) -> u64 {
    match class {
        ClassFilter::Prod => item.routes_non_owner.prod,
        ClassFilter::Test => item.routes_non_owner.test,
        // 本番とテストの両方が引く道を、2 度数えない。
        ClassFilter::All => item.routes.iter().filter(|route| !route.from_owner).count() as u64,
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
