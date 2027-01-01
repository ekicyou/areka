//! シェル・バルーンの切替の入口。
//!
//! 切替要求は台本（受け口 `switch_cue.rs` の `SwitchCueSink` → 受信端 [`SwitchRx`] → 入力の段の
//! 取り出しの系 [`drain_switch_requests`]）とメニューの「シェル」「バルーン」枠の 2 つの出どころから、
//! ここの [`request_skin_switch`] 1 本だけを通る。入口は kanade へ何か送る前に
//! 進行中・ゴースト切替中・更新中・インストール中・文脈・切替先を判定し、受理したら kanade へ台詞の
//! 切れ目の待ちを頼み、頼めたら背景の資産づくりを起こして進行中の印 [`SkinSwitchInFlight`] を置く。
//! 名前の解決とインストールの控えは`areka_runtime::shell_balloon_resolve`。印の見極めと差し替えは
//! 差し替えの相（`frame/switch.rs`）が受け持つ。
//!
//! Reference の組み立ての規則（名前は `descript.txt` の `name`、無ければフォルダ名・パスは
//! 絶対パス）は [`skin_ref_name`]・[`skin_ref_path`]（`areka_runtime::skin_switch`）の 1 か所に置き、差し替えの相の
//! `OnShellChanged`／`OnBalloonChange` も同じものを使う。

use areka_input::input_slot::InputSlot;
use areka_interface::marks::is_busy;
use areka_interface::seat_ghost::seat_ghost;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use areka_actor::reply_channel;
use areka_ghost::catalog_shells::{ShellTier, shell_tier};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_kanade::{GapRaise, KanadeMsg, ShioriMethod};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::TickWaker;

use super::ghost_switch::{BUSY_INSTALL, BUSY_UPDATE, switch_in_flight};
use crate::boot_resolve::{pick_index, shell_field};
use crate::exit_wait::{self, WorkGate};
use crate::ghost_session::{GhostSeats, seat_current};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{
    GhostSeatId, in_seat_map, put_in_seat_map, seat_ghost_name, seats_in_map, take_from_seat_map,
};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::shell_balloon_resolve::{
    balloon_candidates, installed_for, resolve_skin_target, shell_candidates_in,
};
use areka_runtime::switch_assets::{
    SwapBuilt, SwitchBuildError, SwitchBuildRequest, spawn_switch_build,
};

pub use areka_runtime::skin_switch::{SkinOrigin, SkinRequest, SkinSpec, SkinVerdict};
use areka_runtime::skin_switch::{
    SkinRequestRaw, SkinSwitchInFlight, SkinSwitchStage, skin_ref_name, skin_ref_path,
};

/// 台本からの切替要求の受信端（席の表に席ごと・ゴーストごとに新品）。
pub struct SwitchRx(pub(crate) Receiver<SkinRequestRaw>);

/// 受信端を席の表へ据える（ゴーストごと・系は登録しない＝登録は [`register_switch_drain`]）。
///
/// 呼び手は席を据える所（`switch_seat::bind_pending_switch_lines`）。席の前のゴーストの受信端は置き換わって
/// 落ちる。
pub fn wire_switch_rx(world: &mut World, seat: GhostSeatId, rx: Receiver<SkinRequestRaw>) {
    put_in_seat_map(world, seat, SwitchRx(rx));
}

/// 取り出しの系を入力の段へ登録し、門 `skin_switch` を終了の待ちへ登記する（プロセスに 1 回・
/// 持ち物は置かない・呼び手は `ghost_session::register_systems`）。門は背景で書く仕事を持たない
/// （資産づくりはファイルを書かない）。
pub fn register_switch_drain(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_switch_requests
            .after(dispatch_pointer_events)
            .after(InputSlot::AfterBalloonLeave)
            .after(crate::reload::drain),
    );
    exit_wait::register_gate(world, "skin_switch", Arc::new(WorkGate::default()));
}

