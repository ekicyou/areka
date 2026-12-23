//! `catalog` の核となる採否と素性の決定論テスト。
//!
//! 根は `temp-path-kit` の一時フォルダへその場で組むか（構成は
//! `catalog_test_support::temp_root`）、検体の根（`SampleRoot::acquire("emo2")`）を借りる。
//! 足すテストは列挙の採否と素性の判断分岐に限る。

use super::test_support::{
    TARGET, TempRoot, catalog_warns, hold_exclusive, put, put_ghost_in, sjis_descript, temp_root,
};
use super::*;
use crate::test_log_capture::{assert_logged_event, capture};
use std::fs;
use temp_path_kit::TempPath;
use tracing::Level;

#[test]
fn basewareroot_composes_store_paths_without_touching_fs() {
    let root = BasewareRoot::new(PathBuf::from("Z:/no/such/root"));
    assert_eq!(root.dir(), Path::new("Z:/no/such/root"));
    assert_eq!(
        root.ghost_store(),
        Path::new("Z:/no/such/root").join("ghost")
    );
    assert_eq!(
        root.balloon_store(),
        Path::new("Z:/no/such/root").join("balloon")
    );
    assert_eq!(
        root.ghost_dir("a"),
        Path::new("Z:/no/such/root").join("ghost").join("a")
    );
    assert_eq!(
        root.balloon_dir("b"),
        Path::new("Z:/no/such/root").join("balloon").join("b")
    );
}

#[test]
fn missing_stores_list_zero() {
    let tmp = TempPath::new("catalog-missing");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    assert!(scan_ghosts(&root).is_empty());
    assert!(scan_balloons(&root).is_empty());
    assert!(list_shells(&root.ghost_dir("nobody")).is_empty());
}

#[test]
fn ghosts_are_folders_with_master_descript_in_byte_order() {
    let tmp = TempPath::new("catalog-ghosts");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    put_ghost_in(&root.ghost_store(), "b", "charset,UTF-8\nname,Bee\n");
    // Windows の fs は大小を区別しないので、大文字は別の綴り（`Z`）で置く。
    put_ghost_in(&root.ghost_store(), "Z", "charset,UTF-8\nName,Upper\n");
    put_ghost_in(&root.ghost_store(), "a", "charset,UTF-8\n");
    // descript の無いフォルダとフォルダ以外の項目は返さない。
    fs::create_dir_all(root.ghost_dir("no-descript").join("ghost").join("master")).unwrap();
    put(&root.ghost_store().join("stray.txt"), b"x");

    let listed = scan_ghosts(&root);
    let folders: Vec<&str> = listed.iter().map(|g| g.identity.folder.as_str()).collect();
    assert_eq!(folders, ["Z", "a", "b"], "バイト順（要件 2.5）");
    assert_eq!(listed[0].dir, root.ghost_dir("Z"));
    // 鍵は ASCII 小文字化して引く。
    assert_eq!(listed[0].identity.name.as_deref(), Some("Upper"));
    assert_eq!(listed[1].identity.name, None);
}

#[test]
fn identity_reads_seven_items_and_decodes_shift_jis() {
    let tmp = TempPath::new("catalog-identity");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let mut sjis = sjis_descript();
    sjis.extend_from_slice(b"readme,manual.txt\n");
    let dir = root.balloon_dir("sjis");
    put(&dir.join("descript.txt"), &sjis);
    put(&dir.join("manual.txt"), b"m");
    put(&dir.join("thumbnail.png"), b"p");

    let listed = scan_balloons(&root);
    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0].identity,
        Identity {
            folder: "sjis".into(),
            name: Some("吹き出し".into()),
            craftman: Some("stayse".into()),
            craftmanw: Some("作者".into()),
            id: Some("StayseeBalloon".into()),
            readme: Some(dir.join("manual.txt")),
            has_thumbnail: true,
        }
    );
}

