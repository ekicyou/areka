//! 実行系に結びつく窓側の結線。
//!
//! `boot_wired` の boot 後の塊を置く場所。実行系（[`GhostRuntime`]）の送出端を窓の側の状態へ
//! 差し直す。窓の側だけの結線（`wire_balloon_choice`）は含めない。
//!
//! shiori だけの読み直しの本体 [`rebuild_runtime_in_place`] も置く。
//! 降ろす処理の所要を測って記録する [`shut_down_timed`] は、ゴーストの切替も使う。

use std::time::Instant;

use areka_ghost::GhostRuntime;
use areka_ghost::sink::BootKey;
use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_interface::last_name_words::LastNameWords;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_kanade::{BootOrigin, CloseReason, ReloadScope};
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use areka_sylphya::PersistFailure;
use bevy_ecs::world::World;

use super::{GhostBootInputsSource, GhostSeatOrigin, GhostSeats, handle, seat_current};
use crate::runtime_boot;
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{BalloonDecision, GhostDecision};
use areka_interface::seat_ghost::seat_ghost_mut;
use areka_runtime::frame::{PropertyTables, RuntimeWiring};

/// 実行系に結びつく窓側の結線をやり直す。`wire_balloon_choice`（窓の側）は含めない。
pub(crate) fn rewire_runtime_consumers(
    world: &mut World,
    seat: Option<GhostSeatId>,
    origin: GhostSeatOrigin,
    (runtime, boot): (&GhostRuntime, BootKey),
    ghost: &GhostDecision,
    balloon: &BalloonDecision,
    tables: Option<PropertyTables>,
) {
    // kanade Sender クローンで MouseWiring を作って預ける（`bind_pending_input` が席の表へ移す）。region は押された時に窓の席の
    // RuntimeWiring（`put_session` が席の表へ据える）の presenter で解く。
    let sender = runtime.kanade().clone();
    areka_input::wire_mouse_input(
        world,
        sender,
        &areka_ghost::config::listed_ghost_name(runtime.mount()),
    );
    tell(
        world,
        LayerNotice::RuntimeWired {
            boot,
            kanade: runtime.kanade().clone(),
        },
    );
    reseed_last_names(world, runtime);
    // 席が分かれば、その席の記憶の送り口を新しい実行系へ結び直す。続けて起動成功時の記憶を書く。
    crate::boot_seam::on_boot_ok(world, seat, origin, runtime, ghost, balloon);
    // 選択確定通知の受信結線: 呼び手が続けて `wire_balloon_choice` で作る席の `ChoiceSelectionInbox` を毎フレーム
    // drain し、dispatcher の inbox 経由で kanade へ全件転送する系（登録は `register_systems`）の送り口を置く。
    // 送り先が dispatcher なのは、押下の選択を再生の `ChoiceWaiting` と同じ inbox に並べて追い越させないため。
    areka_input::choice_drain::wire_choice_drain(world, runtime.dispatcher().clone());
    // 窓の矩形の読み手を新しい実行系へ登録する。
    // 席を据える前の起動は、席を据えるとき（`seat_session`）に結ぶ。
    if let Some(seat) = seat {
        super::ghost_session_scope_rect::wire(world, seat, runtime);
    }
    // 倍率と DPI・バルーンのプロパティ・ツールチップの定義リストの読み手を毎フレームの配線の表で登録する。
    let (scope_scale, balloon_props, shell_tooltips) = match tables {
        Some(t) => (
            Some(t.scope_scale),
            Some(t.balloon_props),
            Some(t.shell_tooltips),
        ),
        None => (None, None, None),
    };
    super::ghost_session_scope_scale::wire(runtime.sylphya_reader(), scope_scale);
    super::ghost_session_balloon_props::wire(runtime.sylphya_reader(), balloon_props);
    super::ghost_session_shell_tooltips::wire(runtime.sylphya_reader(), shell_tooltips);
}

