//! フリーシェルの書庫（`type,freeshell` と `accept` の無い `type,shell`）を、公開の入口
//! （`open` → `install`）で通して確かめる兄弟テスト。

use super::tests::{files_under, hold, tree};
use super::*;
use sample_ghost_kit::{NarBuilder, WorkDir, install_txt};
use std::fs;

/// `head` の行で名乗るシェルの書庫（`directory` は `dress`）。
fn shell(head: &[&str]) -> NarBuilder {
    let lines = [
        &["charset,UTF-8"],
        head,
        &["name,きがえ", "directory,dress"],
    ]
    .concat();
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
        .file("descript.txt", b"type,shell\r\nname,Dress\r\n")
        .done()
}

fn open(shelf: &WorkDir, nar: &NarBuilder) -> NarArchive {
    let path = shelf.path().join("freeshell.nar");
    nar.write_to(&path).expect("書庫を置ける");
    NarArchive::open(&path).expect("読める")
}

/// 名乗り方ごとの種別・残る `accept`・警告。
#[test]
fn a_shell_without_accept_and_a_declared_freeshell_are_read_as_free_shells() {
    let shelf = WorkDir::new().unwrap();
    let ignored = ManifestWarning::AcceptIgnoredForFreeShell {
        value: "さくら".to_owned(),
    };
    let undeclared = InstallKind::FreeShell { declared: false };
    let declared = InstallKind::FreeShell { declared: true };
    for (head, kind, accept, warnings) in [
        (vec!["type,shell"], undeclared, None, vec![]),
        (vec!["type,shell", "accept,"], undeclared, None, vec![]),
        (vec!["type,freeshell"], declared, None, vec![]),
        (vec!["type,freeshell", "accept,"], declared, None, vec![]),
        (
            vec!["type,freeshell", "accept,さくら"],
            declared,
            None,
            vec![ignored],
        ),
        (
            vec!["type,shell", "accept,さくら"],
            InstallKind::Shell,
            Some("さくら"),
            vec![],
        ),
    ] {
        let archive = open(&shelf, &shell(&head));
        let manifest = archive.manifest();
        assert_eq!(
            (
                manifest.kind,
                manifest.accept.as_deref(),
                &manifest.warnings
            ),
            (kind, accept, &warnings),
            "{head:?}"
        );
    }
}

/// 根ごとに別の場所を答え、最上位のシェルの根のほかは尋ねられたら落ちる口。
struct OnlyShellRoot<'a>(&'a Path);

impl InstallRoots for OnlyShellRoot<'_> {
    fn ghost_root(&self, folder: &str) -> PathBuf {
        panic!("ゴーストの根を尋ねた: {folder}")
    }

    fn balloon_root(&self, folder: &str) -> PathBuf {
        panic!("バルーンの根を尋ねた: {folder}")
    }

    fn shell_root(&self, folder: &str) -> PathBuf {
        assert_eq!(folder, "dress");
        self.0.to_path_buf()
    }
}

/// 本体は宛先のゴースト無しで `<根>/shell/<directory>/` に、同梱のバルーンは同じ根の
/// `<根>/balloon/<名>/` に入る。`shell/` が無ければ作る。
#[test]
fn a_free_shell_lands_in_the_top_level_shell_store() {
    for head in ["type,shell", "type,freeshell"] {
        let (shelf, root) = (WorkDir::new().unwrap(), WorkDir::new().unwrap());
        let nar = shell(&[
            head,
            "balloon.directory,kaku",
            "balloon.source.directory,src",
        ])
        .file("src/descript.txt", b"type,balloon\r\n")
        .done();

        let outcome = open(&shelf, &nar)
            .install(&InstallRequest {
                roots: &OnlyShellRoot(root.path()),
                target_ghost: None,
            })
            .expect("入る");

        assert_eq!(
            files_under(root.path()),
            [
                "balloon/kaku/descript.txt",
                "shell/dress/descript.txt",
                "shell/dress/install.txt",
            ],
            "{head}"
        );
        let installed: Vec<_> = outcome
            .installed
            .iter()
            .map(|e| (e.kind.clone(), e.path.clone(), e.target_ghost.clone()))
            .collect();
        assert_eq!(
            installed,
            [
                (
                    ElementKind::Shell,
                    root.path().join("shell").join("dress"),
                    None
                ),
                (
                    ElementKind::Balloon,
                    root.path().join("balloon").join("kaku"),
                    None
                ),
            ],
            "{head}"
        );
    }
}

