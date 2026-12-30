//! 起動の文脈（根の並びと出どころ・記憶の置き場・SHIORI の読み方の指定・最初の席の決め）。

use crate::seat_current::CurrentGhost;

/// 起動の文脈（プロセスに 1 つ）: 根の並びとその出どころ・記憶の置き場・helper のパス・argv で始まったプロセスか・SHIORI の読み方の指定・起動の決め。
/// 目録とバルーンの解決に要る根を切替の経路へ渡す。`startup` は最初の席の決めで、切替では変わらない（今の決めは席の `GhostSeatCurrent`）。
/// 据え付けは `fn main`（系の登録の直後）。
#[derive(bevy_ecs::prelude::Resource)]
pub struct BootContext {
    pub roots: areka_ghost::BasewareRoots,
    /// 並びの出どころ。読み手はメニューの置き場の項目と並びの変更（`roots::add_root`・`remove_root`）。
    pub roots_origin: RootsOrigin,
    pub app_profile_dir: std::path::PathBuf,
    pub helper_dir: std::path::PathBuf,
    /// argv でゴーストを指定して始まったプロセスか。`fn main` が据え付けで 1 度だけ詰め、
    /// 以後変えない（切替の後の席の決めの `ghost.route` では判断しない）。真なら起動中の印を読まず
    /// 書かず消さない。
    pub argv_session: bool,
    /// どの席のどの起動もここを読む（写しをほかに置かない）。
    pub modules: ModulePolicy,
    pub startup: CurrentGhost,
}

/// SHIORI の読み方の指定（`--option dontloadmodule` で `Skip`）。既定は読む。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModulePolicy {
    #[default]
    Load,
    Skip,
}

/// 並び全体の出どころ（並びで 1 つ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootsOrigin {
    EnvVar,
    Memory,
    Default,
}
