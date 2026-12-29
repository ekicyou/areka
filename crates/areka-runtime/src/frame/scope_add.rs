//! 席ごとの作成待ちの表と預かりの列、名指しでスコープを足す相、切り替えの後に窓の集まりを合わせる差分。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use areka_emo_compose::{BoxName, ComposeMode};
use areka_emo_present::balloon_marker::MarkerPair;
use areka_emo_present::{EmoPresenter, PresentCommand, TargetId};
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_placement::scope_add::{AddedScope, add_scope_windows, remove_scope_windows};
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::{GhostWindows, ScopeOrigin};
use areka_placement::{AuthorDpi, DefaultSurfaces, primary_monitor};
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use tracing::{debug, error, info, warn};
use wintf::ecs::window::monitor::Monitor;

use super::attach::{AttachPool, PlannedAttach, attach_scope};
use super::balloon_props_install::{MeasureTools, forget_scope_props};
use super::move_hold::forget_scope_cues;
use super::{AuthorDpis, RuntimeWiring, balloon_face, balloon_target, shell_target};
use crate::scope_build::{
    ScopeBuildError, ScopeBuildRequest, ScopeBuilder, ScopeBuilt, ShellWorldSource,
    production_scope_builder,
};
use crate::scope_cue::ScopeNamed;
use crate::seat_hidden::sync_seat_windows;
use crate::session_hooks::SessionHooks;
use crate::skin_facts_copy;
use crate::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use crate::target_map::{target_scope, window_scope};

/// 組み立ての材料（起動で据え、シェルとバルーンの切り替えの後始末が入れ替える）。
pub struct ScopeSources {
    pub ghost_root: PathBuf,
    pub shell: ShellWorldSource,
    pub balloon_root: PathBuf,
    pub author_dpi: AuthorDpi,
    pub compose_mode: ComposeMode,
    pub default_surfaces: DefaultSurfaces,
}

/// 席の作成待ちの表・作れなかったスコープ・組み立ての材料（UI スレッドだけが触る）。
///
/// 作成待ち・作れなかったスコープ・席の窓の表は互いに重ならない。
pub(super) struct ScopeAdds {
    rx: Receiver<ScopeNamed>,
    /// 名指しの受け口と分け合う世代（切り替えの確定で進め、走っている台本に名指しし直させる）。
    naming_generation: Arc<AtomicU64>,
    /// 作成待ちのスコープ（番号で引く疎な表）。
    pending: BTreeMap<u32, PendingScope>,
    /// 切り替えの確定から後始末までに、窓の無いスコープ 2 以降へ宛てた表示の指令（後始末で作成待ちへ移す）。
    committed_held: BTreeMap<u32, VecDeque<PresentCommand>>,
    /// 作れなかったスコープ（次の名指しまで）。
    failed: BTreeSet<u32>,
    sources: Option<ScopeSources>,
    builder: ScopeBuilder,
    /// 文字の層へ渡した箱の矢印の絵の写し（文字の層の口は表ごとの入れ替えなので、足すときに合わせて渡し直す）。
    pub(super) box_markers: BTreeMap<ActorKey, BTreeMap<BoxName, MarkerPair>>,
}

struct PendingScope {
    build: Receiver<Result<ScopeBuilt, ScopeBuildError>>,
    held: VecDeque<PresentCommand>,
    origin: ScopeOrigin,
    author_dpi: AuthorDpi,
}

impl Default for ScopeAdds {
    /// 送り手の無い線・材料なしから始める（起動の結線が [`RuntimeWiring::install_scope_adds`] で据える）。
    fn default() -> Self {
        Self {
            rx: mpsc::channel().1,
            naming_generation: Arc::default(),
            pending: BTreeMap::new(),
            committed_held: BTreeMap::new(),
            failed: BTreeSet::new(),
            sources: None,
            builder: production_scope_builder(),
            box_markers: BTreeMap::new(),
        }
    }
}