#[test]
fn readme_falls_back_to_the_default_names_when_the_key_is_absent_or_dangling() {
    let tmp = TempPath::new("catalog-readme");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let with = put_ghost_in(&root.ghost_store(), "with", "charset,UTF-8\n");
    put(&with.join("readme.txt"), b"r");
    let dangling = put_ghost_in(
        &root.ghost_store(),
        "dangling",
        "charset,UTF-8\nreadme,gone.txt\n",
    );
    put(&dangling.join("readme.txt"), b"r");

    let listed = scan_ghosts(&root);
    assert_eq!(listed[0].identity.folder, "dangling");
    assert_eq!(listed[0].identity.readme, Some(dangling.join("readme.txt")));
    assert_eq!(listed[1].identity.readme, Some(with.join("readme.txt")));
    assert!(!listed[1].identity.has_thumbnail);
}

#[test]
fn balloons_keep_absent_or_balloon_type_and_warn_on_others() {
    let tmp = TempPath::new("catalog-balloons");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    put(
        &root.balloon_dir("plain").join("descript.txt"),
        b"charset,UTF-8\n",
    );
    put(
        &root.balloon_dir("typed").join("descript.txt"),
        b"charset,UTF-8\nTYPE, Balloon\n",
    );
    put(
        &root.balloon_dir("plugin").join("descript.txt"),
        b"charset,UTF-8\ntype,plugin\n",
    );

    let mut listed = Vec::new();
    let events = capture(|| listed = scan_balloons(&root));
    let folders: Vec<&str> = listed.iter().map(|b| b.identity.folder.as_str()).collect();
    assert_eq!(folders, ["plain", "typed"]);
    assert_logged_event(&events, Level::WARN, TARGET, "catalog_type_not_balloon");
}

/// 無印と `balloon0` の両方 → 無印が最初の 1 個（`balloon0` は読まれない）・install.txt が無い → 無し。
/// 番号付きだけの場面は `catalog_standard_balloon_tests.rs`。
#[test]
fn companion_balloon_reads_one_key() {
    let tmp = TempPath::new("catalog-install");
    let with = tmp.path().join("with");
    put(
        &with.join("install.txt"),
        b"charset,UTF-8\nBalloon.Directory, kaku \nballoon0.directory,other\n",
    );
    assert_eq!(companion_balloon(&with).as_deref(), Some("kaku"));
    assert_eq!(companion_balloon(&tmp.path().join("none")), None);
}

/// 空の値（trim 後に空）はどの鍵でも「無し」（空の値は仕様が定めないので無しに倒す）。
#[test]
fn empty_values_count_as_absent() {
    let tmp = TempPath::new("catalog-empty");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ghost = put_ghost_in(
        &root.ghost_store(),
        "g",
        "charset,UTF-8\nname,\ncraftman, \ncraftmanw,\nid,\nreadme,\n",
    );
    put(
        &ghost.join("shell").join("s").join("descript.txt"),
        b"charset,UTF-8\nmenu,\n",
    );
    put(
        &ghost.join("install.txt"),
        b"charset,UTF-8\nballoon.directory, \n",
    );
    put(
        &root.balloon_dir("b").join("descript.txt"),
        b"charset,UTF-8\ntype,\n",
    );

    let ghosts = scan_ghosts(&root);
    assert_eq!(
        ghosts[0].identity,
        Identity {
            folder: "g".into(),
            ..Identity::default()
        }
    );
    assert_eq!(list_shells(&ghost).len(), 1, "menu, は隠さない");
    assert_eq!(companion_balloon(&ghost), None);
    let mut balloons = Vec::new();
    let events = capture(|| balloons = scan_balloons(&root));
    assert_eq!(balloons.len(), 1, "type, は type 無しと同じ");
    assert!(
        events.iter().all(|e| e.target != TARGET),
        "type, は warn! しない: {events:?}"
    );
}

