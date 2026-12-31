//! 鎖で決まらなければ最後の段を見る口（`resolve_balloon_or_last_resort`）を実ファイルの根で踏む。
//!
//! 鎖の段の並びは `boot_resolve_balloon_tests.rs` が固定する。ここで見るのは、候補が 0 のときだけ
//! 今のバルーンで決まること・決まらなかったときの理由と表示・記録の件数。起動の入口（`resolve_boot_with`）
//! が位置の引数のバルーンが無い腕だけで最後の段を通ること。
//! 根は `TempPath::under_target`（ワークツリーの `target\test-roots\` の下）。

use super::roots_tests::resolved;
use crate::alert::AlertScene;
use crate::boot_config::{
    LastResort, LastResortMiss, resolve_balloon_or_last_resort, resolve_boot_with,
};
use crate::boot_request::BootRequest;
use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
use crate::boot_resolve::boot_resolve_tests::{events_named, last, no_pick, put_ghost};
use crate::session_end::test_support::put_memory;
use areka_ghost::BasewareRoots;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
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

fn booting(route: GhostRoute, dir: &Path, folder: Option<&str>) -> GhostDecision {
    GhostDecision {
        route,
        dir: dir.to_path_buf(),
        folder: folder.map(str::to_owned),
    }
}

/// 根に既定のゴーストを置き、その中にバルーンを `inner` の名前で組む。
fn put_default_ghost(tmp: &TempPath, inner: &[&str]) -> (PathBuf, Vec<PathBuf>) {
    let dir = put_ghost(&tmp.child("root"), DEFAULT_GHOST_FOLDER, "");
    let balloons = inner
        .iter()
        .map(|name| put_balloon(&dir.join("balloon").join(name)))
        .collect();
    (dir, balloons)
}

fn default_ghost_of<'a>(b: &'a GhostDecision) -> LastResort<'a> {
    LastResort::DefaultGhost { booting: b }
}

/// 起動するゴーストの候補が 0・根の既定のゴーストが中にバルーンを持つ → 経路 `DefaultGhost`・
/// 既定のゴーストの中のバルーン・warn `last_resort_balloon_used` がちょうど 1 件（`route=DefaultGhost`）。
/// 既定のゴーストのフォルダは読むだけで、起動するゴーストの側へ何も写さない。
///
/// # 非空虚性
/// 既定のゴーストを見なければ `NoBalloon` 相当の `Err` で `expect` が落ちる。警告を出さなければ件数で、
/// 経路を鎖の `Only` のまま返せば経路で赤。起動するゴーストの中へ写せば `balloon\` が在って赤。
#[test]
fn boot_falls_back_to_the_default_ghost_balloon_with_one_warning() {
    let tmp = TempPath::under_target("cfg-last-resort-default");
    let (roots, ghost) = empty_root(&tmp);
    let (_, inner) = put_default_ghost(&tmp, &["inner"]);
    let b = booting(GhostRoute::Only, &ghost, Some("g"));
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(&roots, &ghost, default_ghost_of(&b), no_pick));
    assert_eq!(
        got.expect("決まる"),
        current(BalloonRoute::DefaultGhost, &inner[0], Some("inner"))
    );
    let used = events_named(&events, "last_resort_balloon_used");
    assert_eq!(
        (
            used.len(),
            at_level(&events, tracing::Level::WARN).len(),
            used.first().and_then(|w| w.field("route")),
        ),
        (1, 1, Some("DefaultGhost")),
        "{events:?}"
    );
    assert!(!ghost.join("balloon").exists());
}

/// 既定のゴーストに候補が 2 つ以上 → 注入した選び方の答え（末尾）に決まる。
///
/// # 非空虚性
/// 選び方を渡さず先頭や本番の乱数で選べば、末尾の `b` と一致せず赤（先頭は `a`）。
#[test]
fn default_ghost_with_several_balloons_uses_the_injected_pick() {
    let tmp = TempPath::under_target("cfg-last-resort-default-pick");
    let (roots, ghost) = empty_root(&tmp);
    let (_, inner) = put_default_ghost(&tmp, &["a", "b"]);
    let b = booting(GhostRoute::Only, &ghost, Some("g"));
    let got =
        resolve_balloon_or_last_resort(&roots, &ghost, default_ghost_of(&b), last).expect("決まる");
    assert_eq!(
        got,
        current(BalloonRoute::DefaultGhost, &inner[1], Some("b"))
    );
}