impl ScopeAdds {
    pub(super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(super) fn pending_scopes(&self) -> BTreeSet<u32> {
        self.pending.keys().copied().collect()
    }

    /// 表示の指令を振り分ける: 作成待ちのスコープ宛てと、切り替えの確定から後始末までに窓の無いスコープ
    /// 2 以降へ宛てたものは預かり、作れなかったスコープ宛ては読み捨て、それ以外は呼び手が今どおり表示の層へ
    /// 当てるように返す（確定から後始末までの預かりは、後始末がそのスコープを足したときに作成待ちへ移す）。
    pub(super) fn route(
        &mut self,
        world: &World,
        seat: GhostSeatId,
        cmd: PresentCommand,
    ) -> Option<PresentCommand> {
        if let Some(target) = command_target(&cmd) {
            let scope = target_scope(target).0;
            if let Some(pending) = self.pending.get_mut(&scope) {
                hold(&mut pending.held, cmd);
                return None;
            }
            if self.failed.contains(&scope) {
                debug!(
                    scope,
                    ?target,
                    "scope_add: 作れなかったスコープ宛ての表示の指令を読み捨てる"
                );
                return None;
            }
            if scope >= 2
                && switch_committed(world, seat)
                && !seat_windows(world, seat)
                    .is_some_and(|gw| gw.char_window(scope as usize).is_some())
            {
                debug!(
                    seat = %seat,
                    scope,
                    ?target,
                    "scope_add: 切り替えの確定から後始末までに、窓の無いスコープ宛ての表示の指令を預かる"
                );
                hold(self.committed_held.entry(scope).or_default(), cmd);
                return None;
            }
        }
        Some(cmd)
    }

    /// シェルの切り替えの材料へ入れ替える（新しいシェルの面の表の元が無ければ材料を外す）。
    pub(super) fn swap_shell_sources(&mut self, shell: Option<ShellWorldSource>, author_dpi: u16) {
        self.sources = self
            .sources
            .take()
            .zip(shell)
            .map(|(sources, shell)| ScopeSources {
                shell,
                author_dpi: AuthorDpi {
                    shell: author_dpi,
                    ..sources.author_dpi
                },
                ..sources
            });
    }

    /// バルーンの切り替えの材料へ入れ替える。
    pub(super) fn swap_balloon_sources(&mut self, root: &Path, author_dpi: u16) {
        if let Some(sources) = &mut self.sources {
            sources.balloon_root = root.to_path_buf();
            sources.author_dpi.balloon = author_dpi;
        }
    }
}

impl RuntimeWiring {
    /// 名指しの線の受信端と組み立ての材料を据える（起動の結線の口）。
    pub fn install_scope_adds(
        &mut self,
        rx: Receiver<ScopeNamed>,
        naming_generation: Arc<AtomicU64>,
        sources: ScopeSources,
    ) {
        self.scope_adds.rx = rx;
        self.scope_adds.naming_generation = naming_generation;
        self.scope_adds.sources = Some(sources);
    }

    /// 動いている席から 1 スコープを外す: 表示対象 2 つを外し、文字の層に忘れさせ、席の欄と位置の
    /// 預かりからそのスコープを消し、窓を片付けて窓の増減を知らせる。`reason` は記録に残す理由。
    pub fn remove_scope(
        &mut self,
        seat: GhostSeatId,
        world: &mut World,
        scope: u32,
        reason: &'static str,
    ) {
        for target in [shell_target(scope), balloon_target(scope)] {
            self.capped.remove(&target);
            if self.presenter.target_visible(target).is_some() {
                let _ = self.presenter.detach_target(world, target);
            }
        }
        let actor = ActorKey::from(scope.to_string());
        self.runtime.borrow_mut().forget_actor(world, &actor);
        self.balloon_models.remove(&scope);
        self.balloon_definitions.remove(&scope);
        self.balloon_faces.remove(&scope);
        self.unconnected_text.remove(&scope);
        self.text_scale_warned.remove(&scope);
        self.balloon_visibility.remove_scope(scope);
        self.balloon_status.forget_scope(scope);
        self.text_scale.forget_scope(scope);
        self.scope_scale.forget(scope);
        forget_scope_props(self, world, seat, scope);
        let dropped_moves = forget_scope_cues(&mut self.move_held.borrow_mut(), scope);
        let timed = self.timed.get_mut();
        let at = timed.frame_now(world, seat, "scope_removed");
        timed.remove_scope(scope, at);
        let adds = &mut self.scope_adds;
        let dropped_held = adds.pending.remove(&scope).map_or(0, |p| p.held.len())
            + adds.committed_held.remove(&scope).map_or(0, |h| h.len());
        adds.failed.remove(&scope);
        adds.box_markers.remove(&actor);

        let removed = remove_scope_windows(world, seat, scope as usize);
        if removed {
            tell_windows_changed(world, seat);
        }
        info!(
            event = "scope_removed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            reason,
            removed,
            dropped_moves,
            dropped_held,
            "スコープを外した"
        );
    }

