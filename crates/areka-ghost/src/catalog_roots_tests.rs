//! `catalog_roots` の判断の檻（フォルダ名の比べ方・同じ根の比べ方・今見つかる根・
//! 和・隠れ・引き当て・入れる根）。
//!
//! 一時フォルダは `temp-path-kit` の `under_target` の下だけに組む。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::{
    AliasKind, AliasUnusable, Aliases, BasewareRoots, Hidden, InstallRoot, ShellAlias, StoreKind,
    find_balloon, find_ghost, fold_key, install_root, is_alias_origin, list_balloons, list_ghosts,
    same_folder_name, same_root, shells_for, strip_verbatim, survey, vet_aliases,
};
use crate::catalog::test_support::{put, put_balloon, put_ghost_in, two_roots};
use crate::catalog::{BasewareRoot, GhostEntry, scan_balloons, scan_ghosts};

/// ASCII・全角英字・ギリシアは大文字小文字を区別しない。
#[test]
fn folder_names_fold_ascii_fullwidth_greek() {
    assert!(same_folder_name("Emo2", "emo2"));
    assert!(same_folder_name("ＡＢＣ", "ａｂｃ"));
    assert!(same_folder_name("ΣΟΦΙΑ", "σοφια"));
    assert!(!same_folder_name("emo2", "emo3"));
}

/// 2 字以上へ広がる字（`ß` → `SS`）は写さずそのまま残す（NTFS の 1 字 → 1 字の表に合わせる）。
#[test]
fn multi_char_uppercase_is_left_as_is() {
    assert_eq!(fold_key("ß"), "ß");
    assert_eq!(fold_key("straße"), "STRAßE");
    assert!(!same_folder_name("straße", "STRASSE"));
}

/// 末尾の区切りと大文字小文字だけ違う根は同じ根。違う根は違う。
#[test]
fn roots_differing_by_trailing_separator_or_case_are_same() {
    assert!(same_root(
        Path::new(r"C:\Areka\Root\"),
        Path::new(r"c:\areka\root")
    ));
    assert!(same_root(
        Path::new(r"C:\Areka\Root/"),
        Path::new(r"C:\Areka\Root")
    ));
    assert!(!same_root(
        Path::new(r"C:\Areka\Root"),
        Path::new(r"C:\Areka\Root2")
    ));
}

/// 見つからない根は「今見つかる根」から外れ、並びには残る。見つかったら呼ぶたびに入り直す。
#[test]
fn missing_roots_drop_out_of_present_and_come_back() {
    let tmp = TempPath::under_target("catalog-roots-present");
    let a = tmp.child("a");
    let b = tmp.child("b");
    std::fs::create_dir_all(&a).unwrap();
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(a.clone()),
        BasewareRoot::new(b.clone()),
    ]);

    let present = |r: &BasewareRoots| -> Vec<PathBuf> {
        r.present().map(|x| x.dir().to_path_buf()).collect()
    };
    assert_eq!(roots.roots().len(), 2);
    assert_eq!(present(&roots), std::slice::from_ref(&a));
    assert_eq!(roots.ghost_stores(), [a.join("ghost")]);
    assert_eq!(roots.balloon_stores(), [a.join("balloon")]);

    std::fs::create_dir_all(&b).unwrap();
    assert_eq!(present(&roots), [a.clone(), b.clone()]);
    assert_eq!(roots.ghost_stores(), [a.join("ghost"), b.join("ghost")]);
}

/// 根 1 つの並びと、1 根の走査が項目の `root` を詰めること。
#[test]
fn single_root_and_entries_carry_their_root() {
    let tmp = TempPath::under_target("catalog-roots-entry");
    let dir = tmp.path().to_path_buf();
    put_ghost_in(&dir.join("ghost"), "g", "name,G\r\n");
    put_balloon(&dir, "b", "B");

    let roots = BasewareRoots::single(dir.clone());
    assert_eq!(roots.roots(), [BasewareRoot::new(dir.clone())]);
    let root = &roots.roots()[0];
    assert_eq!(scan_ghosts(root)[0].root, dir);
    assert_eq!(scan_balloons(root)[0].root, dir);
}

