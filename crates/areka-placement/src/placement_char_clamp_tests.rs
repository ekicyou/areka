//! `char2` 以降の鍵を持つゴーストは、その番号のスコープにも窓を置く。

use std::fs;

use super::shared_test_support::TempDir;
use super::*;
use crate::sample_test_support::{balloon_root, emo2_root};
use crate::test_support::{
    EMILY_SHAPED_GHOST_DESCRIPT, EMILY_SHAPED_SHELL_DESCRIPT, emily_shaped_scopes,
    synth_declared_dpi_ghost, with_com_initialized,
};

/// えみりの形の固定入力から、配置の設定は `char2.`〜`char4.` の番号も返す。
#[test]
fn emily_shaped_config_has_scopes_zero_to_four() {
    assert_eq!(emily_shaped_scopes(), vec![0, 1, 2, 3, 4]);
}

/// シェル名つきの準備（`prepare_ghost_windows_for_shell`）は、宣言された全スコープに窓を置く。
#[test]
fn emily_shaped_shell_prepare_places_scopes_zero_to_four() {
    with_com_initialized(|| {
        let root = TempDir::new();
        let (ghost_root, balloon_dir) =
            synth_declared_dpi_ghost(root.path(), &emo2_root(), &balloon_root(), "96", "96", None);
        fs::write(
            ghost_root.join("ghost/master/descript.txt"),
            EMILY_SHAPED_GHOST_DESCRIPT,
        )
        .expect("ghost descript");
        fs::write(
            ghost_root.join("shell/master/descript.txt"),
            EMILY_SHAPED_SHELL_DESCRIPT,
        )
        .expect("shell descript");

        let prepared =
            prepare_ghost_windows_for_shell(&ghost_root, &balloon_dir, Some("master"), &NoLocator)
                .expect("えみりの形のゴーストの準備は成功する");

        let scopes: Vec<usize> = prepared.placements.iter().map(|p| p.scope).collect();
        assert_eq!(scopes, vec![0, 1, 2, 3, 4]);
        assert_eq!(prepared.scopes.into_iter().collect::<Vec<_>>(), scopes);
    });
}
