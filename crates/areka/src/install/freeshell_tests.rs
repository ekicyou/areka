//! フリーシェルの書庫を入れる手続きのテスト。
//!
//! 今のゴーストを見ずに受け取り最上位の `shell/` へ入れること・起動の前の口と控え・最上位の `shell/` の
//! 置き場にできる根が無いときと入れ先がエイリアスと重なるときに書かずに断ること・実行ファイルの隣の
//! シェルへの上書きが写しへ書くこと・入れた後の隠れと名前の違いと識別子のかぶりの記録を、本物の
//! `areka-nar` を走らせて確かめる。

use areka_ghost::{Aliases, BasewareRoot, BasewareRoots, ShellAlias};
use areka_interface::skin::SkinKind;
use areka_nar::{InstallKind, InstallRequest, IoPhase};
use areka_runtime::shell_balloon_resolve::{
    LastInstalledShell, NotFoundReason, installed_for, resolve_skin_target, shell_candidates_in,
};
use areka_runtime::skin_switch::SkinSpec;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture, events_named};
use sample_ghost_kit::{NarBuilder, install_txt};
use temp_path_kit::TempPath;

use super::procedure_test_support::{Call, FakePorts, order_of, run_one, with_terms, write_nar};
use super::*;
use crate::file_drop::sort_drops;
use crate::file_tree_test_support::{junction, tree};
use crate::install::before_boot_ports::BootPorts;
use crate::install::desk::place_last_installed;
use crate::install::destination::{CatalogDestinations, install_into};
use crate::install::judge::FailureWord;
use crate::install::worker::carry_record;
use areka_session::descript_file_test_support::write_descript;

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

/// バルーン `kaku` を同梱したフリーシェル。
fn free_shell_with_balloon() -> NarBuilder {
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&[
                "charset,UTF-8",
                "type,freeshell",
                "name,きがえ",
                "directory,dress",
                "balloon.directory,kaku",
            ]),
        )
        .done()
        .file("descript.txt", b"charset,UTF-8\r\nname,Dress\r\n")
        .done()
        .file("kaku/descript.txt", b"charset,UTF-8\r\nname,Kaku\r\n")
        .done()
}

/// ほかのゴーストに結び付いたシェルのエイリアス 1 つ。
fn shell_alias(dir: &Path) -> Aliases {
    Aliases {
        shells: vec![ShellAlias {
            ghost: "other".to_owned(),
            dir: dir.to_path_buf(),
        }],
        ..Default::default()
    }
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

/// 本体か同梱のバルーンの入れ先がエイリアスのフォルダと重なれば、利用条件を尋ねず 1 バイトも書かずに
/// `unsupported` で断る。記録は warn で、重なった入れ先を載せる。
#[test]
fn a_free_shell_whose_destination_overlaps_an_alias_is_refused_unwritten() {
    for (alias, dir) in [
        ("shell/dress", "shell/dress"),
        ("shell/dress/inner", "shell/dress"),
        ("shell", "shell/dress"),
        ("balloon/kaku", "balloon/kaku"),
    ] {
        let mut ports = FakePorts::new();
        let alias = ports.under_root(alias);
        write_descript(&alias, "name,Dev");
        let facts = ports.facts.as_mut().expect("素性がある");
        facts.roots = facts.roots.clone().with_aliases(shell_alias(&alias));
        let before = tree(ports.root.path());

        let (ends, events) = run_one(&mut ports, with_terms(free_shell_with_balloon()));

        assert_eq!(ends, [ArchiveEnd::Failed(FailureWord::Unsupported)]);
        assert_eq!(
            ports.calls,
            [
                Call::Raise("OnInstallBegin", Vec::new()),
                Call::Facts,
                Call::Raise("OnInstallFailure", vec!["unsupported".to_owned()]),
            ],
            "{alias:?}"
        );
        assert_eq!(tree(ports.root.path()), before);
        let refused = events_named(&events, "install_alias_target_refused");
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].level, tracing::Level::WARN);
        assert_eq!(
            refused[0].field("dir"),
            Some(ports.under_root(dir).display().to_string().as_str())
        );
    }
}