/// 置換語の値が在れば、起こしたゴーストの記憶の書き手へ載せ直す（記憶の置き場は起こすたびに新しくなる）。
fn reseed_last_names(world: &World, runtime: &GhostRuntime) {
    let Some(names) = world.get_resource::<LastNameWords>() else {
        return;
    };
    let asker = ghost_asker_id(&runtime.mount().shiori.dir);
    let flat = names.flat();
    if !flat.is_empty() {
        runtime
            .sylphya_publisher()
            .publish_static(asker.clone(), flat, Vec::new());
    }
    tracing::debug!(
        target: "areka::install::names",
        event = "install_names_reseeded",
        ghost = names.ghost.as_deref(),
        object = names.object.as_deref(),
        asker = asker.as_str(),
        "[install] 起こしたゴーストへ置換語の値を載せ直しました"
    );
}

/// 降ろす相手。記録の文と、失敗のときも所要を残すかが違う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DownTarget {
    /// ゴースト全体（失敗したら失敗の記録だけを残す）。
    Ghost,
    /// 実行系だけ（失敗しても、続けて所要の記録を残す）。
    Runtime,
}

/// 降ろす処理を走らせ、所要を測って記録する。失敗の理由は降ろす処理が記録済みで、戻す先も無いので返さない。
pub(crate) fn shut_down_timed<E>(
    world: &World,
    seat: GhostSeatId,
    target: DownTarget,
    shutdown: impl FnOnce() -> Result<(), E>,
) {
    let started = Instant::now();
    let result = shutdown();
    let ms = started.elapsed().as_millis() as u64;
    let (failed, done) = match target {
        DownTarget::Ghost => (
            "ゴーストを降ろすのに失敗した——戻す先が無いので切替を続ける",
            "ゴーストを降ろした",
        ),
        DownTarget::Runtime => (
            "実行系を降ろすのに失敗した——戻す先が無いので組み直しを続ける",
            "実行系を降ろした",
        ),
    };
    if result.is_err() {
        tracing::error!(
            event = "ghost_switch_down_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            ms,
            "{failed}"
        );
        if target == DownTarget::Ghost {
            return;
        }
    }
    tracing::info!(
        event = "ghost_switch_down_ms",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        ms,
        "{done}"
    );
}

/// shiori だけの読み直しの答え（呼び手 `switch_to` が段・既定への戻し・致命を選ぶ）。
#[derive(Debug)]
pub enum RuntimeRebuild {
    /// 新しい実行系を同じ単位に付け直し、窓側の結線をやり直した。
    Rebuilt,
    /// 起こせなかった（理由は記録済み）。置き場には実行系の無い単位か、手を付けていない単位が在る。
    BootFailed,
    /// 降ろした直後の記憶を書けなかった（実行系の無い単位は置き場に在る）。
    WriteFailed(PersistFailure),
}

