//! 1 ゴースト分のバルーンを決める口（`resolve_balloon_for_ghost`）と起動の入口（`resolve_boot_with`）を
//! 2 つの根の和の上で踏む。
//!
//! 確かめること: 同梱のバルーンの引き当て・記憶のフォルダ名からの引き当て（大文字小文字だけ違う
//! 綴りでも当たる）・どの根にも無いときの次の候補と記録（値は格納フォルダの列を `; ` でつないだもの）・
//! 起動の入口の既定ゴーストと既定バルーンの採用・0 体の失敗が各根の格納フォルダを持つこと。
//! 根は `TempPath::under_target`。

use crate::alert::AlertScene;
use crate::boot_config::{resolve_balloon_for_ghost, resolve_boot_with};
use crate::boot_request::BootRequest;
use crate::boot_resolve::DEFAULT_BALLOON_FOLDER;
use crate::boot_resolve::boot_resolve_tests::{events_named, no_pick, put_ghost};
use crate::roots::{ResolvedRoots, RootStatus};
use crate::session_end::test_support::put_memory;
use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_interface::boot_context::RootsOrigin;
use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use log_capture_kit::capture;
use std::path::{Path, PathBuf};
use temp_path_kit::TempPath;

/// 上の根 `top` と下の根 `low`（どちらも `ghost\`・`balloon\` を持つ）。
fn two_roots(tmp: &TempPath) -> (PathBuf, PathBuf, BasewareRoots) {
    let (top, low) = (tmp.child("top"), tmp.child("low"));
    for root in [&top, &low] {
        std::fs::create_dir_all(root.join("ghost")).expect("フォルダを組む");
        std::fs::create_dir_all(root.join("balloon")).expect("フォルダを組む");
    }
    let roots = BasewareRoots::new(vec![
        BasewareRoot::new(top.clone()),
        BasewareRoot::new(low.clone()),
    ]);
    (top, low, roots)
}

pub(super) fn resolved(roots: &BasewareRoots) -> ResolvedRoots {
    ResolvedRoots {
        roots: roots.clone(),
        origin: RootsOrigin::EnvVar,
        status: roots
            .roots()
            .iter()
            .map(|r| RootStatus {
                dir: r.dir().to_path_buf(),
                found: true,
            })
            .collect(),
        skipped: Vec::new(),
        memory_fell_back: false,
    }
}