/// 利用条件は書く前に尋ねる。答えを待つ間に入れ先がエイリアスを指すジャンクションに替わっても、
/// エイリアスのフォルダへ書かない。
#[test]
fn a_junction_to_an_alias_made_while_asking_the_terms_is_still_refused() {
    for replaced in [false, true] {
        let mut ports = FakePorts::new();
        let tmp = TempPath::under_target("install-freeshell-junction");
        let dev = tmp.child("dev");
        write_descript(&dev, "name,Dev");
        let facts = ports.facts.as_mut().expect("素性がある");
        facts.roots = facts.roots.clone().with_aliases(shell_alias(&dev));
        let (link, target) = (ports.under_root("shell/dress"), dev.clone());
        ports.during_terms = Some(Box::new(move || {
            assert!(!link.exists(), "尋ねる前に書かない");
            if replaced {
                junction(&link, &target);
            }
        }));
        let before = tree(&dev);

        let (ends, _) = run_one(&mut ports, with_terms(free_shell("type,freeshell")));

        assert_eq!(
            ports
                .calls
                .iter()
                .filter(|c| matches!(c, Call::Ask(_)))
                .count(),
            1
        );
        if replaced {
            assert_eq!(ends, [ArchiveEnd::Failed(FailureWord::Unsupported)]);
            assert!(!ports.calls.contains(&Call::Elsewhere(None)));
        } else {
            assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
        }
        assert_eq!(tree(&dev), before);
    }
}

/// 入れ先でない根の同じ名前がエイリアスと重なっていても、起動の前でも入る。
#[test]
fn an_alias_over_a_root_that_is_not_the_destination_does_not_matter() {
    let tmp = TempPath::under_target("install-freeshell-other-root");
    let (one, two) = (tmp.child("one"), tmp.child("two"));
    std::fs::create_dir_all(&one).expect("根 1");
    let other = two.join("balloon").join("kaku");
    write_descript(&other, "name,Dev");
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(one.clone()),
        BasewareRoot::new(two.clone()),
    ])
    .with_aliases(shell_alias(&other));
    let nar = write_nar(&tmp, "dress.nar", free_shell_with_balloon());
    let before = tree(&two);

    let ends = run_order(&order_of(&[&nar]), &mut BootPorts::new(roots, true));

    assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
    assert!(one.join("shell/dress/descript.txt").is_file());
    assert!(one.join("balloon/kaku/descript.txt").is_file());
    assert_eq!(tree(&two), before);
}

/// 実行ファイルの隣のシェルへの上書きは、書ける根の写しへ書き、元を変えない。写し先か元がエイリアスと
/// 重なれば、写す前に断る相手になる。
#[test]
fn overwriting_a_bundled_shell_writes_to_the_copy_and_checks_both_places() {
    let tmp = TempPath::under_target("install-freeshell-bundled");
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    std::fs::create_dir_all(&user).expect("書ける根");
    let original = exe.join("shell").join("dress");
    write_descript(&original, "name,Old");
    std::fs::write(original.join("kept.txt"), b"kept").expect("元だけの物");
    let copy = user.join("shell").join("dress");
    let nar = write_nar(&tmp, "dress.nar", free_shell_with_balloon());
    let archive = NarArchive::open(&nar).expect("読める");
    let dest = |aliases| {
        let roots = BasewareRoots::new(vec![
            BasewareRoot::user_root(user.clone(), false),
            BasewareRoot::new(exe.clone()),
        ])
        .with_aliases(aliases);
        CatalogDestinations::new(roots)
            .expect("作れる")
            .with_exe_dir(Some(exe.clone()))
    };
    let before = tree(&exe);

    for overlapped in [&copy, &user.join("balloon").join("kaku"), &original] {
        assert_eq!(
            dest(shell_alias(overlapped)).alias_overlap(archive.manifest()),
            Some(overlapped.clone())
        );
    }
    assert!(!user.join("shell").exists(), "調べるだけでは写さない");

    let dest = dest(Aliases::default());
    assert_eq!(dest.alias_overlap(archive.manifest()), None);
    archive
        .install(&InstallRequest {
            roots: &dest,
            target_ghost: None,
        })
        .expect("入る");

    assert_eq!(tree(&exe), before);
    assert_eq!(
        std::fs::read(copy.join("descript.txt")).expect("写しへ書いた"),
        b"charset,UTF-8\r\nname,Dress\r\n"
    );
    assert!(copy.join("kept.txt").is_file());
    assert!(user.join("balloon/kaku/descript.txt").is_file());
}

