//! 読み直しの対象と、進行中の印。

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use areka_actor::ReplyReceiver;
use areka_kanade::TalkGap;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use bevy_ecs::world::World;

use crate::skin::SkinKind;

/// 読み直しの対象（窓口の語彙）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReloadTarget {
    Ghost,
    Shiori,
    Shell,
    Balloon,
    Descript(DescriptParts),
}

/// descript の読み直しで読み直す部分（空は無い＝語が 1 つも無ければ呼び手が断る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptParts {
    pub ghost: bool,
    pub shell: bool,
    pub balloon: bool,
}

impl DescriptParts {
    /// すべての descript.txt（`\![reload,descript]`・MCP の `descript`）。
    pub const ALL: DescriptParts = DescriptParts {
        ghost: true,
        shell: true,
        balloon: true,
    };
}

/// 読み直しの出どころ（記録の欄）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadOrigin {
    Script,
    Mcp,
}

/// 進行中の印（席の表に席ごとに高々 1 つ）。在ればその席の次の読み直しは断る。
///
/// 消すのは `areka-session` の読み直しの窓口で、対象ごとの終わり（ゴーストの切替の `on_switch_end`・SHIORI の
/// 切れ目の `poll_destroy`・shell／balloon の列の `skin_phase_ended`／`advance_skins`）と終了の片付け `discard_for_exit`。
pub struct ReloadInFlight {
    pub target: ReloadTarget,
    pub origin: ReloadOrigin,
    /// 記録に添えるゴーストの名前（`get_active_ghost_list` と同じ綴り・`TARGET_ERROR` の `ghost` 欄）。
    pub ghost: String,
    pub stage: ReloadStage,
}

/// 印の段。
pub enum ReloadStage {
    /// shiori: 切れ目の印（`OnDestroy`）の返事を待っている（予約はまだ無い・下ろすのは `drain`）。
    AwaitingDestroy { gap: ReplyReceiver<TalkGap> },
    /// ghost／shiori: ゴースト切替の予約に乗っている（終わりは `on_switch_end` が告げる）。
    /// `reserved` は窓口自身が `accept_switch` で立てた予約の鍵（`SwitchTarget.dir`）。
    Switching { reserved: PathBuf },
    /// shell／balloon／descript: 列を進めている。`reserved` は進行中の段で窓口自身が `accept_skin` で
    /// 立てた予約の鍵（`SkinKind`＋`SkinCandidate.dir`）。`Names` の段と段の間は `None`。
    Skins {
        queue: VecDeque<SkinStep>,
        applied: bool,
        reserved: Option<(SkinKind, PathBuf)>,
    },
}

/// shell／balloon／descript の列の段（この順に直列に進める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinStep {
    /// ゴーストの descript.txt の値（名前・readme の置き場）を替える（同期）。
    Names,
    Shell,
    Balloon,
}

/// 差し替えの相の分かれ目（呼び手は `areka-runtime` の `frame/switch.rs` の `finish_shell`／`finish_balloon`
/// で、口の束（`hooks.rs`）を通って届く）: 席の印が `Skins` で、終えようとしている相の `kind`・`dir`
/// （`SkinSwitchInFlight.target.dir`）が窓口の控えた予約の鍵と一致するときだけ真。印があっても他人の予約（利用者の `\![change,shell,…]` など）なら偽。相は印を
/// World から外して進むので、鍵は呼び手が渡す。
pub fn skin_is_reload(world: &World, seat: GhostSeatId, kind: SkinKind, dir: &Path) -> bool {
    in_seat_map::<ReloadInFlight>(world, seat).is_some_and(|f| {
        matches!(&f.stage, ReloadStage::Skins { reserved: Some((k, d)), .. } if *k == kind && d == dir)
    })
}

/// 読み直しの差し替えが済んだ（[`skin_is_reload`] が真のときの `finish_*` から）。
pub fn skin_applied(world: &mut World, seat: GhostSeatId) {
    if let Some(flight) = in_seat_map_mut::<ReloadInFlight>(world, seat)
        && let ReloadStage::Skins { applied, .. } = &mut flight.stage
    {
        *applied = true;
    }
}
