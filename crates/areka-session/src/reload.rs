//! 読み直しの窓口。
//!
//! 台本（受け口 `reload_cue.rs` → 受信端 `ReloadRx` → 入力の段の取り出しの系 [`drain`]）と MCP の
//! `reload` の 2 つの入口は、ここの [`request_reload`] 1 本だけを通る。窓口は 終了の途中 → 別の読み直し →
//! ゴースト切替 → シェル／バルーン切替 → ネットワーク更新 → インストール（この 2 つは MCP の要求だけ）→
//! 文脈 の順に判定し、断りはどれも `warn!(reload_refused)` を 1 件残す（終了の途中だけは `debug!`・返事は落とす）。
//! 最後に、読み直せる語の無い descript を `warn!(reload_descript_no_words)` で断る（`reload_refused` は出さない）。
//! 受理したら `info!(reload_started)` を残し、対象ごとの始め方へ渡す。

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_interface::reload_in_flight::{DescriptParts, ReloadTarget};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_kanade::{
    BootOrigin, ChangeOrigin, GapRaise, KanadeMsg, ReloadScope, ShioriMethod, TalkGap,
};
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::resolve_with_shell;
use bevy_ecs::prelude::Resource;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

use super::ghost_switch::{
    GhostSpec, SwitchEnd, SwitchRequest, SwitchTarget, SwitchVerdict, WelcomeAttempt,
    accept_switch, switch_in_flight,
};
use super::hooks::session_of;
use super::shell_balloon_switch::{SwitchContext, accept_skin};
use crate::body_systems::BodySystems;
use crate::boot_resolve::{running_shell_dir, running_shell_field};
use crate::exit_wait::{self, WorkGate};
use crate::ghost_session::{GhostSeats, seat_current};
use crate::log_history::TARGET_ERROR;
use areka_ghost::catalog_shells::{ShellTier, shell_tier};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{
    GhostSeatId, in_seat_map, in_seat_map_mut, put_in_seat_map, seats_in_map, take_from_seat_map,
};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::reload_args::{DescriptNotes, ScriptReload};
use areka_runtime::reload_cue::ReloadRx;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinVerdict};

/// 読み直しの出どころ（記録の欄）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadOrigin {
    Script,
    Mcp,
}

/// 窓口へ渡す読み直しの要求（`notes` は台本の `\![reload,descript,パラメータ]` の語の仕分けだけが持つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadRequest {
    pub target: ReloadTarget,
    pub origin: ReloadOrigin,
    pub notes: DescriptNotes,
}

/// 窓口の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadVerdict {
    Accepted,
    Refused(RefusedReason),
    /// 終了の途中（始めない・MCP は返事を落とす）。
    Closing,
}

/// 断りの理由（`reload_refused` の `reason` 欄の語）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedReason {
    ReloadInFlight,
    GhostSwitching,
    SkinSwitching,
    Updating,
    Installing,
    NoContext,
    NoWords,
}

impl RefusedReason {
    fn as_ref_str(self) -> &'static str {
        match self {
            RefusedReason::ReloadInFlight => "reload_in_flight",
            RefusedReason::GhostSwitching => "ghost_switching",
            RefusedReason::SkinSwitching => "skin_switching",
            RefusedReason::Updating => "updating",
            RefusedReason::Installing => "installing",
            RefusedReason::NoContext => "no_context",
            RefusedReason::NoWords => "no_words",
        }
    }
}

/// 進行中の印（席の表に席ごとに高々 1 つ）。在ればその席の次の読み直しは断る。
///
/// 消すのは対象ごとの終わり（ゴーストの切替の [`on_switch_end`]・SHIORI の切れ目の [`poll_destroy`]・
/// shell／balloon の列の [`skin_phase_ended`]／[`advance_skins`]）と終了の片付け [`discard_for_exit`]。
pub struct ReloadInFlight {
    pub target: ReloadTarget,
    pub origin: ReloadOrigin,
    /// 記録に添えるゴーストの名前（`get_active_ghost_list` と同じ綴り・`TARGET_ERROR` の `ghost` 欄）。
    pub ghost: String,
    pub stage: ReloadStage,
}

