//! エイリアスの表の読みと書く前の検査の決定論テスト。
//!
//! 入力はすべて値で注入する（プロセスの環境変数は触らない）。実在するフォルダは
//! `TempPath::under_target`（ワークツリーの `target\` の下）に掘る。

use super::*;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use temp_path_kit::TempPath;

fn memory_only(ghost: &str, balloon: &str, shell: &str) -> DecodedAliases {
    decode_aliases(
        [None, None, None],
        [
            Some(ghost.to_string()),
            Some(balloon.to_string()),
            Some(shell.to_string()),
        ],
    )
}

fn reasons(skipped: &[AliasSkip]) -> Vec<(String, &'static str)> {
    skipped
        .iter()
        .map(|s| match s {
            AliasSkip::Unreadable { row, reason, .. } => (row.clone(), *reason),
            AliasSkip::Duplicate { row, .. } => (row.clone(), "duplicate"),
        })
        .collect()
}

#[test]
fn specs_pair_each_kind_with_its_key_and_env() {
    let pairs: Vec<_> = ALIAS_SPECS.iter().map(|s| (s.kind, s.key, s.env)).collect();
    assert_eq!(
        pairs,
        vec![
            (AliasKind::Ghost, "areka.alias.ghost", "AREKA_ALIAS_GHOST"),
            (
                AliasKind::Balloon,
                "areka.alias.balloon",
                "AREKA_ALIAS_BALLOON"
            ),
            (AliasKind::Shell, "areka.alias.shell", "AREKA_ALIAS_SHELL"),
        ]
    );
}