/// `head` の行で名乗り、`directory` と最上位のファイル 1 つを持つ書庫。
fn shell_of(head: &[&str], directory: &str, file: &str) -> NarBuilder {
    let directory = format!("directory,{directory}");
    let lines = [&["charset,UTF-8"], head, &["name,きがえ", &directory]].concat();
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
        .file(file, b"type,shell\r\n")
        .done()
}

fn refusal(shelf: &WorkDir, nar: &NarBuilder) -> RefuseReason {
    let path = shelf.path().join("freeshell.nar");
    nar.write_to(&path).expect("書庫を置ける");
    match NarArchive::open(&path) {
        Err(NarError::Refused { reason, .. }) => reason,
        other => panic!("断るはず: {:?}", other.map(|a| a.manifest().clone())),
    }
}

/// 使えないフリーシェルは読む段で断る。`descript.txt` は最上位に要る（大小は区別しない）。
#[test]
fn a_free_shell_that_cannot_be_used_is_refused_on_open() {
    let shelf = WorkDir::new().unwrap();
    for head in ["type,shell", "type,freeshell"] {
        for directory in ["master", "Master"] {
            assert_eq!(
                refusal(&shelf, &shell_of(&[head], directory, "descript.txt")),
                RefuseReason::ReservedDirectory {
                    value: directory.to_owned()
                },
                "{head}"
            );
        }
        for file in ["surface0.png", "sub/descript.txt"] {
            assert_eq!(
                refusal(&shelf, &shell_of(&[head], "dress", file)),
                RefuseReason::MissingShellDescript {},
                "{head} {file}"
            );
        }
        open(&shelf, &shell_of(&[head], "dress", "Descript.TXT"));
    }
}

/// `accept` のある `type,shell` は、`master` でも `descript.txt` が無くても読める。
#[test]
fn a_ghost_shell_keeps_master_and_needs_no_descript() {
    let shelf = WorkDir::new().unwrap();
    let nar = shell_of(&["type,shell", "accept,さくら"], "master", "surface0.png");
    assert_eq!(open(&shelf, &nar).manifest().kind, InstallKind::Shell);
}

/// `root` の下へファイルを置く（親のフォルダも作る）。
fn plant(root: &Path, files: &[(&str, &str)]) {
    for (path, data) in files {
        let full = root.join(path);
        fs::create_dir_all(full.parent().expect("親がある")).expect("親を作れる");
        fs::write(&full, data).expect("置ける");
    }
}

/// `src/` のバルーンを `kaku` の名で同梱するフリーシェルの書庫。`extra` は `install.txt` に足す行。
fn shell_with_balloon(extra: &[&str]) -> NarBuilder {
    let head = [
        &[
            "type,freeshell",
            "balloon.directory,kaku",
            "balloon.source.directory,src",
        ],
        extra,
    ]
    .concat();
    shell(&head)
        .dir("src/")
        .file("src/descript.txt", b"new balloon")
        .done()
}

/// 前から在る `dress` と `kaku`。シェルの中の `balloon/kaku/` は同梱とは別の、シェル自身のファイル。
const OLD: &[(&str, &str)] = &[
    ("shell/dress/descript.txt", "old shell"),
    ("shell/dress/gone.dat", "shell gone"),
    ("shell/dress/sub/KEEP.dat", "shell keep"),
    ("shell/dress/balloon/kaku/own.dat", "shell own"),
    ("balloon/kaku/descript.txt", "old balloon"),
    ("balloon/kaku/gone.dat", "balloon gone"),
    ("balloon/kaku/sub/KEEP.dat", "balloon keep"),
    ("balloon/other/descript.txt", "other balloon"),
];

