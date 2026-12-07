//! 決めた並びにエイリアスを付ける内側の口の決定論テスト。
//!
//! 環境変数と記憶は値で渡す（プロセスの環境変数は触らない）。フォルダは
//! `TempPath::under_target`（ワークツリーの `target\` の下）に掘る。

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use areka_ghost::BasewareRoot;
use log_capture_kit::capture;
use std::path::PathBuf;
use temp_path_kit::TempPath;

fn resolved_with_root(root: &Path) -> ResolvedRoots {
    std::fs::create_dir_all(root.join("ghost")).unwrap();
    ResolvedRoots {
        roots: areka_ghost::BasewareRoots::new(vec![BasewareRoot::new(root.to_path_buf())]),
        origin: RootsOrigin::Memory,
        status: vec![RootStatus {
            dir: root.to_path_buf(),
            found: true,
        }],
        skipped: Vec::new(),
        memory_fell_back: false,
    }
}

fn put_ghost(dir: &Path) {
    let master = dir.join(r"ghost\master");
    std::fs::create_dir_all(&master).unwrap();
    std::fs::write(master.join("descript.txt"), "charset,UTF-8\r\nname,dev\r\n").unwrap();
}

fn put_balloon(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("descript.txt"), "charset,UTF-8\r\nname,bal\r\n").unwrap();
}

fn real(dir: &Path) -> PathBuf {
    let real = std::fs::canonicalize(dir).unwrap();
    let s = real.to_str().unwrap();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(s))
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

#[test]
fn memory_tables_become_the_alias_layer_of_the_decided_roots() {
    let tmp = TempPath::under_target("alias-read-memory");
    let ghost = tmp.path().join(r"work\emo2");
    let balloon = tmp.path().join(r"work\mybal");
    put_ghost(&ghost);
    put_balloon(&balloon);
    let resolved = resolved_with_root(&tmp.path().join("root"));

    let ((), events) = capture(|| {
        let out = attach_aliases(
            resolved.clone(),
            [None, None, None],
            [Some(s(&ghost)), Some(s(&balloon)), Some(String::new())],
        );
        assert_eq!(out.roots.aliases().ghosts, vec![real(&ghost)]);
        assert_eq!(out.roots.aliases().balloons, vec![real(&balloon)]);
        assert!(out.roots.aliases().shells.is_empty());
        assert_eq!(out.roots.roots(), resolved.roots.roots());
        assert_eq!(out.status, resolved.status);
    });
    let tables = events_named(&events, "alias_table");
    assert_eq!(tables.len(), 3);
    assert!(tables.iter().all(|e| e.level == tracing::Level::INFO));
    assert_eq!(tables[0].field_str("kind"), Some("ghost"));
    assert_eq!(tables[0].field_str("origin"), Some("memory"));
    assert_eq!(tables[0].field_str("var"), Some("areka.alias.ghost"));
    assert_eq!(tables[0].field("rows"), Some("1"));
    assert_eq!(tables[2].field("rows"), Some("0"));
}

#[test]
fn env_kind_ignores_memory_even_when_empty() {
    let tmp = TempPath::under_target("alias-read-env");
    let ghost = tmp.path().join(r"work\emo2");
    let balloon = tmp.path().join(r"work\mybal");
    put_ghost(&ghost);
    put_balloon(&balloon);
    let resolved = resolved_with_root(&tmp.path().join("root"));

    let ((), events) = capture(|| {
        let out = attach_aliases(
            resolved,
            [Some(OsString::new()), Some(balloon.clone().into()), None],
            [Some(s(&ghost)), Some(String::new()), None],
        );
        assert!(out.roots.aliases().ghosts.is_empty());
        assert_eq!(out.roots.aliases().balloons, vec![real(&balloon)]);
    });
    let tables = events_named(&events, "alias_table");
    assert_eq!(tables[0].field_str("origin"), Some("env"));
    assert_eq!(tables[0].field_str("var"), Some("AREKA_ALIAS_GHOST"));
    assert_eq!(tables[0].field("rows"), Some("0"));
    assert_eq!(tables[1].field_str("origin"), Some("env"));
    assert_eq!(tables[1].field_str("var"), Some("AREKA_ALIAS_BALLOON"));
    assert_eq!(tables[2].field_str("origin"), Some("memory"));
}

#[test]
fn skipped_rows_and_unusable_dirs_leave_the_usable_rows() {
    let tmp = TempPath::under_target("alias-read-skip");
    let ok = tmp.path().join(r"work\emo2");
    let missing = tmp.path().join(r"work\gone");
    let bare = tmp.path().join(r"work\bare");
    put_ghost(&ok);
    std::fs::create_dir_all(&bare).unwrap();
    let resolved = resolved_with_root(&tmp.path().join("root"));
    let table = [
        r"relative\dir".to_string(),
        s(&missing),
        s(&bare),
        s(&ok),
        s(&ok),
    ]
    .join("|");

    let ((), events) = capture(|| {
        let out = attach_aliases(resolved, [None, None, None], [Some(table), None, None]);
        assert_eq!(out.roots.aliases().ghosts, vec![real(&ok)]);
    });
    let skipped = events_named(&events, "alias_row_skipped");
    assert!(skipped.iter().all(|e| e.level == tracing::Level::WARN));
    let reasons: Vec<_> = skipped.iter().map(|e| e.field_str("reason")).collect();
    assert_eq!(reasons, vec![Some("relative"), Some("duplicate")]);
    let unusable = events_named(&events, "alias_unusable");
    assert!(unusable.iter().all(|e| e.level == tracing::Level::WARN));
    let reasons: Vec<_> = unusable.iter().map(|e| e.field_str("reason")).collect();
    assert_eq!(reasons, vec![Some("missing"), Some("no_descript")]);
    assert_eq!(unusable[0].field_str("name"), Some("gone"));
}