#[test]
fn rows_split_by_bar_keep_table_order() {
    let d = memory_only(
        r"D:\repos\emo2|D:\repos\other\",
        r"D:\repos\mybal",
        r"emo2>D:\repos\emo2-shell\master|other>D:\s\master",
    );
    assert_eq!(
        d.aliases.ghosts,
        vec![
            PathBuf::from(r"D:\repos\emo2"),
            PathBuf::from(r"D:\repos\other\")
        ]
    );
    assert_eq!(d.aliases.balloons, vec![PathBuf::from(r"D:\repos\mybal")]);
    assert_eq!(
        d.aliases.shells,
        vec![
            ShellAlias {
                ghost: "emo2".into(),
                dir: PathBuf::from(r"D:\repos\emo2-shell\master"),
            },
            ShellAlias {
                ghost: "other".into(),
                dir: PathBuf::from(r"D:\s\master"),
            },
        ]
    );
    assert!(d.skipped.is_empty());
    assert_eq!(
        d.origins.map(|o| (o.kind, o.from_env, o.rows)),
        [
            (AliasKind::Ghost, false, 2),
            (AliasKind::Balloon, false, 1),
            (AliasKind::Shell, false, 2),
        ]
    );
}

#[test]
fn empty_or_absent_value_is_zero_rows() {
    let d = decode_aliases([None, None, None], [Some(String::new()), None, None]);
    assert_eq!(d.aliases, Aliases::default());
    assert!(d.skipped.is_empty());
    assert!(d.origins.iter().all(|o| o.rows == 0 && !o.from_env));
}

#[test]
fn unreadable_rows_are_skipped_with_reason_words() {
    let d = memory_only(r"D:\ok||repos\rel|D:\a?b|D:\|D:\x\..|D:\tab	x", "", "");
    assert_eq!(d.aliases.ghosts, vec![PathBuf::from(r"D:\ok")]);
    assert_eq!(
        reasons(&d.skipped),
        vec![
            (String::new(), "empty"),
            (r"repos\rel".into(), "relative"),
            (r"D:\a?b".into(), "invalid"),
            (r"D:\".into(), "no_name"),
            (r"D:\x\..".into(), "no_name"),
            ("D:\\tab\tx".into(), "invalid"),
        ]
    );
    assert!(d.skipped.iter().all(|s| matches!(
        s,
        AliasSkip::Unreadable {
            kind: AliasKind::Ghost,
            ..
        }
    )));
}

#[test]
fn shell_rows_need_a_ghost_folder_name_before_the_arrow() {
    let d = memory_only(
        "",
        "",
        r"D:\s\master|>D:\s\master|a\b>D:\s\master|emo2>repos\rel|emo2>D:\|emo2>D:\a>b|emo2>D:\ok",
    );
    assert_eq!(
        d.aliases.shells,
        vec![ShellAlias {
            ghost: "emo2".into(),
            dir: PathBuf::from(r"D:\ok"),
        }]
    );
    assert_eq!(
        reasons(&d.skipped),
        vec![
            (r"D:\s\master".into(), "invalid"),
            (r">D:\s\master".into(), "invalid"),
            (r"a\b>D:\s\master".into(), "invalid"),
            (r"emo2>repos\rel".into(), "relative"),
            (r"emo2>D:\".into(), "no_name"),
            (r"emo2>D:\a>b".into(), "invalid"),
        ]
    );
}

#[test]
fn later_row_with_same_name_is_a_duplicate_case_insensitively() {
    let d = memory_only(
        r"D:\a\Emo2|D:\b\emo2|D:\c\other",
        "",
        r"emo2>D:\s\master|EMO2>D:\t\Master|other>D:\t\master",
    );
    assert_eq!(
        d.aliases.ghosts,
        vec![PathBuf::from(r"D:\a\Emo2"), PathBuf::from(r"D:\c\other")]
    );
    assert_eq!(d.aliases.shells.len(), 2);
    assert_eq!(
        d.skipped,
        vec![
            AliasSkip::Duplicate {
                kind: AliasKind::Ghost,
                name: "emo2".into(),
                row: r"D:\b\emo2".into(),
                kept: PathBuf::from(r"D:\a\Emo2"),
            },
            AliasSkip::Duplicate {
                kind: AliasKind::Shell,
                name: "Master".into(),
                row: r"EMO2>D:\t\Master".into(),
                kept: PathBuf::from(r"D:\s\master"),
            },
        ]
    );
}

#[test]
fn env_replaces_memory_per_kind_even_when_empty() {
    let d = decode_aliases(
        [
            Some(OsString::from(r"D:\env\g")),
            Some(OsString::new()),
            None,
        ],
        [
            Some(r"D:\mem\g".into()),
            Some(r"D:\mem\b".into()),
            Some(r"emo2>D:\mem\s".into()),
        ],
    );
    assert_eq!(d.aliases.ghosts, vec![PathBuf::from(r"D:\env\g")]);
    assert!(d.aliases.balloons.is_empty());
    assert_eq!(d.aliases.shells[0].dir, PathBuf::from(r"D:\mem\s"));
    assert_eq!(
        d.origins.map(|o| (o.from_env, o.rows)),
        [(true, 1), (true, 0), (false, 1)]
    );
}

#[test]
fn env_row_that_is_not_utf8_is_skipped_alone() {
    let mut wide: Vec<u16> = r"D:\ok|".encode_utf16().collect();
    wide.extend([b'D' as u16, b':' as u16, b'\\' as u16, 0xD800, b'|' as u16]);
    wide.extend(r"D:\also".encode_utf16());
    let d = decode_aliases(
        [Some(OsString::from_wide(&wide)), None, None],
        [None, None, None],
    );
    assert_eq!(
        d.aliases.ghosts,
        vec![PathBuf::from(r"D:\ok"), PathBuf::from(r"D:\also")]
    );
    assert_eq!(d.skipped.len(), 1);
    assert!(matches!(
        &d.skipped[0],
        AliasSkip::Unreadable { kind: AliasKind::Ghost, reason: "invalid", row } if row.starts_with(r"D:\")
    ));
    assert_eq!(d.origins[0].rows, 3);
}

#[test]
fn check_for_write_accepts_existing_folders() {
    let tmp = TempPath::under_target("alias-check-ok");
    let dir = tmp.path().join("emo2");
    std::fs::create_dir_all(&dir).unwrap();
    let value = dir.to_str().unwrap().to_string();
    assert_eq!(check_for_write(AliasKind::Ghost, &value), Ok(()));
    assert_eq!(
        check_for_write(AliasKind::Shell, &format!("emo2>{value}")),
        Ok(())
    );
    assert_eq!(check_for_write(AliasKind::Balloon, ""), Ok(()));
}

#[test]
fn check_for_write_refuses_skipped_and_missing_rows_in_table_order() {
    let tmp = TempPath::under_target("alias-check-refuse");
    let dir = tmp.path().join("emo2");
    std::fs::create_dir_all(&dir).unwrap();
    let ok = dir.to_str().unwrap().to_string();
    let missing = tmp.path().join("gone").to_str().unwrap().to_string();
    let value = format!(r"{missing}|repos\rel|{ok}|{ok}\");
    let refusals = check_for_write(AliasKind::Ghost, &value).unwrap_err();
    assert_eq!(
        refusals,
        vec![
            RowRefusal {
                row: missing,
                reason: "missing",
            },
            RowRefusal {
                row: r"repos\rel".into(),
                reason: "relative",
            },
            RowRefusal {
                row: format!(r"{ok}\"),
                reason: "duplicate",
            },
        ]
    );
}
