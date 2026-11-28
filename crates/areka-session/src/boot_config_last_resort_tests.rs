//! 鎖で決まらなければ最後の段を見る口（`resolve_balloon_or_last_resort`）を実ファイルの根で踏む。
//!
//! 鎖の段の並びは `boot_resolve_balloon_tests.rs` が固定する。ここで見るのは、候補が 0 のときだけ
//! 今のバルーンで決まること・決まらなかったときの理由と表示・記録の件数。
//! 根は `TempPath::under_target`（ワークツリーの `target\test-roots\` の下）。

use crate::boot_config::{LastResort, LastResortMiss, resolve_balloon_or_last_resort};
use crate::boot_resolve::boot_resolve_tests::{events_named, no_pick, put_ghost};
use crate::boot_resolve::{BalloonDecision, BalloonRoute};
use crate::session_end::test_support::put_memory;
use areka_ghost::BasewareRoots;
use log_capture_kit::{CapturedEvent, capture};
use std::path::{Path, PathBuf};
use temp_path_kit::TempPath;

/// 根にゴースト `g`（中にバルーンを持たない）だけを組み、根の `balloon\` は空にする。
fn empty_root(tmp: &TempPath) -> (BasewareRoots, PathBuf) {
    let root = tmp.child("root");
    std::fs::create_dir_all(root.join("balloon")).expect("フォルダを組む");
    let ghost = put_ghost(&root, "g", "");
    (BasewareRoots::single(root), ghost)
}

fn put_balloon(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).expect("フォルダを組む");
    std::fs::write(dir.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    dir.to_path_buf()
}

fn current(route: BalloonRoute, dir: &Path, folder: Option<&str>) -> BalloonDecision {
    BalloonDecision {
        route,
        dir: dir.to_path_buf(),
        folder: folder.map(str::to_owned),
    }
}

fn at_level(events: &[CapturedEvent], level: tracing::Level) -> Vec<&CapturedEvent> {
    events.iter().filter(|e| e.level == level).collect()
}

fn stores(roots: &BasewareRoots) -> String {
    crate::boot_resolve::joined(&roots.balloon_stores())
}

/// 候補が 0 で今のバルーンに `descript.txt` が在る → 経路 `Kept`・場所とフォルダ名は今のバルーンのまま・
/// warn `last_resort_balloon_used` がちょうど 1 件（欄 `ghost`・`route`・`dir`・`balloon_store`）。
///
/// # 非空虚性
/// 最後の段が無ければ鎖の `NoBalloon` がそのまま返り `expect` で落ちる。警告を出さなければ件数で赤。
#[test]
fn no_candidate_keeps_the_current_balloon_with_one_warning() {
    let tmp = TempPath::under_target("cfg-last-resort-kept");
    let (roots, ghost) = empty_root(&tmp);
    let kept = put_balloon(
        &tmp.child("prev")
            .join("ghost")
            .join("a")
            .join("balloon")
            .join("inner"),
    );
    let now = current(BalloonRoute::Companion, &kept, Some("inner"));
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(&roots, &ghost, LastResort::Kept(&now), no_pick));
    assert_eq!(
        got.expect("決まる"),
        current(BalloonRoute::Kept, &kept, Some("inner"))
    );
    let warned = at_level(&events, tracing::Level::WARN);
    assert_eq!(warned.len(), 1, "{events:?}");
    let w = warned[0];
    let (ghost_s, kept_s, stores_s) = (
        ghost.display().to_string(),
        kept.display().to_string(),
        stores(&roots),
    );
    assert_eq!(
        (
            w.field_str("event"),
            w.field("ghost"),
            w.field("route"),
            w.field("dir"),
            w.field("balloon_store"),
        ),
        (
            Some("last_resort_balloon_used"),
            Some(ghost_s.as_str()),
            Some("Kept"),
            Some(kept_s.as_str()),
            Some(stores_s.as_str()),
        )
    );
}

/// 今のバルーンが起動の行で渡したもの（経路 `Argv`・フォルダ名なし）でも、候補が 0 ならそれで決まる。
///
/// # 非空虚性
/// 最後の段が無ければ `NoBalloon` で落ちる。フォルダ名を組み直せば `folder` が `None` でなくなり赤。
#[test]
fn argv_balloon_is_kept_without_folder_name() {
    let tmp = TempPath::under_target("cfg-last-resort-argv");
    let (roots, ghost) = empty_root(&tmp);
    let kept = put_balloon(&tmp.child("outside").join("argv-balloon"));
    let now = current(BalloonRoute::Argv, &kept, None);
    let got = resolve_balloon_or_last_resort(&roots, &ghost, LastResort::Kept(&now), no_pick)
        .expect("決まる");
    assert_eq!(got, current(BalloonRoute::Kept, &kept, None));
}

