//! ゴーストの中の `balloon\` の走査と根の和との合わせ方。
//!
//! 一時フォルダは `temp-path-kit` の `under_target` の下だけに組む。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::{
    Aliases, BasewareRoots, Hidden, ShellAlias, ShellHidden, StoreKind, balloons_for,
    list_balloons, shell_alias_dir, shells_for, survey,
};
use crate::catalog::test_support::{
    TARGET, catalog_warns, put, put_balloon, put_ghost_in, two_roots,
};
use crate::catalog::{BalloonEntry, ShellEntry, scan_ghost_balloons};
use crate::test_log_capture::capture;

/// `balloon\` の直下の `type` 無し・`type,balloon` は数え、`root` はゴーストのフォルダ・`dir` は
/// `<ゴースト>\balloon\<名>`。ゴーストの直下・`balloon\` そのもの・さらに下は数えない。
/// `type,shell` は除いて `catalog_type_not_balloon` を 1 件だけ残す。
#[test]
fn ghost_balloon_dir_counts_direct_children_by_root_rules() {
    let tmp = TempPath::under_target("ghost-inner-balloon-scan");
    let g = put_ghost_in(tmp.path(), "ghost_a", "name,G");
    put(&g.join(r"balloon\plain\descript.txt"), "name,Plain\r\n");
    put(
        &g.join(r"balloon\typed\descript.txt"),
        "name,Typed\r\ntype,balloon\r\n",
    );
    put(
        &g.join(r"balloon\shell_like\descript.txt"),
        "type,shell\r\n",
    );
    // 数えない場所: ゴーストの直下・`balloon\` そのもの・`balloon\<名>\<下>\`。
    put(&g.join(r"direct\descript.txt"), "type,balloon\r\n");
    put(&g.join(r"balloon\descript.txt"), "type,balloon\r\n");
    put(
        &g.join(r"balloon\outer\inner\descript.txt"),
        "type,balloon\r\n",
    );

    let mut listed = Vec::new();
    let events = capture(|| listed = scan_ghost_balloons(&g));

    let folders: Vec<&str> = listed.iter().map(|b| b.identity.folder.as_str()).collect();
    assert_eq!(folders, ["plain", "typed"]);
    for b in &listed {
        assert_eq!(b.root, g);
        assert_eq!(b.dir, g.join("balloon").join(&b.identity.folder));
    }
    assert_eq!(listed[0].identity.name.as_deref(), Some("Plain"));
    assert_eq!(catalog_warns(&events), ["catalog_type_not_balloon"]);
}

/// `balloon\` が無ければ 0 件で記録も 0 件。
#[test]
fn ghost_without_balloon_dir_lists_zero_silently() {
    let tmp = TempPath::under_target("ghost-inner-balloon-none");
    let g = put_ghost_in(tmp.path(), "ghost_a", "name,G");

    let mut listed = vec![];
    let events = capture(|| listed = scan_ghost_balloons(&g));

    assert!(listed.is_empty());
    assert!(events.iter().all(|e| e.target != TARGET));
}

/// 根 1 つの並び（作って返す）。
fn one_root(tmp: &TempPath, label: &str) -> (PathBuf, BasewareRoots) {
    let r = tmp.child(label);
    std::fs::create_dir_all(&r).unwrap();
    (r.clone(), BasewareRoots::single(r))
}

fn dirs(entries: &[BalloonEntry]) -> Vec<PathBuf> {
    entries.iter().map(|e| e.dir.clone()).collect()
}