/// `icon` は書かれたままの値を持ち、空の値と書かれていないゴーストは無し（何も記録しない）。
#[test]
fn icon_is_listed_as_written_and_absent_when_empty_or_missing() {
    let tmp = TempPath::new("catalog-icon");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let store = root.ghost_store();
    put_ghost_in(&store, "a", "charset,UTF-8\nICON, art/My Face.ICO \n");
    put_ghost_in(&store, "b", "charset,UTF-8\nicon, \n");
    put_ghost_in(&store, "c", "charset,UTF-8\n");

    let mut listed = Vec::new();
    let events = capture(|| listed = scan_ghosts(&root));
    let icons: Vec<Option<&str>> = listed.iter().map(|g| g.icon.as_deref()).collect();
    assert_eq!(icons, [Some("art/My Face.ICO"), None, None]);
    assert!(events.iter().all(|e| e.target != TARGET), "{events:?}");
}

#[test]
fn is_ghost_dir_checks_master_descript_only() {
    let tmp = TempPath::new("catalog-isghost");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let yes = put_ghost_in(&root.ghost_store(), "yes", "");
    assert!(is_ghost_dir(&yes));
    assert!(!is_ghost_dir(&root.ghost_store()));
    assert!(!is_ghost_dir(&tmp.path().join("nothing")));
}

/// 一時の根: 件数・採否・7 項目・バイト順・Shift_JIS の復号を全部突き合わせる。
#[test]
fn temp_root_lists_requirement_8_1_layout() {
    let TempRoot { _tmp, root } = temp_root("catalog-layout");
    let alpha = root.ghost_dir("alpha");

    let mut ghosts = Vec::new();
    let mut balloons = Vec::new();
    let mut shells = Vec::new();
    let events = capture(|| {
        ghosts = scan_ghosts(&root);
        balloons = scan_balloons(&root);
        shells = list_shells(&alpha);
    });

    // ゴースト 2 体（descript の無い `empty`・フォルダ以外の `stray.txt` は返さない）。
    assert_eq!(
        ghosts,
        [
            GhostEntry {
                root: root.dir().to_path_buf(),
                dir: alpha.clone(),
                identity: Identity {
                    folder: "alpha".into(),
                    name: Some("Alpha".into()),
                    craftman: Some("maker".into()),
                    craftmanw: Some("作り手".into()),
                    id: Some("AlphaId".into()),
                    readme: Some(alpha.join("manual.txt")),
                    has_thumbnail: true,
                },
                icon: None,
            },
            GhostEntry {
                root: root.dir().to_path_buf(),
                dir: root.ghost_dir("beta"),
                identity: Identity {
                    folder: "beta".into(),
                    name: Some("Beta".into()),
                    ..Identity::default()
                },
                icon: None,
            },
        ]
    );
    // シェル 2 つのうち `menu,hidden` を除く 1 つ。
    let shell = alpha.join("shell").join("master");
    assert_eq!(
        shells,
        [ShellEntry {
            dir: shell.clone(),
            identity: Identity {
                folder: "master".into(),
                name: Some("Shell".into()),
                readme: Some(shell.join("readme.txt")),
                ..Identity::default()
            },
        }]
    );
    // バルーン: `type` 無しの偽の既定と `type,balloon`。`plugin` は warn!＋除外・`empty` は黙って
    // 除外。大文字始まりの `StayseeBalloon` が先＝バイト順。
    let staysee = root.balloon_dir("StayseeBalloon");
    assert_eq!(
        balloons,
        [
            BalloonEntry {
                root: root.dir().to_path_buf(),
                dir: staysee.clone(),
                identity: Identity {
                    folder: "StayseeBalloon".into(),
                    name: Some("吹き出し".into()),
                    craftman: Some("stayse".into()),
                    craftmanw: Some("作者".into()),
                    id: Some("StayseeBalloon".into()),
                    readme: Some(staysee.join("readme.txt")),
                    has_thumbnail: false,
                },
            },
            BalloonEntry {
                root: root.dir().to_path_buf(),
                dir: root.balloon_dir("kaku"),
                identity: Identity {
                    folder: "kaku".into(),
                    name: Some("Kaku".into()),
                    ..Identity::default()
                },
            },
        ]
    );
    assert_eq!(catalog_warns(&events), ["catalog_type_not_balloon"]);
    // 同梱バルーン名とゴーストの判定。
    assert_eq!(companion_balloon(&alpha).as_deref(), Some("kaku"));
    assert_eq!(companion_balloon(&root.ghost_dir("beta")), None);
    assert!(is_ghost_dir(&alpha));
    assert!(!is_ghost_dir(&root.ghost_dir("empty")));
    assert!(!is_ghost_dir(&root.balloon_dir("kaku")));
}

