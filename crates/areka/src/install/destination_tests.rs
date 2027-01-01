//! 並びでインストールの宛先の根に答える部品の決定論テスト。

use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_nar::InstallRoots;
use temp_path_kit::TempPath;

use super::*;
use crate::file_tree_test_support::{hold, tree};
use areka_session::descript_file_test_support::write_descript;
use log_capture_kit::{capture, events_named};

pub(super) fn put_ghost(root: &Path, folder: &str) {
    write_descript(
        &root.join("ghost").join(folder).join("ghost").join("master"),
        "name,X",
    );
}

fn put_balloon(root: &Path, folder: &str) {
    write_descript(&root.join("balloon").join(folder), "name,B");
}

fn list(dirs: &[PathBuf]) -> BasewareRoots {
    BasewareRoots::new(dirs.iter().cloned().map(BasewareRoot::new).collect())
}

#[test]
fn new_items_go_to_head_root_and_existing_ones_to_their_root() {
    let tmp = TempPath::under_target("install-destination-two-roots");
    let (one, two) = (tmp.child("one"), tmp.child("two"));
    std::fs::create_dir_all(&one).expect("根 1");
    put_ghost(&two, "Below");
    put_balloon(&two, "bln");
    let dest = CatalogDestinations::new(list(&[one.clone(), two.clone()])).expect("作れる");
    let (answers, events) = capture(|| {
        [
            dest.ghost_root("Fresh"),
            dest.ghost_root("below"),
            dest.balloon_root("Fresh"),
            dest.balloon_root("BLN"),
        ]
    });
    assert_eq!(
        answers,
        [one.clone(), two.clone(), one, two],
        "(新しいゴースト→先頭・すでにあるゴースト→その根・新しいバルーン→先頭・すでにあるバルーン→その根)"
    );
    assert_eq!(
        events_named(&events, "install_head_root_skipped").len(),
        0,
        "先頭が見つかるなら warn は無い"
    );
}

#[test]
fn missing_head_root_answers_topmost_found_and_warns() {
    let tmp = TempPath::under_target("install-destination-head-missing");
    let (gone, two, three) = (tmp.child("gone"), tmp.child("two"), tmp.child("three"));
    std::fs::create_dir_all(&two).expect("根 2");
    std::fs::create_dir_all(&three).expect("根 3");
    let dest = CatalogDestinations::new(list(&[gone.clone(), two.clone(), three])).expect("作れる");
    let (answer, events) = capture(|| dest.ghost_root("Fresh"));
    assert_eq!(answer, two, "見つかるいちばん上");
    let warn = events_named(&events, "install_head_root_skipped")
        .first()
        .copied()
        .expect("warn が残る");
    assert_eq!(warn.level, tracing::Level::WARN);
    assert_eq!(
        (warn.field("head_root"), warn.field("root")),
        (
            Some(gone.display().to_string().as_str()),
            Some(two.display().to_string().as_str())
        )
    );
}

#[test]
fn cannot_be_built_without_any_found_root() {
    let tmp = TempPath::under_target("install-destination-none");
    assert!(CatalogDestinations::new(list(&[tmp.child("a"), tmp.child("b")])).is_none());
}

#[test]
fn answers_built_root_when_all_roots_vanish_after_build() {
    let tmp = TempPath::under_target("install-destination-vanish");
    let one = tmp.child("one");
    std::fs::create_dir_all(&one).expect("根 1");
    let dest = CatalogDestinations::new(list(std::slice::from_ref(&one))).expect("作れる");
    std::fs::remove_dir_all(&one).expect("根を消す");
    assert_eq!(dest.balloon_root("Fresh"), one);
}

/// 起動中のゴーストの根が並びから外れ、別の根に同じフォルダ名が見えていても、起動中のゴーストの
/// フォルダ名には起動中のゴーストの根を答える。別のフォルダ名は並びの先頭から探した根を答える。
#[test]
fn running_ghost_folder_answers_its_own_root_even_off_the_list() {
    let tmp = TempPath::under_target("install-destination-running-pin");
    let (gone, seen) = (tmp.child("a"), tmp.child("b"));
    put_ghost(&gone, "Emo");
    put_ghost(&seen, "emo");
    let dest = CatalogDestinations::new(list(std::slice::from_ref(&seen)))
        .expect("作れる")
        .with_running(Some(gone.join("ghost").join("Emo")));
    let (answers, events) = capture(|| [dest.ghost_root("EMO"), dest.ghost_root("Fresh")]);
    assert_eq!(
        answers,
        [gone, seen],
        "(起動中→その根・別の名前→並びの答え)"
    );
    assert!(!events_named(&events, "install_running_ghost_root_kept").is_empty());
}