/// 印の段。
pub enum ReloadStage {
    /// shiori: 切れ目の印（`OnDestroy`）の返事を待っている（予約はまだ無い・下ろすのは [`drain`]）。
    AwaitingDestroy { gap: ReplyReceiver<TalkGap> },
    /// ghost／shiori: ゴースト切替の予約に乗っている（終わりは [`on_switch_end`] が告げる）。
    /// `reserved` は窓口自身が `accept_switch` で立てた予約の鍵（`SwitchTarget.dir`）。
    Switching { reserved: PathBuf },
    /// shell／balloon／descript: 列を進めている。`reserved` は進行中の段で窓口自身が [`accept_skin`] で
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

/// 終了の門（`register` が据える・無ければ終了の途中ではない）。
#[derive(Resource)]
struct ReloadGate(Arc<WorkGate>);

/// 取り出しの系を入力の段（`dispatch_pointer_events` の後）へ登録し、門 `reload` を終了の片付け
/// [`discard_for_exit`] と一緒に終了の待ちへ登記する（プロセスに 1 回・呼び手は
/// `ghost_session::register_systems`）。門は背景で書く仕事を持たない（片付けと `is_closing` のため）。
pub fn register(world: &mut World) {
    let gate = Arc::new(WorkGate::default());
    world.insert_resource(ReloadGate(gate.clone()));
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain.after(dispatch_pointer_events));
    exit_wait::register_gate(world, "reload", gate, discard_for_exit);
}

/// 席を起きた順に回し、溜まった台本の読み直しの要求を全件取り出して 1 件ごとにその席の要求として窓口へ
/// 「台本」の出どころで渡してから、席ごとに shiori の切れ目の返事を覗く（[`poll_destroy`]・Input の系）。
pub fn drain(world: &mut World) {
    accept_script_requests(world);
    for seat in seats_in_map::<ReloadInFlight>(world) {
        poll_destroy(world, seat);
    }
}

/// 席を起きた順に回し、溜まった台本の読み直しの要求を全件取り出して 1 件ごとにその席の要求として窓口へ「台本」の出どころで渡す。
///
/// 受信端がどの席にも無ければ無操作（LogSink の起動・結線の前）。受信端の借用を切ってから窓口を呼ぶ。
pub fn accept_script_requests(world: &mut World) {
    let seats = seats_in_map::<ReloadRx>(world);
    if seats.is_empty() {
        tracing::trace!(
            event = "reload_drain_no_wiring",
            "台本の読み直しの要求の受信端が無い——取り出しは無操作"
        );
    }
    for seat in seats {
        let pending: Vec<ScriptReload> = in_seat_map::<ReloadRx>(world, seat)
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for raw in pending {
            request_reload(
                world,
                seat,
                ReloadRequest {
                    target: raw.target,
                    origin: ReloadOrigin::Script,
                    notes: raw.notes,
                },
            );
        }
    }
}

/// 印が `AwaitingDestroy` なら切れ目の返事を覗く。まだなら何もしない。`Reached` なら
/// 印を下ろして [`start_switch`] へ（予約が立てば `Switching` の印に替わる）。それ以外は始めずに
/// 印を下ろし、`reload_failed`（`gap_cancelled`／`gap_left`／`gap_not_sent`／`kanade_gone`）を 1 件残す（台詞の切れ目に達しなかった＝利用者の取りやめと
/// `TalkGap::Left`（理由は left 欄）は `warn!`、許可表の漏れと kanade の脱落は `error!`）。
fn poll_destroy(world: &mut World, seat: GhostSeatId) {
    let Some(reply) = in_seat_map::<ReloadInFlight>(world, seat).and_then(|f| match &f.stage {
        ReloadStage::AwaitingDestroy { gap } => Some(gap.try_recv()),
        _ => None,
    }) else {
        return;
    };
    if matches!(reply, Ok(None)) {
        return;
    }
    let Some(flight) = take_from_seat_map::<ReloadInFlight>(world, seat) else {
        return;
    };
    let ReloadInFlight {
        target,
        origin,
        ghost,
        ..
    } = flight;
    let (reason, left) = match reply {
        Ok(Some(TalkGap::Reached { .. })) => {
            start_switch(world, seat, target, origin, ghost);
            return;
        }
        Ok(Some(TalkGap::CancelledByUser)) => ("gap_cancelled", None),
        Ok(Some(TalkGap::Left { reason })) => ("gap_left", Some(reason)),
        Ok(Some(TalkGap::NotSent { .. })) => {
            return failed(seat, &ghost, &target, origin, "gap_not_sent");
        }
        Ok(None) | Err(_) => return failed(seat, &ghost, &target, origin, "kanade_gone"),
    };
    tracing::warn!(
        target: TARGET_ERROR,
        ghost = %ghost,
        event = "reload_failed",
        seat = %seat,
        reason = reason,
        left = ?left,
        target = ?target,
        origin = ?origin,
        "台詞の切れ目に達しなかった（利用者の取りやめ、または left 欄の理由）ので shiori を読み直さない"
    );
}