/// 検体の根（emo2＝ゴースト 1・バルーン 1・同梱の install.txt）。同梱バルーンはゴーストの中の
/// `balloon\` に入るので根の `balloon\` は空。期待値は
/// 登記した検体（ghost_dev の emo2）の実物から取った（ゴーストの descript は `id,emo2`）。
#[test]
fn sample_root_emo2_lists_one_ghost_one_balloon() {
    let emo2 = sample_ghost_kit::SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let root = BasewareRoot::new(emo2.root().to_path_buf());
    let ghost = emo2.folder().to_path_buf();
    let kaku = emo2.balloon("emo2-kakukaku").expect("同梱").to_path_buf();

    let mut ghosts = Vec::new();
    let mut root_balloons = Vec::new();
    let mut balloons = Vec::new();
    let mut shells = Vec::new();
    let events = capture(|| {
        ghosts = scan_ghosts(&root);
        root_balloons = scan_balloons(&root);
        balloons = scan_ghost_balloons(&ghost);
        shells = list_shells(&ghost);
    });

    assert_eq!(
        ghosts,
        [GhostEntry {
            root: emo2.root().to_path_buf(),
            dir: ghost.clone(),
            identity: Identity {
                folder: "emo2".into(),
                name: Some("えも？？".into()),
                craftman: Some("ekicyou".into()),
                craftmanw: Some("えちょ".into()),
                id: Some("emo2".into()),
                readme: Some(ghost.join("readme.md")),
                has_thumbnail: false,
            },
            icon: None,
        }]
    );
    assert_eq!(root_balloons, []);
    assert_eq!(
        balloons,
        [BalloonEntry {
            root: ghost.clone(),
            dir: kaku.clone(),
            identity: Identity {
                folder: "emo2-kakukaku".into(),
                name: Some("kakukaku for emo-gs".into()),
                craftman: Some("ekicyou".into()),
                craftmanw: Some("えちょ".into()),
                ..Identity::default()
            },
        }]
    );
    let shell = ghost.join("shell").join("master");
    assert_eq!(
        shells,
        [ShellEntry {
            dir: shell.clone(),
            identity: Identity {
                folder: "master".into(),
                name: Some("「コンフィズリー」＆「City-Pop'n」".into()),
                craftman: Some("ekicyou".into()),
                craftmanw: Some("えちょ".into()),
                id: None,
                readme: Some(shell.join("readme.txt")),
                has_thumbnail: false,
            },
        }]
    );
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
    assert_eq!(companion_balloon(&ghost).as_deref(), Some("emo2-kakukaku"));
    assert!(is_ghost_dir(&ghost));
    assert!(!is_ghost_dir(&kaku));
}

/// descript が I/O 失敗で読めない項目は warn! 1 件＋除外し、残りの列挙を続ける。
#[test]
fn unreadable_descript_warns_once_and_is_excluded() {
    let tmp = TempPath::new("catalog-unreadable");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    put_ghost_in(&root.ghost_store(), "ok", "charset,UTF-8\n");
    let locked = put_ghost_in(&root.ghost_store(), "locked", "charset,UTF-8\n");
    let _held = hold_exclusive(&locked.join("ghost").join("master").join("descript.txt"));

    let mut listed = Vec::new();
    let events = capture(|| listed = scan_ghosts(&root));
    let folders: Vec<&str> = listed.iter().map(|g| g.identity.folder.as_str()).collect();
    assert_eq!(folders, ["ok"]);
    assert_eq!(catalog_warns(&events), ["catalog_descript_unreadable"]);
}