/// 記録 `name` の、挙げた欄の値を順に。
fn fields(events: &[CapturedEvent], name: &str, keys: &[&str]) -> Vec<Vec<String>> {
    events_named(events, name)
        .iter()
        .map(|e| {
            keys.iter()
                .map(|key| {
                    e.field(key)
                        .unwrap_or("(欄なし)")
                        .trim_matches('"')
                        .to_owned()
                })
                .collect()
        })
        .collect()
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// 根 1 つとその中のゴースト `g`。
fn root_with_ghost(tmp: &TempPath) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = tmp.child("root");
    let ghost = root.join("ghost").join("g");
    write_descript(&ghost.join("ghost").join("master"), "name,G");
    (root, ghost)
}

fn dress_record(kind: InstallKind, ghost_folder: Option<&str>) -> InstalledRecord {
    InstalledRecord {
        kind,
        object_name: "きがえ".to_owned(),
        folder: "dress".to_owned(),
        ghost_folder: ghost_folder.map(str::to_owned),
    }
}

/// 今のゴーストの中の同じ名前（`descript.txt` が無くても）かエイリアスに隠れるときだけ、隠した側と一緒に
/// 記録し、`lastinstalled` も当たらない。シェルのエイリアスに隠れた物の記録には混ざらない。
#[test]
fn a_hidden_free_shell_is_noted_with_what_hides_it() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum By {
        Nothing,
        OtherName,
        GhostShell,
        FolderWithoutDescript,
        Alias,
    }
    for by in [
        By::Nothing,
        By::OtherName,
        By::GhostShell,
        By::FolderWithoutDescript,
        By::Alias,
    ] {
        let tmp = TempPath::under_target("install-freeshell-hidden");
        let (root, ghost) = root_with_ghost(&tmp);
        let mut roots = BasewareRoots::single(root.clone());
        let inner = ghost.join("shell").join("Dress");
        let hider = match by {
            By::Nothing => None,
            By::OtherName => {
                write_descript(&ghost.join("shell").join("master"), "name,Dress");
                None
            }
            By::GhostShell => {
                write_descript(&inner, "name,Own");
                Some((inner, NotFoundReason::LastInstalledHidden))
            }
            By::FolderWithoutDescript => {
                std::fs::create_dir_all(&inner).expect("フォルダ");
                Some((inner, NotFoundReason::LastInstalledMissing))
            }
            By::Alias => {
                // エイリアスはゴーストの中の同じ名前も隠すが、残すのは入れたほうだけ。
                write_descript(&inner, "name,Own");
                let dev = tmp.child("dev").join("dress");
                write_descript(&dev, "name,Dev");
                roots = roots.with_aliases(Aliases {
                    shells: vec![ShellAlias {
                        ghost: "g".to_owned(),
                        dir: dev.clone(),
                    }],
                    ..Default::default()
                });
                Some((dev, NotFoundReason::LastInstalledHidden))
            }
        };
        let nar = write_nar(&tmp, "dress.nar", free_shell("type,freeshell"));
        let archive = NarArchive::open(&nar).expect("読める");
        install_into(&roots, &archive, None, None).expect("入る");
        let record = dress_record(archive.manifest().kind, None);

        let (carried, events) = capture(|| carry_record(Some(&roots), Some(&ghost), record));

        let installed = root.join("shell").join("dress");
        let expected: Vec<_> = hider
            .iter()
            .map(|(dir, _)| vec!["dress".to_owned(), shown(&installed), shown(dir)])
            .collect();
        assert_eq!(
            fields(
                &events,
                "installed_shell_hidden",
                &["folder", "installed", "by"]
            ),
            expected,
            "{by:?}"
        );
        assert!(
            events_named(&events, "installed_shell_hidden")
                .iter()
                .all(|e| e.level == tracing::Level::INFO)
        );
        assert!(events_named(&events, "installed_hidden_by_alias").is_empty());

        let mut world = World::new();
        place_last_installed(&mut world, carried);
        let found = resolve_skin_target(
            &shell_candidates_in(&roots, &ghost),
            &SkinSpec::Name("lastinstalled".to_owned()),
            None,
            installed_for(&world, SkinKind::Shell, &ghost)
                .as_ref()
                .map_err(|reason| *reason),
            |_| 0,
        );
        assert_eq!(
            found.map(|c| c.dir),
            match hider {
                Some((_, reason)) => Err(reason),
                None => Ok(installed),
            },
            "{by:?}"
        );
    }
}