/// エイリアス付きの並びで作っても、起動中のゴーストがエイリアスなら、同じフォルダ名にも
/// エイリアスの 2 つ上ではなく置き場の根を答える。
#[test]
fn alias_running_ghost_never_answers_under_the_alias() {
    let tmp = TempPath::under_target("install-destination-alias-running");
    let (seen, alias) = (tmp.child("root"), tmp.child("dev").join("Emo"));
    put_ghost(&seen, "emo");
    write_descript(&alias.join("ghost").join("master"), "name,X");
    let roots = list(std::slice::from_ref(&seen)).with_aliases(areka_ghost::Aliases {
        ghosts: vec![alias.clone()],
        ..Default::default()
    });
    let dest = CatalogDestinations::new(roots)
        .expect("作れる")
        .with_running(Some(alias));
    let (answers, events) = capture(|| [dest.ghost_root("EMO"), dest.ghost_root("Fresh")]);
    assert_eq!(
        answers,
        [seen.clone(), seen],
        "(同じ名前→置き場の根・新しい名前→置き場の根)"
    );
    assert!(events_named(&events, "install_running_ghost_root_kept").is_empty());
}

// ---- 並びを宛先にして入れる（install_into） ----

use std::collections::BTreeMap;

use crate::install::procedure::procedure_test_support::{
    ghost_nar as shared_ghost_nar, shell_nar, supplement_nar, write_nar,
};
use areka_nar::NarArchive;

/// ゴースト `directory` の書庫（`balloon` が在れば同梱のバルーン `kaku` つき）を開く。
fn ghost_nar(tmp: &TempPath, directory: &str, balloon: bool) -> NarArchive {
    let builder = if balloon {
        shared_ghost_nar(
            directory,
            &["balloon.directory,kaku", "balloon.source.directory,kaku"],
        )
        .file("kaku/descript.txt", b"charset,UTF-8\r\nname,K\r\n")
        .done()
    } else {
        shared_ghost_nar(directory, &[])
    };
    NarArchive::open(&write_nar(tmp, &format!("{directory}.nar"), builder)).expect("書庫を開ける")
}