/// 決まらない理由と、表示・記録の件数をまとめて確かめる。
fn assert_unresolved(
    roots: &BasewareRoots,
    ghost: &Path,
    b: &GhostDecision,
    miss: LastResortMiss,
    spelled: &str,
) {
    let (got, events) =
        capture(|| resolve_balloon_or_last_resort(roots, ghost, default_ghost_of(b), no_pick));
    let unresolved = got.expect_err("決まらない");
    assert_eq!(
        (&unresolved.miss, unresolved.miss.as_str()),
        (&miss, spelled)
    );
    assert_eq!(unresolved.balloon_stores, roots.balloon_stores());
    let shown = unresolved.to_string();
    assert!(!shown.contains('\n'), "{shown}");
    for part in [spelled.to_owned(), stores(roots)] {
        assert!(shown.contains(&part), "{shown} に {part} が無い");
    }
    assert!(
        events_named(&events, "last_resort_balloon_used").is_empty(),
        "{events:?}"
    );
    assert!(
        at_level(&events, tracing::Level::ERROR).is_empty(),
        "{events:?}"
    );
}

/// 根に既定のゴーストが無い → 理由 `NoDefaultGhost`。
///
/// # 非空虚性
/// 既定のゴーストの有無を見ずに別の理由や `Ok` を返せば、理由の比べか `expect_err` で赤。
#[test]
fn boot_without_default_ghost_is_unresolved() {
    let tmp = TempPath::under_target("cfg-last-resort-no-default");
    let (roots, ghost) = empty_root(&tmp);
    let b = booting(GhostRoute::Only, &ghost, Some("g"));
    assert_unresolved(
        &roots,
        &ghost,
        &b,
        LastResortMiss::NoDefaultGhost,
        "no_default_ghost",
    );
}

/// 起動するのが既定のゴースト自身（フォルダ名を持つ・綴りの大小が違っても同じ名）→ 理由 `BootingIsDefault`。
/// 場所が既定のゴーストと違っても、フォルダ名を持つならフォルダ名で比べる。
///
/// # 非空虚性
/// 自身かを見なければ既定のゴーストの中のバルーンで `Ok` になり赤。場所で比べれば場所が違うので
/// 自身と見なされず `Ok` で赤。
#[test]
fn booting_the_default_ghost_by_folder_name_is_unresolved() {
    let tmp = TempPath::under_target("cfg-last-resort-self-folder");
    let (roots, _) = empty_root(&tmp);
    put_default_ghost(&tmp, &["inner"]);
    let writable = put_ghost(&tmp.child("writable"), DEFAULT_GHOST_FOLDER, "");
    let b = booting(
        GhostRoute::Default,
        &writable,
        Some(&DEFAULT_GHOST_FOLDER.to_uppercase()),
    );
    assert_unresolved(
        &roots,
        &writable,
        &b,
        LastResortMiss::BootingIsDefault,
        "booting_default_ghost",
    );
}

/// 位置の引数で既定のゴーストの場所を渡した起動（フォルダ名なし）→ 場所で比べて理由 `BootingIsDefault`。
///
/// 起動するゴースト自身に候補が無いよう、既定のゴーストは中にバルーンを持たない。
///
/// # 非空虚性
/// フォルダ名が無いときに比べを飛ばせば既定のゴーストの鎖へ進み、理由が `DefaultGhostUnresolved` になり赤。
#[test]
fn booting_the_default_ghost_by_location_is_unresolved() {
    let tmp = TempPath::under_target("cfg-last-resort-self-dir");
    let (roots, _) = empty_root(&tmp);
    let (dir, _) = put_default_ghost(&tmp, &[]);
    let b = booting(GhostRoute::Argv, &dir, None);
    assert_unresolved(
        &roots,
        &dir,
        &b,
        LastResortMiss::BootingIsDefault,
        "booting_default_ghost",
    );
}

/// 既定のゴーストも候補が 0 → 理由 `DefaultGhostUnresolved`。
///
/// # 非空虚性
/// 既定のゴーストの鎖の `Err` を別の理由に写す・`Ok` にすれば、理由の比べか `expect_err` で赤。
#[test]
fn default_ghost_without_balloon_is_unresolved() {
    let tmp = TempPath::under_target("cfg-last-resort-default-empty");
    let (roots, ghost) = empty_root(&tmp);
    put_default_ghost(&tmp, &[]);
    let b = booting(GhostRoute::Only, &ghost, Some("g"));
    assert_unresolved(
        &roots,
        &ghost,
        &b,
        LastResortMiss::DefaultGhostUnresolved,
        "default_ghost_unresolved",
    );
}

