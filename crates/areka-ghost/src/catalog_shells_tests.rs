//! シェルを探す 3 段と、最上位のシェルの引き当て・入れる根の決定論テスト。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::{ShellTier, find_shared_shell, find_shell, shell_tier, shells_for};
use crate::catalog::test_support::{
    catalog_warns, hold_exclusive, junction, put, put_ghost_in, two_roots,
};
use crate::catalog::{BasewareRoot, read_shell};
use crate::catalog_roots::{
    Aliases, BasewareRoots, Hidden, InstallRoot, ShellAlias, ShellHidden, StoreKind, install_root,
    overlaps_alias, survey, vet_aliases,
};
use crate::test_log_capture::capture;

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

fn listed(roots: &BasewareRoots, ghost: &Path, include_hidden: bool) -> Vec<PathBuf> {
    let shells = shells_for(roots, ghost, include_hidden).listed;
    shells.into_iter().map(|e| e.dir).collect()
}

fn found(roots: &BasewareRoots, ghost: &Path, folder: &str) -> Option<PathBuf> {
    find_shell(roots, ghost, folder).map(|e| e.dir)
}

fn hidden_in_emo2(folder: &str, hidden: &Path, by: &Path) -> ShellHidden {
    ShellHidden {
        ghost: "emo2".into(),
        folder: folder.into(),
        hidden: hidden.to_path_buf(),
        by: by.to_path_buf(),
    }
}

/// 根 `a`（ゴースト `emo2` を持つ）・`b` と、`emo2` のシェルのエイリアスを置く `work`。
fn emo2_in_two_roots(label: &str) -> (TempPath, PathBuf, PathBuf, BasewareRoots, PathBuf, PathBuf) {
    let (tmp, a, b, roots) = two_roots(label);
    let ghost = put_ghost_in(&a.join("ghost"), "emo2", "name,E");
    let work = tmp.child("work");
    (tmp, a, b, roots, ghost, work)
}