    /// 組み立ての口を差し替える（テストが手元で作った結果を返すのに使う）。
    pub fn set_scope_builder(&mut self, builder: ScopeBuilder) {
        self.scope_adds.builder = builder;
    }
}

fn command_target(cmd: &PresentCommand) -> Option<TargetId> {
    match cmd {
        PresentCommand::ShowSurface { target, .. }
        | PresentCommand::Hide { target, .. }
        | PresentCommand::InvalidateCache { target, .. }
        | PresentCommand::ReplaceTarget { target, .. }
        | PresentCommand::StageAck { target, .. }
        | PresentCommand::MoveShift { target, .. } => Some(*target),
        _ => None,
    }
}

/// 預かりの列へ入れる。同じ表示対象へ続く返信の無い `ShowSurface` は最後の 1 件に畳む
/// （取り出しと同じ決まり・`ShowSurface` でない指令は区切り）。
fn hold(held: &mut VecDeque<PresentCommand>, cmd: PresentCommand) {
    if let PresentCommand::ShowSurface { target, .. } = &cmd {
        let run_start = held
            .iter()
            .rposition(|c| !matches!(c, PresentCommand::ShowSurface { .. }))
            .map_or(0, |i| i + 1);
        let superseded = (run_start..held.len()).find(|&i| {
            matches!(&held[i], PresentCommand::ShowSurface { target: t, reply: None, .. } if t == target)
        });
        if let Some(i) = superseded {
            held.remove(i);
        }
    }
    held.push_back(cmd);
}

fn apply_noting(
    presenter: &mut EmoPresenter,
    world: &mut World,
    cmd: PresentCommand,
    shown: &mut Vec<TargetId>,
) {
    if let PresentCommand::ShowSurface { target, .. } = &cmd
        && !shown.contains(target)
    {
        shown.push(*target);
    }
    presenter.apply(world, cmd);
}

/// 名指しの線を取り出し、1 件ごとにスコープを足す口を呼ぶ。起動の装着が済むまでと、シェルとバルーンの
/// 切り替えの確定から後始末までは線が預かる（後始末が新しい材料で取り出す）。
pub(super) fn sync_named_scopes(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    if !switch_committed(world, seat) {
        drain_named(wiring, seat, world);
    }
}

fn switch_committed(world: &World, seat: GhostSeatId) -> bool {
    in_seat_map::<SkinSwitchInFlight>(world, seat)
        .is_some_and(|f| matches!(f.stage, SkinSwitchStage::Committed { .. }))
}

fn drain_named(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    if !wiring.attached {
        return;
    }
    let named: Vec<ScopeNamed> = wiring.scope_adds.rx.try_iter().collect();
    for ScopeNamed { scope } in named {
        ensure_scope(wiring, seat, world, scope, ScopeOrigin::Named);
    }
}

/// スコープを足す口。窓がある・作成待ちなら何もしない。そうでなければ組み立てを頼み、作成待ちに入れ、
/// 文字の層へ伝える。作れなかった印は外してから試みる（呼ぶのは名指しと、材料を入れ替えた切り替えの後始末）。
pub(super) fn ensure_scope(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    scope: u32,
    origin: ScopeOrigin,
) {
    let adds = &mut wiring.scope_adds;
    adds.failed.remove(&scope);
    if adds.pending.contains_key(&scope)
        || seat_windows(world, seat).is_some_and(|gw| gw.char_window(scope as usize).is_some())
    {
        return;
    }
    let Some(sources) = adds.sources.as_ref() else {
        return fail_scope(wiring, seat, world, scope, 0, false, "no_sources");
    };
    let monitors: Vec<Monitor> = world.query::<&Monitor>().iter(world).cloned().collect();
    if primary_monitor(&monitors).is_none() {
        return fail_scope(wiring, seat, world, scope, 0, false, "no_primary_monitor");
    }
    let open_scopes = seat_windows(world, seat)
        .into_iter()
        .flat_map(|gw| gw.scopes())
        .collect();
    let build = (adds.builder)(ScopeBuildRequest {
        scope,
        shell: sources.shell.clone(),
        default_surfaces: sources.default_surfaces.clone(),
        open_scopes,
        ghost_root: sources.ghost_root.clone(),
        balloon_root: sources.balloon_root.clone(),
        author_dpi: sources.author_dpi,
        compose_mode: sources.compose_mode,
    });
    adds.pending.insert(
        scope,
        PendingScope {
            build,
            held: VecDeque::new(),
            origin,
            author_dpi: sources.author_dpi,
        },
    );
    wiring
        .runtime
        .borrow_mut()
        .expect_actor(ActorKey::from(scope.to_string()));
    debug!(seat = %seat, scope, ?origin, "scope_add: 組み立てを頼み、作成待ちに入れた");
}

/// 名指しの相（装着の相の直後）。名指しの線を取り出し、組み立ての結果が届いた作成待ちを窓にする。
pub(super) fn run_scope_add_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
) {
    if !wiring.attached {
        return;
    }
    sync_named_scopes(wiring, seat, world);
    let arrived: Vec<(u32, Result<ScopeBuilt, String>)> = wiring
        .scope_adds
        .pending
        .iter()
        .filter_map(|(&scope, pending)| match pending.build.try_recv() {
            Ok(result) => Some((scope, result.map_err(|e| format!("build: {e}")))),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some((scope, Err("worker_gone".to_owned()))),
        })
        .collect();
    for (scope, result) in arrived {
        let Some(pending) = wiring.scope_adds.pending.remove(&scope) else {
            continue;
        };
        match result {
            Ok(built) => finish_scope(wiring, seat, world, scope, built, pending),
            Err(reason) => fail_scope(
                wiring,
                seat,
                world,
                scope,
                pending.held.len(),
                false,
                &reason,
            ),
        }
    }
}

