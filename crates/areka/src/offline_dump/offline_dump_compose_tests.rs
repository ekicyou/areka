//! オフラインの書き出しが読むシェルの世界に、ゴーストの `areka.compose` が載るテスト。

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use areka_emo_compose::ComposeMode;

use super::load_shell;
use super::offline_dump_test_support as fixture;

fn loaded_modes(label: &str, ghost_descript: &[&str]) -> (ComposeMode, ComposeMode) {
    // SAFETY: テストスレッドごとの COM 初期化。結果は既初期化でも続けてよいので捨てる。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let root = fixture::build_ghost(
        label,
        Some(ghost_descript),
        &[fixture::variety_shell("master")],
    );
    let shell = load_shell(root.path(), None).expect("検体のシェルは読める");
    (
        shell.world.compose_mode(),
        shell.target.build_world().compose_mode(),
    )
}

#[test]
fn the_declared_compose_mode_reaches_the_dumped_shell_worlds() {
    let modes = loaded_modes("offline-compose-f16", &["name,g", "areka.compose,f16"]);
    assert_eq!(modes, (ComposeMode::F16, ComposeMode::F16));
}

#[test]
fn a_ghost_without_the_declaration_dumps_in_u8() {
    let modes = loaded_modes("offline-compose-none", &["name,g"]);
    assert_eq!(modes, (ComposeMode::U8, ComposeMode::U8));
}