/// 唯一の入口（`seat` は読み直す席）。判定 → 語の記録 → 始めの記録 → 対象ごとの始め方。
pub fn request_reload(world: &mut World, seat: GhostSeatId, req: ReloadRequest) -> ReloadVerdict {
    let ghost = ghost_name(world, seat);
    if world
        .get_resource::<ReloadGate>()
        .is_some_and(|gate| gate.0.is_closing())
    {
        tracing::debug!(
            event = "reload_refused",
            seat = %seat,
            reason = "closing",
            target = ?req.target,
            origin = ?req.origin,
            ghost = %ghost,
            "終了の途中なので読み直しを始めない"
        );
        return ReloadVerdict::Closing;
    }
    if let Some(reason) = overlap_or_context(world, seat, req.origin) {
        tracing::warn!(
            target: TARGET_ERROR,
            ghost = %ghost,
            event = "reload_refused",
            seat = %seat,
            reason = reason.as_ref_str(),
            target = ?req.target,
            origin = ?req.origin,
            "読み直しを断った（ほかの切替・読み直し・更新・インストールの途中か、文脈が無い）"
        );
        return ReloadVerdict::Refused(reason);
    }
    for word in &req.notes.unsupported {
        tracing::warn!(
            target: TARGET_ERROR,
            ghost = %ghost,
            event = "reload_descript_unsupported",
            seat = %seat,
            word = %word,
            "areka には無い種類の descript は読み直さずに飛ばす"
        );
    }
    for word in &req.notes.unknown {
        tracing::warn!(
            target: TARGET_ERROR,
            ghost = %ghost,
            event = "reload_descript_unknown",
            seat = %seat,
            word = %word,
            "descript の読み直しの知らない語を飛ばす"
        );
    }
    // 読み直せる語が 1 つも無い（正本は対象の 3 つの印）。
    if let ReloadTarget::Descript(DescriptParts {
        ghost: false,
        shell: false,
        balloon: false,
    }) = req.target
    {
        tracing::warn!(
            target: TARGET_ERROR,
            ghost = %ghost,
            event = "reload_descript_no_words",
            seat = %seat,
            origin = ?req.origin,
            "descript の読み直しに読み直せる語が 1 つも無い——読み直さない"
        );
        return ReloadVerdict::Refused(RefusedReason::NoWords);
    }

    tracing::info!(
        event = "reload_started",
        target = ?req.target,
        origin = ?req.origin,
        ghost = %ghost,
        seat = %seat,
        dir = %ghost_dir(world, seat),
        "読み直しを始める"
    );
    crate::ghost_swap::drop_own_held(world, seat, "reload");
    start(world, seat, req.target, req.origin, ghost);
    ReloadVerdict::Accepted
}