/// 席を起きた順に回し、溜まった台本の切替要求を全件取り出して 1 件ごとにその席の要求として入口へ
/// 「台本」の出どころで渡す（Input の系）。
///
/// 受信端がどの席にも無ければ無操作（LogSink の起動・結線の前）。受信端の借用を切ってから入口を呼ぶ。
pub(crate) fn drain_switch_requests(world: &mut World) {
    drain_switch_requests_with(world, skin_candidates, spawn_switch_build);
}

/// 取り出しの中身。候補の読み方と組み立ての起こし方を外から受ける（決定論テスト用）。
fn drain_switch_requests_with(
    world: &mut World,
    mut read: impl FnMut(SkinKind, &SwitchContext) -> Vec<SkinCandidate>,
    mut spawn: impl FnMut(SwitchBuildRequest) -> Receiver<Result<SwapBuilt, SwitchBuildError>>,
) {
    let seats = seats_in_map::<SwitchRx>(world);
    if seats.is_empty() {
        tracing::trace!(
            event = "skin_switch_drain_no_wiring",
            "台本のシェル・バルーンの切替要求の受信端が無い——取り出しは無操作"
        );
        return;
    }
    for seat in seats {
        let pending: Vec<SkinRequestRaw> = in_seat_map::<SwitchRx>(world, seat)
            .map(|rx| rx.0.try_iter().collect())
            .unwrap_or_default();
        // 候補は席のゴーストから読むので、席ごとに読み直す。
        let mut catalog = [None, None];
        for raw in pending {
            request_skin_switch_with(
                world,
                seat,
                SkinRequest {
                    kind: raw.kind,
                    target: SkinSpec::Name(raw.name),
                    origin: SkinOrigin::Script {
                        raise_event: raw.raise_event,
                    },
                },
                pick_index,
                &mut catalog,
                &mut read,
                &mut spawn,
            );
        }
    }
}

/// 切替要求の唯一の入口（`seat` は切り替える席）。乱数は本番の `pick_index`。
pub fn request_skin_switch(world: &mut World, seat: GhostSeatId, req: SkinRequest) -> SkinVerdict {
    request_skin_switch_with(
        world,
        seat,
        req,
        pick_index,
        &mut [None, None],
        &mut skin_candidates,
        &mut spawn_switch_build,
    )
}

fn skin_candidates(kind: SkinKind, ctx: &SwitchContext) -> Vec<SkinCandidate> {
    match kind {
        SkinKind::Shell => shell_candidates_in(&ctx.roots, &ctx.ghost_dir),
        SkinKind::Balloon => balloon_candidates(&ctx.roots, &ctx.ghost_dir),
    }
}