/// 本体と同梱は、それぞれ自分の `refresh`・`refreshundeletemask` だけに従う。取り出し元の
/// `src/` はシェルのフォルダに残らない。
#[test]
fn a_free_shell_and_its_balloon_each_follow_their_own_refresh_keys() {
    let body = ["refresh,1", "refreshundeletemask,keep.dat"];
    let companion = ["balloon.refresh,1", "balloon.refreshundeletemask,keep.dat"];
    let (overlaid, refreshed) = (ExistingState::Overlaid, ExistingState::Refreshed);
    // 残らないのは、全消去の側のマスクに無い名前だけ。
    let shell_lost = ["shell/dress/gone.dat", "shell/dress/balloon/kaku/own.dat"];
    let balloon_lost = ["balloon/kaku/gone.dat"];
    for (extra, states, lost) in [
        (vec![], [overlaid, overlaid], vec![]),
        (body.to_vec(), [refreshed, overlaid], shell_lost.to_vec()),
        (
            companion.to_vec(),
            [overlaid, refreshed],
            balloon_lost.to_vec(),
        ),
        (
            [body, companion].concat(),
            [refreshed, refreshed],
            [&shell_lost[..], &balloon_lost].concat(),
        ),
    ] {
        let (shelf, root) = (WorkDir::new().unwrap(), WorkDir::new().unwrap());
        plant(root.path(), OLD);
        let archive = open(&shelf, &shell_with_balloon(&extra));

        let outcome = archive
            .install(&InstallRequest {
                roots: &OnlyShellRoot(root.path()),
                target_ghost: None,
            })
            .expect("入る");

        let existing: Vec<_> = outcome.installed.iter().map(|e| e.existing).collect();
        assert_eq!(existing, states, "{extra:?}");

        // 期待する木は、前の木から消える物を除き、書庫の物を重ねて組む。
        let expected = WorkDir::new().unwrap();
        let kept: Vec<_> = OLD
            .iter()
            .filter(|(path, _)| !lost.contains(path))
            .copied()
            .collect();
        plant(expected.path(), &kept);
        plant(
            expected.path(),
            &[
                ("shell/dress/descript.txt", "type,shell\r\nname,Dress\r\n"),
                ("balloon/kaku/descript.txt", "new balloon"),
            ],
        );
        let mut after = tree(root.path());
        assert!(
            after.remove("shell/dress/install.txt").is_some(),
            "{extra:?}"
        );
        after.retain(|path, _| !path.starts_with(".nar-work"));
        assert_eq!(after, tree(expected.path()), "{extra:?}");
    }
}

/// 同梱の確定に失敗すると、先に確定した本体（新規でも上書きでも）は入れる前へ戻り、
/// 同梱の前の中身も変わらない。
#[test]
fn a_failing_balloon_puts_the_committed_free_shell_back() {
    // 掴みっぱなしなので待っても放されない。眠らずに同じ失敗を見る。
    crate::install::RENAME_PATIENCE.set(std::time::Duration::ZERO);
    for (extra, old_shell, state) in [
        (vec![], false, ExistingState::New),
        (vec![], true, ExistingState::Overlaid),
        (
            vec!["refresh,1", "balloon.refresh,1"],
            true,
            ExistingState::Refreshed,
        ),
    ] {
        let (shelf, root) = (WorkDir::new().unwrap(), WorkDir::new().unwrap());
        let old: Vec<_> = OLD
            .iter()
            .filter(|(path, _)| old_shell || !path.starts_with("shell/"))
            .copied()
            .collect();
        plant(root.path(), &old);
        // 格納先のフォルダは確定が掘り、戻しの後も残る。中身だけを比べられるように先に作る。
        fs::create_dir_all(root.path().join("shell")).expect("格納先を作れる");
        let before = tree(root.path());
        let archive = open(&shelf, &shell_with_balloon(&extra));
        let balloon = root.path().join("balloon").join("kaku");
        let held = hold(&balloon.join("descript.txt"));

        let error = archive
            .install(&InstallRequest {
                roots: &OnlyShellRoot(root.path()),
                target_ghost: None,
            })
            .expect_err("同梱の宛先が使用中なので確定できない");
        drop(held);

        let NarError::Io {
            phase,
            path,
            committed,
            rolled_back,
            ..
        } = &error
        else {
            panic!("I/O の失敗のはず: {error:?}");
        };
        assert_eq!(
            (*phase, path, *rolled_back),
            (IoPhase::Commit, &balloon, true),
            "{state:?}"
        );
        let committed: Vec<_> = committed
            .iter()
            .map(|e| (e.path.clone(), e.existing))
            .collect();
        assert_eq!(
            committed,
            [(root.path().join("shell").join("dress"), state)],
            "本体は確定した後に戻されている"
        );
        let mut after = tree(root.path());
        after.retain(|path, _| !path.starts_with(".nar-work"));
        assert_eq!(after, before, "{state:?}");
    }
}
