//! 最上位のシェルの引き当てと入れる根の決定論テスト。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::find_shared_shell;
use crate::catalog::test_support::{put, put_ghost_in, two_roots};
use crate::catalog::{BasewareRoot, read_shell};
use crate::catalog_roots::{BasewareRoots, InstallRoot, StoreKind, install_root};

/// `<base>/shell/<folder>/descript.txt` を置き、シェルのフォルダを返す。
fn put_shell(base: &Path, folder: &str, descript: &str) -> PathBuf {
    let dir = base.join("shell").join(folder);
    put(&dir.join("descript.txt"), descript);
    dir
}

fn shell_root(roots: &BasewareRoots, folder: &str) -> Option<PathBuf> {
    install_root(roots, StoreKind::Shell, folder).map(|r| r.root)
}

/// `[一時の置き場 t, ゴーストのフォルダそのもの g, 普通の根 a]`。`t` と `g` は `shell/dress` を持つ。
fn excluded_then_plain(label: &str) -> (TempPath, PathBuf, BasewareRoots) {
    let tmp = TempPath::under_target(label);
    let t = tmp.child("t");
    let g = put_ghost_in(tmp.path(), "g", "name,G");
    let a = tmp.child("a");
    std::fs::create_dir_all(&a).unwrap();
    put_shell(&t, "dress", "name,T");
    put_shell(&g, "dress", "name,G");
    let roots = BasewareRoots::new(vec![
        BasewareRoot::temporary(t),
        BasewareRoot::new(g),
        BasewareRoot::new(a.clone()),
    ]);
    (tmp, a, roots)
}

#[test]
fn shared_shell_is_found_by_folded_folder_name_with_its_root() {
    let (_tmp, _a, b, roots) = two_roots("catalog-shells-find");
    let dir = put_shell(&b, "Dress", "name,ドレス\r\nmenu,hidden");

    let hit = find_shared_shell(&roots, "dRESS").expect("当たる");
    assert_eq!(hit.entry.dir, dir);
    assert_eq!(hit.root, b);
    assert_eq!(find_shared_shell(&roots, "ドレス"), None);
}

#[test]
fn upper_root_wins_and_folders_without_descript_are_passed_over() {
    let (_tmp, a, b, roots) = two_roots("catalog-shells-order");
    let upper = put_shell(&a, "both", "name,A");
    put_shell(&b, "both", "name,B");
    std::fs::create_dir_all(a.join("shell").join("bare")).unwrap();
    let lower = put_shell(&b, "bare", "name,B");

    assert_eq!(find_shared_shell(&roots, "both").unwrap().entry.dir, upper);
    assert_eq!(find_shared_shell(&roots, "bare").unwrap().entry.dir, lower);
}

#[test]
fn install_goes_to_the_visible_shells_root_or_the_topmost_present_one() {
    let (tmp, a, b, _) = two_roots("catalog-shells-install");
    let gone = tmp.child("gone");
    put_shell(&b, "dress", "name,D");
    put_ghost_in(&b.join("ghost"), "g", "name,G");
    let roots = BasewareRoots::new(
        [&gone, &a, &b]
            .map(|d| BasewareRoot::new(d.clone()))
            .to_vec(),
    );

    assert_eq!(shell_root(&roots, "DRESS"), Some(b));
    assert_eq!(
        install_root(&roots, StoreKind::Shell, "new"),
        Some(InstallRoot {
            root: a.clone(),
            head_skipped: Some(gone),
        })
    );
    // 同じ名前のゴーストは関わらない。
    assert_eq!(shell_root(&roots, "g"), Some(a));
}

#[test]
fn temporary_roots_and_ghost_folders_neither_provide_nor_receive_shared_shells() {
    let (_tmp, a, roots) = excluded_then_plain("catalog-shells-excluded");

    assert_eq!(find_shared_shell(&roots, "dress"), None);
    assert_eq!(shell_root(&roots, "dress"), Some(a.clone()));
    assert_eq!(shell_root(&roots, "new"), Some(a.clone()));

    let dir = put_shell(&a, "dress", "name,A");
    assert_eq!(find_shared_shell(&roots, "dress").unwrap().entry.dir, dir);

    let excluded_only = roots.with_roots(roots.roots()[..2].to_vec());
    assert_eq!(install_root(&excluded_only, StoreKind::Shell, "new"), None);
}

#[test]
fn one_shell_is_read_as_its_entry_and_whether_the_menu_hides_it() {
    let tmp = TempPath::under_target("catalog-shells-read");
    let shown = put_shell(tmp.path(), "shown", "name,S");
    let hidden = put_shell(tmp.path(), "hidden", "name,H\r\nmenu, Hidden");

    let (entry, is_hidden) = read_shell(&shown).unwrap();
    assert_eq!((entry.dir, is_hidden), (shown, false));
    let (entry, is_hidden) = read_shell(&hidden).unwrap();
    assert_eq!((entry.dir, is_hidden), (hidden, true));
    assert_eq!(read_shell(&tmp.child("none")), Err("missing"));
}
