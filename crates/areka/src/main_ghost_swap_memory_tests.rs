//! 覚えていた交代モードでの初回の起動のテスト（偽の SHIORI）。
//!
//! `main_session_mark_tests.rs` の子モジュール。初回の起動の形（`first_boot`）は親のものを使う。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_placement::seat_windows::seat_windows;
use areka_session::ghost_session::ghost_seats::take_seat_session_for_test;
use areka_session::ghost_swap::toggle;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots};
use wintf::ecs::WindowHidden;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;

/// 席の窓に隠す印が付いているか（窓がまだ無ければ空）。
fn marks(world: &World, seat: GhostSeatId) -> Vec<bool> {
    let Some(windows) = seat_windows(world, seat) else {
        return Vec::new();
    };
    windows
        .scopes()
        .flat_map(|s| [windows.char_window(s), windows.balloon_window(s)])
        .flatten()
        .map(|w| world.entity(w).contains::<WindowHidden>())
        .collect()
}

fn put(app: &std::path::Path, entries: Vec<(PersistKey, String)>) {
    let roots = ScopeRoots {
        app: Some(app.to_path_buf()),
        ..ScopeRoots::default()
    };
    let saved = areka_sylphya::save_scope(PersistScope::App, &roots, &fs_backend(), entries);
    assert_eq!(saved, PersistOutcome::Saved);
}

/// 前回の並びが A・B のとき、覚えていた入り切りの値 `mode` で起動した結果。
fn boot_with(mode: &str) -> (Vec<bool>, bool, [Option<String>; 2]) {
    let script = || FakeShiori::Scripted(Box::new(|| standard_script(r"\0起動\e")));
    let mut rig = switch_rig(vec![("A", script()), ("B", script())]);
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    let app = app_dir(&rig);
    put(
        &app,
        vec![
            (PersistKey::LastGhost, "A|B".to_owned()),
            (PersistKey::GhostSwapMode, mode.to_owned()),
        ],
    );
    let (_, ghost, _, _, _, rest) = resolve_boot_from(
        areka_session::roots::single_env(rig.root.dir().to_path_buf()),
        &["areka.exe".to_owned()],
        &app,
        |n| panic!("無作為の段へ届いてはならない（候補 {n}）"),
        |_, dir| Ok(dir.to_path_buf()),
    )
    .expect("決まる");
    assert_eq!(ghost.folder.as_deref(), Some("A"));
    // 並びの記憶を別の値で塗り、この起動が書いた値だけを見る。
    put(&app, vec![(PersistKey::LastGhost, "painted".to_owned())]);
    first_boot(&mut rig, ghost, BootOrigin::Plain, false);
    let before = read_session_mark(&app);
    crate::seat_extra_boot::boot_restored(&mut rig.world, &rest);
    let b = rig
        .world
        .resource::<GhostSeatIndex>()
        .in_boot_order()
        .nth(1)
        .expect("B の席");
    let windows = |rig: &SwitchRig| rig.world.resource::<WintfTaskPool>().drain_commands();
    let mut commands = Vec::new();
    let opened = rig.wait_for(|| {
        commands.extend(windows(&rig));
        !commands.is_empty()
    });
    for command in commands {
        command(&mut rig.world);
    }
    let marks = marks(&rig.world, b);
    let steady = rig.pump_until(|_| read_last_ghost(&app).as_deref() == Some("A|B"));
    let memory = [read_session_mark(&app), read_last_ghost(&app)];
    let was_on = !toggle(&mut rig.world, GhostSeatId::FIRST);
    let b_down = take_seat_session_for_test(&mut rig.world, b)
        .is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok());
    let down = (b_down, rig.shutdown());
    assert_eq!(
        (before.as_deref(), opened, steady, down),
        (Some("A"), true, true, (true, true))
    );
    (marks, was_on, memory)
}

/// 入を覚えていれば並びの残りの窓は生まれた時から隠れ、切なら全員が出る。並びの記憶と起動中の印は
/// どちらでも同じに書かれる。
#[test]
fn remembered_mode_hides_the_rest_and_keeps_the_roster_memory() {
    let roster = [(); 2].map(|()| Some("A|B".to_owned()));
    assert_eq!(boot_with(""), (vec![false; 4], false, roster.clone()));
    assert_eq!(boot_with("on"), (vec![true; 4], true, roster));
}
