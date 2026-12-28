//! 起動の窓のスコープの集まり（配置の準備が descript から導き、窓と起動の結線へ同じ値を渡す）。

use areka_user_data::profile_areka_root;
use std::path::Path;
use std::time::{Duration, Instant};

use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::resolve_with_shell;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use areka_placement::seat_windows::{seat_state, seat_windows};
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::{commit_ghost_windows, prepare_ghost_windows};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

fn rig_a() -> SwitchRig {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig
}

fn append(path: &Path, lines: &str) {
    let mut bytes = std::fs::read(path).expect("descript.txt を読む");
    bytes.extend_from_slice(lines.as_bytes());
    std::fs::write(path, bytes).expect("descript.txt を書く");
}

/// 準備の後に窓を投函し、閉包を走らせて席の窓のスコープを返す（準備が結線へ渡す集まりと一緒に）。
pub(super) fn boot_scopes(rig: &mut SwitchRig) -> (Vec<u32>, Vec<usize>) {
    let cfg = rig.cfg("A");
    let prepared = prepare_ghost_windows(&mut rig.world, &cfg).expect("配置の準備は通る");
    let descript_scopes = prepared.descript.scopes.clone();
    let seat = areka_placement::test_support::ensure_first_seat(&mut rig.world);
    commit_ghost_windows(&mut rig.world, prepared, seat);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pending = Vec::new();
    while pending.is_empty() && Instant::now() < deadline {
        pending.extend(rig.world.resource::<WintfTaskPool>().drain_commands());
        std::thread::yield_now();
    }
    for command in pending {
        command(&mut rig.world);
    }
    let windows = seat_windows(&rig.world, seat)
        .map(|gw| gw.scopes().collect())
        .unwrap_or_default();
    (descript_scopes, windows)
}

/// `char2.` と `char3.` の鍵を持つゴーストは、起動で 4 つのスコープに窓を作り、起動の結線へも
/// 同じ 4 つを渡す。
#[test]
fn a_four_character_descript_boots_four_scopes() {
    let mut rig = rig_a();
    let ghost_dir = rig.root.ghost_dir("A");
    append(
        &ghost_dir.join("ghost/master/descript.txt"),
        "\r\nchar2.name,さんにん\r\n",
    );
    let shell_dir = resolve_with_shell(&ghost_dir, DefaultEncoding::Ansi, None)
        .expect("検体の既定のシェル")
        .shell
        .dir;
    append(&shell_dir.join("descript.txt"), "\r\nchar3.defaultx,0\r\n");

    let (descript, windows) = boot_scopes(&mut rig);

    assert_eq!(
        (descript, windows),
        (vec![0, 1, 2, 3], vec![0, 1, 2, 3]),
        "(結線へ渡す集まり, 席の窓)"
    );
}

/// 覚えた「話すときに手前に出る」は、投函した時点（窓が着く前）で席に在る。
#[test]
fn the_remembered_raise_on_talk_is_on_the_seat_as_soon_as_the_windows_are_posted() {
    let mut rig = rig_a();
    let master = rig.root.ghost_dir("A").join("ghost").join("master");
    let roots = ScopeRoots {
        ghost: Some(profile_areka_root(&master)),
        ..ScopeRoots::default()
    };
    let saved = save_scope(
        PersistScope::Ghost,
        &roots,
        &areka_sylphya::store::fs_backend(),
        vec![(PersistKey::RaiseOnTalk, "false".to_owned())],
    );
    assert_eq!(saved, PersistOutcome::Saved);
    let cfg = rig.cfg("A");
    let prepared = prepare_ghost_windows(&mut rig.world, &cfg).expect("配置の準備は通る");
    let seat = areka_placement::test_support::ensure_first_seat(&mut rig.world);

    commit_ghost_windows(&mut rig.world, prepared, seat);

    let on = seat_state::<RaiseOnTalkSetting>(&rig.world, seat).map(RaiseOnTalkSetting::is_on);
    assert_eq!(
        (on, seat_windows(&rig.world, seat).is_some()),
        (Some(false), false),
        "(席の値, 窓の正本)"
    );
}

/// scope 0・1 だけのゴーストは今と同じく 2 つ。
#[test]
fn a_two_character_descript_still_boots_two_scopes() {
    let mut rig = rig_a();

    let (descript, windows) = boot_scopes(&mut rig);

    assert_eq!(
        (descript, windows),
        (vec![0, 1], vec![0, 1]),
        "(結線へ渡す集まり, 席の窓)"
    );
}