/// install.txt が I/O 失敗で読めない → warn!＋同梱は無し。
#[test]
fn unreadable_install_warns_and_yields_none() {
    let tmp = TempPath::new("catalog-install-unreadable");
    let ghost = tmp.path().join("g");
    put(&ghost.join("install.txt"), b"balloon.directory,kaku\n");
    let _held = hold_exclusive(&ghost.join("install.txt"));

    let mut companion = Some(String::new());
    let events = capture(|| companion = companion_balloon(&ghost));
    assert_eq!(companion, None);
    assert_eq!(catalog_warns(&events), ["catalog_install_unreadable"]);
}

/// 非 UTF-8 のフォルダ名（対の無いサロゲートを含む UTF-16 名）は warn!＋除外。
#[test]
fn non_utf8_folder_name_warns_and_is_excluded() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let tmp = TempPath::new("catalog-non-utf8");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    put_ghost_in(&root.ghost_store(), "ok", "charset,UTF-8\n");
    let bad = root
        .ghost_store()
        .join(OsString::from_wide(&[0xD800, u16::from(b'x')]));
    put(
        &bad.join("ghost").join("master").join("descript.txt"),
        b"charset,UTF-8\n",
    );
    assert!(
        is_ghost_dir(&bad),
        "前提: 名前以外はゴーストとして揃っている"
    );

    let mut listed = Vec::new();
    let events = capture(|| listed = scan_ghosts(&root));
    let folders: Vec<&str> = listed.iter().map(|g| g.identity.folder.as_str()).collect();
    assert_eq!(folders, ["ok"]);
    assert_eq!(catalog_warns(&events), ["catalog_non_utf8_name"]);
}

/// `sakura.name` の単独の読み手: 在る → 値・鍵が無い／descript が無い → 黙って None。
#[test]
fn sakura_name_reads_one_key_from_master_descript() {
    let tmp = TempPath::new("catalog-sakura-name");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let with = put_ghost_in(
        &root.ghost_store(),
        "with",
        "charset,UTF-8\nSakura.Name,さくら\nname,With\n",
    );
    let without = put_ghost_in(
        &root.ghost_store(),
        "without",
        "charset,UTF-8\nname,Without\n",
    );

    let mut got = (None, None, None);
    let events = capture(|| {
        got = (
            sakura_name(&with),
            sakura_name(&without),
            sakura_name(&root.ghost_dir("none")),
        )
    });
    assert_eq!(got, (Some("さくら".to_owned()), None, None));
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
}

/// descript が I/O 失敗で読めない → warn!＋本体側の名前は無し。
#[test]
fn sakura_name_unreadable_warns_and_yields_none() {
    let tmp = TempPath::new("catalog-sakura-name-unreadable");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ghost = put_ghost_in(
        &root.ghost_store(),
        "locked",
        "charset,UTF-8\nsakura.name,さくら\n",
    );
    let _held = hold_exclusive(&ghost.join("ghost").join("master").join("descript.txt"));

    let mut got = Some(String::new());
    let events = capture(|| got = sakura_name(&ghost));
    assert_eq!(got, None);
    assert_eq!(catalog_warns(&events), ["catalog_descript_unreadable"]);
}

/// `sakura.name` と `install.accept` を 1 回の読みで返す: `install.accept` はカンマで分けて前後の空白を
/// 落とし、空の名前は落とす。鍵は大文字小文字を問わない。鍵が無い／descript が無い → 黙って空。
#[test]
fn master_install_keys_reads_sakura_name_and_install_accept_at_once() {
    let tmp = TempPath::new("catalog-install-accept");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let with = put_ghost_in(
        &root.ghost_store(),
        "with",
        "charset,UTF-8\nInstall.Accept, さくら ,,Emily ,  ,\t毒子\nsakura.name,本体\n",
    );
    let one = put_ghost_in(
        &root.ghost_store(),
        "one",
        "charset,UTF-8\ninstall.accept,ひとり\n",
    );
    let without = put_ghost_in(
        &root.ghost_store(),
        "without",
        "charset,UTF-8\nname,名無し\n",
    );

    let mut got = Vec::new();
    let events = capture(|| {
        got = [&with, &one, &without, &root.ghost_dir("none")]
            .map(|dir| master_install_keys(dir))
            .to_vec()
    });
    assert_eq!(
        got[0],
        MasterInstallKeys {
            sakura_name: Some("本体".to_owned()),
            install_accept: vec!["さくら".to_owned(), "Emily".to_owned(), "毒子".to_owned()],
        }
    );
    assert_eq!(got[1].sakura_name, None);
    assert_eq!(got[1].install_accept, ["ひとり"]);
    assert_eq!(got[2], MasterInstallKeys::default());
    assert_eq!(got[3], MasterInstallKeys::default());
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
}