/// 席の窓の隠す印を合わせてから、窓が増減したことを知らせる。
fn tell_windows_changed(world: &mut World, seat: GhostSeatId) {
    // 印は同じフレームの後ろの相（手前に出す窓を選ぶ相）が読むので、受け手を待たない。
    sync_seat_windows(world, seat);
    tell(world, LayerNotice::SeatWindowsChanged { seat });
}

fn finish_scope(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    scope: u32,
    built: ScopeBuilt,
    pending: PendingScope,
) {
    let PendingScope {
        held,
        origin,
        author_dpi,
        ..
    } = pending;
    let ScopeBuilt {
        shell,
        balloon,
        balloon_table,
        box_markers,
        sizes,
        windowposition,
        restored,
        ..
    } = built;
    let added = AddedScope {
        scope: scope as usize,
        origin,
        sizes,
        windowposition,
        restored,
    };
    match add_scope_windows(world, seat, added) {
        Ok(windows) => wiring.window_state.join(world, &windows),
        Err(e) => {
            let reason = format!("windows: {e}");
            return fail_scope(wiring, seat, world, scope, held.len(), false, &reason);
        }
    }
    tell_windows_changed(world, seat);

    let item = PlannedAttach {
        scope,
        shell_target: shell_target(scope),
        balloon_target: balloon_target(scope),
        initial_surface_id: shell.initial_surface_id,
        shell_index: 0,
        balloon_index: Some(0),
    };
    let mut pool = AttachPool::single(
        AuthorDpis {
            shell: author_dpi.shell,
            balloon: author_dpi.balloon,
        },
        shell,
        balloon,
    );
    let attached = seat_windows(world, seat).cloned().is_some_and(|windows| {
        attach_scope(
            wiring,
            seat,
            world,
            &windows,
            &item,
            &mut pool,
            &MeasureTools::default(),
        )
    });
    if !attached {
        return fail_scope(wiring, seat, world, scope, held.len(), true, "attach");
    }

    let actor = ActorKey::from(scope.to_string());
    if let Some(sink) = (SessionHooks::of(world).seriko_sink)(world, seat) {
        if !sink.send_scope_added(actor.clone(), balloon_table) {
            warn!(
                seat = %seat,
                scope,
                "scope_add: seriko へバルーンのアニメ表を送れなかった（受け口が閉じている）"
            );
        }
        let scopes = seat_windows(world, seat)
            .into_iter()
            .flat_map(|gw| gw.scopes())
            .filter_map(window_scope);
        sink.set_facts(skin_facts_copy::copy(wiring.presenter(), scopes));
    } else {
        warn!(
            seat = %seat,
            scope,
            "scope_add: seriko の送り手が無いので、足したスコープのバルーンのアニメ表と事実を送らない"
        );
    }
    wiring.scope_adds.box_markers.insert(actor, box_markers);
    wiring
        .runtime
        .borrow_mut()
        .set_box_markers(wiring.scope_adds.box_markers.clone());

    let replayed = held.len();
    let mut shown = Vec::new();
    for cmd in held {
        apply_noting(&mut wiring.presenter, world, cmd, &mut shown);
    }
    balloon_face::after_drain(wiring, seat, world, &shown);
    debug!(seat = %seat, scope, replayed, "scope_add: 装着し、預かった表示の指令を当てた");
}