fn ghost_dirs(entries: &[GhostEntry]) -> Vec<PathBuf> {
    entries.iter().map(|e| e.dir.clone()).collect()
}

/// 2 つの根の同じフォルダ名は上だけが見え、下は隠れとして控えられる。ゴーストとバルーンは
/// 別々に判断し、フォルダ名 `x` のゴーストと `x` のバルーンは互いを隠さない。
#[test]
fn union_hides_lower_same_name_per_kind_and_sorts_by_folder() {
    let (_tmp, a, b, roots) = two_roots("catalog-roots-union");
    let ga = put_ghost_in(&a.join("ghost"), "g", "name,G");
    let gb = put_ghost_in(&b.join("ghost"), "g", "name,G");
    let only_b = put_ghost_in(&b.join("ghost"), "a_only_b", "name,G");
    let ba = put_balloon(&a, "bal", "B");
    let bb = put_balloon(&b, "bal", "B");
    // フォルダ名 x: a にゴースト・b にバルーン → 互いを隠さない。
    let xg = put_ghost_in(&a.join("ghost"), "x", "name,G");
    let xb = put_balloon(&b, "x", "B");

    let s = survey(&roots);
    assert_eq!(ghost_dirs(&s.ghosts), [only_b, ga.clone(), xg.clone()]);
    let balloon_dirs: Vec<PathBuf> = s.balloons.iter().map(|e| e.dir.clone()).collect();
    assert_eq!(balloon_dirs, [ba.clone(), xb.clone()]);
    assert_eq!(s.ghosts[0].root, b);
    assert_eq!(
        s.hidden,
        [
            Hidden {
                kind: StoreKind::Ghost,
                folder: "g".into(),
                hidden: gb,
                by: ga.clone(),
            },
            Hidden {
                kind: StoreKind::Balloon,
                folder: "bal".into(),
                hidden: bb,
                by: ba.clone(),
            },
        ]
    );
    assert_eq!(list_ghosts(&roots), s.ghosts);
    assert_eq!(list_balloons(&roots), s.balloons);

    assert_eq!(find_ghost(&roots, "g").unwrap().dir, ga);
    assert_eq!(find_balloon(&roots, "bal").unwrap().dir, ba);
    assert_eq!(find_ghost(&roots, "x").unwrap().dir, xg);
    assert_eq!(find_balloon(&roots, "x").unwrap().dir, xb);
    assert!(find_ghost(&roots, "none").is_none());
}

/// descript の無い上の `x` は一覧に出せないので、下の根の `x` を隠さない。
#[test]
fn unlistable_upper_folder_does_not_hide_lower() {
    let (_tmp, a, b, roots) = two_roots("catalog-roots-unlistable");
    std::fs::create_dir_all(a.join(r"ghost\x")).unwrap();
    std::fs::create_dir_all(a.join(r"balloon\x")).unwrap();
    let gx = put_ghost_in(&b.join("ghost"), "x", "name,G");
    let bx = put_balloon(&b, "x", "B");

    assert!(survey(&roots).hidden.is_empty());
    assert_eq!(find_ghost(&roots, "x").unwrap().dir, gx);
    assert_eq!(find_balloon(&roots, "x").unwrap().dir, bx);
}

/// 大文字小文字だけ違うフォルダ名は同じ名前: 上の `Emo2` が下の `emo2` を隠し、どちらの綴りでも
/// 上が引ける。
#[test]
fn case_only_difference_hides_and_finds() {
    let (_tmp, a, b, roots) = two_roots("catalog-roots-case");
    let upper = put_ghost_in(&a.join("ghost"), "Emo2", "name,G");
    let lower = put_ghost_in(&b.join("ghost"), "emo2", "name,G");

    let s = survey(&roots);
    assert_eq!(ghost_dirs(&s.ghosts), std::slice::from_ref(&upper));
    assert_eq!(
        s.hidden,
        [Hidden {
            kind: StoreKind::Ghost,
            folder: "emo2".into(),
            hidden: lower,
            by: upper.clone(),
        }]
    );
    assert_eq!(find_ghost(&roots, "emo2").unwrap().dir, upper);
    assert_eq!(find_ghost(&roots, "EMO2").unwrap().dir, upper);
}

