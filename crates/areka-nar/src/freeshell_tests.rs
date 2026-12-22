//! フリーシェルの書庫（`type,freeshell` と `accept` の無い `type,shell`）を、公開の入口
//! （`open` → `install`）で通して確かめる兄弟テスト。

use super::tests::files_under;
use super::*;
use sample_ghost_kit::{NarBuilder, WorkDir, install_txt};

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
