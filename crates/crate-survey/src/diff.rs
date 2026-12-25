//! 前の値との差。前と今を「区分と鍵 → 名前の付いた数」の表に写して比べる。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::error::Category;

use crate::modules::Class;
use crate::report::{
    Diff, DiffChange, DiffEntry, DiffMove, DiffTotal, FORMAT_VERSION, ItemRow, Report,
};
use crate::workspace::DepKind;

/// 並びが、差の一覧の区分の順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Crate,
    Dependency,
    Reexport,
    Item,
    Route,
    HookBundle,
    TestTree,
}

impl Section {
    fn name(self) -> String {
        let name = match self {
            Self::Crate => "crate",
            Self::Dependency => "dependency",
            Self::Reexport => "reexport",
            Self::Item => "item",
            Self::Route => "route",
            Self::HookBundle => "hook_bundle",
            Self::TestTree => "test_tree",
        };
        name.to_owned()
    }
}

type Key = (Section, Vec<String>);

struct Entry {
    place: Option<Place>,
    /// 名前と並びは区分と鍵だけで決まる。
    numbers: Vec<(&'static str, u64)>,
}

/// 移りうる物の置き場。
struct Place {
    module: String,
    /// モジュールの道を外した鍵。
    rest: Vec<String>,
}

/// 残った物の鍵と、置き場のモジュール。
type Left<'t> = BTreeMap<(Section, &'t [String]), Vec<(&'t Key, &'t str)>>;

#[derive(Default)]
struct Table(BTreeMap<Key, Entry>);

impl Table {
    /// 同じ鍵の行は数を足す。
    fn add(
        &mut self,
        section: Section,
        key: &[&str],
        place: Option<Place>,
        numbers: &[(&'static str, u64)],
    ) {
        let entry = (self.0.entry((section, owned(key)))).or_insert_with(|| Entry {
            place,
            numbers: numbers.iter().map(|&(name, _)| (name, 0)).collect(),
        });
        for ((_, sum), (_, number)) in entry.numbers.iter_mut().zip(numbers) {
            *sum += number;
        }
    }

    /// `other` に無い移りうる物を、モジュールの道を外した鍵ごとに集める。
    fn left_from(&self, other: &Self) -> Left<'_> {
        let mut left = Left::new();
        for (key, entry) in &self.0 {
            if let Some(place) = &entry.place
                && !other.0.contains_key(key)
            {
                let rest = (key.0, place.rest.as_slice());
                left.entry(rest)
                    .or_default()
                    .push((key, place.module.as_str()));
            }
        }
        left
    }
}

/// 前と今を比べる。
pub fn compare(before: &Report, after: &Report) -> Diff {
    let totals = (before.totals.entries().into_iter())
        .zip(after.totals.entries())
        .map(|((name, before), (_, after))| DiffTotal {
            name: name.to_owned(),
            before,
            after,
            change: after as i64 - before as i64,
        })
        .collect();
    let (mut before, after) = (table(before), table(after));
    let (moved, new_keys) = pair_moves(&before, &after);
    before.0 = (before.0.into_iter())
        .map(|(key, entry)| (current_key(key, &new_keys), entry))
        .collect();

    let mut changed = Vec::new();
    for ((section, key), old) in &before.0 {
        let Some(new) = after.0.get(&(*section, key.clone())) else {
            continue;
        };
        for (&(field, before), &(_, after)) in old.numbers.iter().zip(&new.numbers) {
            if before != after {
                changed.push(DiffChange {
                    section: section.name(),
                    key: key.clone(),
                    field: field.to_owned(),
                    before,
                    after,
                });
            }
        }
    }
    Diff {
        totals,
        changed,
        added: only_in(&after, &before),
        removed: only_in(&before, &after),
        moved,
    }
}

/// 片方だけに残った物を 1 対 1 で組み、移った物の一覧と、前の鍵から今の鍵への対応を返す。
fn pair_moves(before: &Table, after: &Table) -> (Vec<DiffMove>, BTreeMap<Key, Key>) {
    let mut moved = Vec::new();
    let mut new_keys = BTreeMap::new();
    let added = after.left_from(before);
    for (rest, old) in before.left_from(after) {
        let new = added.get(&rest).map_or(&[][..], Vec::as_slice);
        if let (&[(old_key, from)], &[(new_key, to)]) = (old.as_slice(), new) {
            moved.push(DiffMove {
                section: rest.0.name(),
                key: rest.1.to_vec(),
                from: from.to_owned(),
                to: to.to_owned(),
            });
            new_keys.insert(old_key.clone(), new_key.clone());
        }
    }
    (moved, new_keys)
}

/// 前の表の鍵を、移った先の鍵に直す。道の鍵は、項目の部分だけを直す。
fn current_key(key: Key, new_keys: &BTreeMap<Key, Key>) -> Key {
    let (section, mut parts) = key;
    if section == Section::Route {
        let item = (Section::Item, vec![parts[0].clone()]);
        if let Some((_, new_item)) = new_keys.get(&item) {
            parts[0].clone_from(&new_item[0]);
        }
        return (section, parts);
    }
    let key = (section, parts);
    new_keys.get(&key).cloned().unwrap_or(key)
}

fn only_in(table: &Table, other: &Table) -> Vec<DiffEntry> {
    let missing = table.0.keys().filter(|key| !other.0.contains_key(key));
    missing
        .map(|(section, key)| DiffEntry {
            section: section.name(),
            key: key.clone(),
        })
        .collect()
}

fn table(report: &Report) -> Table {
    let mut table = Table::default();
    for row in &report.crates {
        table.add(
            Section::Crate,
            &[&row.name],
            None,
            &[
                ("dep_level", row.dep_level),
                ("internal_deps", row.internal_deps.len() as u64),
                ("redundant_deps", row.redundant_deps.len() as u64),
                ("reexports_prod", row.reexports.prod),
                ("reexports_test", row.reexports.test),
                ("hooks", row.hooks),
                ("src_root_total", row.src_root.total),
                ("src_root_prod", row.src_root.prod),
                ("src_root_test", row.src_root.test),
            ],
        );
    }
    for row in &report.dependencies {
        for &kind in &row.kinds {
            let numbers = [
                ("redundant", u64::from(row.redundant)),
                ("files_prod", row.files_prod),
                ("files_test", row.files_test),
            ];
            // 重複は通常の依存だけで決まるので、ほかの種類の行には出さない。
            let numbers = &numbers[usize::from(kind != DepKind::Normal)..];
            let key = [row.from.as_str(), &row.to, kind_name(kind)];
            table.add(Section::Dependency, &key, None, numbers);
        }
    }
    for row in &report.reexports {
        let exported_as = if row.glob {
            format!("{}::*", row.route)
        } else {
            row.exported_as.clone()
        };
        let class = match row.class {
            Class::Prod => "prod",
            Class::Test => "test",
        };
        table.add(
            Section::Reexport,
            &[&row.crate_name, &row.module, &exported_as, class],
            Some(Place {
                module: row.module.clone(),
                rest: owned(&[&row.crate_name, &exported_as, class]),
            }),
            &[("count", 1)],
        );
    }
    for row in &report.items {
        table.add(
            Section::Item,
            &[&row.item],
            Some(Place {
                module: item_module(row).to_owned(),
                rest: owned(&[&row.owner, &row.name]),
            }),
            &[
                ("routes_owner_prod", row.routes_owner.prod),
                ("routes_owner_test", row.routes_owner.test),
                ("routes_non_owner_prod", row.routes_non_owner.prod),
                ("routes_non_owner_test", row.routes_non_owner.test),
            ],
        );
        for route in &row.routes {
            table.add(
                Section::Route,
                &[&row.item, &route.route],
                None,
                &[
                    ("files_prod", route.files_prod),
                    ("files_test", route.files_test),
                ],
            );
        }
    }
    for row in &report.hook_bundles {
        table.add(
            Section::HookBundle,
            &[&row.crate_name, &row.module, &row.name],
            Some(Place {
                module: row.module.clone(),
                rest: owned(&[&row.crate_name, &row.name]),
            }),
            &[("hooks", row.hooks.len() as u64)],
        );
    }
    for row in &report.test_trees {
        table.add(
            Section::TestTree,
            &[&row.crate_name, &row.folder],
            None,
            &[("files", row.files), ("lines", row.lines)],
        );
    }
    table
}

fn owned(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|&part| part.to_owned()).collect()
}