/// 入口の中身。乱数・候補の読み方・組み立ての起こし方を外から受ける（決定論テスト用）。`catalog` は種別ごとに
/// 候補を 1 度だけ埋める置き場で、取り出しの系が 1 回の取り出しの間だけ共用する。
///
/// 判定は 席の進行中 → 席のゴースト切替中 → 更新中 → インストール中（メニューの要求だけ）→ 文脈なし（置き場・根・
/// 結線・kanade の送出端・seriko の送り手）→ 該当なし の順で、断りはどれも `warn!` を 1 件残し kanade へ
/// 何も送らない。受理したら `info!(skin_switch_requested)` → 待ちの依頼（メニューのシェルと
/// `raise-event` 付きの台本のシェルだけ `OnShellChanging` の印つき）→ 背景の資産づくり →
/// 進行中の印、の順。送れなければ `error!(skin_switch_send_failed)` で印を置かない。
/// 定常でない kanade での無視は、待ちの返事で差し替えの相が判定する。
fn request_skin_switch_with(
    world: &mut World,
    seat: GhostSeatId,
    req: SkinRequest,
    pick: impl FnOnce(usize) -> usize,
    catalog: &mut [Option<Vec<SkinCandidate>>; 2],
    read: &mut impl FnMut(SkinKind, &SwitchContext) -> Vec<SkinCandidate>,
    spawn: &mut impl FnMut(SwitchBuildRequest) -> Receiver<Result<SwapBuilt, SwitchBuildError>>,
) -> SkinVerdict {
    if in_seat_map::<SkinSwitchInFlight>(world, seat).is_some() {
        tracing::warn!(
            event = "skin_switch_busy",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            kind = ?req.kind,
            spec = ?req.target,
            "シェル・バルーンの切替の途中に新しい切替要求が届いた——重ねずに無視する"
        );
        return SkinVerdict::Busy;
    }
    if switch_in_flight(world, seat).is_some() {
        tracing::warn!(
            event = "skin_switch_ghost_switching",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            kind = ?req.kind,
            spec = ?req.target,
            "ゴースト切替の途中にシェル・バルーンの切替要求が届いた——無視する"
        );
        return SkinVerdict::GhostSwitching;
    }
    if is_busy(world, BUSY_UPDATE) {
        tracing::warn!(
            event = "skin_switch_updating",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            kind = ?req.kind,
            spec = ?req.target,
            "ネットワーク更新の実行中にシェル・バルーンの切替要求が届いた——無視する"
        );
        return SkinVerdict::Updating;
    }
    if req.origin == SkinOrigin::Menu && is_busy(world, BUSY_INSTALL) {
        tracing::warn!(
            event = "skin_switch_installing",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            kind = ?req.kind,
            spec = ?req.target,
            "インストールの作業の途中にメニューからシェル・バルーンの切替要求が届いた——無視する"
        );
        return SkinVerdict::Installing;
    }

    let Some(ctx) = SwitchContext::read(world, seat) else {
        return SkinVerdict::NoContext;
    };
    let slot = match req.kind {
        SkinKind::Shell => 0,
        SkinKind::Balloon => 1,
    };
    let candidates = &*catalog[slot].get_or_insert_with(|| read(req.kind, &ctx));
    let current = match req.kind {
        SkinKind::Shell => ctx.current_shell_in(candidates),
        SkinKind::Balloon => ctx.current_balloon.clone(),
    };
    let installed = installed_for(world, req.kind, &ctx.ghost_dir);
    let target = match resolve_skin_target(
        candidates,
        &req.target,
        current.as_deref(),
        installed.as_ref().map_err(|e| *e),
        pick,
    ) {
        Ok(target) => target,
        Err(reason) => {
            tracing::warn!(
                event = "skin_switch_unknown",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                kind = ?req.kind,
                reason = ?reason,
                spec = ?req.target,
                "切替先が候補のどれにも一致しない——切替を無視する（イベントも送らない）"
            );
            return SkinVerdict::NotFound;
        }
    };

    tracing::info!(
        event = "skin_switch_requested",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        kind = ?req.kind,
        to = %target.folder,
        dir = %target.dir.display(),
        shared = target.shared,
        origin = ?req.origin,
        "シェル・バルーンの切替要求を受けた"
    );
    let marked = req.kind == SkinKind::Shell
        && matches!(
            req.origin,
            SkinOrigin::Menu | SkinOrigin::Script { raise_event: true }
        );
    // Ref1＝今のシェルの名前（目録の `name`、無ければフォルダ名・今のシェルが分からなければ空）。
    // 目録で隠れているシェルの名前は、そのフォルダの descript.txt から読む。
    let raise = marked.then(|| {
        let current_name = match (&current, &ctx.current_shell) {
            (Some(folder), _) => candidates
                .iter()
                .find(|c| areka_ghost::same_folder_name(&c.folder, folder))
                .map_or_else(|| folder.clone(), skin_ref_name),
            (None, Some(folder)) => ctx
                .current_shell_dir
                .as_deref()
                .and_then(areka_ghost::catalog::descript_name)
                .unwrap_or_else(|| folder.clone()),
            (None, None) => String::new(),
        };
        GapRaise {
            id: "OnShellChanging".to_owned(),
            references: vec![
                skin_ref_name(&target),
                current_name,
                skin_ref_path(&target.dir),
            ],
            method: ShioriMethod::Get,
        }
    });
    // 受理の後の要求は進行中の印が候補より先に退けるので、捨てるのは備え: 印が同じ取り出しの中で
    // 下りても、差し替える前のゴーストから読んだ候補を使わせない。
    *catalog = [None, None];
    accept_skin_with(world, seat, &ctx, req.kind, target, raise, spawn)
}