/// 見つからない根は 0 件として読み、下の根のものが見える。
#[test]
fn missing_root_reads_as_zero_items() {
    let tmp = TempPath::under_target("catalog-roots-missing");
    let gone = tmp.child("gone");
    let b = tmp.child("b");
    let g = put_ghost_in(&b.join("ghost"), "g", "name,G");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(gone), BasewareRoot::new(b)]);

    let s = survey(&roots);
    assert_eq!(ghost_dirs(&s.ghosts), [g]);
    assert!(s.balloons.is_empty());
    assert!(s.hidden.is_empty());
}

/// 入れる根の 4 つの分岐。
#[test]
fn install_root_branches() {
    let tmp = TempPath::under_target("catalog-roots-install");
    let gone = tmp.child("gone");
    let a = tmp.child("a");
    let b = tmp.child("b");
    std::fs::create_dir_all(&a).unwrap();
    put_ghost_in(&b.join("ghost"), "g", "name,G");
    put_balloon(&b, "bal", "B");
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(a.clone()),
        BasewareRoot::new(b.clone()),
    ]);
    let at = |root: &PathBuf| {
        Some(InstallRoot {
            root: root.clone(),
            head_skipped: None,
        })
    };

    // ① 見えているものがあればその根（種類ごとに・フォルダ名は大文字小文字を区別しない）。
    assert_eq!(install_root(&roots, StoreKind::Ghost, "G"), at(&b));
    assert_eq!(install_root(&roots, StoreKind::Balloon, "bal"), at(&b));
    // ② 無ければ先頭の根（バルーンの `g` は無い）。
    assert_eq!(install_root(&roots, StoreKind::Ghost, "new"), at(&a));
    assert_eq!(install_root(&roots, StoreKind::Balloon, "g"), at(&a));

    // ③ 先頭が見つからなければ見つかるいちばん上の根へ、飛ばした先頭を添える。
    let skipped = BasewareRoots::new(vec![
        BasewareRoot::new(gone.clone()),
        BasewareRoot::new(a.clone()),
        BasewareRoot::new(b.clone()),
    ]);
    assert_eq!(
        install_root(&skipped, StoreKind::Ghost, "new"),
        Some(InstallRoot {
            root: a.clone(),
            head_skipped: Some(gone.clone()),
        })
    );
    // 見えているものがあれば、先頭を飛ばしていても添えない。
    assert_eq!(install_root(&skipped, StoreKind::Ghost, "g"), at(&b));

    // ④ 見つかる根が無ければ無し。
    let none = BasewareRoots::new(vec![BasewareRoot::new(gone)]);
    assert_eq!(install_root(&none, StoreKind::Ghost, "new"), None);
}

/// 今の口 `new`・`single` は印の無い項目（`Plain`）を作る。印の付いた項目が無い並びは `user_root` が無し。
#[test]
fn existing_constructors_make_plain_items() {
    use crate::catalog::RootMark;
    assert_eq!(
        BasewareRoot::new(PathBuf::from(r"C:\a")).mark(),
        RootMark::Plain
    );
    let single = BasewareRoots::single(PathBuf::from(r"C:\a"));
    assert_eq!(single.roots()[0].mark(), RootMark::Plain);
    assert_eq!(single.user_root(), None);
}

/// 印の付いた項目（書ける根）は並びのどこにあっても `user_root` で引ける。
#[test]
fn marked_item_is_found_in_the_list() {
    use crate::catalog::RootMark;
    let marked = BasewareRoot::user_root(PathBuf::from(r"C:\user"), true);
    assert_eq!(marked.mark(), RootMark::UserRoot { from_env: true });
    assert_eq!(marked.dir(), Path::new(r"C:\user"));
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(PathBuf::from(r"C:\a")),
        marked.clone(),
        BasewareRoot::new(PathBuf::from(r"C:\b")),
    ]);
    assert_eq!(roots.user_root(), Some(&marked));
    // 同じ場所でも印の有無で別の項目（並びを組み直す呼び手が印を落とさないための目印）。
    assert_ne!(marked, BasewareRoot::new(PathBuf::from(r"C:\user")));
}