/// ゴーストへ入れたシェルが同じ名前の最上位のシェルを隠しても、エイリアスに隠れた記録もフリーシェルの
/// 記録も出ない。エイリアスが両方を隠すときは、入れたほうの 1 件だけ。
#[test]
fn a_shared_shell_of_the_same_name_does_not_join_the_note_of_a_ghosts_shell() {
    for aliased in [false, true] {
        let tmp = TempPath::under_target("install-freeshell-ghost-shell");
        let (root, ghost) = root_with_ghost(&tmp);
        write_descript(&root.join("shell").join("dress"), "name,Shared");
        let installed = ghost.join("shell").join("dress");
        write_descript(&installed, "name,Own");
        let mut roots = BasewareRoots::single(root);
        let mut expected = Vec::new();
        if aliased {
            let dev = tmp.child("dev").join("dress");
            write_descript(&dev, "name,Dev");
            expected.push(vec![shown(&installed), shown(&dev)]);
            roots = roots.with_aliases(Aliases {
                shells: vec![ShellAlias {
                    ghost: "g".to_owned(),
                    dir: dev,
                }],
                ..Default::default()
            });
        }

        let record = dress_record(InstallKind::Shell, Some("g"));
        let (_, events) = capture(|| carry_record(Some(&roots), Some(&ghost), record));

        assert_eq!(
            fields(&events, "installed_hidden_by_alias", &["installed", "by"]),
            expected
        );
        assert!(events_named(&events, "installed_shell_hidden").is_empty());
    }
}

/// 識別子が同じ最上位のシェルが在れば、フリーシェルを入れた後にだけ警告する。起動の前でも出る。
#[test]
fn a_shell_id_clash_is_warned_after_installing_a_free_shell() {
    let tmp = TempPath::under_target("install-freeshell-clash");
    let (root, ghost) = root_with_ghost(&tmp);
    let other = root.join("shell").join("other");
    write_descript(&other, "name,Other\r\nid,DRESS");
    let nar = write_nar(&tmp, "dress.nar", free_shell("type,freeshell"));
    let roots = BasewareRoots::single(root.clone());
    let clash = "shared_shell_id_clash";

    let (ends, events) =
        capture(|| run_order(&order_of(&[&nar]), &mut BootPorts::new(roots.clone(), true)));

    assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
    let dirs = [shown(&root.join("shell").join("dress")), shown(&other)];
    assert_eq!(
        fields(&events, clash, &["a", "b", "occasion"]),
        [[&dirs[..], &["install".to_owned()]].concat()]
    );
    assert_eq!(events_named(&events, clash)[0].level, tracing::Level::WARN);

    let record = dress_record(InstallKind::Shell, Some("g"));
    let (_, events) = capture(|| carry_record(Some(&roots), Some(&ghost), record));
    assert!(events_named(&events, clash).is_empty());
}

/// 上書きで `name` が変わったときだけ、前と後の名前を警告に残す。写しへ書くときの前の名前は元の物。
#[test]
fn a_changed_shell_name_is_warned_with_both_names() {
    for (before, bundled, expected) in [
        (None, false, None),
        (Some("name,Dress"), false, None),
        (Some("name,Old"), false, Some("Old")),
        (Some("craftman,x"), false, Some("")),
        (Some("name,Old"), true, Some("Old")),
    ] {
        let tmp = TempPath::under_target("install-freeshell-renamed");
        let (user, exe) = (tmp.child("user"), tmp.child("exe"));
        std::fs::create_dir_all(&user).expect("書ける根");
        std::fs::create_dir_all(&exe).expect("実行ファイルの隣");
        let written = user.join("shell").join("dress");
        if let Some(line) = before {
            let at = if bundled { &exe } else { &user };
            write_descript(&at.join("shell").join("dress"), line);
        }
        let nar = write_nar(&tmp, "dress.nar", free_shell("type,freeshell"));
        let archive = NarArchive::open(&nar).expect("読める");
        let dest = CatalogDestinations::new(BasewareRoots::new(vec![
            BasewareRoot::user_root(user, false),
            BasewareRoot::new(exe.clone()),
        ]))
        .expect("作れる")
        .with_exe_dir(Some(exe));

        let (outcome, events) = capture(|| dest.install(&archive, None));

        assert_eq!(outcome.expect("入る").installed[0].path, written);
        let name = "shared_shell_name_changed";
        let expected: Vec<_> = expected
            .map(|old| vec![shown(&written), old.to_owned(), "Dress".to_owned()])
            .into_iter()
            .collect();
        assert_eq!(
            fields(&events, name, &["dir", "before", "after"]),
            expected,
            "{before:?} bundled={bundled}"
        );
        assert!(
            events_named(&events, name)
                .iter()
                .all(|e| e.level == tracing::Level::WARN)
        );
    }
}

