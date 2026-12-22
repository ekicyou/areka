//! シェルの識別子の 3 段・記憶のフォルダ名・記憶の置き場・かぶりの決定論テスト。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::{ShellId, ShellIdClash, ShellIdSource, memory_folder, shell_id, shell_id_clashes};
use super::{shell_memory_root, shell_tier};
use crate::catalog::BasewareRoot;
use crate::catalog::test_support::{catalog_warns, hold_exclusive, put, put_ghost_in, two_roots};
use crate::catalog_roots::{Aliases, BasewareRoots, ShellAlias};
use crate::catalog_shells::ShellTier;
use crate::test_log_capture::capture;

fn put_shell(base: &Path, folder: &str, descript: &str) -> PathBuf {
    let dir = base.join("shell").join(folder);
    put(&dir.join("descript.txt"), descript);
    dir
}

fn id(value: &str, source: ShellIdSource) -> ShellId {
    ShellId {
        value: value.to_owned(),
        source,
    }
}

#[test]
fn id_comes_from_descript_then_install_then_folder() {
    let tmp = TempPath::under_target("shell-id-steps");
    let dir = put_shell(tmp.path(), "Dress", "name,D\r\nID, FromDescript \r\n");
    put(
        &dir.join("install.txt"),
        "type,shell\r\nDirectory,fromInstall",
    );
    assert_eq!(shell_id(&dir), id("FromDescript", ShellIdSource::Descript));

    put(&dir.join("descript.txt"), "name,D\r\nid, \r\n");
    assert_eq!(shell_id(&dir), id("fromInstall", ShellIdSource::Install));

    put(&dir.join("install.txt"), "type,shell\r\ndirectory,\r\n");
    assert_eq!(shell_id(&dir), id("Dress", ShellIdSource::Folder));

    std::fs::remove_file(dir.join("install.txt")).unwrap();
    std::fs::remove_file(dir.join("descript.txt")).unwrap();
    assert_eq!(shell_id(&dir), id("Dress", ShellIdSource::Folder));
}

#[test]
fn unreadable_files_are_logged_and_the_next_step_decides() {
    let tmp = TempPath::under_target("shell-id-unreadable");
    let dir = put_shell(tmp.path(), "dress", "id,x");
    put(&dir.join("install.txt"), "directory,y");
    let _descript = hold_exclusive(&dir.join("descript.txt"));

    let mut got = None;
    let events = capture(|| got = Some(shell_id(&dir)));
    assert_eq!(got.take(), Some(id("y", ShellIdSource::Install)));
    assert_eq!(catalog_warns(&events), ["catalog_descript_unreadable"]);

    let _install = hold_exclusive(&dir.join("install.txt"));
    let events = capture(|| got = Some(shell_id(&dir)));
    assert_eq!(got, Some(id("dress", ShellIdSource::Folder)));
    assert_eq!(
        catalog_warns(&events),
        ["catalog_descript_unreadable", "catalog_install_unreadable"]
    );
}

