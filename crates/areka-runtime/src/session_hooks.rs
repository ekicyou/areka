//! 本体の口の束（`SessionHooks`）。
//!
//! `runtime` は本体の状態（置き場のゴースト・起動の文脈・切替と読み直しの予約）を名指さず、
//! 本体が据えた関数のポインタの束を通して同期で読み書きする（前例 `wintf::ecs::cursor::CursorQuery`）。
//! 中身と据え付けは `areka_session::hooks` が持つ。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use areka_seriko::SerikoSink;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use crate::shell_balloon_resolve::SkinCandidate;
use crate::skin_switch::SkinKind;

/// 本体の状態を同期で読み書きする口の束（`areka_session::hooks::install` が据える）。
#[derive(Resource, Clone, Copy)]
pub struct SessionHooks {
    /// 置き場のゴーストの kanade への送り手（`GhostSession::kanade`）。
    pub kanade: fn(&World, GhostSeatId) -> Option<&Sender<KanadeMsg>>,
    /// 置き場のゴーストの seriko の送り手（`GhostSession::seriko_sink`）。
    pub seriko_sink: fn(&World, GhostSeatId) -> Option<&SerikoSink>,
    /// Reference のゴーストの名前（`descript.txt` の `name`、無ければフォルダ名、ゴーストが無ければ空）。
    pub ghost_ref_name: fn(&World, GhostSeatId) -> String,
    /// 席の今のゴーストのフォルダ名（席の `GhostSeatCurrent` の `ghost.folder`）。
    pub ghost_folder: fn(&World, GhostSeatId) -> Option<String>,
    /// 実行系の今のシェルを書き換える（`GhostSession::set_shell_dir`・ゴーストが無ければ偽）。
    pub set_shell_dir: fn(&mut World, GhostSeatId, PathBuf) -> bool,
    /// 席の今のバルーンを記憶の決め方で書き換える（席の決めが無ければ偽）。
    pub set_current_balloon: fn(&mut World, GhostSeatId, &SkinCandidate) -> bool,
    /// 記憶の書き手で `LastShell`／`LastBalloon` を書く（書き手が無ければ偽）。
    pub record_last_skin: fn(&World, GhostSeatId, SkinKind, &str) -> bool,
    /// 席にゴースト切替の予約（`SwitchInFlight`）が在るか。
    pub ghost_switch_in_flight: fn(&World, GhostSeatId) -> bool,
    /// 読み直しの差し替えなら済んだ印を付けて真（`reload::skin_is_reload` → `reload::skin_applied`）。
    pub reload_skin_applied: fn(&mut World, GhostSeatId, SkinKind, &Path) -> bool,
    /// 差し替えの相が終わったことを読み直しの窓口へ告げる（`reload::skin_phase_ended`）。
    pub skin_phase_ended: fn(&mut World, GhostSeatId, SkinKind, &Path),
    /// 席の窓が増減した（スコープの窓を足した直後・外した直後に呼ぶ）。
    pub scope_windows_changed: fn(&mut World, GhostSeatId),
    /// 席へのイベントを止めているか（真なら画面側のイベントの送り手は送らずに記録する）。
    pub events_withheld: fn(&World, GhostSeatId) -> bool,
    /// 席が終わりに入ったか（1 体の終了・全体の終了・アプリの終わり）。
    pub seat_leaving: fn(&World, GhostSeatId) -> bool,
    /// 右クリックか通知領域のメニューが開いているか（入力の門が閉じているか）。
    pub menu_open: fn() -> bool,
}

impl SessionHooks {
    /// 据えられた口。本番で無ければ `error!(session_hooks_missing)` を出して `NO_BODY` を返す
    /// （`&World` しか持たないので回数は絞らない・絞る `OnceLock` は共有の状態を増やす）。
    pub(crate) fn of(world: &World) -> Self {
        if let Some(hooks) = world.get_resource::<SessionHooks>() {
            return *hooks;
        }
        #[cfg(not(test))]
        tracing::error!(
            event = "session_hooks_missing",
            "本体の口が据わっていない（結線の誤り）——本体の状態が無いものとして続ける"
        );
        NO_BODY
    }
}

/// 本体の状態が無いときの答え: `None`・偽・空の文字・何もしない（今の「状態が無い」ときの答えと同じ）。
pub const NO_BODY: SessionHooks = SessionHooks {
    kanade: |_, _| None,
    seriko_sink: |_, _| None,
    ghost_ref_name: |_, _| String::new(),
    ghost_folder: |_, _| None,
    set_shell_dir: |_, _, _| false,
    set_current_balloon: |_, _, _| false,
    record_last_skin: |_, _, _, _| false,
    ghost_switch_in_flight: |_, _| false,
    reload_skin_applied: |_, _, _, _| false,
    skin_phase_ended: |_, _, _, _| {},
    scope_windows_changed: |_, _| {},
    events_withheld: |_, _| false,
    seat_leaving: |_, _| false,
    menu_open: || false,
};

#[cfg(test)]
#[path = "session_hooks_test_support.rs"]
pub(crate) mod test_support;
