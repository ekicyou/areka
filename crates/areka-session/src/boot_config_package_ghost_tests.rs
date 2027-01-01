//! 起動の求めの `package_ghost`（フォルダ名だけで指す起動のゴースト）の選び方。
//!
//! 根は `TempPath::under_target`。

use super::roots_tests::resolved;
use super::*;
use crate::boot_request::BootRequest;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event, no_pick, put_ghost};
use crate::boot_resolve::{DEFAULT_BALLOON_FOLDER, DEFAULT_GHOST_FOLDER, seed_session_mark};
use crate::roots::user_root::CopyRefused;
use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_interface::seat_current::GhostRoute;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, store::fs_backend};
use log_capture_kit::{CapturedEvent, capture};
use std::path::{Path, PathBuf};
use temp_path_kit::TempPath;

/// 写した印に、フォルダ名へ `-copied` を足して返す。
fn mark_copied(_: &BasewareRoots, dir: &Path) -> Result<PathBuf, CopyRefused> {
    let name = dir.file_name().expect("フォルダ名").to_string_lossy();
    Ok(dir.with_file_name(format!("{name}-copied")))
}

/// 既定のゴースト・`g1`・`g2`（`name` は `二番`）・`g3` と既定のバルーンを持つ根。
fn installed(label: &str) -> TempPath {
    let tmp = TempPath::under_target(label);
    for (folder, descript) in [
        (DEFAULT_GHOST_FOLDER, ""),
        ("g1", ""),
        ("g2", "name,二番\n"),
        ("g3", ""),
    ] {
        put_ghost(tmp.path(), folder, descript);
    }
    let balloon = tmp.child("balloon").join(DEFAULT_BALLOON_FOLDER);
    std::fs::create_dir_all(&balloon).expect("フォルダを組む");
    std::fs::write(balloon.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    tmp
}

fn remember(tmp: &TempPath, value: &str) {
    assert_eq!(
        areka_sylphya::save_scope(
            PersistScope::App,
            &ScopeRoots {
                app: Some(tmp.child("app-profile")),
                ..ScopeRoots::default()
            },
            &fs_backend(),
            vec![(PersistKey::LastGhost, value.to_owned())],
        ),
        PersistOutcome::Saved
    );
}

fn package(folder: &str) -> BootRequest {
    BootRequest {
        package_ghost: Some(folder.to_owned()),
        ..BootRequest::default()
    }
}

/// 経路・起こすフォルダ名・復元の数と、記録。
fn boot(
    tmp: &TempPath,
    request: &BootRequest,
) -> ((GhostRoute, String, usize), Vec<CapturedEvent>) {
    let roots = BasewareRoots::new(vec![BasewareRoot::new(tmp.path().to_path_buf())]);
    let (got, events) = capture(|| {
        resolve_boot_with(
            Ok(resolved(&roots)),
            request,
            &tmp.child("app-profile"),
            no_pick,
            mark_copied,
        )
    });
    let (_, ghost, _, _, _, restore) = got.expect("決まる");
    let name = ghost.dir.file_name().expect("フォルダ名").to_string_lossy();
    ((ghost.route, name.into_owned(), restore.len()), events)
}

fn answer(route: GhostRoute, dir: &str, restored: usize) -> (GhostRoute, String, usize) {
    (route, dir.to_owned(), restored)
}

fn default_copied() -> String {
    format!("{DEFAULT_GHOST_FOLDER}-copied")
}

#[test]
fn package_ghost_wins_over_memory_and_restores_nothing() {
    let tmp = installed("cfg-package-ghost-memory");
    remember(&tmp, "g1|g3");
    let (got, events) = boot(&tmp, &package("G2"));
    assert_eq!(got, answer(GhostRoute::Pointed, "g2-copied", 0));
    assert_eq!(count_event(&events, "package_ghost_not_found"), 0);
    assert_eq!(
        boot(&tmp, &BootRequest::default()).0,
        answer(GhostRoute::Memory, "g1-copied", 1),
        "欄が空なら今までどおり"
    );
}

#[test]
fn package_ghost_wins_over_the_unclean_mark() {
    let tmp = installed("cfg-package-ghost-mark");
    remember(&tmp, "g1|g3");
    seed_session_mark(&tmp.child("app-profile"), "g1|g3").expect("印を据える");
    let (got, events) = boot(&tmp, &package("g2"));
    assert_eq!(got, answer(GhostRoute::Pointed, "g2-copied", 0));
    assert_eq!(count_event(&events, "session_mark_found"), 1);
}

#[test]
fn names_and_paths_are_not_folder_names() {
    let tmp = installed("cfg-package-ghost-not-folder");
    remember(&tmp, "g1|g3");
    let absolute = tmp.child("ghost").join("g2");
    let outside = put_ghost(&tmp.child("elsewhere"), "out", "");
    for value in [
        "二番",
        "gone",
        "",
        "..",
        r"..\ghost\g2",
        "./g2",
        absolute.to_str().expect("UTF-8"),
        outside.to_str().expect("UTF-8"),
    ] {
        let (got, events) = boot(&tmp, &package(value));
        assert_eq!(got, answer(GhostRoute::Memory, "g1-copied", 1), "{value}");
        assert_one_event(&events, "package_ghost_not_found", tracing::Level::WARN);
    }
}

#[test]
fn missing_package_ghost_falls_to_the_default_without_memory() {
    let tmp = installed("cfg-package-ghost-default");
    assert_eq!(
        boot(&tmp, &package("gone")).0,
        answer(GhostRoute::Default, &default_copied(), 0)
    );
}

#[test]
fn user_given_ghost_wins_even_when_it_is_missing() {
    let tmp = installed("cfg-package-ghost-user");
    let with_option = |ghost: &str| BootRequest {
        ghost: Some(ghost.to_owned()),
        ..package("g2")
    };
    assert_eq!(
        boot(&tmp, &with_option("g3")).0,
        answer(GhostRoute::Pointed, "g3-copied", 0)
    );
    assert_eq!(
        boot(&tmp, &with_option("gone")).0,
        answer(GhostRoute::Default, &default_copied(), 0)
    );
    let positional = BootRequest {
        positional_ghost: Some(tmp.child("ghost").join("g3")),
        ..package("g2")
    };
    assert_eq!(boot(&tmp, &positional).0, answer(GhostRoute::Argv, "g3", 0));
}

#[test]
fn random_wins_over_package_ghost() {
    let tmp = TempPath::under_target("cfg-package-ghost-random");
    for folder in ["g1", "g2"] {
        put_ghost(tmp.path(), folder, "");
    }
    let balloon = tmp.child("balloon").join(DEFAULT_BALLOON_FOLDER);
    std::fs::create_dir_all(&balloon).expect("フォルダを組む");
    std::fs::write(balloon.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(tmp.path().to_path_buf())]);
    let request = BootRequest {
        random: true,
        ..package("g2")
    };
    let got = resolve_boot_with(
        Ok(resolved(&roots)),
        &request,
        &tmp.child("app-profile"),
        |_| 0,
        mark_copied,
    )
    .expect("決まる");
    assert_eq!(
        (got.1.route, got.1.folder.as_deref()),
        (GhostRoute::Random, Some("g1"))
    );
}