/// 作業フォルダ `work` の下にゴースト `ghost` とバルーン `balloon` のエイリアスを組み、2 つの根に付ける。
fn roots_with_aliases(
    label: &str,
    ghost: &str,
    balloon: &str,
) -> (TempPath, PathBuf, PathBuf, BasewareRoots, PathBuf, PathBuf) {
    let (tmp, a, b, roots) = two_roots(label);
    let work = tmp.child("work");
    let ag = put_ghost_in(&work, ghost, "name,AliasG");
    let ab = put_balloon(&work, balloon, "AliasB");
    let roots = roots.with_aliases(Aliases {
        ghosts: vec![ag.clone()],
        balloons: vec![ab.clone()],
        shells: Vec::new(),
    });
    (tmp, a, b, roots, ag, ab)
}

/// エイリアスは大小違いの同じ名前の置き場の項目を隠し、一覧・名前での引き当て・まとめての調べが
/// エイリアスを返す。エイリアスの項目の `root` はエイリアスのフォルダそのもの。
#[test]
fn alias_hides_same_name_root_items_in_union_and_lookup() {
    let (_tmp, a, b, roots, ag, ab) = roots_with_aliases("catalog-roots-alias-hide", "Emo2", "Bal");
    let gb = put_ghost_in(&b.join("ghost"), "emo2", "name,G");
    let ba = put_balloon(&a, "bal", "B");
    let other = put_ghost_in(&a.join("ghost"), "other", "name,G");

    let s = survey(&roots);
    assert_eq!(ghost_dirs(&s.ghosts), [ag.clone(), other]);
    assert_eq!(s.ghosts[0].root, ag);
    let balloon_dirs: Vec<PathBuf> = s.balloons.iter().map(|e| e.dir.clone()).collect();
    assert_eq!(balloon_dirs, std::slice::from_ref(&ab));
    assert_eq!(s.balloons[0].root, ab);
    assert_eq!(
        s.hidden,
        [
            Hidden {
                kind: StoreKind::Ghost,
                folder: "emo2".into(),
                hidden: gb,
                by: ag.clone(),
            },
            Hidden {
                kind: StoreKind::Balloon,
                folder: "bal".into(),
                hidden: ba,
                by: ab.clone(),
            },
        ]
    );
    assert_eq!(list_ghosts(&roots), s.ghosts);
    assert_eq!(list_balloons(&roots), s.balloons);
    assert_eq!(find_ghost(&roots, "emo2").unwrap().dir, ag);
    assert_eq!(find_balloon(&roots, "BAL").unwrap().dir, ab);

    // 並びにはエイリアスが載らない。
    assert_eq!(
        roots.roots(),
        [BasewareRoot::new(a.clone()), BasewareRoot::new(b.clone())]
    );
    assert_eq!(roots.ghost_stores(), [a.join("ghost"), b.join("ghost")]);
}

/// エイリアスの項目は毎回今のフォルダから読み直す: 消えたら和から外れ、置き場の項目が見える。
#[test]
fn alias_entry_is_reread_and_vanished_alias_unhides_root_item() {
    let (_tmp, _a, b, roots, ag, _ab) = roots_with_aliases("catalog-roots-alias-reread", "g", "x");
    let gb = put_ghost_in(&b.join("ghost"), "g", "name,G");
    assert_eq!(find_ghost(&roots, "g").unwrap().dir, ag);

    std::fs::remove_dir_all(&ag).unwrap();
    assert_eq!(find_ghost(&roots, "g").unwrap().dir, gb);
    assert!(survey(&roots).hidden.is_empty());
}

