//! 名前の差し替えの口の決定論テスト（本体の系を登記した World で起こす）。

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use wintf::AppExit;

use super::ghost_session_restart_tests::{boot_round, shutdown_bounded};
use crate::sample_test_support::acquire_emo2;
use areka_parsers::package::GhostNames;
use areka_session::ghost_session::*;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use std::path::PathBuf;

/// 名前の差し替え: 実行系があれば委ねて真を返し、`names()` が新しい名前を読む。
/// 実行系が無ければ偽。束は結線ありの腕だけが持つ（テスト用の組み立ては `None`）。
#[test]
fn set_names_delegates_to_runtime_or_returns_false() {
    let mut names = GhostNames::default();
    names.name = Some("読み直した名前".to_owned());

    let mut bare = GhostSession::for_test(None, PathBuf::from("ghost_session_reload_tests/根"));
    let bare_result = (
        bare.ghost.set_names(names.clone()),
        bare.seated.sink_sources().is_none(),
    );

    // SAFETY: 資産の焼き込み（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, crate::BODY_SYSTEMS);
    crate::body_register::register_body(&mut world);
    let sample = acquire_emo2();
    let (mut session, shiori) = boot_round(&mut world, &sample);
    let replaced = session.ghost.set_names(names.clone());
    let read_back = session.ghost.names().cloned();
    shutdown_bounded("名前を替えた単位を降ろす", session, &shiori);

    assert_eq!(
        (bare_result, replaced, read_back),
        ((false, true), true, Some(names)),
        "名前の差し替えが実行系へ委ねられていない（実行系なし (偽・束なし)・実行系あり (真・読み返した名前)）"
    );
}