/// 受理の後半: 席の kanade へ台詞の切れ目の待ち（`raise` の印つき）→ 背景の資産づくり → 席の進行中の印、の順。
/// 席の窓が無ければ `warn!(skin_switch_no_context, reason=seat_windows)` で何も送らない。
/// 送れなければ `error!(skin_switch_send_failed)` で資産づくりを起こさず印も置かない。
/// 判定はしない（呼び手が済ませる）。
///
/// 呼び手は読み直しの窓口（`reload.rs`・`raise` は無し）。入口 [`request_skin_switch_with`] は
/// 組み立ての起こし方を受けて [`accept_skin_with`] を呼ぶ。
pub(crate) fn accept_skin(
    world: &mut World,
    seat: GhostSeatId,
    ctx: &SwitchContext,
    kind: SkinKind,
    target: SkinCandidate,
    raise: Option<GapRaise>,
) -> SkinVerdict {
    accept_skin_with(world, seat, ctx, kind, target, raise, spawn_switch_build)
}

/// [`accept_skin`] の中身。組み立ての起こし方を外から受ける（決定論テスト用）。
fn accept_skin_with(
    world: &mut World,
    seat: GhostSeatId,
    ctx: &SwitchContext,
    kind: SkinKind,
    target: SkinCandidate,
    raise: Option<GapRaise>,
    spawn: impl FnOnce(SwitchBuildRequest) -> Receiver<Result<SwapBuilt, SwitchBuildError>>,
) -> SkinVerdict {
    let Some(scopes) = seat_windows(world, seat).map(|windows| {
        windows
            .scopes()
            .map(|scope| scope as u32)
            .collect::<Vec<u32>>()
    }) else {
        tracing::warn!(
            event = "skin_switch_no_context",
            reason = "seat_windows",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "切替に要る文脈が無いのでシェル・バルーンの切替要求を無視する"
        );
        return SkinVerdict::NoContext;
    };
    let (reply, gap) = reply_channel();
    if ctx
        .kanade
        .send(KanadeMsg::AwaitTalkGap { raise, reply })
        .is_err()
    {
        tracing::error!(
            event = "skin_switch_send_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            kind = ?kind,
            to = %target.folder,
            "kanade へ台詞の切れ目の待ちを頼めなかった（kanade は止まっている）——切替を行わない"
        );
        return SkinVerdict::NoContext;
    }
    crate::ghost_swap::drop_own_held(world, seat, "skin_switch");
    let build = spawn(match kind {
        SkinKind::Shell => SwitchBuildRequest::Shell {
            ghost_root: ctx.ghost_dir.clone(),
            folder: shell_field(&ctx.roots, &ctx.ghost_dir, &target.dir),
            balloon_dir: ctx.balloon_dir.clone(),
            compose_mode: ctx.compose_mode,
            scopes,
            roots: ctx.roots.clone(),
        },
        SkinKind::Balloon => SwitchBuildRequest::Balloon {
            dir: target.dir.clone(),
            compose_mode: ctx.compose_mode,
            scopes,
        },
    });
    put_in_seat_map(
        world,
        seat,
        SkinSwitchInFlight {
            kind,
            target,
            stage: SkinSwitchStage::Waiting {
                gap: Some(gap),
                gap_result: None,
                build,
                built: None,
            },
        },
    );
    // 印を毎刻み見る側が、資産づくりの終わりを待たずに切替の始まりを知るため。
    TickWaker::new().wake();
    SkinVerdict::Accepted
}

