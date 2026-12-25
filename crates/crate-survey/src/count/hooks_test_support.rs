//! 見本のクレートの口を数え、束を 1 行ずつの文にする部品。

use super::{Hooks, count};
use crate::resolve::Resolver;
use crate::resolve::test_support::{Crate, load};

pub fn hooks(crates: &[Crate<'_>]) -> Hooks {
    let loaded = load(crates);
    let tree = loaded.build().unwrap();
    count(&tree, &Resolver::new(&tree))
}

/// 形は `クレート::モジュール 構造体 = 口の名前`。
pub fn bundles(hooks: &Hooks) -> Vec<String> {
    let rows = hooks.bundles.iter();
    rows.map(|row| {
        let at = [row.crate_name.as_str(), &row.module].join("::");
        format!("{at} {} = {}", row.name, row.hooks.join(" "))
    })
    .collect()
}

/// `before` の後に、型ごとに 1 つのフィールドを持つ構造体を書き、口になる型を返す。
fn hook_types<'a>(others: &[Crate<'_>], before: &str, types: &[&'a str]) -> Vec<&'a str> {
    let fields: String = types.iter().map(|ty| format!("{ty}, ")).collect();
    let text = format!("{before} #[derive(Resource)] struct Probe<'a, F>({fields});");
    let on_others: String = (others.iter())
        .map(|(name, ..)| format!("{name} = {{ path = \"../{name}\" }}\n"))
        .collect();
    let files = [("src/lib.rs", text.as_str())];
    let mut crates = others.to_vec();
    crates.push(("last", &on_others, &files));
    let found = hooks(&crates);
    let names = found.bundles.iter().flat_map(|row| &row.hooks);
    names
        .map(|name| types[name.parse::<usize>().unwrap()])
        .collect()
}

/// `yes` の型は全部口になり、`no` の型は 1 つも口にならない。
#[track_caller]
pub fn assert_types(others: &[Crate<'_>], before: &str, yes: &[&str], no: &[&str]) {
    let all = [yes, no].concat();
    assert_eq!(hook_types(others, before, &all), yes);
}
