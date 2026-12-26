//! ukadoc の一覧のさくらスクリプトの項目が、段の表に抜けなく在るかのテスト。

use super::*;
use areka_parsers::sakura::parse_noted;

const CATALOG: &str = include_str!("../../../doc/ukadoc-coverage/catalog.toml");

/// タグではない見出し。
const NOT_TAGS: &[&str] = &["環境変数の記述例"];

/// 一覧の 1 行の `title`（`\\` と `\"` を戻す）。
fn title(line: &str) -> String {
    let (_, rest) = line.split_once(r#"title = ""#).expect("no title in row");
    let mut chars = rest.chars();
    let mut title = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return title,
            '\\' => title.extend(chars.next()),
            c => title.push(c),
        }
    }
    panic!("unterminated title: {line}");
}

#[test]
fn every_catalog_tag_has_a_tier() {
    let titles: Vec<String> = CATALOG
        .lines()
        .filter(|line| line.contains(r#"page = "list_sakura_script""#))
        .map(title)
        .collect();
    assert!(
        titles.len() >= 300,
        "only {} titles were read from the catalog",
        titles.len()
    );

    let missing: Vec<&String> = titles
        .iter()
        .filter(|title| !NOT_TAGS.contains(&title.as_str()))
        .filter(|title| {
            // 一覧の「(,」は引数を省ける印で、台本の綴りではない。
            let script = title.replace("(,", ",");
            parse_noted(&script).first().and_then(impact_of).is_none()
        })
        .collect();
    assert!(
        missing.is_empty(),
        "catalog titles without a tier (add a row to BOTH \
         crates/areka-runtime/src/impact_table.rs and doc/impact-tiers.md): {missing:#?}"
    );
}
