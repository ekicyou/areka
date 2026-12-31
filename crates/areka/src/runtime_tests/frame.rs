//! `areka_runtime::frame` の代わりの親（子のテストの宣言だけ）。

use areka_runtime::frame::*;

// 常に手前の状態と台本の組の寿命（ゴーストの読み直し・切り替え・SHIORI だけの読み直し）。
#[cfg(test)]
#[path = "frame_stay_on_top_lifecycle_tests.rs"]
mod stay_on_top_lifecycle_tests;