/// ゴーストの中だけ・根だけ・両方に同じフォルダ名（大文字小文字だけ違う綴りを含む）。
/// `listed` はゴーストの中（フォルダ名のバイト順）が先、根の残りが後。`hidden` はゴーストの中が
/// 隠した根の項目だけで、どちらも記録を残さない。
#[test]
fn ghost_inner_comes_first_and_hides_same_folder_in_root() {
    let tmp = TempPath::under_target("ghost-inner-balloon-for");
    let (r, roots) = one_root(&tmp, "root");
    let g = put_ghost_in(tmp.path(), "ghost_a", "name,G");
    let g_only = put_balloon(&g, "zeta", "Zeta");
    let g_same = put_balloon(&g, "Shared", "Inner");
    let g_case = put_balloon(&g, "mix", "InnerMix");
    let r_only = put_balloon(&r, "alpha", "Alpha");
    let r_same = put_balloon(&r, "Shared", "Outer");
    let r_case = put_balloon(&r, "MIX", "OuterMix");

    let mut got = None;
    let events = capture(|| got = Some(balloons_for(&roots, &g)));
    let got = got.unwrap();

    // ゴーストの中はバイト順（大文字が先）: Shared・mix・zeta。根の残りは alpha だけ。
    assert_eq!(
        dirs(&got.listed),
        [g_same.clone(), g_case.clone(), g_only, r_only]
    );
    assert_eq!(got.listed[0].identity.name.as_deref(), Some("Inner"));
    assert_eq!(got.listed[0].root, g);
    assert_eq!(got.listed[3].root, r);
    assert_eq!(
        got.hidden,
        [
            Hidden {
                kind: StoreKind::Balloon,
                folder: "MIX".into(),
                hidden: r_case,
                by: g_case,
            },
            Hidden {
                kind: StoreKind::Balloon,
                folder: "Shared".into(),
                hidden: r_same,
                by: g_same,
            },
        ]
    );
    assert!(events.is_empty(), "記録は残さない: {events:?}");
}

/// ゴーストの中が 0 件なら `listed` は根の和と同じで `hidden` は空。根どうしの隠れの答え
/// （`survey`）は変わらず、`hidden` へは入らない。以前に根へ入れた同名でないバルーンは根の
/// 項目のまま出る。
#[test]
fn ghost_without_inner_matches_root_union_and_keeps_root_hiding() {
    let (tmp, a, b, roots) = two_roots("ghost-inner-balloon-for-none");
    let g = put_ghost_in(tmp.path(), "ghost_a", "name,G");
    put_balloon(&a, "dup", "Upper");
    put_balloon(&b, "dup", "Lower");
    let installed = put_balloon(&b, "companion_old", "Old");
    let before = survey(&roots);

    let got = balloons_for(&roots, &g);

    assert_eq!(got.listed, list_balloons(&roots));
    assert!(got.hidden.is_empty());
    assert_eq!(survey(&roots), before);
    assert_eq!(before.hidden.len(), 1, "根どうしの隠れは survey にだけ在る");
    let old = got.listed.iter().find(|e| e.dir == installed).unwrap();
    assert_eq!(old.root, b);
}

/// 2 つのゴーストで呼び分けると他方の中は出ず、他方が隠した根のものは出る。ゴーストの
/// フォルダを消した後は、その中のものは出ない（呼ぶたびに今のファイルから作る）。
#[test]
fn each_ghost_sees_only_its_own_inner_and_deleted_ghost_drops_out() {
    let tmp = TempPath::under_target("ghost-inner-balloon-for-two");
    let (r, roots) = one_root(&tmp, "root");
    let g1 = put_ghost_in(tmp.path(), "ghost_1", "name,G");
    let g2 = put_ghost_in(tmp.path(), "ghost_2", "name,G");
    let in1 = put_balloon(&g1, "shared", "One");
    let in2 = put_balloon(&g2, "only2", "Two");
    let r_shared = put_balloon(&r, "shared", "Root");

    let for1 = balloons_for(&roots, &g1);
    let for2 = balloons_for(&roots, &g2);

    assert_eq!(dirs(&for1.listed), [in1]);
    assert_eq!(dirs(&for2.listed), [in2, r_shared.clone()]);
    assert!(for2.hidden.is_empty());

    std::fs::remove_dir_all(&g1).unwrap();
    let after = balloons_for(&roots, &g1);
    assert_eq!(dirs(&after.listed), [r_shared]);
    assert!(after.hidden.is_empty());
}

