//! 本体の口の束（`SessionHooks`）。
//!
//! 欄は無い。入力の層（`areka-input`）も実行系も、本体の状態を `areka-interface` の型で直接読む。

use bevy_ecs::prelude::Resource;

/// 本体の口の束（`areka_session::hooks::install` が据える）。
#[derive(Resource, Clone, Copy)]
pub struct SessionHooks;

/// 本体の状態が無いときの束。
pub const NO_BODY: SessionHooks = SessionHooks;