/// 公開した後に 1 字でも変わると、利用者の記憶が前のフォルダに取り残される。
#[test]
fn memory_folder_names_are_pinned() {
    let a = |n: usize| "a".repeat(n);
    let up = |n: usize| "A".repeat(n);
    let cases = [
        ("MyShell-2_x".to_owned(), "id-MYSHELL-2_X".to_owned()),
        (String::new(), "id-".to_owned()),
        ("..".to_owned(), "id-%2E%2E".to_owned()),
        (r"..\a/b".to_owned(), "id-%2E%2E%5CA%2FB".to_owned()),
        (r"C:\x".to_owned(), "id-C%3A%5CX".to_owned()),
        ("CON".to_owned(), "id-CON".to_owned()),
        ("x.".to_owned(), "id-X%2E".to_owned()),
        ("x ".to_owned(), "id-X%20".to_owned()),
        ("50%~*?".to_owned(), "id-50%25%7E%2A%3F".to_owned()),
        ("\u{1}\u{7f}\u{85}".to_owned(), "id-%01%7F%C2%85".to_owned()),
        ("ドレスé😀".to_owned(), "id-ドレスÉ😀".to_owned()),
        (a(61), format!("id-{}", up(61))),
        (a(62), format!("id-{}~EAC0D2A7979917E3", up(37))),
        // 64 字は UTF-16 で数える（絵文字は 2）。
        (a(59) + "😀", format!("id-{}😀", up(59))),
        (a(60) + "😀", format!("id-{}~AD6CE0181C0D03FC", up(37))),
        // 40 字目が絵文字の途中なら、絵文字ごと落とす。
        (
            a(36) + "😀" + &"b".repeat(30),
            format!("id-{}~2C783762506BAE98", up(36)),
        ),
        // 40 字目が `%XX` の途中でも、違う識別子はハッシュで分かれる。
        (
            a(36) + "." + &"b".repeat(30),
            format!("id-{}%~B1A83B9766865C15", up(36)),
        ),
        (
            a(36) + ":" + &"b".repeat(30),
            format!("id-{}%~5434866D853628F9", up(36)),
        ),
    ];
    for (id, want) in &cases {
        assert_eq!(&memory_folder(id), want, "{id:?}");
    }

    let tmp = TempPath::under_target("shell-id-folders");
    for (_, name) in &cases {
        std::fs::create_dir_all(tmp.child(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let on_disk: BTreeSet<String> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    let wanted: BTreeSet<String> = cases.into_iter().map(|(_, name)| name).collect();
    assert_eq!(on_disk, wanted, "書いた名前のまま 1 段のフォルダになる");
}

#[test]
fn memory_folder_ignores_case_only() {
    for (a, b) in [
        ("Dress é", "dRESS É"),
        (&*"xY".repeat(50), &*"Xy".repeat(50)),
    ] {
        assert_eq!(memory_folder(a), memory_folder(b));
    }
}

#[test]
fn shared_shell_memory_stays_in_the_ghost_even_after_its_root_is_gone() {
    let (_tmp, a, b, roots) = two_roots("shell-id-memory-shared");
    let ghost = put_ghost_in(&a.join("ghost"), "g", "name,G");
    let shell = put_shell(&b, "dress", r"id,..\..\Up");
    let want = ghost.join(r"ghost\master\profile\areka\shell\id-%2E%2E%5C%2E%2E%5CUP");

    assert_eq!(shell_memory_root(&roots, &ghost, &shell), want);
    let without_b = BasewareRoots::new(vec![BasewareRoot::new(a.clone())]);
    assert_eq!(shell_memory_root(&without_b, &ghost, &shell), want);

    let other = put_ghost_in(&a.join("ghost"), "h", "name,H");
    assert!(shell_memory_root(&roots, &other, &shell).starts_with(&other));
}

#[test]
fn ghost_and_alias_shells_keep_their_own_folder() {
    let (tmp, a, _b, _) = two_roots("shell-id-memory-own");
    let ghost = put_ghost_in(&a.join("ghost"), "g", "name,G");
    let inner = put_shell(&ghost, "master", "id,x");
    let alias = put_shell(&tmp.child("dev"), "dress", "id,x");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(a)]).with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "g".to_owned(),
            dir: alias.clone(),
        }],
        ..Default::default()
    });

    assert_eq!(shell_tier(&roots, &ghost, &alias), ShellTier::Alias);
    for shell in [inner, alias] {
        assert_eq!(
            shell_memory_root(&roots, &ghost, &shell),
            shell.join("profile").join("areka")
        );
    }
}

#[test]
fn clashes_pair_visible_shared_shells_with_the_same_id() {
    let (_tmp, a, b, roots) = two_roots("shell-id-clash");
    let first = put_shell(&a, "one", "id,Same");
    put_shell(&a, "other", "id,different");
    let by_install = put_shell(&b, "three", "name,3");
    put(&by_install.join("install.txt"), "directory,sAME");
    let by_folder = put_shell(&b, "SAME", "menu,hidden");

    let clash = |b: &PathBuf| ShellIdClash {
        id: "Same".to_owned(),
        a: first.clone(),
        b: b.clone(),
    };
    assert_eq!(
        shell_id_clashes(&roots),
        [clash(&by_folder), clash(&by_install)]
    );
}

#[test]
fn an_original_hidden_by_its_copy_is_not_a_clash() {
    let (_tmp, a, b, roots) = two_roots("shell-id-clash-copy");
    put_shell(&a, "dress", "id,x");
    put_shell(&b, "Dress", "id,x");

    assert_eq!(shell_id_clashes(&roots), []);
}