fn kind_name(kind: DepKind) -> &'static str {
    match kind {
        DepKind::Normal => "normal",
        DepKind::Dev => "dev",
        DepKind::Build => "build",
        DepKind::Optional => "optional",
    }
}

fn item_module(row: &ItemRow) -> &str {
    (row.item.strip_prefix(&row.owner))
        .and_then(|rest| rest.strip_suffix(&row.name))
        .unwrap_or_default()
        .trim_matches(':')
}

/// 前の細部のファイルを読む。先に版だけを見て、違えば残りを読まない。失敗の理由は英語の ASCII。
pub fn parse_baseline(text: &str) -> Result<Report, String> {
    #[derive(Deserialize)]
    struct Version {
        format_version: u64,
    }

    // `serde_json` の文はファイルの中身を写すので、場所だけを使う。
    let place = |error: &serde_json::Error| {
        let (line, column) = (error.line(), error.column());
        format!("line {line} column {column}")
    };
    let version: Version = serde_json::from_str(text).map_err(|error| match error.classify() {
        Category::Data => "format_version is missing or not a whole number".to_owned(),
        _ => format!("not valid JSON at {}", place(&error)),
    })?;
    if version.format_version != u64::from(FORMAT_VERSION) {
        return Err(format!(
            "format version {} is not supported (expected {FORMAT_VERSION})",
            version.format_version
        ));
    }
    Report::from_json(text).map_err(|error| {
        format!(
            "unexpected content for format version {FORMAT_VERSION} at {}",
            place(&error)
        )
    })
}

#[cfg(test)]
#[path = "diff_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "diff_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "diff_moved_tests.rs"]
mod moved_tests;

#[cfg(test)]
#[path = "diff_baseline_tests.rs"]
mod baseline_tests;