/// バルーンのエイリアスはゴーストの中の同じ名前を隠し、ゴーストの中は置き場の同じ名前を隠す。
/// `listed` はゴーストの中が先・エイリアスを含む和が後。
#[test]
fn balloon_alias_hides_inner_and_inner_hides_root() {
    let tmp = TempPath::under_target("ghost-inner-balloon-alias");
    let (r, roots) = one_root(&tmp, "root");
    let g = put_ghost_in(tmp.path(), "ghost_a", "name,G");
    let alias = put_balloon(&tmp.child("work"), "Shared", "Alias");
    let roots = roots.with_aliases(Aliases {
        balloons: vec![alias.clone()],
        ..Aliases::default()
    });
    let g_shared = put_balloon(&g, "shared", "Inner");
    let g_mix = put_balloon(&g, "mix", "InnerMix");
    put_balloon(&r, "Shared", "Outer");
    let r_mix = put_balloon(&r, "mix", "OuterMix");
    let r_alpha = put_balloon(&r, "alpha", "Alpha");

    let got = balloons_for(&roots, &g);

    assert_eq!(dirs(&got.listed), [g_mix.clone(), alias.clone(), r_alpha]);
    assert_eq!(
        got.hidden,
        [
            Hidden {
                kind: StoreKind::Balloon,
                folder: "shared".into(),
                hidden: g_shared,
                by: alias,
            },
            Hidden {
                kind: StoreKind::Balloon,
                folder: "mix".into(),
                hidden: r_mix,
                by: g_mix,
            },
        ]
    );
}

/// `<ghost>\shell\<folder>\descript.txt` に `descript` を置き、シェルのフォルダを返す。
fn put_shell(base: &Path, folder: &str, descript: &str) -> PathBuf {
    let dir = base.join("shell").join(folder);
    put(&dir.join("descript.txt"), descript);
    dir
}

fn shell_dirs(entries: &[ShellEntry]) -> Vec<PathBuf> {
    entries.iter().map(|e| e.dir.clone()).collect()
}

/// 置き場のゴースト `emo2` と、作業フォルダの同じ名前のゴースト、シェルのエイリアス 4 行
/// （`EMO2` の `Dev`・`emo2` の `menu,hidden` の `Master`・`emo2` の `extra`・別のゴーストの `x`）。
struct ShellFixture {
    _tmp: TempPath,
    roots: BasewareRoots,
    ghost: PathBuf,
    alias_ghost: PathBuf,
    inner_dev: PathBuf,
    inner_master: PathBuf,
    inner_secret: PathBuf,
    dev: PathBuf,
    master: PathBuf,
    extra: PathBuf,
}

fn shell_fixture(label: &str) -> ShellFixture {
    let tmp = TempPath::under_target(label);
    let (r, roots) = one_root(&tmp, "root");
    let ghost = put_ghost_in(&r.join("ghost"), "emo2", "name,G\r\n");
    let work = tmp.child("work");
    let alias_ghost = put_ghost_in(&work, "emo2", "name,G\r\n");
    let inner_dev = put_shell(&ghost, "dev", "name,InnerDev\r\n");
    let inner_master = put_shell(&ghost, "master", "name,InnerMaster\r\n");
    let inner_secret = put_shell(&ghost, "secret", "name,S\r\nmenu,hidden\r\n");
    let shells = work.join("shells");
    let dev = put_shell(&shells, "Dev", "name,AliasDev\r\n");
    let master = put_shell(&shells, "Master", "name,AliasMaster\r\nmenu,hidden\r\n");
    let extra = put_shell(&shells, "extra", "name,Extra\r\n");
    let other = put_shell(&shells, "x", "name,X\r\n");
    let roots = roots.with_aliases(Aliases {
        ghosts: Vec::new(),
        balloons: Vec::new(),
        shells: vec![
            ShellAlias {
                ghost: "EMO2".into(),
                dir: dev.clone(),
            },
            ShellAlias {
                ghost: "emo2".into(),
                dir: master.clone(),
            },
            ShellAlias {
                ghost: "emo2".into(),
                dir: extra.clone(),
            },
            ShellAlias {
                ghost: "other".into(),
                dir: other,
            },
        ],
    });
    ShellFixture {
        _tmp: tmp,
        roots,
        ghost,
        alias_ghost,
        inner_dev,
        inner_master,
        inner_secret,
        dev,
        master,
        extra,
    }
}