/// 新しいゴーストは先頭の根へ、同梱のバルーンはそのゴーストの中へ入り、要素ごとに `install_placed`。
/// 別の根に在る同じフォルダ名のバルーンには触らない。
#[test]
fn new_ghost_goes_to_head_and_companion_balloon_inside_it() {
    let tmp = TempPath::under_target("install-into-companion");
    let (one, two) = (tmp.child("one"), tmp.child("two"));
    std::fs::create_dir_all(&one).expect("根 1");
    put_balloon(&two, "kaku");
    let below = tree(&two);
    let archive = ghost_nar(&tmp, "fresh", true);

    let (result, events) =
        capture(|| install_into(&list(&[one.clone(), two.clone()]), &archive, None, None));
    result.expect("入る");
    assert!(
        one.join("ghost/fresh/ghost/master/descript.txt").is_file(),
        "ゴーストは先頭の根"
    );
    assert!(
        !one.join("balloon").exists(),
        "先頭の根の置き場にバルーンを作らない"
    );
    assert_eq!(
        std::fs::read(one.join("ghost/fresh/balloon/kaku/descript.txt")).expect("入る"),
        b"charset,UTF-8\r\nname,K\r\n",
        "同梱のバルーンはゴーストの中"
    );
    assert_eq!(
        tree(&two),
        below,
        "別の根の同じフォルダ名は 1 バイトも変わらない"
    );
    let placed: Vec<_> = events_named(&events, "install_placed")
        .into_iter()
        .map(|e| {
            (
                e.field("root").map(str::to_owned),
                e.field("folder").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        placed,
        [
            (Some(one.display().to_string()), Some("fresh".to_owned())),
            (Some(one.display().to_string()), Some("kaku".to_owned())),
        ]
    );
}

/// すでにあるゴーストは見えている上の根で上書きされ、下の根の同じ名前には触らない。
#[test]
fn existing_ghost_is_overwritten_in_its_root_and_the_hidden_one_is_untouched() {
    let tmp = TempPath::under_target("install-into-existing");
    let (one, two) = (tmp.child("one"), tmp.child("two"));
    put_ghost(&one, "Dup");
    put_ghost(&two, "dup");
    let below = tree(&two);
    let archive = ghost_nar(&tmp, "dup", false);

    install_into(&list(&[one.clone(), two.clone()]), &archive, None, None).expect("入る");
    assert_eq!(
        std::fs::read(one.join("ghost/Dup/ghost/master/descript.txt")).expect("上書き"),
        b"charset,UTF-8\r\nname,Newbie\r\n"
    );
    assert_eq!(tree(&two), below, "下の根の同じ名前は 1 バイトも変わらない");
}

/// 別の根の同じフォルダ名のバルーンが使用中（掴まれている）でも、同梱はゴーストの中へ入り、
/// 掴まれたほうは 1 バイトも変わらない（同梱は根の置き場を宛先にしない）。
#[test]
fn a_held_root_balloon_of_the_same_name_does_not_block_the_companion() {
    let tmp = TempPath::under_target("install-into-held-root-balloon");
    let (one, two) = (tmp.child("one"), tmp.child("two"));
    std::fs::create_dir_all(&one).expect("根 1");
    put_balloon(&two, "kaku");
    let second = tree(&two);
    let archive = ghost_nar(&tmp, "fresh", true);
    // 読みだけを共有して掴む（areka-nar の檻と同じ型）。宛先なら確定の入れ替えが失敗する。
    let handle = hold(&two.join("balloon/kaku/descript.txt"));

    let outcome = install_into(&list(&[one.clone(), two.clone()]), &archive, None, None);
    drop(handle);
    outcome.expect("同梱の宛先は掴まれたバルーンではない");
    assert!(one.join("ghost/fresh/balloon/kaku/descript.txt").is_file());
    assert_eq!(
        tree(&two)
            .into_iter()
            .filter(|(p, _)| !p.starts_with(".nar-work"))
            .collect::<BTreeMap<_, _>>(),
        second,
        "2 つ目の根の同じフォルダ名は元のまま"
    );
}

/// 見つかる根が無ければ入れずに error `install_no_root` を残し、書く前の失敗として返す。
/// 段は `Stage` なので、失敗理由の語は `fileio`。
#[test]
fn no_found_root_fails_before_writing_with_an_error() {
    let tmp = TempPath::under_target("install-into-no-root");
    let archive = ghost_nar(&tmp, "fresh", false);
    let (result, events) = capture(|| {
        install_into(
            &list(&[tmp.child("a"), tmp.child("b")]),
            &archive,
            None,
            None,
        )
    });
    assert!(
        matches!(
            result,
            Err(NarError::Io {
                phase: IoPhase::Stage,
                rolled_back: true,
                ..
            })
        ),
        "{result:?}"
    );
    let error = result.expect_err("入らない");
    assert_eq!(
        crate::install::judge::failure_word(&error).as_ref_str(),
        "fileio"
    );
    let logged = events_named(&events, "install_no_root")
        .first()
        .copied()
        .expect("error が残る");
    assert_eq!(logged.level, tracing::Level::ERROR);
    assert!(!tmp.child("a").exists(), "何も作らない");
}

// ---- 同梱の物は写しの根で答える ----

/// 並び `[書ける根（印付き）, 実行ファイルの隣]` と、実行ファイルの隣の同梱のゴースト `emo2`。
fn bundled(label: &str) -> (TempPath, PathBuf, PathBuf) {
    let tmp = TempPath::under_target(label);
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    std::fs::create_dir_all(&user).expect("書ける根");
    put_ghost(&exe, "emo2");
    (tmp, user, exe)
}

/// 同梱のゴーストへシェルを足すとき（`ghost_root(対象)`）、写してから写しの根を並びの綴りで答える。
/// 2 回目は写しが見えているのでそのまま写しの根（写し直さない）。
#[test]
fn bundled_ghost_answers_the_copy_root() {
    let (_tmp, user, exe) = bundled("install-destination-bundled-copy");
    let roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    let dest = CatalogDestinations::new(roots)
        .expect("作れる")
        .with_exe_dir(Some(exe.clone()));
    assert_eq!(dest.ghost_root("EMO2"), user, "写しの根");
    let copy = user.join("ghost").join("emo2");
    assert_eq!(
        tree(&copy),
        tree(&exe.join("ghost").join("emo2")),
        "同梱の中身が写っている"
    );
    assert_eq!(dest.ghost_root("emo2"), user, "2 回目も写しの根");
    assert_eq!(dest.ghost_root("Fresh"), user, "新しい物は先頭の根");
}

/// 最上位のシェルも同じ: 新しい名前は先頭の根、実行ファイルの隣に在る名前は写してから写しの根。
#[test]
fn bundled_shared_shell_answers_the_copy_root() {
    let (_tmp, user, exe) = bundled("install-destination-shared-shell-copy");
    let original = exe.join("shell").join("dress");
    write_descript(&original, "name,D");
    let roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    let dest = CatalogDestinations::new(roots)
        .expect("作れる")
        .with_exe_dir(Some(exe));
    assert_eq!(dest.shell_root("Fresh"), user);
    assert!(!user.join("shell").exists(), "新しい名前では写さない");
    assert_eq!(dest.shell_root("DRESS"), user);
    assert_eq!(tree(&user.join("shell").join("dress")), tree(&original));
}

/// 印の無い並びでは写さず、同梱のゴーストの根を答える。
#[test]
fn unmarked_list_answers_the_bundled_root() {
    let (_tmp, user, exe) = bundled("install-destination-bundled-unmarked");
    let dest = CatalogDestinations::new(list(&[user.clone(), exe.clone()]))
        .expect("作れる")
        .with_exe_dir(Some(exe.clone()));
    assert_eq!(dest.ghost_root("emo2"), exe, "同梱のゴーストの根");
    assert!(!user.join("ghost").exists(), "写さない");
}

// ---- 根の置き場の同名と以前の同梱に触らない ----

/// 同梱のバルーン `kaku` つきのシェル `dress` の書庫を開く。
fn shell_nar_with_companion(tmp: &TempPath) -> NarArchive {
    let builder = shell_nar(
        "emo2",
        &["balloon.directory,kaku", "balloon.source.directory,kaku"],
    )
    .file("kaku/descript.txt", b"charset,UTF-8\r\nname,K\r\n")
    .done();
    NarArchive::open(&write_nar(tmp, "dress.nar", builder)).expect("書庫を開ける")
}

/// 実行ファイルの隣の根に同じフォルダ名のバルーン `kaku` が在っても、ゴーストの書庫・シェルの書庫の
/// 同梱はそれを写さず（書ける根の `balloon\` を作らない＝`copied_root` を通らない）上書きもしない。
#[test]
fn bundled_root_balloon_of_the_same_name_is_neither_copied_nor_overwritten() {
    let (tmp, user, exe) = bundled("install-destination-companion-bundled-balloon");
    put_balloon(&exe, "kaku");
    let before = tree(&exe.join("balloon"));
    let roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    let dest = CatalogDestinations::new(roots)
        .expect("作れる")
        .with_exe_dir(Some(exe.clone()));

    let ghost = ghost_nar(&tmp, "fresh", true);
    ghost
        .install(&InstallRequest {
            roots: &dest,
            target_ghost: None,
        })
        .expect("ゴーストの書庫が入る");
    let shell = shell_nar_with_companion(&tmp);
    shell
        .install(&InstallRequest {
            roots: &dest,
            target_ghost: Some("emo2"),
        })
        .expect("シェルの書庫が入る");

    for ghost in ["fresh", "emo2"] {
        assert_eq!(
            std::fs::read(
                user.join("ghost")
                    .join(ghost)
                    .join("balloon/kaku/descript.txt")
            )
            .expect("同梱はゴーストの中"),
            b"charset,UTF-8\r\nname,K\r\n",
            "{ghost}"
        );
    }
    assert!(
        !user.join("balloon").exists(),
        "実行ファイルの隣の同じフォルダ名を書ける根へ写さない"
    );
    assert_eq!(
        tree(&exe.join("balloon")),
        before,
        "実行ファイルの隣の同じフォルダ名は 1 バイトも変わらない"
    );
}

/// 以前の areka が根へ入れた同梱 `kaku` は、そのゴーストを上書きインストールしても根のまま残り、
/// 根の項目として候補に出る（同梱はゴーストの中へ入り、そのゴーストからは隠れる）。
#[test]
fn a_companion_installed_into_the_root_earlier_stays_a_root_entry() {
    let tmp = TempPath::under_target("install-into-earlier-root-companion");
    let root = tmp.child("root");
    put_ghost(&root, "fresh");
    put_ghost(&root, "other");
    put_balloon(&root, "kaku");
    let earlier = tree(&root.join("balloon"));
    let archive = ghost_nar(&tmp, "fresh", true);

    install_into(&list(std::slice::from_ref(&root)), &archive, None, None).expect("入る");

    let old = root.join("balloon").join("kaku");
    assert_eq!(
        tree(&root.join("balloon")),
        earlier,
        "根の同梱は移さず消さず変えない"
    );
    assert!(root.join("ghost/fresh/balloon/kaku/descript.txt").is_file());
    let roots = list(std::slice::from_ref(&root));
    let other = areka_ghost::catalog_roots::balloons_for(&roots, &root.join("ghost/other"));
    assert!(
        other.listed.iter().any(|e| e.dir == old && e.root == root),
        "根の項目として候補に出る: {:?}",
        other.listed
    );
    let fresh = areka_ghost::catalog_roots::balloons_for(&roots, &root.join("ghost/fresh"));
    assert!(
        fresh.hidden.iter().any(|h| h.hidden == old),
        "入れたゴーストからはゴーストの中が先: {:?}",
        fresh.hidden
    );
}

// ---- 入れ先が行き先になるときは断る ----

use areka_session::package::InstallSide;

/// 並び `[書ける根（印付き）, 入れ先]`。入れ先には同梱のゴースト・バルーン・最上位のシェル。
fn packaged(label: &str) -> (TempPath, PathBuf, PathBuf) {
    let (tmp, user, exe) = bundled(label);
    put_balloon(&exe, "kaku");
    write_descript(&exe.join("shell").join("dress"), "name,D");
    (tmp, user, exe)
}

fn packaged_dest(user: &Path, exe: &Path, side: InstallSide) -> CatalogDestinations {
    CatalogDestinations::new(BasewareRoots::new(vec![
        BasewareRoot::user_root(user.to_path_buf(), false),
        BasewareRoot::new(exe.to_path_buf()),
    ]))
    .expect("作れる")
    .with_exe_dir(Some(exe.to_path_buf()))
    .with_install_side(side)
}

fn sealed(exe: &Path) -> InstallSide {
    InstallSide::Sealed {
        dir: exe.to_path_buf(),
    }
}

type Answer = fn(&CatalogDestinations) -> PathBuf;

const KINDS: [(&str, Answer); 3] = [
    ("ghost", |d| d.ghost_root("emo2")),
    ("balloon", |d| d.balloon_root("kaku")),
    ("shell", |d| d.shell_root("dress")),
];

/// 断った根 `refused` を指す、何も書いていない失敗で、失敗理由の語は `fileio`。
fn assert_fileio(result: Result<InstallOutcome, NarError>, refused: &Path) {
    let error = result.expect_err("入らない");
    assert!(
        matches!(
            &error,
            NarError::Io { archive, path, committed, rolled_back: true, .. }
                if archive.is_file() && path == refused && committed.is_empty()
        ),
        "{error:?}"
    );
    assert_eq!(
        crate::install::judge::failure_word(&error).as_ref_str(),
        "fileio",
        "{error:?}"
    );
}

/// 写しに失敗した物の行き先は、守るときは在りえない根（error 1 件）。守らないときは今と同じ元の根。
#[test]
fn a_failed_copy_is_refused_only_when_the_install_folder_is_sealed() {
    for (kind, answer) in KINDS {
        let (_tmp, user, exe) = packaged(&format!("install-destination-sealed-copy-{kind}"));
        // 写し先の親をファイルにして、写しを失敗させる。
        std::fs::write(user.join(kind), b"x").expect("置き場を塞ぐ");
        let before = tree(&exe);

        let open = packaged_dest(&user, &exe, InstallSide::Open);
        assert_eq!(answer(&open), exe, "{kind}: 守らないときは元の根");

        let dest = packaged_dest(&user, &exe, sealed(&exe));
        let (got, events) = capture(|| answer(&dest));
        assert_eq!(got, PathBuf::new(), "{kind}");
        assert_eq!(
            events_named(&events, "install_folder_refused").len(),
            1,
            "{kind}"
        );
        assert_eq!(tree(&exe), before, "{kind}: 入れ先は変わらない");
    }
}

/// 写しに失敗した物へ書庫を入れると、書けない失敗になり、入れ先には作業フォルダもできない。
#[test]
fn installing_over_a_failed_copy_leaves_the_install_folder_untouched() {
    let (tmp, user, exe) = packaged("install-destination-sealed-install");
    std::fs::write(user.join("ghost"), b"x").expect("置き場を塞ぐ");
    let before = tree(&exe);
    let dest = packaged_dest(&user, &exe, sealed(&exe));

    let ghost = ghost_nar(&tmp, "emo2", false);
    let shell = shell_nar_with_companion(&tmp);
    let supplement = open_supplement(&tmp);
    for (archive, target) in [
        (&ghost, None),
        (&shell, Some("emo2")),
        (&supplement, Some("emo2")),
    ] {
        let (result, events) = capture(|| dest.install(archive, target));
        assert_fileio(result, &exe);
        assert_eq!(events_named(&events, "install_folder_refused").len(), 1);
    }
    assert_eq!(tree(&exe), before, "入れ先は変わらない");
}

fn open_supplement(tmp: &TempPath) -> NarArchive {
    NarArchive::open(&write_nar(tmp, "extra.nar", supplement_nar("さくら"))).expect("書庫を開ける")
}

/// 起動中のゴーストが入れ先の中にいるときも、その根へは入れない。
#[test]
fn a_running_ghost_inside_the_sealed_folder_is_not_written_to() {
    let (tmp, user, exe) = packaged("install-destination-sealed-running");
    let before = tree(&exe);
    let running = Some(exe.join("ghost").join("emo2"));

    let open = packaged_dest(&user, &exe, InstallSide::Open).with_running(running.clone());
    assert_eq!(open.ghost_root("emo2"), exe, "守らないときは起動中の根");

    let dest = packaged_dest(&user, &exe, sealed(&exe)).with_running(running);
    let supplement = open_supplement(&tmp);
    let (result, events) = capture(|| dest.install(&supplement, Some("emo2")));
    assert_fileio(result, &exe);
    assert_eq!(events_named(&events, "install_folder_refused").len(), 1);
    assert_eq!(tree(&exe), before, "入れ先は変わらない");
}

/// 先頭の根が消えて新しい物の行き先が入れ先になるときも、守るなら断る。
#[test]
fn a_vanished_head_root_does_not_send_new_items_into_the_sealed_folder() {
    let (tmp, user, exe) = packaged("install-destination-sealed-head-missing");
    std::fs::remove_dir_all(&user).expect("先頭の根を消す");
    let before = tree(&exe);

    let open = packaged_dest(&user, &exe, InstallSide::Open);
    assert_eq!(open.ghost_root("Fresh"), exe, "守らないときは次の根");

    let dest = packaged_dest(&user, &exe, sealed(&exe));
    for answer in [
        dest.ghost_root("Fresh"),
        dest.balloon_root("Fresh"),
        dest.shell_root("Fresh"),
    ] {
        assert_eq!(answer, PathBuf::new());
    }
    let fresh = ghost_nar(&tmp, "fresh", true);
    let (result, events) = capture(|| dest.install(&fresh, None));
    assert_fileio(result, &exe);
    assert_eq!(events_named(&events, "install_folder_refused").len(), 1);
    assert_eq!(tree(&exe), before, "入れ先は変わらない");
}