/// 重なりと文脈の判定。判定の順はここの並びのとおり。読み直し・切替の重なりは求めた席の印だけを見る。
/// 更新中・インストール中は MCP からの要求だけを断り、
/// ゴーストの台本からの要求は止めない（インストール完了の応えの台本の読み直しを時刻の偶然で止めない）。
fn overlap_or_context(
    world: &World,
    seat: GhostSeatId,
    origin: ReloadOrigin,
) -> Option<RefusedReason> {
    let body = BodySystems::of(world);
    if in_seat_map::<ReloadInFlight>(world, seat).is_some() {
        return Some(RefusedReason::ReloadInFlight);
    }
    if switch_in_flight(world, seat).is_some() {
        return Some(RefusedReason::GhostSwitching);
    }
    if in_seat_map::<SkinSwitchInFlight>(world, seat).is_some() {
        return Some(RefusedReason::SkinSwitching);
    }
    if origin == ReloadOrigin::Mcp {
        if (body.update_busy)(world) {
            return Some(RefusedReason::Updating);
        }
        if (body.install_busy)(world) {
            return Some(RefusedReason::Installing);
        }
    }
    let has_kanade = session_of(world, seat).is_some_and(|session| session.kanade().is_some());
    if !has_kanade || world.get_resource::<BootContext>().is_none() {
        return Some(RefusedReason::NoContext);
    }
    None
}

/// 対象ごとの始め方の継ぎ目（始めたら席に印 [`ReloadInFlight`] を置く）。
fn start(
    world: &mut World,
    seat: GhostSeatId,
    target: ReloadTarget,
    origin: ReloadOrigin,
    ghost: String,
) {
    match &target {
        ReloadTarget::Ghost => start_switch(world, seat, target, origin, ghost),
        ReloadTarget::Shiori => start_shiori(world, seat, target, origin, ghost),
        ReloadTarget::Shell | ReloadTarget::Balloon | ReloadTarget::Descript(_) => {
            let queue = skin_steps(&target);
            put_in_seat_map(
                world,
                seat,
                ReloadInFlight {
                    target,
                    origin,
                    ghost,
                    stage: ReloadStage::Skins {
                        queue,
                        applied: false,
                        reserved: None,
                    },
                },
            );
            advance_skins(world, seat);
        }
    }
}