/// 候補が 1 つ在れば鎖の経路（`Only`）で決まり、別の場所に在る今のバルーンは使わず警告 0 件。
///
/// # 非空虚性
/// 今のバルーンを鎖より先に見る・候補に混ぜると、経路か場所が `Kept`／今のバルーンになり赤。
/// 候補が在るのに最後の段の警告を出せば警告の件数で赤。
#[test]
fn a_candidate_wins_and_the_current_balloon_is_not_used() {
    let tmp = TempPath::under_target("cfg-last-resort-candidate");
    let (roots, ghost) = empty_root(&tmp);
    let only = put_balloon(&tmp.child("root").join("balloon").join("only"));
    let kept = put_balloon(&tmp.child("prev").join("kept"));
    let now = current(BalloonRoute::Memory, &kept, Some("kept"));
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(&roots, &ghost, LastResort::Kept(&now), no_pick));
    assert_eq!(
        got.expect("決まる"),
        current(BalloonRoute::Only, &only, Some("only"))
    );
    assert!(
        at_level(&events, tracing::Level::WARN).is_empty(),
        "{events:?}"
    );
}

/// 今のバルーンのフォルダに `descript.txt` が無い → 理由 `KeptMissing`（そのフォルダ）と置き場の列で
/// 決まらず、表示は理由の綴り・フォルダ・置き場の列を 1 行に持つ。この口の warn／error は 0 件。
///
/// # 非空虚性
/// `descript.txt` を確かめずに今のバルーンを返せば `Ok` で赤。決まらないのに警告や
/// エラーを出せば件数で赤。表示が理由かフォルダか置き場を落とせば `contains` で赤。
#[test]
fn current_balloon_without_descript_is_unresolved_with_reason() {
    let tmp = TempPath::under_target("cfg-last-resort-missing");
    let (roots, ghost) = empty_root(&tmp);
    let gone = tmp.child("prev").join("gone");
    std::fs::create_dir_all(&gone).expect("フォルダを組む");
    let now = current(BalloonRoute::Memory, &gone, Some("gone"));
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(&roots, &ghost, LastResort::Kept(&now), no_pick));
    let unresolved = got.expect_err("決まらない");
    assert_eq!(
        unresolved.miss,
        LastResortMiss::KeptMissing { dir: gone.clone() }
    );
    assert_eq!(unresolved.balloon_stores, roots.balloon_stores());
    assert_eq!(unresolved.miss.as_str(), "kept_balloon_missing");
    let shown = unresolved.to_string();
    assert!(!shown.contains('\n'), "{shown}");
    for part in [
        "kept_balloon_missing".to_owned(),
        gone.display().to_string(),
        stores(&roots),
    ] {
        assert!(shown.contains(&part), "{shown} に {part} が無い");
    }
    assert!(
        at_level(&events, tracing::Level::WARN).is_empty(),
        "{events:?}"
    );
    assert!(
        at_level(&events, tracing::Level::ERROR).is_empty(),
        "{events:?}"
    );
}

/// 起こすゴーストの記憶が消えた根のバルーンを指し、候補が 0 → 鎖の `last_balloon_not_found` と最後の段の
/// `last_resort_balloon_used` が別々に 1 件ずつ出る。
///
/// # 非空虚性
/// 鎖の警告を最後の段の 1 件に数えて片方を出さなければ、どちらかの件数が 0 になり赤。
#[test]
fn chain_warning_and_last_resort_warning_are_separate() {
    let tmp = TempPath::under_target("cfg-last-resort-memory-gone");
    let (roots, ghost) = empty_root(&tmp);
    put_memory(&ghost, "gone");
    let kept = put_balloon(&tmp.child("prev").join("kept"));
    let now = current(BalloonRoute::Memory, &kept, Some("kept"));
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(&roots, &ghost, LastResort::Kept(&now), no_pick));
    assert_eq!(got.expect("決まる").route, BalloonRoute::Kept);
    assert_eq!(
        (
            events_named(&events, "last_balloon_not_found").len(),
            events_named(&events, "last_resort_balloon_used").len(),
            at_level(&events, tracing::Level::WARN).len(),
        ),
        (1, 1, 2),
        "{events:?}"
    );
}