/// `new` は層が無く、`with_roots` は並びだけを替えて層を持ち越し、`without_aliases` は層を落とす。
#[test]
fn with_roots_carries_and_without_aliases_drops_the_layer() {
    let aliases = Aliases {
        ghosts: vec![PathBuf::from(r"C:\work\g")],
        balloons: vec![PathBuf::from(r"C:\work\b")],
        shells: vec![ShellAlias {
            ghost: "g".into(),
            dir: PathBuf::from(r"C:\work\s"),
        }],
    };
    let plain = BasewareRoots::single(PathBuf::from(r"C:\a"));
    assert_eq!(plain.aliases(), &Aliases::default());

    let roots = plain.with_aliases(aliases.clone());
    assert_eq!(roots.aliases(), &aliases);

    let swapped = roots.with_roots(vec![BasewareRoot::new(PathBuf::from(r"C:\z"))]);
    assert_eq!(swapped.roots(), [BasewareRoot::new(PathBuf::from(r"C:\z"))]);
    assert_eq!(swapped.aliases(), &aliases);

    let dropped = roots.without_aliases();
    assert_eq!(dropped.roots(), roots.roots());
    assert_eq!(dropped.aliases(), &Aliases::default());
}

/// 入れ先はエイリアスを見ない: エイリアスに隠れた置き場の項目があればその根、無ければ先頭の根。
#[test]
fn install_root_answers_the_root_hidden_by_an_alias() {
    let (_tmp, a, b, roots, _ag, _ab) =
        roots_with_aliases("catalog-roots-alias-install", "G", "Bal");
    put_ghost_in(&b.join("ghost"), "g", "name,G");
    put_balloon(&b, "bal", "B");
    let at = |root: &PathBuf| {
        Some(InstallRoot {
            root: root.clone(),
            head_skipped: None,
        })
    };

    assert_eq!(install_root(&roots, StoreKind::Ghost, "g"), at(&b));
    assert_eq!(install_root(&roots, StoreKind::Balloon, "bal"), at(&b));
    // 置き場に無ければエイリアスがあっても先頭の根。
    std::fs::remove_dir_all(b.join(r"ghost\g")).unwrap();
    assert_eq!(install_root(&roots, StoreKind::Ghost, "G"), at(&a));
}

fn unusable(
    kind: AliasKind,
    name: &str,
    ghost: Option<&str>,
    dir: &Path,
    reason: &'static str,
) -> AliasUnusable {
    AliasUnusable {
        kind,
        name: name.into(),
        ghost: ghost.map(str::to_owned),
        dir: dir.to_path_buf(),
        reason,
    }
}

/// テストの側で実体のパスを求める（`\\?\` の頭は外す）。
fn real(dir: &Path) -> PathBuf {
    let real = std::fs::canonicalize(dir).expect("実体を引ける");
    let s = real.to_str().expect("UTF-8 のパス");
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(s))
}

