//! 見本のクレートの入口を数え、行を 1 行ずつの文にする部品。

use super::{Entries, count};
use crate::modules::Class;
use crate::report::{ClassCounts, ItemRow, ReexportRow, UndecidedRow};
use crate::resolve::Resolver;
use crate::resolve::test_support::{Crate, load};

pub const TALK: Crate<'_> = (
    "talk",
    "",
    &[(
        "src/lib.rs",
        "pub struct TalkId; pub mod path { pub struct Place; pub struct Other; } pub enum Kind { A }",
    )],
);
pub const ON_TALK: &str = "talk = { path = \"../talk\" }\n";
pub const ON_SAKURA: &str = "sakura = { path = \"../sakura\" }\n";

pub fn entries(crates: &[Crate<'_>]) -> Entries {
    let loaded = load(crates);
    let tree = loaded.build().unwrap();
    count(&tree, &Resolver::new(&tree))
}

/// `talk`、その上の `sakura`、両方に依存する `last` を数える。
pub fn entries_through(sakura: &str, last: &[(&str, &str)]) -> Entries {
    let on_both = format!("{ON_TALK}{ON_SAKURA}");
    entries(&[
        TALK,
        ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
        ("last", &on_both, last),
    ])
}

/// 形は `クレート::モジュール 道 名前 > 出す名前 = 項目 定義の形 区分`。
pub fn reexports(entries: &Entries) -> Vec<String> {
    entries.reexports.iter().map(reexport).collect()
}

fn reexport(row: &ReexportRow) -> String {
    let at = [row.crate_name.as_str(), &row.module].join("::");
    let kind = row.definition.map(|definition| format!("{definition:?}"));
    format!(
        "{at} {} {} > {} = {} {} {}",
        row.route,
        row.name,
        row.exported_as,
        row.item.as_deref().unwrap_or("?"),
        kind.as_deref().unwrap_or("?"),
        class(row.class),
    )
}

/// 項目の行の後に、道の行を並べる。
///
/// 項目は `項目 = 持ち主から始まる道の数 / 持ち主でない道の数`、道は `  道 = ファイルの数` で、
/// 数は `本番+テスト`。持ち主から始まる道には `*` を付ける。
pub fn items(entries: &Entries) -> Vec<String> {
    entries.items.iter().flat_map(item).collect()
}

fn item(row: &ItemRow) -> Vec<String> {
    let pair = |counts: &ClassCounts| format!("{}+{}", counts.prod, counts.test);
    let (own, other) = (pair(&row.routes_owner), pair(&row.routes_non_owner));
    let mut lines = vec![format!("{} = {own} / {other}", row.item)];
    lines.extend(row.routes.iter().map(|route| {
        let mark = if route.from_owner { "*" } else { "" };
        let (prod, test) = (route.files_prod, route.files_test);
        format!("  {}{mark} = {prod}+{test}", route.route)
    }));
    lines
}

/// 形は `ファイル:行 use の道 理由 区分`。
pub fn undecided(entries: &Entries) -> Vec<String> {
    let line = |row: &UndecidedRow| {
        let place = format!("{}:{}", row.file, row.line);
        let class = class(row.class);
        format!("{place} {} {:?} {class}", row.use_path, row.reason)
    };
    entries.undecided.iter().map(line).collect()
}

fn class(class: Class) -> &'static str {
    match class {
        Class::Prod => "prod",
        Class::Test => "test",
    }
}
