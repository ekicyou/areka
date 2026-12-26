//! MCP の道具の一覧と、影響の段の文書の道具の表がずれていないかのテスト。

use std::collections::BTreeSet;

use super::*;

#[test]
fn the_document_table_names_every_tool() {
    let document = include_str!("../../../../doc/impact-tiers.md");
    let table = document
        .split_once("<!-- impact-tools:begin -->")
        .and_then(|(_, rest)| rest.split_once("<!-- impact-tools:end -->"))
        .expect("the impact-tools markers")
        .0;
    let mut written = BTreeSet::new();
    // 表の頭の 2 行（見出しと区切り）は読まない。1 つの道具は場合ごとに複数の行を持てる。
    for line in table.lines().filter(|l| l.starts_with('|')).skip(2) {
        let mut cells = line.split('|').skip(1).map(str::trim);
        let tier = cells.next().expect(line);
        assert!(
            ["高", "中", "低", "台本による"].contains(&tier),
            "unknown tier: {line}"
        );
        written.insert(cells.next().expect(line).trim_matches('`').to_owned());
    }
    let coded: BTreeSet<_> = all_specs().into_iter().map(|spec| spec.name).collect();
    assert!(!written.is_empty(), "the impact-tools table has no rows");
    let document_only: Vec<_> = written.difference(&coded).collect();
    let code_only: Vec<_> = coded.difference(&written).collect();
    assert!(
        document_only.is_empty() && code_only.is_empty(),
        "only in doc/impact-tiers.md: {document_only:?}\nonly in all_specs(): {code_only:?}"
    );
}
