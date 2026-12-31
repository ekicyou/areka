//! `areka_runtime::frame` の代わりの親（子のテストの宣言だけ）。

use areka_placement::spawn::GhostWindows;
use areka_runtime::frame::*;
use bevy_ecs::world::World;
use wintf::ecs::SizeI;
// 中で記録を出す私有の関数は渡し口から同じ名前で引く。
use areka_runtime::frame::drain_resnap::test_support::{finalize_chain_once_with, resnap_with};

// 常に手前の状態と台本の組の寿命（ゴーストの読み直し・切り替え・SHIORI だけの読み直し）。
#[cfg(test)]
#[path = "frame_stay_on_top_lifecycle_tests.rs"]
mod stay_on_top_lifecycle_tests;
// 並べ直しから記憶まで。共有の部品と、それを使うテストファイル（1,000 行の上限に合わせて分けてある）。
#[cfg(test)]
#[path = "frame_chain_finalize_persist_nowrite_tests.rs"]
mod chain_finalize_persist_nowrite_tests;
#[cfg(test)]
#[path = "frame_chain_finalize_persist_restart_tests.rs"]
mod chain_finalize_persist_restart_tests;
#[cfg(test)]
#[path = "frame_chain_finalize_persist_test_support.rs"]
mod chain_finalize_persist_test_support;
#[cfg(test)]
#[path = "frame_chain_finalize_persist_tests.rs"]
mod chain_finalize_persist_tests;
