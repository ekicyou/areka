//! ゴーストの切替の入口。
//!
//! 切替要求は台本の `\![change,ghost,…]` とメニューの「ゴースト」枠の 2 つの出どころから、
//! ここの [`request_ghost_switch`] 1 本だけを通る。入口は降ろす前・`OnGhostChanging`
//! を送る前に目録と突き合わせ、受理したら求めた席に切替の予約 [`SwitchInFlight`] を
//! 立てて kanade へ切替の要求を送る。台本からの要求は受け口 `ChangeCueSink` から受信端
//! [`ChangeRx`] を経て、入力の段の取り出しの系 [`drain_change_requests`] が入口へ渡す。
//! 送り出しの握手が済んだら [`switch_to`] が降ろして切替先を起こし、失敗なら
//! [`switch_to_default`] が既定ゴーストへ 1 回だけ戻す（それも失敗なら致命で終了）。
//! 台本の特別な名前（`random`・`sequential`・`lastinstalled`）は、入口が目録を読んだ直後に
//! [`resolve_special_name`] で目録のフォルダ名へ解いてから突き合わせる。

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use areka_ghost::catalog_roots::list_ghosts;
use areka_ghost::{BasewareRoots, GhostEntry, same_folder_name};
use areka_kanade::{
    BootOrigin, ChangeHandoff, ChangeOrigin, ChangeRequest, ChangeTarget, ChangedFrom, CloseReason,
    KanadeMsg, KanadeNotice, KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind,
};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

use crate::app_exit::{WindowsClosed, close_windows_for_restart};
use crate::body_systems::BodySystems;
use crate::boot_config::{LastResort, resolve_balloon_or_last_resort};
use crate::boot_resolve::{DEFAULT_GHOST_FOLDER, pick_index, running_folder};
use crate::ghost_session::{
    GhostBootInputsSource, GhostSeats, RuntimeRebuild, boot_ghost_strict, commit_ghost_windows,
    rebuild_runtime_in_place, reopen_ghost_windows, seat_current, seat_running,
};
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};
use areka_interface::seat_current::{GhostDecision, GhostRoute};
use areka_placement::seat::{
    GhostSeatId, in_seat_map, in_seat_map_mut, put_in_seat_map, seat_ghost_name, seats_in_map,
    take_from_seat_map,
};
use areka_runtime::change_cue::ChangeRequestRaw;
use areka_runtime::frame::{DiscardReason, log_stay_on_top_discard};
pub use areka_runtime::special_name::LastInstalledGhost;
use areka_runtime::special_name::{NameResolution, resolve_special_name};

/// 切替要求（入口 [`request_ghost_switch`] の型）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRequest {
    pub ghost: GhostSpec,
    /// 真なら送り出す側へ `OnGhostChanging` を送る。
    pub raise_event: bool,
    pub origin: ChangeOrigin,
    /// 切替先を起こすときの起動の知らせ（イベントの名前と Reference・ネットワーク更新の読み直しだけが
    /// `Some`）。在れば由来は「切替で来た」の代わりに `BootOrigin::Updated`。既定へ戻すときは使わない。
    pub boot_event: Option<(&'static str, Vec<String>)>,
}

/// 切替先の指し方。台本は名前（`descript.txt` の `name` → フォルダ名の順）、メニューはフォルダ名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GhostSpec {
    Name(String),
    Folder(String),
}

/// 入口の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchVerdict {
    Accepted,
    Busy,
    NotFound,
    NoContext,
    /// メニューからの要求をネットワーク更新の実行中に断った。
    Updating,
    /// 切り替え先がほかの席（`seat`）で動いているので断った（どの席も降ろさない）。
    RunningInOtherSeat {
        seat: GhostSeatId,
    },
    /// 呼ばれて起動の台詞を終えていない席なので断った。
    CallBooting,
    /// 交代モードの間なので表示の切り替えにした（どの席も降ろさない・起きていない相手は起こしてから替える）。
    DisplaySwitched,
    /// 交代モードの間に、起きていない相手を起こせなかった（表示は替わらない）。
    BootFailed,
    /// 交代モードの間の、表示中でない席からの要求なので断った。
    NotDisplayed,
    /// 切替先を利用者ごとの置き場へ写せず、入れ先から起こすことになるので断った（今のゴーストを続ける）。
    CopyRefused,
}

/// 切替先（`OnGhostChanging` の Ref0〜3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchTarget {
    pub dir: PathBuf,
    pub folder: String,
    /// `descript.txt` の `name`（無ければフォルダ名）。
    pub name: String,
    /// `descript.txt` の `sakura.name`（切替先だけ読む）。
    pub sakura_name: Option<String>,
}

/// 直前のゴースト（`OnGhostChanged` の Ref0・2・3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrevGhost {
    pub dir: PathBuf,
    pub name: Option<String>,
    pub sakura_name: Option<String>,
    /// シェルのフォルダ名（無ければ空）。
    pub shell_folder: String,
}

