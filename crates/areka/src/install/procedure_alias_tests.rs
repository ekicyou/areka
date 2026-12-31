//! 開発中のフォルダ（エイリアス）が関わるインストールの手続きのテスト。
//!
//! エイリアスのゴーストへのシェル・追加ファイルは書かずに `unsupported` で断る・同じ名前のゴーストは
//! 置き場の根へ入れて上書きの一周を呼ばない・入れた物がエイリアスに隠れるときの info を、偽の口の
//! 上で本物の `areka-nar` を走らせて確かめる。

use std::path::PathBuf;

use areka_ghost::{Aliases, ShellAlias};
use log_capture_kit::{CapturedEvent, capture, events_named};
use temp_path_kit::TempPath;
use tracing::Level;

use super::procedure_test_support::{
    Call, FakePorts, RUNNING, RUNNING_SAKURA, balloon_nar, ghost_nar, run_one, shell_nar,
    supplement_nar, with_terms,
};
use super::*;
use crate::file_tree_test_support::tree;
use crate::install::judge::FailureWord;
use crate::install::worker::carry_record;
use areka_session::descript_file_test_support::write_descript;

/// 偽の口の根の並びにエイリアスの層を付ける。
fn with_aliases(ports: &mut FakePorts, aliases: Aliases) {
    let facts = ports.facts.as_mut().expect("素性がある");
    facts.roots = facts.roots.clone().with_aliases(aliases);
}

/// 今のゴーストをエイリアスのゴースト `<alias>\<folder>`（`sakura.name` は起動中のものと同じ）にする。
fn run_alias_ghost(ports: &mut FakePorts, alias: &TempPath, folder: &str) -> PathBuf {
    let dir = alias.path().join(folder);
    write_descript(&dir.join("ghost").join("master"), "name,Dev");
    with_aliases(
        ports,
        Aliases {
            ghosts: vec![dir.clone()],
            ..Default::default()
        },
    );
    let facts = ports.facts.as_mut().expect("素性がある");
    facts.dir = dir.clone();
    facts.folder = Some(folder.to_owned());
    facts.running_dir = Some(dir.clone());
    dir
}

fn writes(ports: &FakePorts) -> usize {
    ports
        .calls
        .iter()
        .filter(|call| matches!(call, Call::Elsewhere(_) | Call::Overwrite(_)))
        .count()
}

fn recorded(ports: &FakePorts) -> InstalledRecord {
    ports
        .calls
        .iter()
        .find_map(|call| match call {
            Call::Record(record) => Some(record.clone()),
            _ => None,
        })
        .expect("入れた後の記録がある")
}

/// 欄の値（`%` で渡した欄は表示の綴り）。
fn shown(e: &CapturedEvent, name: &str) -> String {
    e.field_str(name)
        .or(e.field(name))
        .unwrap_or_default()
        .to_owned()
}

fn hidden_infos(events: &[CapturedEvent]) -> Vec<(String, String, String, String)> {
    events_named(events, "installed_hidden_by_alias")
        .into_iter()
        .map(|e| {
            assert_eq!(e.level, Level::INFO);
            let field = |name| shown(e, name);
            (
                field("kind"),
                field("folder"),
                field("installed"),
                field("by"),
            )
        })
        .collect()
}

/// エイリアスのゴーストへのシェル・追加ファイルは、利用条件も展開も無しに `unsupported` で断り、
/// 置き場にもエイリアスのフォルダにも何も書かない。記録は warn で、error は出ない。
#[test]
fn shell_and_supplement_for_an_alias_ghost_are_refused_unwritten() {
    for builder in [
        with_terms(shell_nar(RUNNING_SAKURA, &[])),
        supplement_nar(RUNNING_SAKURA),
    ] {
        let mut ports = FakePorts::new();
        let alias = TempPath::under_target("install-alias-ghost");
        let dir = run_alias_ghost(&mut ports, &alias, "emo2");
        let root_before = tree(ports.root.path());
        let alias_before = tree(alias.path());

        let (ends, events) = run_one(&mut ports, builder);

        assert_eq!(ends, [ArchiveEnd::Failed(FailureWord::Unsupported)]);
        assert_eq!(
            ports.raised(),
            [
                ("OnInstallBegin", vec![]),
                ("OnInstallFailure", vec!["unsupported".to_owned()]),
            ]
        );
        assert_eq!(writes(&ports), 0);
        assert!(!ports.calls.iter().any(|c| matches!(c, Call::Ask(_))));
        assert_eq!(tree(ports.root.path()), root_before);
        assert_eq!(tree(alias.path()), alias_before);
        let refused = events_named(&events, "install_alias_target_refused");
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].level, Level::WARN);
        assert_eq!(shown(refused[0], "dir"), dir.display().to_string());
        assert!(events.iter().all(|e| e.level != Level::ERROR), "{events:?}");
    }
}