/// 足せなかったスコープの後始末: 理由と捨てた預かりの件数を残し、文字の層に忘れさせ、作りかけの窓を
/// 片付け、作れなかった印を付ける（装着に失敗した窓に表示対象は無いので、外す対象は無い）。
fn fail_scope(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    scope: u32,
    dropped_held: usize,
    made_window: bool,
    reason: &str,
) {
    error!(
        event = "scope_add_failed",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        dropped_held,
        reason,
        "スコープの窓を足せなかった——預かった表示の指令を捨て、次の名指しまで作らない"
    );
    wiring
        .runtime
        .borrow_mut()
        .forget_actor(world, &ActorKey::from(scope.to_string()));
    if made_window && remove_scope_windows(world, seat, scope as usize) {
        tell_windows_changed(world, seat);
    }
    forget_scope_props(wiring, world, seat, scope);
    wiring.scope_adds.failed.insert(scope);
}

/// シェルとバルーンの切り替えの確定で、作成待ちを取り消す（作成待ちごとの組み立ての受信端・預かり・位置の
/// 預かりを捨て、文字の層とバルーンの値の表に忘れさせる。名指しの線は空にしない）。
/// 預かりは古い材料の指令で、名指しの窓は次の名指しで作る。走っている台本にも名指しし直させる。
pub(super) fn cancel_pending(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    wiring
        .scope_adds
        .naming_generation
        .fetch_add(1, Ordering::Relaxed);
    wiring.scope_adds.committed_held.clear();
    for (scope, pending) in std::mem::take(&mut wiring.scope_adds.pending) {
        let dropped_moves = forget_scope_cues(&mut wiring.move_held.borrow_mut(), scope);
        wiring
            .runtime
            .borrow_mut()
            .forget_actor(world, &ActorKey::from(scope.to_string()));
        forget_scope_props(wiring, world, seat, scope);
        debug!(
            seat = %seat,
            scope,
            dropped_held = pending.held.len(),
            dropped_moves,
            "scope_add: 切り替えの確定で作成待ちを取り消した"
        );
    }
}

/// 切り替えの後始末の初め: 今の窓のうち荷物に無かったスコープを外す（スコープ 0 は外さない）。
pub(super) fn remove_unkept(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    kept: &BTreeSet<u32>,
    reason: &'static str,
) {
    let gone: BTreeSet<u32> = seat_windows(world, seat)
        .into_iter()
        .flat_map(GhostWindows::scopes)
        .filter_map(window_scope)
        .filter(|scope| *scope != 0 && !kept.contains(scope))
        .collect();
    for scope in gone {
        wiring.remove_scope(seat, world, scope, reason);
    }
}

/// 切り替えの後始末の終わり（材料を入れ替えた後）: 新しい集まりにあって窓の無いスコープを足し、確定の後の
/// 名指しを取り出して足し、確定から後始末までに預かった指令をその作成待ちへ移し、ここで作成待ちに入った
/// スコープの今の面を seriko に出し直させる（外して作り直すスコープの面も）。
pub(super) fn settle_after_switch(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    declared: Option<&BTreeSet<usize>>,
) {
    let before = wiring.scope_adds.pending_scopes();
    let missing: Vec<u32> = match (declared, seat_windows(world, seat)) {
        (Some(declared), Some(windows)) => declared
            .iter()
            .filter(|&&scope| windows.char_window(scope).is_none())
            .filter_map(|&scope| window_scope(scope))
            .collect(),
        (Some(declared), None) => {
            warn!(
                event = "scope_add_settle_no_windows",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                ?declared,
                "scope_add: 切り替えの後始末で席の窓の表が無いので、新しいシェルのスコープを足さない"
            );
            Vec::new()
        }
        (None, _) => Vec::new(),
    };
    for scope in missing {
        ensure_scope(wiring, seat, world, scope, ScopeOrigin::Declared);
    }
    drain_named(wiring, seat, world);
    for (scope, held) in std::mem::take(&mut wiring.scope_adds.committed_held) {
        match wiring.scope_adds.pending.get_mut(&scope) {
            Some(pending) => held
                .into_iter()
                .for_each(|cmd| hold(&mut pending.held, cmd)),
            None => debug!(
                seat = %seat,
                scope,
                dropped = held.len(),
                "scope_add: 後始末で足さなかったスコープ宛ての、確定から後始末までの表示の指令を読み捨てる"
            ),
        }
    }
    let sink = (SessionHooks::of(world).seriko_sink)(world, seat);
    for &scope in wiring.scope_adds.pending.keys() {
        if before.contains(&scope) {
            continue;
        }
        if !sink.is_some_and(|s| s.send_reshow(ActorKey::from(scope.to_string()))) {
            warn!(
                seat = %seat,
                scope,
                "scope_add: 後始末で足すスコープの面の出し直しを seriko へ頼めなかった（受け口が無い）"
            );
        }
    }
}

#[cfg(test)]
#[path = "scope_add_tests.rs"]
mod tests;