fn put_balloon(root: &Path, folder: &str) -> PathBuf {
    let dir = root.join("balloon").join(folder);
    std::fs::create_dir_all(&dir).expect("フォルダを組む");
    std::fs::write(dir.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    dir
}

/// 同梱のバルーンが下の根にだけ在る → 同梱の段で下の根の項目。
#[test]
fn companion_balloon_is_found_in_the_lower_root() {
    let tmp = TempPath::under_target("cfg-roots-companion");
    let (top, low, roots) = two_roots(&tmp);
    let ghost = put_ghost(&top, "g", "");
    std::fs::write(
        ghost.join("install.txt"),
        "charset,UTF-8\nballoon.directory,bundled\n",
    )
    .expect("install.txt");
    put_balloon(&top, DEFAULT_BALLOON_FOLDER);
    let bundled = put_balloon(&low, "bundled");
    let (got, events) = capture(|| resolve_balloon_for_ghost(&roots, &ghost, no_pick));
    let got = got.expect("決まる");
    assert_eq!(
        (got.route, got.dir, got.folder.as_deref()),
        (BalloonRoute::Companion, bundled, Some("bundled"))
    );
    assert!(events_named(&events, "companion_balloon_not_found").is_empty());
}

/// 記憶のフォルダ名が大文字小文字だけ違っても下の根の項目に当たり、フォルダ名は項目の綴り。
#[test]
fn memory_folder_name_hits_by_the_one_rule_across_roots() {
    let tmp = TempPath::under_target("cfg-roots-memory");
    let (top, low, roots) = two_roots(&tmp);
    let ghost = put_ghost(&top, "g", "");
    put_memory(&ghost, "MINE");
    put_balloon(&top, DEFAULT_BALLOON_FOLDER);
    let mine = put_balloon(&low, "mine");
    let (got, events) = capture(|| resolve_balloon_for_ghost(&roots, &ghost, no_pick));
    let got = got.expect("決まる");
    assert_eq!(
        (got.route, got.dir, got.folder.as_deref()),
        (BalloonRoute::Memory, mine, Some("mine"))
    );
    assert!(events_named(&events, "last_balloon_not_found").is_empty());
}

/// どの根にも無い記憶 → warn `last_balloon_not_found` 1 件（`balloon_store` は各根の `balloon\` を
/// `; ` でつないだもの）で、次の候補（既定）へ。
#[test]
fn memory_in_no_root_warns_with_store_list_and_falls_through() {
    let tmp = TempPath::under_target("cfg-roots-memory-gone");
    let (top, low, roots) = two_roots(&tmp);
    let ghost = put_ghost(&top, "g", "");
    put_memory(&ghost, "gone");
    put_balloon(&top, "x");
    let default_balloon = put_balloon(&low, DEFAULT_BALLOON_FOLDER);
    let (got, events) = capture(|| resolve_balloon_for_ghost(&roots, &ghost, no_pick));
    let got = got.expect("決まる");
    assert_eq!(
        (got.route, got.dir),
        (BalloonRoute::Default, default_balloon)
    );
    let warned = events_named(&events, "last_balloon_not_found");
    assert_eq!(warned.len(), 1, "{events:?}");
    let stores = format!(
        "{}; {}",
        top.join("balloon").display(),
        low.join("balloon").display()
    );
    assert_eq!(warned[0].field("balloon_store"), Some(stores.as_str()));
    assert_eq!(warned[0].level, tracing::Level::WARN);
}

/// 既定ゴーストが下の根にだけ在る → 和の上で既定の段が当たり、場所は下の根の項目。
/// 既定バルーンも下の根にだけ在る → 既定の段が当たる。
#[test]
fn default_ghost_and_balloon_are_adopted_from_the_lower_root() {
    let tmp = TempPath::under_target("cfg-roots-default");
    let (top, low, roots) = two_roots(&tmp);
    put_ghost(&top, "a", "");
    put_ghost(&low, "b", "");
    let emo2 = put_ghost(&low, "emo2", "");
    put_balloon(&top, "x");
    let default_balloon = put_balloon(&low, DEFAULT_BALLOON_FOLDER);
    let app_dir = tmp.child("app-profile");
    let (got, _) = capture(|| {
        resolve_boot_with(
            Ok(resolved(&roots)),
            &BootRequest::default(),
            &app_dir,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    });
    let (cfg, ghost, balloon, _, _, _) = got.expect("決まる");
    assert_eq!((ghost.route, ghost.dir), (GhostRoute::Default, emo2));
    assert_eq!(
        (balloon.route, balloon.dir),
        (BalloonRoute::Default, default_balloon)
    );
    assert_eq!(cfg.ghost_root, tmp.child("low").join("ghost").join("emo2"));
}

/// 和にゴーストが 0 体 → 告知の場面は各根の `ghost\` の列を持つ。
#[test]
fn no_ghost_in_any_root_carries_every_ghost_store() {
    let tmp = TempPath::under_target("cfg-roots-no-ghost");
    let (top, low, roots) = two_roots(&tmp);
    let app_dir = tmp.child("app-profile");
    let got = resolve_boot_with(
        Ok(resolved(&roots)),
        &BootRequest::default(),
        &app_dir,
        no_pick,
        |_, dir| Ok(dir.to_path_buf()),
    );
    assert_eq!(
        got.map(|_| ()),
        Err(AlertScene::GhostMissing {
            ghost_stores: vec![top.join("ghost"), low.join("ghost")],
            argv: None,
        })
    );
}

/// エイリアス付きの並びで `--ghost <絶対パス>` が一時の置き場を足しても、層は和に残る。
/// 指したゴーストが選ばれ、起動の隠れの記録にエイリアスによる隠れとシェルの隠れが載る。
#[test]
fn temporary_root_keeps_aliases_and_logs_alias_and_shell_hides() {
    let tmp = TempPath::under_target("cfg-roots-temporary-alias");
    let (top, _low, roots) = two_roots(&tmp);
    put_ghost(&top, "a", "");
    put_balloon(&top, DEFAULT_BALLOON_FOLDER);
    let alias_ghost = put_ghost(&tmp.child("work"), "a", "");
    let under = alias_ghost.join("shell").join("master");
    let shell_alias = tmp.child("shellwork").join("master");
    for dir in [&under, &shell_alias] {
        std::fs::create_dir_all(dir).expect("フォルダを組む");
        std::fs::write(dir.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    }
    let aliases = areka_ghost::Aliases {
        ghosts: vec![alias_ghost.clone()],
        balloons: Vec::new(),
        shells: vec![areka_ghost::ShellAlias {
            ghost: "a".to_owned(),
            dir: shell_alias.clone(),
        }],
    };
    let roots = roots.with_aliases(aliases.clone());
    let pointed = put_ghost(&tmp.child("loose"), "x", "");
    let request = BootRequest {
        ghost: Some(pointed.display().to_string()),
        ..BootRequest::default()
    };
    let app_dir = tmp.child("app-profile");
    let (got, events) = capture(|| {
        resolve_boot_with(
            Ok(resolved(&roots)),
            &request,
            &app_dir,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    });
    let (_, ghost, _, _, resolved_roots, _) = got.expect("決まる");
    assert_eq!(ghost.dir, pointed);
    assert_eq!(resolved_roots.roots.aliases(), &aliases);
    assert!(resolved_roots.roots.roots()[0].is_temporary());
    let hidden = events_named(&events, "root_hidden_item");
    assert!(
        hidden
            .iter()
            .any(|e| e.field("by") == Some(alias_ghost.display().to_string().as_str())),
        "{events:?}"
    );
    let shell = events_named(&events, "shell_alias_hides_shell");
    assert_eq!(shell.len(), 1, "{events:?}");
    assert_eq!(
        shell[0].field("hidden"),
        Some(under.display().to_string().as_str())
    );
    assert_eq!(
        shell[0].field("by"),
        Some(shell_alias.display().to_string().as_str())
    );
}

/// 起動の目録の記録で、最上位のシェルの識別子のかぶりが組ごとに 1 件出る。
#[test]
fn boot_warns_once_per_shared_shell_id_clash() {
    let tmp = TempPath::under_target("cfg-roots-shell-clash");
    let (top, low, roots) = two_roots(&tmp);
    put_ghost(&top, "a", "");
    put_balloon(&top, DEFAULT_BALLOON_FOLDER);
    for (root, folder) in [(&top, "one"), (&low, "two")] {
        let dir = root.join("shell").join(folder);
        std::fs::create_dir_all(&dir).expect("フォルダを組む");
        std::fs::write(dir.join("descript.txt"), "charset,UTF-8\nid,same\n").expect("descript");
    }
    let app_dir = tmp.child("app-profile");
    let (got, events) = capture(|| {
        resolve_boot_with(
            Ok(resolved(&roots)),
            &BootRequest::default(),
            &app_dir,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    });
    got.expect("決まる");
    let warned = events_named(&events, "shared_shell_id_clash");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].field_str("occasion"), Some("boot"));
}

/// ゴーストを argv で渡した起動でも、最上位のシェルの隠れと識別子のかぶりは記録する。
/// 目録の外のゴーストも最上位のシェルを使うため。ゴーストの隠れは記録しない。
#[test]
fn boot_with_a_positional_ghost_still_records_shared_shells() {
    let tmp = TempPath::under_target("cfg-roots-argv-shell");
    let (top, low, roots) = two_roots(&tmp);
    put_ghost(&top, "a", "");
    put_ghost(&low, "a", "");
    put_balloon(&top, DEFAULT_BALLOON_FOLDER);
    for (root, folder, id) in [
        (&top, "one", "same"),
        (&low, "two", "same"),
        (&low, "one", "other"),
    ] {
        let dir = root.join("shell").join(folder);
        std::fs::create_dir_all(&dir).expect("フォルダを組む");
        std::fs::write(
            dir.join("descript.txt"),
            format!("charset,UTF-8\nid,{id}\n"),
        )
        .expect("descript");
    }
    let request = BootRequest {
        positional_ghost: Some(top.join("ghost").join("a")),
        ..BootRequest::default()
    };
    let app_dir = tmp.child("app-profile");
    let (got, events) = capture(|| {
        resolve_boot_with(
            Ok(resolved(&roots)),
            &request,
            &app_dir,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    });
    got.expect("決まる");
    let hidden = events_named(&events, "root_hidden_item");
    assert_eq!(hidden.len(), 1, "{events:?}");
    assert_eq!(hidden[0].field_str("kind"), Some("shell"));
    assert_eq!(
        events_named(&events, "shared_shell_id_clash").len(),
        1,
        "{events:?}"
    );
}