/// 結び付いたゴーストのエイリアスだけがゴーストの下の同じ名前（大小違い）を隠して並ぶ
/// （フォルダ名のバイト順）。`menu,hidden` は指定で除き、除いたエイリアスも名前は取る。
/// ゴーストが置き場でもエイリアスでも同じ答え。
#[test]
fn shells_for_lists_bound_aliases_first_and_hides_inner_same_name() {
    let f = shell_fixture("ghost-shells-for");

    for ghost in [&f.ghost, &f.alias_ghost] {
        let menu = shells_for(&f.roots, ghost, false);
        assert_eq!(shell_dirs(&menu.listed), [f.dev.clone(), f.extra.clone()]);
        let all = shells_for(&f.roots, ghost, true);
        let mut want = vec![f.dev.clone(), f.master.clone(), f.extra.clone()];
        if ghost == &f.ghost {
            want.push(f.inner_secret.clone());
        }
        assert_eq!(shell_dirs(&all.listed), want);
        if ghost == &f.ghost {
            assert_eq!(
                all.hidden,
                [
                    ShellHidden {
                        ghost: "emo2".into(),
                        folder: "dev".into(),
                        hidden: f.inner_dev.clone(),
                        by: f.dev.clone(),
                    },
                    ShellHidden {
                        ghost: "emo2".into(),
                        folder: "master".into(),
                        hidden: f.inner_master.clone(),
                        by: f.master.clone(),
                    },
                ]
            );
            assert_eq!(menu.hidden, all.hidden);
        }
    }
    let plain = shells_for(&f.roots.without_aliases(), &f.ghost, true);
    assert_eq!(
        shell_dirs(&plain.listed),
        [
            f.inner_dev.clone(),
            f.inner_master.clone(),
            f.inner_secret.clone()
        ]
    );
    assert!(plain.hidden.is_empty());
}

/// 名前（大小違い）と既定のシェル名で、そのゴーストのシェルのエイリアスを引く。
#[test]
fn shell_alias_dir_by_name_and_default_shell_name() {
    let f = shell_fixture("ghost-shell-alias-dir");

    assert_eq!(
        shell_alias_dir(&f.roots, &f.ghost, Some("DEV")),
        Some(f.dev.clone())
    );
    assert_eq!(
        shell_alias_dir(&f.roots, &f.alias_ghost, Some("extra")),
        Some(f.extra.clone())
    );
    assert_eq!(shell_alias_dir(&f.roots, &f.ghost, Some("x")), None);
    assert_eq!(shell_alias_dir(&f.roots, &f.ghost, Some("secret")), None);
    // 既定のシェル名が無い descript は `master`。
    assert_eq!(
        shell_alias_dir(&f.roots, &f.ghost, None),
        Some(f.master.clone())
    );
    put(
        &f.ghost.join(r"ghost\master\descript.txt"),
        "name,G\r\nseriko.defaultsurfacedirectoryname,extra\r\n",
    );
    assert_eq!(
        shell_alias_dir(&f.roots, &f.ghost, None),
        Some(f.extra.clone())
    );
}

/// まとめての調べはゴーストの下のシェルの隠れを返す。
#[test]
fn survey_reports_shell_hidden_by_alias() {
    let f = shell_fixture("ghost-shells-survey");

    let s = survey(&f.roots);

    let folders: Vec<&str> = s.shell_hidden.iter().map(|h| h.folder.as_str()).collect();
    assert_eq!(folders, ["dev", "master"]);
    assert!(s.shell_hidden.iter().all(|h| h.ghost == "emo2"));
    assert!(survey(&f.roots.without_aliases()).shell_hidden.is_empty());
}