/// descript が I/O 失敗で読めない → warn! 1 件＋2 欄とも空。
#[test]
fn master_install_keys_unreadable_warns_once_and_yields_empty() {
    let tmp = TempPath::new("catalog-install-accept-unreadable");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ghost = put_ghost_in(
        &root.ghost_store(),
        "locked",
        "charset,UTF-8\nsakura.name,本体\ninstall.accept,さくら\n",
    );
    let _held = hold_exclusive(&ghost.join("ghost").join("master").join("descript.txt"));

    let mut got = None;
    let events = capture(|| got = Some(master_install_keys(&ghost)));
    assert_eq!(got, Some(MasterInstallKeys::default()));
    assert_eq!(catalog_warns(&events), ["catalog_descript_unreadable"]);
}

/// `homeurl`・`name` の単独の読み手: 渡したフォルダの descript.txt から読む。
/// 鍵は大文字小文字を問わず、値は前後の空白を落として無変形。空の値・空白だけの値・鍵が無い・
/// descript が無い → 黙って None。
#[test]
fn homeurl_and_descript_name_read_one_key_each() {
    let tmp = TempPath::new("catalog-homeurl");
    let dir = |name: &str| tmp.path().join(name);
    let with = dir("with");
    put(
        &with.join("descript.txt"),
        "charset,UTF-8\nHomeURL,  https://Example.test/Ghost/  \nName, あるふぁ \n".as_bytes(),
    );
    let empty = dir("empty");
    put(
        &empty.join("descript.txt"),
        b"charset,UTF-8\nhomeurl,\nname,\n",
    );
    let blank = dir("blank");
    put(
        &blank.join("descript.txt"),
        b"charset,UTF-8\nhomeurl,   \nname,\t\n",
    );
    let without = dir("without");
    put(
        &without.join("descript.txt"),
        b"charset,UTF-8\ncraftman,x\n",
    );

    let mut got = Vec::new();
    let events = capture(|| {
        got = [&with, &empty, &blank, &without, &dir("none")]
            .into_iter()
            .map(|d| (homeurl(d), descript_name(d)))
            .collect()
    });
    assert_eq!(
        got,
        [
            (
                Some("https://Example.test/Ghost/".to_owned()),
                Some("あるふぁ".to_owned())
            ),
            (None, None),
            (None, None),
            (None, None),
            (None, None),
        ]
    );
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
}

/// ゴーストは `ghost/master`、バルーンはフォルダを渡す。`Shift_JIS` 宣言の descript も復号して読む。
#[test]
fn homeurl_and_descript_name_follow_the_given_folder_and_decode_shift_jis() {
    let TempRoot { _tmp, root } = temp_root("catalog-homeurl-layout");
    let master = root.ghost_dir("alpha").join("ghost").join("master");
    let staysee = root.balloon_dir("StayseeBalloon");

    let mut got = (None, None, None, None);
    let events = capture(|| {
        got = (
            descript_name(&master),
            descript_name(&staysee),
            homeurl(&staysee),
            descript_name(&root.ghost_dir("alpha")),
        )
    });
    assert_eq!(
        got,
        (
            Some("Alpha".to_owned()),
            Some("吹き出し".to_owned()),
            None,
            None
        )
    );
    assert_eq!(catalog_warns(&events), Vec::<&str>::new());
}