#[test]
fn shells_are_listed_alias_and_ghost_by_name_then_shared_in_root_order() {
    let (_tmp, a, b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-tiers");
    let inner_z = put_shell(&ghost, "z", "name,Z");
    let inner_b = put_shell(&ghost, "b", "name,B");
    let alias = put_shell(&work, "m", "name,M");
    let upper_y = put_shell(&a, "y", "name,Y");
    let upper_x = put_shell(&a, "x", "name,X");
    let lower = put_shell(&b, "a", "name,A");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    let got = shells_for(&roots, &ghost, false);

    assert_eq!(
        listed(&roots, &ghost, false),
        [inner_b, alias, inner_z, upper_x, upper_y, lower]
    );
    assert_eq!(got.hidden, []);
}

#[test]
fn earlier_tiers_hide_shared_shells_of_the_same_folder_name() {
    let (_tmp, a, b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-tiers-hide");
    let alias = put_shell(&work, "dev", "name,Alias");
    let inner_dev = put_shell(&ghost, "DEV", "name,Inner");
    let inner = put_shell(&ghost, "dress", "name,Inner");
    let shared_dev = put_shell(&a, "Dev", "name,Shared");
    let shared_dress = put_shell(&b, "Dress", "name,Shared");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    let got = shells_for(&roots, &ghost, true);

    assert_eq!(listed(&roots, &ghost, true), [alias.clone(), inner.clone()]);
    assert_eq!(
        got.hidden,
        [
            hidden_in_emo2("DEV", &inner_dev, &alias),
            hidden_in_emo2("Dev", &shared_dev, &alias),
            hidden_in_emo2("Dress", &shared_dress, &inner),
        ]
    );
    let s = survey(&roots);
    assert_eq!(
        s.shell_hidden,
        [hidden_in_emo2("DEV", &inner_dev, &alias)],
        "調べの答えはエイリアスが隠したゴーストの下のシェルだけ"
    );
    assert_eq!(s.hidden, []);
}

#[test]
fn upper_root_hides_the_same_shared_shell_and_the_survey_reports_it() {
    let (_tmp, a, b, roots, ghost, _work) = emo2_in_two_roots("catalog-shells-roots-hide");
    let upper = put_shell(&a, "dress", "name,A");
    let lower = put_shell(&b, "Dress", "name,B");
    let secret = put_shell(&a, "secret", "name,A\r\nmenu,hidden");
    let below_secret = put_shell(&b, "secret", "name,B");

    assert_eq!(listed(&roots, &ghost, false), std::slice::from_ref(&upper));
    assert_eq!(
        listed(&roots, &ghost, true),
        [upper.clone(), secret.clone()]
    );
    assert_eq!(shells_for(&roots, &ghost, true).hidden, []);
    let shell = |folder: &str, hidden, by| Hidden {
        kind: StoreKind::Shell,
        folder: folder.into(),
        hidden,
        by,
    };
    assert_eq!(
        survey(&roots).hidden,
        [
            shell("Dress", lower, upper),
            shell("secret", below_secret, secret)
        ]
    );
}

#[test]
fn menu_hidden_shells_take_their_name_from_later_tiers() {
    let (_tmp, a, _b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-menu-hidden");
    let alias = put_shell(&work, "one", "menu,hidden");
    let inner = put_shell(&ghost, "two", "menu,hidden");
    let one = put_shell(&a, "one", "name,1");
    let two = put_shell(&a, "two", "name,2");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    assert_eq!(listed(&roots, &ghost, false), Vec::<PathBuf>::new());
    assert_eq!(listed(&roots, &ghost, true), [alias.clone(), inner.clone()]);
    for include_hidden in [false, true] {
        assert_eq!(
            shells_for(&roots, &ghost, include_hidden).hidden,
            [
                hidden_in_emo2("one", &one, &alias),
                hidden_in_emo2("two", &two, &inner)
            ]
        );
    }
    assert_eq!(found(&roots, &ghost, "ONE"), Some(alias));
    assert_eq!(found(&roots, &ghost, "two"), Some(inner));
}

#[test]
fn ghost_folder_without_descript_hides_the_shared_shell_unlisted() {
    let (_tmp, a, _b, roots, ghost, _work) = emo2_in_two_roots("catalog-shells-bare");
    let bare = ghost.join(r"shell\Dress");
    std::fs::create_dir_all(&bare).unwrap();
    let shared = put_shell(&a, "dress", "name,D");

    let got = shells_for(&roots, &ghost, true);

    assert_eq!(got.listed, []);
    assert_eq!(got.hidden, [hidden_in_emo2("dress", &shared, &bare)]);
    assert_eq!(found(&roots, &ghost, "dress"), None);
    let other = put_ghost_in(&a.join("ghost"), "other", "name,O");
    assert_eq!(found(&roots, &other, "dress"), Some(shared));
}

#[test]
fn temporary_roots_and_ghost_folders_are_not_searched_for_shared_shells() {
    let (_tmp, a, roots) = excluded_then_plain("catalog-shells-tiers-excluded");
    let ghost = put_ghost_in(&a.join("ghost"), "emo2", "name,E");

    assert_eq!(listed(&roots, &ghost, true), Vec::<PathBuf>::new());
    assert_eq!(found(&roots, &ghost, "dress"), None);

    let dir = put_shell(&a, "dress", "name,A");
    assert_eq!(listed(&roots, &ghost, true), std::slice::from_ref(&dir));
    assert_eq!(found(&roots, &ghost, "dress"), Some(dir));
    assert_eq!(survey(&roots).hidden, []);
}

#[test]
fn one_shell_is_found_in_the_first_tier_that_has_its_folder_name() {
    let (_tmp, a, b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-find-tiers");
    let alias = put_shell(&work, "dev", "name,Alias");
    let inner = put_shell(&ghost, "dress", "name,Inner");
    put_shell(&ghost, "dev", "name,Inner");
    put_shell(&a, "dev", "name,Shared");
    let unread = put_shell(&a, "dress", "name,Shared");
    let upper = put_shell(&a, "coat", "name,A\r\nmenu,hidden");
    put_shell(&b, "coat", "name,B");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    assert_eq!(found(&roots, &ghost, "DEV"), Some(alias));
    assert_eq!(found(&roots, &ghost, "Coat"), Some(upper));
    assert_eq!(found(&roots, &ghost, "name"), None);

    let _held = hold_exclusive(&unread.join("descript.txt"));
    let mut hit = None;
    let events = capture(|| hit = found(&roots, &ghost, "Dress"));
    assert_eq!(hit, Some(inner));
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
}

#[test]
fn names_that_are_paths_find_no_shell() {
    let (_tmp, a, _b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-find-paths");
    let alias = put_shell(&work, "dev", "name,Alias");
    put_shell(&ghost, "inner", "name,Inner");
    let shared = put_shell(&a, "dress", "name,Shared");
    put(&a.join("descript.txt"), "name,Above");
    put(&shared.join(r"part\descript.txt"), "name,Part");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    for name in [
        "",
        ".",
        "..",
        r"..\shell\dress",
        r".\dress",
        r"dress\part",
        "dress/part",
        r"dress\",
        "../inner",
        shared.to_str().unwrap(),
        alias.to_str().unwrap(),
    ] {
        assert_eq!(found(&roots, &ghost, name), None, "{name:?}");
    }
}

#[test]
fn tier_of_a_shell_folder_is_shared_unless_it_is_the_ghosts_own_or_its_alias() {
    let (tmp, a, _b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-tier-of");
    let alias = put_shell(&work, "dev", "name,Alias");
    let inner = put_shell(&ghost, "dress", "name,Inner");
    let shared = put_shell(&a, "dress", "name,Shared");
    let other = put_ghost_in(&a.join("ghost"), "emo22", "name,O");
    let roots = roots.with_aliases(shell_aliases(&[&alias]));
    let shouted = |p: &Path| PathBuf::from(p.to_str().unwrap().to_uppercase());
    let tier = |ghost: &Path, dir: &Path| shell_tier(&roots, ghost, dir);

    assert_eq!(tier(&ghost, &alias), ShellTier::Alias);
    assert_eq!(tier(&ghost, &shouted(&alias)), ShellTier::Alias);
    assert_eq!(tier(&other, &alias), ShellTier::Shared);
    assert_eq!(tier(&ghost, &inner), ShellTier::Ghost);
    assert_eq!(tier(&ghost, &shouted(&inner)), ShellTier::Ghost);
    assert_eq!(tier(&other, &inner), ShellTier::Shared);
    assert_eq!(tier(&ghost, &shared), ShellTier::Shared);
    assert_eq!(tier(&ghost, &tmp.child("unknown")), ShellTier::Shared);
}

#[test]
fn without_shared_shells_the_list_is_the_alias_and_ghost_shells_only() {
    let (_tmp, a, _b, roots, ghost, work) = emo2_in_two_roots("catalog-shells-empty");
    let alias = put_shell(&work, "dev", "name,Alias");
    let inner_dev = put_shell(&ghost, "dev", "name,Inner");
    let master = put_shell(&ghost, "master", "name,M");
    std::fs::create_dir_all(ghost.join(r"shell\bare")).unwrap();
    let roots = roots.with_aliases(shell_aliases(&[&alias]));

    let before = shells_for(&roots, &ghost, false);
    assert_eq!(
        listed(&roots, &ghost, false),
        [alias.clone(), master.clone()]
    );
    assert_eq!(before.hidden, [hidden_in_emo2("dev", &inner_dev, &alias)]);

    std::fs::create_dir_all(a.join(r"shell\bare")).unwrap();
    assert_eq!(shells_for(&roots, &ghost, false), before);
    assert_eq!(survey(&roots).hidden, []);
}