/// 同梱のバルーンがほかの根の同じ名前を隠すか隠されるときだけ、どちらが隠れたかを残す。
#[test]
fn a_companion_balloon_overlapping_another_root_is_noted() {
    for (balloon_at, shell_at, hides) in [
        (None, 0, None),
        (Some((1, "other")), 0, None),
        (Some((0, "kaku")), 0, None),
        (Some((1, "Kaku")), 0, Some(true)),
        (Some((0, "Kaku")), 1, Some(false)),
    ] {
        let tmp = TempPath::under_target("install-freeshell-companion");
        let dirs = [tmp.child("one"), tmp.child("two")];
        for dir in &dirs {
            std::fs::create_dir_all(dir).expect("根");
        }
        // 見えている根へ入るので、下の根へ入れたいときはそこに同じシェルを置く。
        if shell_at == 1 {
            write_descript(&dirs[1].join("shell").join("dress"), "name,Dress");
        }
        let there = balloon_at.map(|(at, name): (usize, &str)| {
            let dir = dirs[at].join("balloon").join(name);
            write_descript(&dir, "name,There");
            dir
        });
        let nar = write_nar(&tmp, "dress.nar", free_shell_with_balloon());
        let archive = NarArchive::open(&nar).expect("読める");
        let roots = BasewareRoots::new(dirs.iter().cloned().map(BasewareRoot::new).collect());

        let (outcome, events) = capture(|| install_into(&roots, &archive, None, None));

        let placed = outcome.expect("入る").installed[1].path.clone();
        assert_eq!(placed, dirs[shell_at].join("balloon").join("kaku"));
        let name = "shared_companion_overlap";
        let expected: Vec<_> = hides
            .map(|hides| {
                let there = there.expect("在る");
                let (hidden, by) = if hides {
                    (&there, &placed)
                } else {
                    (&placed, &there)
                };
                vec![shown(hidden), shown(by)]
            })
            .into_iter()
            .collect();
        assert_eq!(
            fields(&events, name, &["hidden", "by"]),
            expected,
            "{balloon_at:?} {shell_at}"
        );
        assert!(events_named(&events, name).iter().all(|e| {
            e.level == tracing::Level::INFO
                && e.field_str("folder")
                    .is_some_and(|f| f.eq_ignore_ascii_case("kaku"))
        }));
    }
}

/// `install.txt` の無いシェルの書庫は、投げ込みではただのファイルのまま。手続きへ直に渡すと
/// `invalid type` で失敗し、根の中は変わらない。
#[test]
fn a_shell_archive_without_install_txt_is_not_installed() {
    let root = TempPath::under_target("install-freeshell-bare");
    write_descript(&root.path().join("shell").join("master"), "name,Kept");
    let dir = TempPath::under_target("install-freeshell-nar");
    let nar = NarBuilder::new()
        .file(
            "descript.txt",
            b"charset,UTF-8\r\ntype,shell\r\nname,Dress\r\n",
        )
        .done()
        .file("surface0.png", b"png")
        .done();
    let nar = write_nar(&dir, "dress.nar", nar);

    let sorted = sort_drops(
        vec![nar.clone()],
        |_| Ok(false),
        areka_nar::peek_install_txt,
    );

    assert_eq!(sorted.files, std::slice::from_ref(&nar));
    assert!(sorted.installs.is_empty() && sorted.notes.is_empty());

    let mut ports = BootPorts::new(BasewareRoots::single(root.path().to_path_buf()), true);
    let before = tree(root.path());

    let ends = run_order(&order_of(&[&nar]), &mut ports);

    assert_eq!(ends, [ArchiveEnd::Failed(FailureWord::InvalidType)]);
    assert_eq!(tree(root.path()), before);
}
