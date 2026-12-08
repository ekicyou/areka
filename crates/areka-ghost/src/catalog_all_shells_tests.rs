//! `list_all_shells` の兄弟テスト。
//!
//! 隠しシェル（`menu,hidden`）は名指しの切替の候補に入るが、今の列挙
//! `list_shells` は除いたまま（`updateother` が除外に依る）。素性の型に欄は足さない。

use super::test_support::put;
use super::*;
use std::fs;
use temp_path_kit::TempPath;

#[test]
fn all_shells_include_menu_hidden_while_list_shells_excludes_it() {
    let tmp = TempPath::new("catalog-all-shells");
    let ghost = tmp.path().join("g");
    let shell = ghost.join("shell");
    put(
        &shell.join("master").join("descript.txt"),
        b"charset,UTF-8\nname,Master\n",
    );
    put(
        &shell.join("secret").join("descript.txt"),
        b"charset,UTF-8\nname,Secret\nMENU, Hidden \n",
    );
    fs::create_dir_all(shell.join("empty")).unwrap();

    let all = list_all_shells(&ghost);
    assert_eq!(
        all,
        [
            ShellEntry {
                dir: shell.join("master"),
                identity: Identity {
                    folder: "master".into(),
                    name: Some("Master".into()),
                    ..Identity::default()
                },
            },
            ShellEntry {
                dir: shell.join("secret"),
                identity: Identity {
                    folder: "secret".into(),
                    name: Some("Secret".into()),
                    ..Identity::default()
                },
            },
        ]
    );

    let folders: Vec<String> = list_shells(&ghost)
        .into_iter()
        .map(|s| s.identity.folder)
        .collect();
    assert_eq!(folders, ["master"]);
}

#[test]
fn shell_at_reads_one_folder_or_names_the_reason() {
    let tmp = TempPath::new("catalog-shell-at");
    let master = tmp.path().join("master");
    let secret = tmp.path().join("secret");
    put(
        &master.join("descript.txt"),
        b"charset,UTF-8\nname,Master\n",
    );
    put(
        &secret.join("descript.txt"),
        b"charset,UTF-8\nmenu,hidden\n",
    );
    fs::create_dir_all(tmp.path().join("empty")).unwrap();

    let entry = shell_at(&master, false).expect("シェル");
    assert_eq!(entry.dir, master);
    assert_eq!(entry.identity.folder, "master");
    assert_eq!(entry.identity.name.as_deref(), Some("Master"));

    assert_eq!(shell_at(&secret, false), Err("hidden"));
    assert_eq!(
        shell_at(&secret, true).map(|s| s.identity.folder),
        Ok("secret".into())
    );
    assert_eq!(shell_at(&tmp.path().join("nowhere"), true), Err("missing"));
    assert_eq!(
        shell_at(&tmp.path().join("empty"), true),
        Err("no_descript")
    );
}