/// ghost の読み直し: 目録を引かず席の今のゴーストから切替先を組み、
/// `raise_event: false` で [`accept_switch`] を呼ぶ。受理されたら立った予約の鍵を印に控えて置く。
/// 受理されなければ印を置かずに `reload_failed(not_accepted)`（`accept_switch` が理由を記録済み）。
fn start_switch(
    world: &mut World,
    seat: GhostSeatId,
    target: ReloadTarget,
    origin: ReloadOrigin,
    ghost: String,
) {
    let Some(current) = seat_current(world, seat).map(|c| c.ghost.clone()) else {
        failed(seat, &ghost, &target, origin, "no_context");
        return;
    };
    // 起動の引数で直に指したゴースト（`folder` が無い）はフォルダの末尾を名乗る。
    let folder = current.folder.clone().unwrap_or_else(|| {
        current
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let to = SwitchTarget {
        dir: current.dir.clone(),
        name: crate::boot_resolve::running_name(&current),
        folder: folder.clone(),
        sakura_name: None,
    };
    let req = SwitchRequest {
        ghost: GhostSpec::Folder(folder),
        raise_event: false,
        origin: ChangeOrigin::Automatic,
        boot_event: None,
    };
    match accept_switch(world, seat, to, req) {
        SwitchVerdict::Accepted => {
            let reserved = switch_in_flight(world, seat)
                .map(|f| f.target.dir.clone())
                .unwrap_or(current.dir);
            put_in_seat_map(
                world,
                seat,
                ReloadInFlight {
                    target,
                    origin,
                    ghost,
                    stage: ReloadStage::Switching { reserved },
                },
            );
        }
        verdict => {
            tracing::debug!(
                event = "reload_switch_verdict",
                seat = %seat,
                ghost = %ghost,
                verdict = ?verdict,
                "切替の受理の判定"
            );
            failed(seat, &ghost, &target, origin, "not_accepted");
        }
    }
}

/// shiori の読み直し: 台詞の切れ目の待ちに `OnDestroy`（Reference0＝`reload`・NOTIFY）
/// の印を載せて kanade へ送り、返事の受け手を `AwaitingDestroy` の印に置く（返事は [`drain`] が覗く）。
/// 送れなければ印を置かずに `reload_failed(kanade_gone)`。
fn start_shiori(
    world: &mut World,
    seat: GhostSeatId,
    target: ReloadTarget,
    origin: ReloadOrigin,
    ghost: String,
) {
    let (reply, gap) = reply_channel();
    let raise = Some(GapRaise {
        id: "OnDestroy".to_owned(),
        references: vec!["reload".to_owned()],
        method: ShioriMethod::Notify,
    });
    let sent = session_of(world, seat)
        .and_then(|session| session.kanade())
        .is_some_and(|k| k.send(KanadeMsg::AwaitTalkGap { raise, reply }).is_ok());
    if !sent {
        failed(seat, &ghost, &target, origin, "kanade_gone");
        return;
    }
    put_in_seat_map(
        world,
        seat,
        ReloadInFlight {
            target,
            origin,
            ghost,
            stage: ReloadStage::AwaitingDestroy { gap },
        },
    );
}

/// 失敗の終わりの記録（`TARGET_ERROR`＋`ghost`）。
fn failed(
    seat: GhostSeatId,
    ghost: &str,
    target: &ReloadTarget,
    origin: ReloadOrigin,
    reason: &str,
) {
    tracing::error!(
        target: TARGET_ERROR,
        ghost = %ghost,
        event = "reload_failed",
        seat = %seat,
        reason = reason,
        target = ?target,
        origin = ?origin,
        "読み直しが終わらなかった"
    );
}

/// 席の進行中の予約が窓口自身の予約か（席の印が `Switching { reserved }` で `reserved == SwitchInFlight.target.dir`）。
fn own_switch(world: &World, seat: GhostSeatId) -> Option<&ReloadInFlight> {
    let flight = in_seat_map::<ReloadInFlight>(world, seat)?;
    let ReloadStage::Switching { reserved } = &flight.stage else {
        return None;
    };
    let switch = switch_in_flight(world, seat)?;
    (switch.target.dir == *reserved).then_some(flight)
}

/// 席のゴースト切替の予約が下りる全部の出口から（呼び手 `ghost_switch::end_switch`・**予約を下ろす前**に呼ぶ）。
/// 同じ席の印が `Switching` なら終わりの記録を 1 件残して印を下ろす。予約が窓口自身の
/// ものでなければ `reload_failed(overtaken)`。印が無い・別の段なら何もしない。
pub fn on_switch_end(world: &mut World, seat: GhostSeatId, end: SwitchEnd) {
    if !matches!(
        in_seat_map::<ReloadInFlight>(world, seat).map(|f| &f.stage),
        Some(ReloadStage::Switching { .. })
    ) {
        return;
    }
    let own = own_switch(world, seat).is_some();
    let Some(flight) = take_from_seat_map::<ReloadInFlight>(world, seat) else {
        return;
    };
    let reason = match end {
        _ if !own => "overtaken",
        SwitchEnd::Steady {
            attempt: WelcomeAttempt::Target,
        } => {
            tracing::info!(
                event = "reload_done",
                seat = %seat,
                target = ?flight.target,
                origin = ?flight.origin,
                ghost = %flight.ghost,
                "読み直しが終わった"
            );
            return;
        }
        SwitchEnd::Steady {
            attempt: WelcomeAttempt::Default,
        } => "fell_back_to_default",
        SwitchEnd::Cancelled => "cancelled",
        SwitchEnd::NotAccepted => "not_accepted",
        SwitchEnd::TargetQuit => "target_quit",
        SwitchEnd::Closing => "closing",
        SwitchEnd::DefaultFault | SwitchEnd::Fatal | SwitchEnd::WriteFailure => "fatal",
    };
    failed(seat, &flight.ghost, &flight.target, flight.origin, reason);
}

/// `switch_to` が由来を決めるとき: 席の印が ghost／shiori の読み直しで、席の進行中の予約が
/// 窓口自身のものなら `Some(Reloaded{scope})`。他人の予約なら `None`（既存の由来のまま）。
pub fn boot_origin_override(world: &World, seat: GhostSeatId) -> Option<BootOrigin> {
    let scope = match own_switch(world, seat)?.target {
        ReloadTarget::Ghost => ReloadScope::Ghost,
        ReloadTarget::Shiori => ReloadScope::Shiori,
        _ => return None,
    };
    Some(BootOrigin::Reloaded { scope })
}

/// `switch_to` の分かれ目: 印が shiori の読み直しで、進行中の予約が窓口自身のものなら真（窓を閉じずに
/// 実行系だけ組み直す）。
pub fn wants_runtime_only(world: &World, seat: GhostSeatId) -> bool {
    own_switch(world, seat).is_some_and(|f| f.target == ReloadTarget::Shiori)
}

/// `switch_to` の分かれ目: 印が ghost の読み直しで、進行中の予約が窓口自身のものなら真（窓を作り直す
/// 前に表示中の面を控え、作り直した窓へ出し直す）。
pub fn carries_shell_state(world: &World, seat: GhostSeatId) -> bool {
    own_switch(world, seat).is_some_and(|f| f.target == ReloadTarget::Ghost)
}

/// 対象から段の列を組む: `shell`（`reloadsurface` も）→ `[Shell]`、
/// `balloon` → `[Balloon]`、`descript` → 語の集合から（`ghost` は `Names`＋`Shell`＝ゴーストの descript の
/// 配置の値はシェルの差し替えの後始末が入れ直す・重なった段は 1 度）。
fn skin_steps(target: &ReloadTarget) -> VecDeque<SkinStep> {
    let (names, shell, balloon) = match target {
        ReloadTarget::Shell => (false, true, false),
        ReloadTarget::Balloon => (false, false, true),
        ReloadTarget::Descript(parts) => (parts.ghost, parts.ghost || parts.shell, parts.balloon),
        ReloadTarget::Ghost | ReloadTarget::Shiori => (false, false, false),
    };
    [
        (names, SkinStep::Names),
        (shell, SkinStep::Shell),
        (balloon, SkinStep::Balloon),
    ]
    .into_iter()
    .filter_map(|(on, step)| on.then_some(step))
    .collect()
}

/// 列を進める。`Shell`／`Balloon` は `accept_skin(raise: None)` で予約の鍵を印に控えて戻り、終わりは
/// 差し替えの相の [`skin_phase_ended`] が告げる。列が空なら `reload_done`、始められなければ
/// `reload_failed` を残して印を下ろす。
fn advance_skins(world: &mut World, seat: GhostSeatId) {
    loop {
        let Some(step) =
            in_seat_map_mut::<ReloadInFlight>(world, seat).and_then(|f| match &mut f.stage {
                ReloadStage::Skins { queue, .. } => Some(queue.pop_front()),
                _ => None,
            })
        else {
            return;
        };
        let kind = match step {
            None => {
                if let Some(done) = take_from_seat_map::<ReloadInFlight>(world, seat) {
                    tracing::info!(
                        event = "reload_done",
                        seat = %seat,
                        target = ?done.target,
                        origin = ?done.origin,
                        ghost = %done.ghost,
                        "読み直しが終わった"
                    );
                }
                return;
            }
            Some(SkinStep::Names) => {
                if !reload_names(world, seat) {
                    return end_skins(world, seat, "names_failed");
                }
                continue;
            }
            Some(SkinStep::Shell) => SkinKind::Shell,
            Some(SkinStep::Balloon) => SkinKind::Balloon,
        };
        // 段の間に通った同じ席の他人の切替の予約を上書きしない（印は他人の切替に追い越された）。
        if in_seat_map::<SkinSwitchInFlight>(world, seat).is_some()
            || switch_in_flight(world, seat).is_some()
        {
            return end_skins(world, seat, "overtaken");
        }
        let Some(ctx) = SwitchContext::read(world, seat) else {
            return end_skins(world, seat, "no_context");
        };
        let Some(to) = current_skin(world, seat, &ctx, kind) else {
            return end_skins(world, seat, "no_context");
        };
        let dir = to.dir.clone();
        match accept_skin(world, seat, &ctx, kind, to, None) {
            SkinVerdict::Accepted => {}
            // 窓の表の無い席と kanade の止まりは同じ断りで返る（どちらも warn／error が先に理由を残す）。
            SkinVerdict::NoContext if seat_windows(world, seat).is_none() => {
                return end_skins(world, seat, "no_context");
            }
            _ => return end_skins(world, seat, "kanade_gone"),
        }
        if let Some(flight) = in_seat_map_mut::<ReloadInFlight>(world, seat)
            && let ReloadStage::Skins {
                applied, reserved, ..
            } = &mut flight.stage
        {
            *applied = false;
            *reserved = Some((kind, dir));
        }
        return;
    }
}

/// 今のシェル（実行系のマウントの `shell.dir` を [`running_shell_dir`] に通した先）／今のバルーン
/// （席の決めの `balloon.dir`）を切替先として組む。実行系が無くシェルが分からなければ `None`。
fn current_skin(
    world: &World,
    seat: GhostSeatId,
    ctx: &SwitchContext,
    kind: SkinKind,
) -> Option<SkinCandidate> {
    let (dir, folder, shared) = match kind {
        SkinKind::Shell => {
            let dir = session_of(world, seat)
                .and_then(|session| session.current_shell_dir())
                .map(|dir| running_shell_dir(Some(&ctx.roots), &ctx.ghost_dir, dir))?;
            let shared = shell_tier(&ctx.roots, &ctx.ghost_dir, &dir) == ShellTier::Shared;
            (dir, ctx.current_shell.clone()?, shared)
        }
        SkinKind::Balloon => {
            let folder = ctx.current_balloon.clone().unwrap_or_else(|| {
                ctx.balloon_dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            (ctx.balloon_dir.clone(), folder, false)
        }
    };
    Some(SkinCandidate {
        dir,
        folder,
        name: None,
        hidden: false,
        shared,
    })
}

/// 読み直しで起こすシェルの名前（今のシェルを [`running_shell_dir`] に通した先）。実行系が無ければ `None`。
pub(crate) fn shell_to_reload(world: &World, seat: GhostSeatId) -> Option<String> {
    let roots = world.get_resource::<BootContext>().map(|ctx| &ctx.roots);
    let session = session_of(world, seat)?;
    let ghost_dir = session.ghost_dir();
    let shell = running_shell_dir(roots, ghost_dir, session.current_shell_dir()?);
    running_shell_field(roots, ghost_dir, Some(shell))
}

/// `Names` の段: ゴーストの descript.txt を
/// 今のシェルの名前つきで読み直し、名前（`set_names`＝sylphya の静的構成も・席の名前も）と readme の置き場を替える。
/// 読めなければ今の値を保って `reload_descript_read_failed` を残し、真を返して列を続ける。実行系が無く
/// 名前を替えられなければ偽。sylphya への投函の barrier は待たない（読み手は次に問い合わせるとき見る）。
fn reload_names(world: &mut World, seat: GhostSeatId) -> bool {
    let ghost = in_seat_map::<ReloadInFlight>(world, seat)
        .map(|f| f.ghost.clone())
        .unwrap_or_default();
    let Some(root) = session_of(world, seat).map(|s| s.ghost_dir().to_path_buf()) else {
        return false;
    };
    let shell = shell_to_reload(world, seat);
    let model = match resolve_with_shell(&root, DefaultEncoding::Ansi, shell.as_deref()) {
        Ok(model) => model,
        Err(err) => {
            tracing::error!(
                target: TARGET_ERROR,
                ghost = %ghost,
                event = "reload_descript_read_failed",
                seat = %seat,
                file = %root.join("ghost").join("master").join("descript.txt").display(),
                reason = ?err,
                "ゴーストの descript.txt を読めなかった——今の名前と readme の置き場を保つ"
            );
            return true;
        }
    };
    let replaced = world
        .get_non_send_mut::<GhostSeats>()
        .and_then(|mut seats| seats.get_mut(seat).map(|s| s.set_names(model.names)))
        .unwrap_or(false);
    if replaced {
        crate::ghost_session::ghost_seats::rewrite_seat_names(world, seat);
        crate::readme::set_path(
            world,
            seat,
            crate::readme::resolve_path(&root, model.readme.as_deref()),
        );
    }
    replaced
}

fn end_skins(world: &mut World, seat: GhostSeatId, reason: &str) {
    if let Some(flight) = take_from_seat_map::<ReloadInFlight>(world, seat) {
        failed(seat, &flight.ghost, &flight.target, flight.origin, reason);
    }
}

/// 差し替えの相の分かれ目（呼び手は `areka-runtime` の `frame/switch.rs` の `finish_shell`／`finish_balloon`
/// で、口の束（`hooks.rs`）を通って届く）: 席の印が `Skins` で、終えようとしている相の `kind`・`dir`
/// （`SkinSwitchInFlight.target.dir`）が窓口の控えた予約の鍵と一致するときだけ真。印があっても他人の予約（利用者の `\![change,shell,…]` など）なら偽。相は印を
/// World から外して進むので、鍵は呼び手が渡す。
pub(crate) fn skin_is_reload(world: &World, seat: GhostSeatId, kind: SkinKind, dir: &Path) -> bool {
    in_seat_map::<ReloadInFlight>(world, seat).is_some_and(|f| {
        matches!(&f.stage, ReloadStage::Skins { reserved: Some((k, d)), .. } if *k == kind && d == dir)
    })
}

/// 読み直しの差し替えが済んだ（[`skin_is_reload`] が真のときの `finish_*` から）。
pub(crate) fn skin_applied(world: &mut World, seat: GhostSeatId) {
    if let Some(flight) = in_seat_map_mut::<ReloadInFlight>(world, seat)
        && let ReloadStage::Skins { applied, .. } = &mut flight.stage
    {
        *applied = true;
    }
}

/// 差し替えの相が終わった（`run_switch_phase` が印を残さなかったとき・鍵は終えた相の `kind`・`dir`）。
/// 印が `Skins` でなければ何もしない。窓口自身の予約で `applied` なら次の段へ、`applied` 無しは
/// `reload_failed(skin_failed)`（理由は相の側の記録が残す）、他人の予約は `reload_failed(overtaken)`。
pub(crate) fn skin_phase_ended(world: &mut World, seat: GhostSeatId, kind: SkinKind, dir: &Path) {
    let Some(applied) = in_seat_map::<ReloadInFlight>(world, seat).and_then(|f| match &f.stage {
        ReloadStage::Skins { applied, .. } => Some(*applied),
        _ => None,
    }) else {
        return;
    };
    match (skin_is_reload(world, seat, kind, dir), applied) {
        (false, _) => end_skins(world, seat, "overtaken"),
        (true, false) => end_skins(world, seat, "skin_failed"),
        (true, true) => {
            if let Some(flight) = in_seat_map_mut::<ReloadInFlight>(world, seat)
                && let ReloadStage::Skins {
                    applied, reserved, ..
                } = &mut flight.stage
            {
                *applied = false;
                *reserved = None;
            }
            advance_skins(world, seat);
        }
    }
}

/// 終了が始まった（`exit_wait::begin_close` が呼ぶ）: 全部の席の印を、印ごとに
/// `info!(reload_dropped, reason=exit)` を残して下ろす。
fn discard_for_exit(world: &mut World) {
    for seat in seats_in_map::<ReloadInFlight>(world) {
        if let Some(dropped) = take_from_seat_map::<ReloadInFlight>(world, seat) {
            tracing::info!(
                event = "reload_dropped",
                reason = "exit",
                seat = %seat,
                target = ?dropped.target,
                origin = ?dropped.origin,
                ghost = %dropped.ghost,
                "終了が始まったので読み直しを取りやめた"
            );
        }
    }
}

/// 席のゴーストの名前（`get_active_ghost_list` と同じ綴り＝descript の `name`、無ければルート
/// フォルダの絶対パス・末尾の区切りなし）。席が空なら空文字列。
fn ghost_name(world: &World, seat: GhostSeatId) -> String {
    let Some(session) = session_of(world, seat) else {
        return String::new();
    };
    areka_ghost::config::listed_name(
        session.names().and_then(|n| n.name.as_deref()),
        session.ghost_dir(),
    )
}

/// 読むゴーストのフォルダ（同梱の根から起こすと 2 回目からは写しを読むので、どこを読んだかを記録に残す）。
fn ghost_dir(world: &World, seat: GhostSeatId) -> String {
    session_of(world, seat)
        .map(|session| session.ghost_dir().display().to_string())
        .unwrap_or_default()
}

#[cfg(any(test, feature = "test-support"))]
#[path = "reload_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "reload_skin_tests.rs"]
mod skin_tests;
