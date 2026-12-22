//! フリーシェルの書庫を入れる手続きのテスト。
//!
//! 今のゴーストを見ずに受け取り最上位の `shell/` へ入れること・起動の前の口と控え・最上位の `shell/` の
//! 置き場にできる根が無いときに書かずに断ることを、本物の `areka-nar` を走らせて確かめる。

use areka_ghost::{Aliases, BasewareRoots};
use areka_nar::InstallKind;
use areka_runtime::shell_balloon_resolve::LastInstalledShell;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use sample_ghost_kit::{NarBuilder, install_txt};
use temp_path_kit::TempPath;

use super::procedure_test_support::{Call, FakePorts, order_of, run_one, write_nar};
use super::*;
use crate::install::before_boot_ports::BootPorts;
use crate::install::desk::place_last_installed;
use crate::install::destination::install_into;
use crate::session_tests::{events_named, tree, write_descript};

/// 名乗り方 2 通り（`type` の行と、読み取った種別）。
const HEADS: [(&str, InstallKind); 2] = [
    ("type,shell", InstallKind::FreeShell { declared: false }),
    ("type,freeshell", InstallKind::FreeShell { declared: true }),
];

fn free_shell(head: &str) -> NarBuilder {
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&["charset,UTF-8", head, "name,きがえ", "directory,dress"]),
        )
        .done()
        .file("descript.txt", b"charset,UTF-8\r\nname,Dress\r\n")
        .done()
}

/// どちらの名乗り方も、今のゴーストが普通でもエイリアスのフォルダから動いていても受け取り、最上位の
/// `shell/` へ入れ、正典の `shell` で知らせる。記録に種別と入れた先が残る。
#[test]
fn a_free_shell_is_accepted_whatever_the_running_ghost_is() {
    for (head, kind) in HEADS {
        for from_alias in [false, true] {
            let mut ports = FakePorts::new();
            if from_alias {
                let facts = ports.facts.as_mut().expect("素性がある");
                facts.dir = std::path::PathBuf::from(r"D:\dev\emo2");
                facts.roots = facts.roots.clone().with_aliases(Aliases {
                    ghosts: vec![facts.dir.clone()],
                    ..Default::default()
                });
            }

            let (ends, events) = run_one(&mut ports, free_shell(head));

            assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
            let at = ports.under_root("shell/dress");
            assert!(at.join("descript.txt").is_file());
            let refs = ["shell", "きがえ", at.to_str().unwrap()].map(str::to_owned);
            assert_eq!(
                ports.calls,
                [
                    Call::Raise("OnInstallBegin", Vec::new()),
                    Call::Facts,
                    Call::Elsewhere(None),
                    Call::Record(InstalledRecord {
                        kind,
                        object_name: "きがえ".to_owned(),
                        folder: "dress".to_owned(),
                        ghost_folder: None,
                    }),
                    Call::Raise("OnInstallCompleteEx", refs.to_vec()),
                    Call::Raise(
                        "OnInstallComplete",
                        ["shell", "きがえ", ""].map(str::to_owned).to_vec()
                    ),
                ],
                "{head} from_alias={from_alias}"
            );
            let done = events_named(&events, "install_done");
            assert_eq!(
                (done[0].field("kind"), done[0].field("places")),
                (
                    Some(format!("{kind:?}").as_str()),
                    Some(format!("{:?}", [at.display().to_string()]).as_str())
                )
            );
        }
    }
}

/// 起動の前でも入り、控えはどのゴーストのものでもないシェルとして `lastinstalled` へ届く。
#[test]
fn a_free_shell_installed_before_boot_is_carried_without_a_ghost() {
    for (head, _) in HEADS {
        let root = TempPath::under_target("install-freeshell-boot");
        let dir = TempPath::under_target("install-freeshell-nar");
        let nar = write_nar(&dir, "dress.nar", free_shell(head));
        let mut ports = BootPorts::new(BasewareRoots::single(root.path().to_path_buf()), true);

        let ends = run_order(&order_of(&[&nar]), &mut ports);

        assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
        assert!(root.path().join("shell/dress/descript.txt").is_file());
        let mut world = World::new();
        for installed in ports.take_carried() {
            assert_eq!(installed.ghost_name, None);
            place_last_installed(&mut world, installed);
        }
        assert_eq!(
            world.get_resource::<LastInstalledShell>(),
            Some(&LastInstalledShell {
                ghost_folder: None,
                folder: "dress".to_owned(),
            })
        );
    }
}

/// 見つかる根がゴーストのフォルダそのものだけなら、そのゴースト自身の `shell/dress` に触れずに
/// `unsupported` で断る。手前の判断を通り抜けても（尋ねる間に根が減っても）書かない。
#[test]
fn a_free_shell_never_lands_in_the_shell_folder_of_a_ghost_used_as_a_root() {
    let ghost = TempPath::under_target("install-freeshell-ghost-root");
    write_descript(&ghost.path().join("ghost").join("master"), "name,X");
    write_descript(&ghost.path().join("shell").join("dress"), "name,Own");
    let dir = TempPath::under_target("install-freeshell-nar");
    let nar = write_nar(&dir, "dress.nar", free_shell("type,freeshell"));
    let roots = BasewareRoots::single(ghost.path().to_path_buf());
    let before = tree(ghost.path());

    let (ends, events) =
        capture(|| run_order(&order_of(&[&nar]), &mut BootPorts::new(roots.clone(), true)));

    assert_eq!(ends, [ArchiveEnd::Failed(FailureWord::Unsupported)]);
    let failed = events_named(&events, "install_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].level, tracing::Level::ERROR);
    assert_eq!(failed[0].field_str("kind"), Some("NoShellRoot"));
    assert_eq!(tree(ghost.path()), before);

    let archive = NarArchive::open(&nar).expect("読める");
    let result = install_into(&roots, &archive, None, None);
    assert!(
        matches!(
            result,
            Err(NarError::Io {
                phase: IoPhase::Stage,
                ..
            })
        ),
        "{result:?}"
    );
    assert_eq!(tree(ghost.path()), before);
}

/// 使えないフリーシェルは、理由の語を知らせて断り、根の中を変えない。
#[test]
fn a_free_shell_that_cannot_be_used_leaves_the_root_untouched() {
    for (head, _) in HEADS {
        for (directory, file, word) in [
            ("master", "descript.txt", FailureWord::Unsupported),
            ("Master", "descript.txt", FailureWord::Unsupported),
            ("dress", "surface0.png", FailureWord::InvalidType),
        ] {
            let root = TempPath::under_target("install-freeshell-refused");
            write_descript(&root.path().join("shell").join("master"), "name,Kept");
            let dir = TempPath::under_target("install-freeshell-nar");
            let directory = format!("directory,{directory}");
            let nar = NarBuilder::new()
                .file(
                    "install.txt",
                    &install_txt(&["charset,UTF-8", head, "name,きがえ", &directory]),
                )
                .done()
                .file(file, b"charset,UTF-8\r\n")
                .done();
            let nar = write_nar(&dir, "dress.nar", nar);
            let mut ports = BootPorts::new(BasewareRoots::single(root.path().to_path_buf()), true);
            let before = tree(root.path());

            let ends = run_order(&order_of(&[&nar]), &mut ports);

            assert_eq!(
                ends,
                [ArchiveEnd::Failed(word)],
                "{head} {directory} {file}"
            );
            assert_eq!(tree(root.path()), before);
        }
    }
}
