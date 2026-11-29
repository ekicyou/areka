//! alias.txt の読み手（`parse_alias_file`）と別名の差し込み（`Shell::prepend_aliases`）の単体テスト。

use super::{AliasKey, AliasOwner, DefRef, ShellIssue, SurfaceAlias, parse, parse_alias_file};

fn alias(owner: u32, key: &str, ids: &[u32]) -> SurfaceAlias {
    SurfaceAlias {
        key: AliasKey::new(key.to_string()),
        ids: ids.to_vec(),
        owner: AliasOwner::Character(owner),
    }
}

#[test]
fn reads_only_character_alias_braces() {
    let text = "\
charset,UTF-8
descript
{
animation-sort,descend
}
sakura.surface.alias
{
笑顔,[5,6]
}
surface0
{
element0,overlay,surface0.png,0,0
name,通常
}
surface.append0
{
element1,overlay,a.png,0,0
}
kero.surface.alias
{
怒り,[10]
}
name,浮いた行
";
    let file = parse_alias_file(text);
    assert_eq!(
        file.aliases,
        vec![alias(0, "笑顔", &[5, 6]), alias(1, "怒り", &[10])]
    );
    assert!(file.issues.is_empty());
}

#[test]
fn returns_breaks_and_unreadable_numbers_in_order() {
    let text = "\
}
sakura.surface.alias
{
笑顔,[5,x]
}
kero.surface.alias
{
怒り,[10]
";
    let file = parse_alias_file(text);
    assert_eq!(file.aliases, vec![alias(0, "笑顔", &[5])]);
    assert_eq!(
        file.issues,
        vec![
            ShellIssue::StrayBrace { line: 1 },
            ShellIssue::UnreadableNumber {
                heading: "sakura.surface.alias".to_string(),
                text: "x".to_string(),
            },
            ShellIssue::UnclosedAtEnd {
                heading: "kero.surface.alias".to_string(),
                line: 6,
            },
        ]
    );
}

#[test]
fn prepend_puts_aliases_first_and_keeps_old_refs() {
    let mut shell = parse(
        "\
surface0
{
element0,overlay,surface0.png,0,0
}
sakura.surface.alias
{
笑顔,[0]
}
",
    );
    let before: Vec<SurfaceAlias> = alias_targets(&shell);
    let added = vec![alias(0, "笑顔", &[7]), alias(1, "怒り", &[8])];

    shell.prepend_aliases(added.clone());

    assert_eq!(&shell.aliases[..2], &added[..]);
    assert_eq!(
        &shell.definitions[..3],
        &[DefRef::Alias(0), DefRef::Alias(1), DefRef::Surface(0)]
    );
    assert_eq!(alias_targets(&shell)[2..], before[..]);
}

#[test]
fn prepend_of_nothing_changes_nothing() {
    let mut shell = parse("sakura.surface.alias\n{\n笑顔,[0]\n}\n");
    let before = shell.clone();
    shell.prepend_aliases(Vec::new());
    assert_eq!(shell, before);
}

/// 定義の流れの `DefRef::Alias` が指す別名を流れの順に並べる。
fn alias_targets(shell: &super::Shell) -> Vec<SurfaceAlias> {
    shell
        .definitions
        .iter()
        .filter_map(|def| match *def {
            DefRef::Alias(i) => Some(shell.aliases[i].clone()),
            _ => None,
        })
        .collect()
}