/// 入口が受理に要る文脈（World から借りずに写し取ったもの）。
pub(crate) struct SwitchContext {
    pub(super) roots: areka_ghost::BasewareRoots,
    pub(super) ghost_dir: std::path::PathBuf,
    pub(super) kanade: std::sync::mpsc::Sender<KanadeMsg>,
    /// 今のシェルのフォルダ名（実行系のマウントの末尾・実行系が無ければ無し）。
    pub(super) current_shell: Option<String>,
    /// 今のシェルのフォルダ（実行系のマウント・実行系が無ければ無し）。
    pub(super) current_shell_dir: Option<std::path::PathBuf>,
    /// 今のバルーンのフォルダ名（席の決めの写し）。
    pub(super) current_balloon: Option<String>,
    /// 今のバルーンのフォルダ（席の決めの写し・シェルの差し替えで配置の値を読む先）。
    pub(super) balloon_dir: std::path::PathBuf,
    /// 走っているゴーストの合成の色空間（起動の値の写し・シェルとバルーンで同じ値）。
    pub(super) compose_mode: areka_runtime::switch_assets::ComposeMode,
}

impl SwitchContext {
    /// 席のゴースト・起動の文脈・結線・kanade の送出端・seriko の送り手をそろえる。欠けていれば
    /// `warn!(skin_switch_no_context)` を `reason` つきで 1 件残して `None`。
    pub(super) fn read(world: &World, seat: GhostSeatId) -> Option<Self> {
        let missing = |reason: &'static str| {
            tracing::warn!(
                event = "skin_switch_no_context",
                reason,
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                "切替に要る文脈が無いのでシェル・バルーンの切替要求を無視する"
            );
        };
        let (Some(ghost), Some(session)) = (
            seat_ghost(world, seat),
            world.get_non_send::<GhostSeats>().and_then(|s| s.get(seat)),
        ) else {
            missing("ghost_slot");
            return None;
        };
        let Some(ctx) = world.get_resource::<BootContext>() else {
            missing("boot_context");
            return None;
        };
        let Some(current) = seat_current(world, seat) else {
            missing("seat_current");
            return None;
        };
        if in_seat_map::<RuntimeWiring>(world, seat).is_none() {
            missing("wiring");
            return None;
        }
        let Some(kanade) = ghost.kanade().cloned() else {
            missing("kanade");
            return None;
        };
        if ghost.seriko().is_none() {
            missing("seriko_sink");
            return None;
        }
        Some(Self {
            roots: ctx.roots.clone(),
            ghost_dir: ghost.ghost_dir().to_path_buf(),
            kanade,
            current_shell: ghost.current_shell_folder(),
            current_shell_dir: ghost.current_shell_dir().map(Path::to_path_buf),
            current_balloon: current.balloon.folder.clone(),
            balloon_dir: current.balloon.dir.clone(),
            compose_mode: session.compose_mode(),
        })
    }

    /// 候補の中の今のシェルのフォルダ名。同じフォルダ名でも最上位かどうかが違えば別のシェルなので `None`。
    fn current_shell_in(&self, candidates: &[SkinCandidate]) -> Option<String> {
        let shared = shell_tier(
            &self.roots,
            &self.ghost_dir,
            self.current_shell_dir.as_deref()?,
        ) == ShellTier::Shared;
        self.current_shell.clone().filter(|folder| {
            candidates
                .iter()
                .any(|c| c.shared == shared && areka_ghost::same_folder_name(&c.folder, folder))
        })
    }
}

/// 終了が始まった（`exit_wait::begin_close` が呼ぶ）: 全部の席の進行中の印を、印ごとに
/// `info!(skin_switch_dropped, reason=exit)` を残して消す。背景の資産づくりは
/// 受け手が落ちたことで結果を捨てる。
pub fn discard_for_exit(world: &mut World) {
    for seat in seats_in_map::<SkinSwitchInFlight>(world) {
        if let Some(dropped) = take_from_seat_map::<SkinSwitchInFlight>(world, seat) {
            tracing::info!(
                event = "skin_switch_dropped",
                reason = "exit",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                kind = ?dropped.kind,
                to = %dropped.target.folder,
                "終了が始まったのでシェル・バルーンの切替を取りやめた"
            );
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
#[path = "shell_balloon_switch_request_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "shell_balloon_switch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shell_balloon_switch_request_tests.rs"]
mod request_tests;