/// descript が I/O 失敗で読めない → 口ごとに warn! 1 件＋None。
#[test]
fn homeurl_and_descript_name_unreadable_warn_and_yield_none() {
    let tmp = TempPath::new("catalog-homeurl-unreadable");
    let path = tmp.path().join("locked").join("descript.txt");
    put(
        &path,
        b"charset,UTF-8\nhomeurl,https://example.test/\nname,Locked\n",
    );
    let _held = hold_exclusive(&path);
    let dir = path.parent().expect("親");

    let mut got = (Some(String::new()), Some(String::new()));
    let events = capture(|| got = (homeurl(dir), descript_name(dir)));
    assert_eq!(got, (None, None));
    assert_eq!(
        catalog_warns(&events),
        ["catalog_descript_unreadable", "catalog_descript_unreadable"]
    );
}

/// readme がフォルダの外・下のフォルダを指す → 無し（最上位のファイルだけを受ける）。
#[test]
fn readme_outside_the_top_folder_is_absent() {
    let tmp = TempPath::new("catalog-readme-outside");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    put_ghost_in(&root.ghost_store(), "up", r"readme,..\outside.txt");
    put(&root.ghost_store().join("outside.txt"), b"o");
    let sub = put_ghost_in(&root.ghost_store(), "sub", r"readme,sub\x.txt");
    put(&sub.join("sub").join("x.txt"), b"x");

    let listed = scan_ghosts(&root);
    assert_eq!(listed.len(), 2);
    assert!(
        listed.iter().all(|g| g.identity.readme.is_none()),
        "{listed:?}"
    );
}

/// descript.txt がフォルダ → 一覧の読み手も単独の鍵の読み手も warn! 1 件ずつ。
#[test]
fn a_descript_that_is_a_folder_warns_in_both_readers() {
    let tmp = TempPath::new("catalog-descript-folder");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ghost = root.ghost_store().join("g");
    fs::create_dir_all(ghost.join("ghost").join("master").join("descript.txt")).unwrap();

    let mut got = (Vec::new(), Some(String::new()));
    let events = capture(|| got = (scan_ghosts(&root), sakura_name(&ghost)));
    assert_eq!(got, (Vec::new(), None));
    assert_eq!(
        catalog_warns(&events),
        ["catalog_descript_unreadable", "catalog_descript_unreadable"]
    );
}

#[test]
fn ghost_at_reads_one_folder_or_names_the_reason() {
    let tmp = TempPath::new("catalog-ghost-at");
    let dir = put_ghost_in(tmp.path(), "Dev", "charset,UTF-8\nname,Dev\n");
    fs::create_dir_all(tmp.path().join("bare")).unwrap();

    let entry = ghost_at(&dir).expect("ゴースト");
    assert_eq!(entry.dir, dir);
    assert_eq!(entry.root, dir);
    assert_eq!(entry.identity.folder, "Dev");
    assert_eq!(entry.identity.name.as_deref(), Some("Dev"));

    assert_eq!(ghost_at(&tmp.path().join("nowhere")), Err("missing"));
    assert_eq!(ghost_at(&tmp.path().join("bare")), Err("no_descript"));
}

#[test]
fn balloon_at_reads_one_folder_or_names_the_reason() {
    let TempRoot { _tmp, root } = temp_root("catalog-balloon-at");

    let kaku = root.balloon_dir("kaku");
    let entry = balloon_at(&kaku).expect("バルーン");
    assert_eq!(entry.dir, kaku);
    assert_eq!(entry.root, kaku);
    assert_eq!(entry.identity.name.as_deref(), Some("Kaku"));

    assert_eq!(balloon_at(&root.balloon_dir("nowhere")), Err("missing"));
    assert_eq!(balloon_at(&root.balloon_dir("empty")), Err("no_descript"));
    assert_eq!(balloon_at(&root.balloon_dir("plugin")), Err("not_balloon"));
}