/// 先が無い・descript が無い・バルーンでない行は理由つきで外れ、使える行だけが表の順のまま
/// 実体のパスで残る。外した後は置き場の同じ名前の項目が見える。
#[test]
fn vet_drops_unusable_rows_and_root_items_show_again() {
    let (tmp, _a, b, roots) = two_roots("catalog-roots-vet-unusable");
    let gb = put_ghost_in(&b.join("ghost"), "g", "name,G");
    let hb = put_ghost_in(&b.join("ghost"), "h", "name,H");
    let bb = put_balloon(&b, "bal", "B");
    let emo2 = put_ghost_in(&b.join("ghost"), "emo2", "name,E");
    put(&emo2.join(r"shell\dev\descript.txt"), "name,InnerDev\r\n");

    let work = tmp.child("work");
    let ok2 = put_ghost_in(&work, "ok2", "name,O2");
    let missing = work.join("gone").join("g");
    let no_descript = work.join("h");
    std::fs::create_dir_all(&no_descript).unwrap();
    let ok1 = put_ghost_in(&work, "ok1", "name,O1");
    let plugin = work.join(r"bals\bal");
    put(&plugin.join("descript.txt"), "type,plugin\r\nname,P\r\n");
    let bare_shell = work.join(r"shells\dev");
    std::fs::create_dir_all(&bare_shell).unwrap();

    let (kept, dropped) = vet_aliases(
        &roots,
        Aliases {
            ghosts: vec![
                ok2.clone(),
                missing.clone(),
                no_descript.clone(),
                ok1.clone(),
            ],
            balloons: vec![plugin.clone()],
            shells: vec![ShellAlias {
                ghost: "emo2".into(),
                dir: bare_shell.clone(),
            }],
        },
    );
    assert_eq!(
        kept,
        Aliases {
            ghosts: vec![real(&ok2), real(&ok1)],
            balloons: Vec::new(),
            shells: Vec::new(),
        }
    );
    assert_eq!(
        dropped,
        [
            unusable(AliasKind::Ghost, "g", None, &missing, "missing"),
            unusable(AliasKind::Ghost, "h", None, &no_descript, "no_descript"),
            unusable(AliasKind::Balloon, "bal", None, &plugin, "not_balloon"),
            unusable(
                AliasKind::Shell,
                "dev",
                Some("emo2"),
                &bare_shell,
                "no_descript"
            ),
        ]
    );

    let roots = roots.with_aliases(kept);
    assert_eq!(find_ghost(&roots, "g").unwrap().dir, gb);
    assert_eq!(find_ghost(&roots, "h").unwrap().dir, hb);
    assert_eq!(find_balloon(&roots, "bal").unwrap().dir, bb);
    let shells: Vec<PathBuf> = shells_for(&roots, &emo2, true)
        .listed
        .into_iter()
        .map(|e| e.dir)
        .collect();
    assert_eq!(shells, [emo2.join(r"shell\dev")]);
}

/// `link` に `target` を指すジャンクションを作る（`cmd /c mklink /J`・管理者は要らない）。
fn junction(link: &Path, target: &Path) {
    std::fs::create_dir_all(link.parent().expect("親")).unwrap();
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("cmd を起こせる");
    assert!(
        out.status.success() && link.exists(),
        "ジャンクションを作れない"
    );
}