/// 位置の引数で起動を解く（ゴーストは写さない）。
fn boot_positional(
    tmp: &TempPath,
    roots: &BasewareRoots,
    ghost: &Path,
    balloon: Option<&Path>,
) -> (
    Result<crate::boot_config::BootResolved, AlertScene>,
    Vec<CapturedEvent>,
) {
    let request = BootRequest {
        positional_ghost: Some(ghost.to_path_buf()),
        positional_balloon: balloon.map(Path::to_path_buf),
        ..BootRequest::default()
    };
    let app_dir = tmp.child("app-profile");
    capture(|| {
        resolve_boot_with(
            Ok(resolved(roots)),
            &request,
            &app_dir,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    })
}

/// 位置の引数でゴーストだけを渡した起動で候補が 0・根の既定のゴーストが中にバルーンを持つ →
/// 既定のゴーストのバルーンで決まり、info `balloon_resolved` がちょうど 1 件で `route=DefaultGhost`。
///
/// # 非空虚性
/// 起動の腕が最後の段を呼ばなければ `BalloonMissing` が返り `expect` で落ちる。決めた記録を
/// 最後の段の中でも出せば 2 件で赤、経路を鎖のまま載せれば `route` で赤。
#[test]
fn boot_with_positional_ghost_falls_back_to_the_default_ghost_balloon() {
    let tmp = TempPath::under_target("cfg-last-resort-boot-default");
    let (roots, ghost) = empty_root(&tmp);
    let (_, inner) = put_default_ghost(&tmp, &["inner"]);
    let (got, events) = boot_positional(&tmp, &roots, &ghost, None);
    let (cfg, _, balloon, _, _, _) = got.expect("決まる");
    assert_eq!(
        (balloon.route, &balloon.dir, &cfg.balloon_root),
        (BalloonRoute::DefaultGhost, &inner[0], &inner[0])
    );
    let resolved = events_named(&events, "balloon_resolved");
    assert_eq!(
        (
            resolved.len(),
            resolved.first().and_then(|e| e.field("route"))
        ),
        (1, Some("DefaultGhost")),
        "{events:?}"
    );
}

/// 位置の引数でゴーストだけを渡した起動で、候補が 0 で既定のゴーストも無い → 告知の場面
/// `BalloonMissing` が起動するゴーストの置き場の列と理由の綴りを持ち、起動の解決の中では `error!` が 0 件。
///
/// # 非空虚性
/// 理由を載せなければ綴りの比べで、解決の中でエラーを残せば `error!` の件数で赤。
#[test]
fn boot_without_any_balloon_returns_the_scene_with_reason_and_no_error() {
    let tmp = TempPath::under_target("cfg-last-resort-boot-miss");
    let (roots, ghost) = empty_root(&tmp);
    let (got, events) = boot_positional(&tmp, &roots, &ghost, None);
    assert_eq!(
        got.map(|_| ()),
        Err(AlertScene::BalloonMissing {
            balloon_stores: roots.balloon_stores(),
            reason: "no_default_ghost",
        })
    );
    assert!(
        at_level(&events, tracing::Level::ERROR).is_empty(),
        "{events:?}"
    );
}

/// 位置の引数でバルーンも渡した起動は、候補が 0 で既定のゴーストが在っても渡したバルーンの経路 `Argv`
/// で決まり、最後の段の警告は 0 件。
///
/// # 非空虚性
/// バルーンを渡した腕まで最後の段へ替えれば、ゴーストの候補が 0 なので既定のゴーストのバルーンに
/// 決まり経路で赤（警告も 1 件出る）。
#[test]
fn boot_with_positional_balloon_skips_the_last_resort() {
    let tmp = TempPath::under_target("cfg-last-resort-boot-argv");
    let (roots, ghost) = empty_root(&tmp);
    put_default_ghost(&tmp, &["inner"]);
    let given = put_balloon(&tmp.child("given"));
    let (got, events) = boot_positional(&tmp, &roots, &ghost, Some(&given));
    let (_, _, balloon, _, _, _) = got.expect("決まる");
    assert_eq!((balloon.route, &balloon.dir), (BalloonRoute::Argv, &given));
    assert!(
        events_named(&events, "last_resort_balloon_used").is_empty(),
        "{events:?}"
    );
}
