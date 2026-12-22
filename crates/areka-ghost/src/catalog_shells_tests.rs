//! 最上位のシェルの引き当てと入れる根の決定論テスト。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::find_shared_shell;
use crate::catalog::test_support::{junction, put, put_ghost_in, two_roots};
use crate::catalog::{BasewareRoot, read_shell};
use crate::catalog_roots::{
    Aliases, BasewareRoots, InstallRoot, ShellAlias, StoreKind, install_root, overlaps_alias,
    vet_aliases,
};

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

fn shell_aliases(dirs: &[&PathBuf]) -> Aliases {
    Aliases {
        shells: dirs
            .iter()
            .map(|dir| ShellAlias {
                ghost: "emo2".into(),
                dir: dir.to_path_buf(),
            })
            .collect(),
        ..Aliases::default()
    }
}

/// `vet_aliases` が外した行の（フォルダ, 理由）。
fn dropped_by_vet(roots: &BasewareRoots, dirs: &[&PathBuf]) -> Vec<(PathBuf, &'static str)> {
    let (_, dropped) = vet_aliases(roots, shell_aliases(dirs));
    dropped.into_iter().map(|d| (d.dir, d.reason)).collect()
}

#[test]
fn vet_drops_aliases_overlapping_the_shared_shell_store_by_real_path() {
    let (tmp, a, b, roots) = two_roots("catalog-shells-vet");
    let below = put_shell(&a, "dress", "name,D");
    let store = a.join("SHELL");
    put(&store.join("descript.txt"), "name,Store");
    put(&a.join("descript.txt"), "name,Above");
    let work = tmp.child("work");
    let linked = put_shell(&work, "linked", "name,L");
    let inside_linked = linked.join("part");
    put(&inside_linked.join("descript.txt"), "name,P");
    junction(&b.join(r"shell\other-name"), &linked);
    let free = put_shell(&work, "free", "name,F");

    assert_eq!(
        dropped_by_vet(
            &roots,
            &[&store, &below, &a, &linked, &inside_linked, &free]
        ),
        [&store, &below, &a, &linked, &inside_linked].map(|d| (d.clone(), "inside_root"))
    );
}

#[test]
fn vet_covers_an_empty_shell_store_but_not_a_temporary_root() {
    let tmp = TempPath::under_target("catalog-shells-vet-stores");
    let (plain, temporary) = (tmp.child("plain"), tmp.child("temporary"));
    put(&plain.join("descript.txt"), "name,P");
    std::fs::create_dir_all(plain.join("shell")).unwrap();
    let linked = put_shell(&tmp.child("work"), "linked", "name,L");
    junction(&temporary.join(r"shell\linked"), &linked);
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(plain.clone()),
        BasewareRoot::temporary(temporary),
    ]);

    assert_eq!(
        dropped_by_vet(&roots, &[&plain, &linked]),
        [(plain, "inside_root")]
    );
}

#[test]
fn overlap_with_an_alias_is_seen_for_the_same_lower_and_upper_folders() {
    let (tmp, a, _b, roots) = two_roots("catalog-shells-overlap");
    let work = tmp.child("work");
    let shell = put_shell(&work, "dev", "name,D");
    let ghost = put_ghost_in(&work, "g", "name,G");
    let balloon = work.join("bal");
    put(&balloon.join("descript.txt"), "type,balloon");
    let roots = roots.with_aliases(Aliases {
        ghosts: vec![ghost.clone()],
        balloons: vec![balloon.clone()],
        ..shell_aliases(&[&shell])
    });

    for alias in [&shell, &ghost, &balloon] {
        assert!(overlaps_alias(&roots, alias), "{alias:?}");
        assert!(
            overlaps_alias(&roots, &alias.join(r"new\deep")),
            "{alias:?}"
        );
    }
    assert!(overlaps_alias(&roots, &work.join("SHELL")));
    assert!(overlaps_alias(&roots, &work));
    assert!(!overlaps_alias(&roots, &work.join("shell").join("dev2")));
    assert!(!overlaps_alias(&roots, &put_shell(&a, "dev", "name,A")));
}

#[test]
fn overlap_with_an_alias_follows_junctions_even_for_folders_not_yet_created() {
    let (tmp, a, b, roots) = two_roots("catalog-shells-overlap-junction");
    let dev = put_shell(&tmp.child("work"), "dev", "name,D");
    junction(&a.join(r"shell\dress"), &dev);
    junction(&b.join("shell"), &dev);
    let written = tmp.child("links").join("written");
    junction(&written, &dev);

    for alias in [&dev, &written] {
        let roots = roots.clone().with_aliases(shell_aliases(&[alias]));
        assert!(overlaps_alias(&roots, &a.join(r"shell\dress")));
        assert!(overlaps_alias(&roots, &b.join(r"shell\new")));
        assert!(!overlaps_alias(&roots, &a.join(r"shell\new")));
    }

    let gone = b.join(r"shell\Gone");
    let roots = roots.with_aliases(shell_aliases(&[&gone]));
    assert!(overlaps_alias(&roots, &dev.join("gONE")));
    assert!(!overlaps_alias(&roots, &dev.join("other")));
}