/// 置き場の項目と実体が同じ（綴りが大小違い・置き場の項目が作業フォルダへのジャンクション）・
/// その下（置き場のゴーストの中のシェル）・その上（置き場の `balloon\` そのもの）の行は
/// `inside_root` で外れ、無関係な行は実体のパスで残る。
#[test]
fn vet_drops_aliases_overlapping_root_items_by_real_path() {
    let (tmp, a, b, roots) = two_roots("catalog-roots-vet-overlap");
    let emo2 = put_ghost_in(&a.join("ghost"), "emo2", "name,E");
    put(&emo2.join(r"shell\dev\descript.txt"), "name,InnerDev\r\n");
    put_balloon(&a, "bal", "B");
    put(&a.join(r"balloon\descript.txt"), "name,Store\r\n");

    let work = tmp.child("work");
    let linked = put_ghost_in(&work, "linked", "name,L");
    junction(&b.join(r"ghost\linked"), &linked);
    let other = put_ghost_in(&work, "other", "name,O");

    let same = a.join(r"GHOST\EMO2");
    let under = emo2.join(r"shell\dev");
    let above = a.join("balloon");
    let (kept, dropped) = vet_aliases(
        &roots,
        Aliases {
            ghosts: vec![same.clone(), linked.clone(), other.clone()],
            balloons: vec![above.clone()],
            shells: vec![ShellAlias {
                ghost: "emo2".into(),
                dir: under.clone(),
            }],
        },
    );
    assert_eq!(
        kept,
        Aliases {
            ghosts: vec![real(&other)],
            balloons: Vec::new(),
            shells: Vec::new(),
        }
    );
    assert!(!kept.ghosts[0].to_string_lossy().starts_with(r"\\?\"));
    assert_eq!(
        dropped,
        [
            unusable(AliasKind::Ghost, "EMO2", None, &same, "inside_root"),
            unusable(AliasKind::Ghost, "linked", None, &linked, "inside_root"),
            unusable(AliasKind::Balloon, "balloon", None, &above, "inside_root"),
            unusable(AliasKind::Shell, "dev", Some("emo2"), &under, "inside_root"),
        ]
    );
}

/// 末尾のフォルダが別の名前のゴーストへのジャンクションでも、残す行は書いた名前のままで、
/// その名前で引き当てられる。
#[test]
fn vet_keeps_the_written_last_folder_when_it_is_a_junction() {
    let (tmp, _a, _b, roots) = two_roots("catalog-roots-vet-leaf-junction");
    let src = put_ghost_in(&tmp.child("git"), "ghost-src", "name,S");
    let written = tmp.child("dev").join("emo2");
    junction(&written, &src);

    let (kept, dropped) = vet_aliases(
        &roots,
        Aliases {
            ghosts: vec![written.clone()],
            ..Aliases::default()
        },
    );
    assert!(dropped.is_empty());
    let kept_dir = real(&tmp.child("dev")).join("emo2");
    assert_eq!(kept.ghosts, std::slice::from_ref(&kept_dir));
    let roots = roots.with_aliases(kept);
    assert_eq!(find_ghost(&roots, "emo2").unwrap().dir, kept_dir);
    assert!(find_ghost(&roots, "ghost-src").is_none());
}

/// 長いパスの頭はドライブと UNC だけ外し、ほかの形はそのまま。
#[test]
fn verbatim_prefix_is_stripped_for_disk_and_unc_only() {
    assert_eq!(
        strip_verbatim(PathBuf::from(r"\\?\C:\work\emo2")),
        PathBuf::from(r"C:\work\emo2")
    );
    assert_eq!(
        strip_verbatim(PathBuf::from(r"\\?\UNC\srv\share\emo2")),
        PathBuf::from(r"\\srv\share\emo2")
    );
    assert_eq!(
        strip_verbatim(PathBuf::from(r"C:\work\emo2")),
        PathBuf::from(r"C:\work\emo2")
    );
    let volume = PathBuf::from(r"\\?\Volume{0a1b2c3d-0000-0000-0000-000000000000}\emo2");
    assert_eq!(strip_verbatim(volume.clone()), volume);
}

/// 由来はエイリアスのフォルダそのもの、またはゴーストのエイリアスの下。綴りの大小と末尾の
/// 区切りは問わず、名前の続く別のフォルダ・親・無関係なフォルダは外れる。
#[test]
fn alias_origin_matches_alias_dirs_and_ghost_subtrees_by_spelling() {
    let roots = BasewareRoots::single(PathBuf::from(r"C:\areka")).with_aliases(Aliases {
        ghosts: vec![PathBuf::from(r"C:\Work\Emo2")],
        balloons: vec![PathBuf::from(r"C:\Work\Bal")],
        shells: vec![ShellAlias {
            ghost: "emo2".into(),
            dir: PathBuf::from(r"C:\Work\Shells\dev"),
        }],
    });
    let origin = |p: &str| is_alias_origin(&roots, Path::new(p));

    assert!(origin(r"c:\work\emo2\"));
    assert!(origin(r"C:\WORK\EMO2\shell\master"));
    assert!(origin(r"c:\work\bal"));
    assert!(origin(r"C:\Work\Shells\DEV"));
    assert!(!origin(r"C:\Work\Emo2x"));
    assert!(!origin(r"C:\Work"));
    assert!(!origin(r"C:\areka\ghost\emo2"));
    assert!(!is_alias_origin(
        &roots.without_aliases(),
        Path::new(r"C:\Work\Emo2")
    ));
}

/// 空のパスはどのエイリアスにも当たらず、記録も出さない。
#[test]
fn empty_path_is_not_alias_origin_and_logs_nothing() {
    let roots = BasewareRoots::single(PathBuf::from(r"C:\areka")).with_aliases(Aliases {
        ghosts: vec![PathBuf::from(r"C:\Work\Emo2")],
        balloons: vec![],
        shells: vec![],
    });
    let mut got = true;
    let events = crate::test_log_capture::capture(|| got = is_alias_origin(&roots, Path::new("")));

    assert!(!got);
    assert!(events.is_empty(), "{events:?}");
}