/// shiori だけの読み直しの本体: 置き場の単位から実行系だけを外して
/// 降ろし（窓・seriko・loop ticker・束は残る）、降ろした直後の名簿の書き換えを `switch_to` と同じ意味で行い、
/// 起動時と同じ作り口（[`GhostBootInputsSource`]）で由来 `Reloaded{Shiori}` の実行系を今のシェルで
/// 起こし、付け直して [`rewire_runtime_consumers`] をやり直す。`target_name` は記録に載せる切替先の名前。
///
/// 外している間も単位は置き場に戻しておく＝失敗して呼び手が既定へ戻す `take_down` は seriko・ticker
/// を正しく降ろす。起動の失敗の記録は `boot_runtime` が 1 度だけ残す（ここでは記録し直さない）。
pub fn rebuild_runtime_in_place(
    world: &mut World,
    seat: GhostSeatId,
    target_name: &str,
) -> RuntimeRebuild {
    let no_context = |reason: &str| {
        tracing::error!(
            event = "reload_runtime_no_context",
            reason,
            seat = %seat,
            ghost = %target_name,
            "実行系を組み直す材料が無い（置き場の単位には手を付けていない）"
        );
        RuntimeRebuild::BootFailed
    };
    if !world.contains_resource::<BootContext>() {
        return no_context("boot_context");
    }
    if !world.contains_non_send::<GhostBootInputsSource>() {
        return no_context("inputs_source");
    }
    let Some(current) = seat_current(world, seat) else {
        return no_context("seat_current");
    };
    let (cfg, ghost, balloon) = (
        current.cfg.clone(),
        current.ghost.clone(),
        current.balloon.clone(),
    );
    let Some(slot) = world.get_non_send::<GhostSeats>() else {
        return no_context("slot");
    };
    // 束が無い単位（LogSink へ倒れた腕など）は組み直せない。単位はそのまま置き場に残す。
    let sources = slot.get(seat).and_then(|s| s.sink_sources().cloned());
    let (Some(sources), Some(seat_ghost)) = (sources, seat_ghost_mut(world, seat)) else {
        return no_context("sink_sources");
    };
    let shell = seat_ghost.current_shell_dir().map(ToOwned::to_owned);
    let ghost_dir = seat_ghost.ghost_dir().to_path_buf();
    let old = seat_ghost.split_runtime();
    let shell = crate::boot_resolve::running_shell_field(
        world.get_resource::<BootContext>().map(|ctx| &ctx.roots),
        &ghost_dir,
        shell,
    );

    if let Some(old) = old {
        shut_down_timed(world, seat, DownTarget::Runtime, || {
            old.shutdown(CloseReason::System)
        });
    }
    // 結線は組み直しをまたいで残る。配送が止まった後・新しい実行系が送り始める前に捨てる。
    if let Some(wiring) = in_seat_map::<RuntimeWiring>(world, seat) {
        wiring.drop_stopped_flow_moves(&sources.move_tx);
    }
    // `switch_to` の降ろした直後の名簿の書き換えと同じ意味で書く。
    let folder = crate::boot_resolve::running_folder(&ghost);
    let writes_app = crate::ghost_session::ghost_seats::writes_app_scope(world, Some(seat));
    if let Err(failure) = crate::seat_roster::try_update(world, |roster, dir| {
        if writes_app {
            roster.replace(dir, seat, &folder)
        } else {
            Ok(())
        }
    }) {
        return RuntimeRebuild::WriteFailed(failure);
    }
    let inputs = (world.non_send::<GhostBootInputsSource>().0)(
        &cfg,
        BootOrigin::Reloaded {
            scope: ReloadScope::Shiori,
        },
    );
    let (kanade_stop, notices) = std::sync::mpsc::channel();
    let Ok((runtime, boot)) = runtime_boot::boot_runtime(
        world,
        inputs.wiring,
        &sources,
        kanade_stop,
        shell.as_deref(),
    ) else {
        return RuntimeRebuild::BootFailed;
    };
    drop(sources);
    let tables = in_seat_map::<RuntimeWiring>(world, seat).map(RuntimeWiring::property_tables);
    let origin = super::ghost_seats::seat_origin(world, seat).unwrap_or(GhostSeatOrigin::Startup);
    rewire_runtime_consumers(
        world,
        Some(seat),
        origin,
        (&runtime, boot),
        &ghost,
        &balloon,
        tables,
    );
    crate::body_systems::bind_seat_wiring(world, seat, Some(boot));
    crate::switch_seat::bind_pending_switch_lines(world, seat);
    crate::ghost_swap::gate::bind_pending(world, seat);
    let Some(runtime) = handle::attach_runtime(world, seat, (runtime, boot), notices) else {
        return RuntimeRebuild::Rebuilt;
    };
    tracing::error!(
        event = "reload_runtime_slot_lost",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        "組み直している間に置き場の単位が消えた——起こした実行系を降ろす"
    );
    if runtime.shutdown(CloseReason::System).is_err() {
        tracing::error!(
            event = "ghost_switch_down_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "起こした実行系を降ろすのに失敗した"
        );
    }
    RuntimeRebuild::BootFailed
}

#[cfg(test)]
#[path = "ghost_session_runtime_tests.rs"]
mod tests;