/// 説明書のファイルは `readme` 鍵の指すファイル、無ければ既定の名前の順（Markdown が先）で最初に在るもの。
#[test]
fn readme_file_follows_the_key_then_md_then_txt() {
    let tmp = TempPath::new("catalog-readme-file");
    let dir = |name: &str| tmp.path().join(name);
    let descript = |name: &str| dir(name).join("descript.txt");

    put(
        &descript("key"),
        "charset,UTF-8\nreadme,manual.txt\nreadme.charset,Shift_JIS\n",
    );
    put(&dir("key").join("manual.txt"), b"m");
    put(&dir("key").join("readme.md"), b"r");
    put(&descript("txt"), "charset,UTF-8\n");
    put(&dir("txt").join("readme.txt"), b"r");
    put(&descript("md"), "charset,UTF-8\n");
    put(&dir("md").join("readme.md"), b"m");
    put(&descript("both"), "charset,UTF-8\n");
    put(&dir("both").join("readme.txt"), b"r");
    put(&dir("both").join("readme.md"), b"m");
    put(&descript("sub"), r"readme,sub\x.txt");
    put(&dir("sub").join("sub").join("x.txt"), b"x");
    put(&descript("sub_and_txt"), r"readme,sub\x.txt");
    put(&dir("sub_and_txt").join("sub").join("x.txt"), b"x");
    put(&dir("sub_and_txt").join("readme.txt"), b"r");
    put(&descript("gone"), "charset,UTF-8\nreadme,gone.txt\n");
    put(&dir("gone").join("お読みください.txt"), b"r");
    put(&descript("none"), "charset,UTF-8\n");

    let file = |name: &str| readme_file(&dir(name), &descript(name));
    assert_eq!(
        file("key"),
        Some(ReadmeFile {
            path: dir("key").join("manual.txt"),
            charset: Some("Shift_JIS".into()),
        })
    );
    assert_eq!(
        file("txt").map(|f| f.path),
        Some(dir("txt").join("readme.txt"))
    );
    assert_eq!(
        file("md").map(|f| f.path),
        Some(dir("md").join("readme.md"))
    );
    assert_eq!(
        file("both").map(|f| f.path),
        Some(dir("both").join("readme.md"))
    );
    assert_eq!(
        file("gone").map(|f| f.path),
        Some(dir("gone").join("お読みください.txt")),
        "鍵の指すファイルが無ければ既定の名前へ進む"
    );
    assert_eq!(file("sub"), None, "直下でない名前は受けない");
    assert_eq!(
        file("sub_and_txt").map(|f| f.path),
        Some(dir("sub_and_txt").join("readme.txt")),
        "直下でない名前は飛ばして既定の名前へ進む"
    );
    assert_eq!(file("none"), None);
    assert_eq!(file("txt").and_then(|f| f.charset), None);
}

/// `readme.charset` は値が在るときだけ返し、空の値・鍵が無い・descript が無いは宣言なし。
#[test]
fn readme_charset_is_none_when_absent_or_empty() {
    let tmp = TempPath::new("catalog-readme-charset");
    let at = |name: &str| tmp.path().join(name).join("descript.txt");
    put(&at("set"), "charset,UTF-8\nREADME.charset,EUC-JP\n");
    put(&at("empty"), "charset,UTF-8\nreadme.charset,\n");
    put(&at("blank"), "charset,UTF-8\nreadme.charset, \n");
    put(&at("absent"), "charset,UTF-8\n");

    assert_eq!(readme_charset(&at("set")).as_deref(), Some("EUC-JP"));
    assert_eq!(readme_charset(&at("empty")), None);
    assert_eq!(readme_charset(&at("blank")), None);
    assert_eq!(readme_charset(&at("absent")), None);
    assert_eq!(readme_charset(&at("missing")), None);
}

/// `readme.md` だけのバルーンも素性に説明書が載る。
#[test]
fn identity_falls_back_to_readme_md() {
    let tmp = TempPath::new("catalog-readme-md");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let dir = root.balloon_dir("md");
    put(&dir.join("descript.txt"), "charset,UTF-8\n");
    put(&dir.join("readme.md"), b"m");

    let listed = scan_balloons(&root);
    assert_eq!(listed[0].identity.readme, Some(dir.join("readme.md")));
}