/// 切替の段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStage {
    /// kanade へ切替の要求を送り、送り出しの握手の終わり（停止通知）を待っている。
    SendOff,
    /// 起こしたゴーストの定常到達を待っている（起こしたのが切替先か既定か）。
    Welcoming { attempt: WelcomeAttempt },
    /// 前のゴーストは止まったが写しが終わっていない（[`super::switch_copy::poll`] が続きを走らせる）。
    CopyWait,
}

/// 迎え入れているゴースト（既定へ戻す試みは 1 回だけ＝`Default` からは戻らない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeAttempt {
    Target,
    Default,
}

/// 切替の予約（席の表に席ごと・在ればその席は切替中）。二重要求の判定はその席の予約の有無で行う。
#[derive(Debug)]
pub struct SwitchInFlight {
    pub target: SwitchTarget,
    pub prev: PrevGhost,
    pub stage: SwitchStage,
    /// 切替先を起こすときの起動の知らせ（[`SwitchRequest::boot_event`] の写し）。
    pub boot_event: Option<(&'static str, Vec<String>)>,
    /// 写しの見込み（受理の直後に [`super::switch_copy::start`] が決める）。
    pub copy: super::switch_copy::SwitchCopy,
}

/// 予約の終わり（[`end_switch`] へ渡す出口の語彙）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchEnd {
    /// 迎え入れたゴーストが定常に入った。
    Steady { attempt: WelcomeAttempt },
    /// 切替は中止された。
    Cancelled,
    /// kanade が受理しないまま止まった。
    NotAccepted,
    /// 迎え入れたゴーストが失敗以外で止まった。
    TargetQuit,
    /// 止まりかけの席なので引き継ぎを捨てた。
    Closing,
    /// 既定ゴーストの SHIORI が失敗した。
    DefaultFault,
    /// 既定ゴーストへ戻せなかった。
    Fatal,
    /// 降ろした直後の記憶を書けなかった。
    WriteFailure,
}

/// 席の切替の予約（無ければ `None`）。
pub fn switch_in_flight(world: &World, seat: GhostSeatId) -> Option<&SwitchInFlight> {
    in_seat_map::<SwitchInFlight>(world, seat)
}

/// 予約を下ろす唯一の口（OS のセッションの終了の 1 か所 `session_end` を除く）。
/// 読み直しの窓口へ終わりを告げてから下ろす（窓口は予約の鍵を照合する）。
fn end_switch(world: &mut World, seat: GhostSeatId, end: SwitchEnd) {
    super::reload::on_switch_end(world, seat, end);
    take_from_seat_map::<SwitchInFlight>(world, seat);
}

/// 最後に入れたゴーストのフォルダ名を記録する（前の記録は置き換わる＝最後の 1 件だけ残る）。
pub fn record_last_installed(world: &mut World, folder: String) {
    tracing::info!(
        event = "last_installed_recorded",
        folder = %folder,
        "最後に入れたゴーストを記録した"
    );
    world.insert_resource(LastInstalledGhost(folder));
}

#[path = "ghost_switch_boot.rs"]
mod boot;
#[path = "ghost_switch_entry.rs"]
mod entry;
#[path = "ghost_switch_notice.rs"]
mod notice;

pub(crate) use boot::fall_back_seat;
pub use boot::switch_to;
#[cfg(test)]
use boot::take_down;
use boot::{boot_into, fatal, set_stage, stop_closing_target, switch_to_default};
pub(crate) use entry::ChangeRx;
#[cfg(any(test, feature = "test-support"))]
pub(crate) use entry::drain_change_requests;
pub use entry::request_ghost_switch;
pub(crate) use entry::{
    accept_switch, register_change_drain, resolve_switch_target, wire_change_rx,
};
#[cfg(test)]
use entry::{drain_change_requests_with, request_ghost_switch_with};
pub use notice::on_notice;
pub(crate) use notice::{drop_switch_for_close, on_ghost_stopped};

#[path = "ghost_switch_between.rs"]
mod between;
pub use between::{hold_between, resume_between};

#[cfg(test)]
#[path = "ghost_switch_between_tests.rs"]
mod between_tests;

#[cfg(test)]
#[path = "ghost_switch_between_close_tests.rs"]
mod between_close_tests;

#[cfg(test)]
#[path = "ghost_switch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ghost_switch_guard_tests.rs"]
mod guard_tests;

#[cfg(test)]
#[path = "ghost_switch_fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
#[path = "ghost_switch_notice_tests.rs"]
mod notice_tests;

#[cfg(test)]
#[path = "ghost_switch_boot_event_tests.rs"]
mod boot_event_tests;

#[cfg(test)]
#[path = "ghost_switch_balloon_tests.rs"]
mod balloon_tests;

#[cfg(test)]
#[path = "ghost_switch_roots_tests.rs"]
mod roots_tests;

#[cfg(test)]
#[path = "ghost_switch_drop_write_tests.rs"]
mod drop_write_tests;

#[cfg(test)]
#[path = "ghost_switch_reload_tests.rs"]
mod reload_tests;

#[cfg(test)]
#[path = "ghost_switch_last_resort_tests.rs"]
mod last_resort_tests;

#[cfg(test)]
#[path = "ghost_switch_pair_tests.rs"]
mod pair_tests;