/// エイリアスで動いているゴーストと同じ名前のゴーストの書庫は、置き場の根へ入り、降ろして上書き
/// する一周を呼ばない。入れた物はエイリアスに隠れる info が出て、切替の名前は和（エイリアス）から引く。
#[test]
fn same_name_ghost_goes_to_the_root_and_is_noted_hidden_by_the_alias() {
    let mut ports = FakePorts::new();
    let alias = TempPath::under_target("install-alias-ghost");
    let dir = run_alias_ghost(&mut ports, &alias, "newbie");
    let alias_before = tree(alias.path());

    let (ends, _) = run_one(&mut ports, ghost_nar("newbie", &[]));

    assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");
    assert!(ports.calls.contains(&Call::Elsewhere(None)));
    assert!(!ports.calls.iter().any(|c| matches!(c, Call::Overwrite(_))));
    let installed = ports.under_root("ghost/newbie");
    assert!(installed.join("ghost/master/descript.txt").is_file());
    assert_eq!(tree(alias.path()), alias_before);

    let facts = ports.facts.clone().expect("素性がある");
    let (carried, events) =
        capture(|| carry_record(Some(&facts.roots), Some(&facts.dir), recorded(&ports)));

    assert_eq!(
        hidden_infos(&events),
        [(
            "ghost".to_owned(),
            "newbie".to_owned(),
            installed.display().to_string(),
            dir.display().to_string(),
        )]
    );
    assert_eq!(carried.ghost_name.as_deref(), Some("Dev"));
}

/// 入れたバルーンが同じ名前のバルーンのエイリアスに隠れると info が出る。
#[test]
fn balloon_hidden_by_a_balloon_alias_is_noted() {
    let mut ports = FakePorts::new();
    let alias = TempPath::under_target("install-alias-balloon");
    let by = alias.path().join("round");
    write_descript(&by, "name,DevRound");
    with_aliases(
        &mut ports,
        Aliases {
            balloons: vec![by.clone()],
            ..Default::default()
        },
    );

    let (ends, _) = run_one(&mut ports, balloon_nar());
    assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");

    let facts = ports.facts.clone().expect("素性がある");
    let (_, events) =
        capture(|| carry_record(Some(&facts.roots), Some(&facts.dir), recorded(&ports)));

    assert_eq!(
        hidden_infos(&events),
        [(
            "balloon".to_owned(),
            "round".to_owned(),
            ports.under_root("balloon/round").display().to_string(),
            by.display().to_string(),
        )]
    );
}

/// 普通のゴーストへ入れたシェルが、そのゴーストのシェルのエイリアスに隠れると info が出る。
/// 結び付きの無いシェルのエイリアス・隠れない入れ方では出ない。
#[test]
fn shell_hidden_by_the_ghosts_shell_alias_is_noted() {
    let alias = TempPath::under_target("install-alias-shell");
    let by = alias.path().join("dress");
    write_descript(&by, "name,DevDress");
    for (ghost, expected) in [(RUNNING, 1), ("other", 0)] {
        let mut ports = FakePorts::new();
        with_aliases(
            &mut ports,
            Aliases {
                shells: vec![ShellAlias {
                    ghost: ghost.to_owned(),
                    dir: by.clone(),
                }],
                ..Default::default()
            },
        );

        let (ends, _) = run_one(&mut ports, shell_nar(RUNNING_SAKURA, &[]));
        assert!(matches!(&ends[..], [ArchiveEnd::Installed(_)]), "{ends:?}");

        let facts = ports.facts.clone().expect("素性がある");
        let (_, events) =
            capture(|| carry_record(Some(&facts.roots), Some(&facts.dir), recorded(&ports)));

        let infos = hidden_infos(&events);
        assert_eq!(infos.len(), expected, "{ghost}: {infos:?}");
        if expected == 1 {
            assert_eq!(
                infos[0],
                (
                    "shell".to_owned(),
                    "dress".to_owned(),
                    ports
                        .under_root(&format!("ghost/{RUNNING}/shell/dress"))
                        .display()
                        .to_string(),
                    by.display().to_string(),
                )
            );
        }
    }
}

/// エイリアスが無ければ隠れの info は出ない。
#[test]
fn no_alias_no_hidden_note() {
    let mut ports = FakePorts::new();
    let (_, _) = run_one(&mut ports, ghost_nar("newbie", &[]));
    let facts = ports.facts.clone().expect("素性がある");
    let (_, events) =
        capture(|| carry_record(Some(&facts.roots), Some(&facts.dir), recorded(&ports)));
    assert!(hidden_infos(&events).is_empty());
}
