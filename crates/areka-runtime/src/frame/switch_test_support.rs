//! 差し替えの相のテストが使う、作り終えた資産とフレームの時刻。

use std::collections::BTreeMap;
use std::path::PathBuf;

use areka_emo_compose::BindSet;
use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::source::{DescriptSource, GhostTitles};
use areka_seriko::{AnimationTable, BindResolver, SurfaceResolver};

use super::super::test_support::{empty_atlas, empty_world};
use crate::assets::{BalloonAssets, BalloonScopeAssets, ScopeAssets, ShellAssets};
use crate::switch_assets::SwapBuilt;

/// 土台の World のフレームの時刻。
pub const FRAME_AT: dola::TimePoint = dola::time::testing::at_ms(1_000);

/// scope 0・1 の新しいシェルの資産（作者の DPI は 120）。
pub fn shell_built() -> SwapBuilt {
    SwapBuilt::Shell {
        natives: Default::default(),
        assets: ShellAssets {
            shells: [0, 1]
                .map(|scope| ScopeAssets {
                    scope,
                    emo_world: empty_world(),
                    atlas: empty_atlas(),
                    initial_surface_id: 0,
                })
                .into(),
            resolver: SurfaceResolver::new(BTreeMap::new()),
            static_binds: areka_seriko::DefaultBinds::uniform(BindSet::default()),
            bind_resolver: BindResolver::empty(),
            loop_table: AnimationTable::empty(),
            author_dpi: 120,
            bake_failures: Vec::new(),
            boxes: crate::shell_box_assets::ShellBoxAssets::default(),
            cursors: crate::shell_cursor_assets::ShellCursorAssets::default(),
            tooltips: Default::default(),
            naming_defaults: Default::default(),
            shell_source: None,
        },
        source: DescriptSource {
            ghost_kv: BTreeMap::new(),
            shell_kv: BTreeMap::new(),
            shell_dir: PathBuf::from("shell/B"),
            titles: GhostTitles::from_scope_titles([(0, "s".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
        restored: Vec::new(),
        declared: [0, 1].into(),
    }
}

/// scope 0・1 の新しいバルーンの資産（作者の DPI は 144）。
pub fn balloon_built() -> SwapBuilt {
    SwapBuilt::Balloon {
        natives: Default::default(),
        assets: BalloonAssets {
            balloons: [0, 1]
                .map(|scope| BalloonScopeAssets {
                    scope,
                    emo_world: empty_world(),
                    atlas: empty_atlas(),
                    definitions: crate::assets::empty_definitions(scope),
                    background_color: (255, 255, 255),
                    name: String::new(),
                    props: Default::default(),
                })
                .into(),
            loop_tables: [0, 1].map(|s| (s, AnimationTable::empty())).into(),
            author_dpi: 144,
        },
    }
}
