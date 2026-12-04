//! 前回の並びの復元の計画を返す起動の解決。
//!
//! 起動中の印と「最後に使ったゴースト」の並びを置き場に据え、起動の席・Reference7 の名前・復元する
//! 残りのフォルダを見る。根は `TempPath::under_target`（ワークツリーの `target\test-roots\` の下）。

use crate::session_tests::{no_pick, save_scope};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_session::alert::AlertScene;
use areka_session::boot_config::{BootResolved, resolve_boot_with};
use areka_session::boot_resolve::{
    DEFAULT_BALLOON_FOLDER, DEFAULT_GHOST_FOLDER, GhostRoute, seed_session_mark,
};
use areka_session::seat_roster::SeatRoster;
use bevy_ecs::prelude::World;
use std::path::PathBuf;
use temp_path_kit::TempPath;

/// 根に既定のバルーンと `g1`・`g2`・`g3`・既定のゴーストを置く（名前はフォルダ名の大文字）。
fn installed(label: &str) -> TempPath {
    let tmp = TempPath::under_target(label);
    for g in ["g1", "g2", "g3", DEFAULT_GHOST_FOLDER] {
        let master = tmp.child("ghost").join(g).join("ghost").join("master");
        std::fs::create_dir_all(&master).expect("フォルダを組む");
        std::fs::write(
            master.join("descript.txt"),
            format!("charset,UTF-8\nname,{}\n", g.to_uppercase()),
        )
        .expect("descript");
    }
    let balloon = tmp.child("balloon").join(DEFAULT_BALLOON_FOLDER);
    std::fs::create_dir_all(&balloon).expect("フォルダを組む");
    std::fs::write(balloon.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    tmp
}

fn boot(tmp: &TempPath, rest: &[&str], call_ghost: Option<&str>) -> BootResolved {
    boot_with(tmp, rest, call_ghost, no_pick)
}

fn boot_with(
    tmp: &TempPath,
    rest: &[&str],
    call_ghost: Option<&str>,
    pick: fn(usize) -> usize,
) -> BootResolved {
    let args: Vec<String> = std::iter::once("areka.exe")
        .chain(rest.iter().copied())
        .map(str::to_owned)
        .collect();
    let got: Result<BootResolved, AlertScene> = resolve_boot_with(
        areka_session::roots::single_env(tmp.path().to_path_buf()),
        &crate::cli::parse::parse(&args).options.boot,
        call_ghost,
        &tmp.child("app-profile"),
        pick,
        |_, dir| dir.to_path_buf(),
    );
    got.unwrap_or_else(|_| panic!("決まる"))
}

/// 起動の席の経路とフォルダ名・Reference7 の名前・復元するフォルダ名。
fn answer(got: &BootResolved) -> (GhostRoute, String, Option<String>, Vec<String>) {
    let name = |dir: &PathBuf| {
        dir.file_name()
            .expect("フォルダ名")
            .to_string_lossy()
            .into_owned()
    };
    (
        got.1.route,
        name(&got.1.dir),
        got.3.clone(),
        got.5.iter().map(name).collect(),
    )
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn clean_previous_list_boots_first_and_returns_the_rest() {
    let tmp = installed("cfg-restore-clean");
    save_scope(&tmp.child("app-profile"), "g2|g1|g3");
    assert_eq!(
        answer(&boot(&tmp, &[], None)),
        (
            GhostRoute::Memory,
            "g2".to_owned(),
            None,
            names(&["g1", "g3"])
        )
    );
}

#[test]
fn missing_first_falls_to_remaining_stages_and_keeps_the_rest() {
    let tmp = installed("cfg-restore-first-missing");
    save_scope(&tmp.child("app-profile"), "gone|g1|lost|g3");
    assert_eq!(
        answer(&boot(&tmp, &[], None)),
        (
            GhostRoute::Default,
            DEFAULT_GHOST_FOLDER.to_owned(),
            None,
            names(&["g1", "g3"])
        ),
        "見つからない先頭は残りの段へ・見つからない残りは外す"
    );
}

#[test]
fn mark_present_does_not_restore_and_names_the_earliest() {
    let tmp = installed("cfg-restore-mark");
    let app = tmp.child("app-profile");
    save_scope(&app, "g1|g2");
    seed_session_mark(&app, "g2|g1").expect("印を据える");
    assert_eq!(
        answer(&boot(&tmp, &[], None)),
        (
            GhostRoute::Default,
            DEFAULT_GHOST_FOLDER.to_owned(),
            Some("G2".to_owned()),
            Vec::new()
        )
    );
}

#[test]
fn ghost_stopped_alone_earlier_is_not_in_reference7() {
    let tmp = installed("cfg-restore-stopped-alone");
    let app = tmp.child("app-profile");
    let mut world = World::new();
    let mut roster = SeatRoster::new(true);
    let mut seats = Vec::new();
    for folder in ["g1", "g2"] {
        let seat = GhostSeatIndex::allocate(
            &mut world,
            GhostSeatNames {
                name: folder.to_owned(),
                sakura_name: String::new(),
            },
        )
        .0;
        roster.add(&app, folder).expect("加える");
        roster.bind(folder, seat);
        roster.running(&app, seat).expect("定常");
        seats.push(seat);
    }
    roster.remove_clean(&app, seats[0]).expect("1 体だけの終了");
    assert_eq!(
        answer(&boot(&tmp, &[], None)),
        (
            GhostRoute::Default,
            DEFAULT_GHOST_FOLDER.to_owned(),
            Some("G2".to_owned()),
            Vec::new()
        ),
        "先に止めた g1 は印に無く、落ちた g2 だけが載る"
    );
}

#[test]
fn ghost_option_random_and_call_ghost_do_not_restore() {
    let tmp = installed("cfg-restore-selectors");
    save_scope(&tmp.child("app-profile"), "g1|g2|g3");
    assert_eq!(
        answer(&boot(&tmp, &["--ghost", "g3"], None)),
        (GhostRoute::Pointed, "g3".to_owned(), None, Vec::new())
    );
    let random = boot_with(&tmp, &["--random"], None, |_| 0);
    assert_eq!(
        (random.1.route, random.5.len()),
        (GhostRoute::Random, 0),
        "--random は復元しない"
    );
    assert_eq!(
        answer(&boot(&tmp, &[], Some("g3"))),
        (GhostRoute::CallGhost, "g3".to_owned(), None, Vec::new())
    );
}

#[test]
fn call_ghost_target_missing_restores_from_memory() {
    let tmp = installed("cfg-restore-callghost-missing");
    save_scope(&tmp.child("app-profile"), "g1|g2");
    assert_eq!(
        answer(&boot(&tmp, &[], Some("gone"))),
        (GhostRoute::Memory, "g1".to_owned(), None, names(&["g2"])),
        "callghost が決めなかったら記憶の並びをそのまま復元する"
    );
}

#[test]
fn restored_folders_go_through_the_copy_step() {
    let tmp = installed("cfg-restore-prepared");
    save_scope(&tmp.child("app-profile"), "g1|g2|g3");
    let got = resolve_boot_with(
        areka_session::roots::single_env(tmp.path().to_path_buf()),
        &crate::cli::parse::parse(&["areka.exe".to_owned()])
            .options
            .boot,
        None,
        &tmp.child("app-profile"),
        no_pick,
        |_, dir| dir.join("prepared"),
    )
    .unwrap_or_else(|_| panic!("決まる"));
    let ghost_root = tmp.child("ghost");
    assert_eq!(
        got.5,
        vec![
            ghost_root.join("g2").join("prepared"),
            ghost_root.join("g3").join("prepared"),
        ]
    );
}

#[test]
fn old_single_value_boots_as_before() {
    let tmp = installed("cfg-restore-old-value");
    save_scope(&tmp.child("app-profile"), "g3");
    assert_eq!(
        answer(&boot(&tmp, &[], None)),
        (GhostRoute::Memory, "g3".to_owned(), None, Vec::new())
    );
}
