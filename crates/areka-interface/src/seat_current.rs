//! 席の今の決め（構成入力・ゴーストとバルーンの決めと、決まった経路）。

use std::path::PathBuf;

use bevy_ecs::prelude::Component;

/// 構成入力（解決済みルートパス）。
///
/// ゴースト／バルーンのルートパスを保持する。値は `main` の起動前の解決（根 → ゴースト →
/// バルーン）が決めたもので、この型自身はマウントも読取もしない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigInputs {
    pub ghost_root: std::path::PathBuf,
    pub balloon_root: std::path::PathBuf,
}

/// 今のゴースト（構成入力・ゴーストの決定・バルーンの決定）。
#[derive(Clone)]
pub struct CurrentGhost {
    pub cfg: ConfigInputs,
    pub ghost: GhostDecision,
    /// バルーンの差し替えの完了で `areka-runtime` の `frame::set_current_balloon` が書き換える（経路は `Memory`＝記憶へは `last_skin` が書く）。
    pub balloon: BalloonDecision,
}

/// 席の今のゴースト・シェル・バルーンの決め。
#[derive(Component, Clone)]
pub struct GhostSeatCurrent(pub CurrentGhost);

/// ゴーストが決まった経路（記録に載せる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhostRoute {
    Argv,
    /// `--ghost` の指し先で決まった（記憶・印の書き込みは他の経路と同じ）。
    Pointed,
    Memory,
    Only,
    Default,
    Random,
    /// 実行中の切替で決まった（記憶を書く経路。書かないのは `Argv` だけ）。
    Switched,
}

/// バルーンが決まった経路（記録に載せる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonRoute {
    Argv,
    Memory,
    /// ゴーストの descript.txt の `default.balloon.path`・`balloon` で決まった。
    Descript,
    Companion,
    Only,
    Default,
    Random,
    /// 切替先の候補が 0 なので、切り替えの直前まで使っていたバルーンのまま起こした。
    Kept,
    /// 起動するゴーストの候補が 0 なので、既定のゴーストに決まるバルーンで起こした。
    DefaultGhost,
}

impl BalloonRoute {
    /// 前回のバルーンの記憶へ書く経路か（`Argv`・`Kept`・`DefaultGhost` は書かない）。
    pub fn writes_memory(self) -> bool {
        !matches!(self, Self::Argv | Self::Kept | Self::DefaultGhost)
    }
}

/// 決まったゴースト（argv なら渡されたパスそのもの・それ以外は当たった和の項目の場所）。
/// argv の経路だけ `folder` が `None`（根の外かもしれないので名前を持たない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostDecision {
    pub route: GhostRoute,
    pub dir: PathBuf,
    pub folder: Option<String>,
}

/// 決まったバルーン（argv なら渡されたパスそのもの・それ以外は当たった和の項目の場所）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalloonDecision {
    pub route: BalloonRoute,
    pub dir: PathBuf,
    pub folder: Option<String>,
}
