//! 動いている席へ 1 スコープの窓を足す口と片付ける口。

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::*;
use tracing::{debug, error, info, warn};
use wintf::ecs::WindowPos;
use wintf::ecs::window::monitor::Monitor;

use crate::balloon_limit::apply_balloon_limit;
use crate::balloon_lock::{BalloonLockLedger, sync_balloon_drag_writer};
use crate::balloon_settled::{BalloonSettled, record_settled};
use crate::default_pos::DesktopAreas;
use crate::descript_window_keys::read_balloon_dontmove;
use crate::display_scaling::seat_display_scaling;
use crate::follow::{Anchored, MonitorSnapshot, begin_descript_osuwari, sync_drag_writer};
use crate::measure::{scale_scope_input, standard_sizes};
use crate::persist::{
    char_pos_entries, char_pos_to_origin_x, persist_entries, restore_and_judge,
    restored_scope_marks,
};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{ChainSeed, PointPx, ScopeInput, SizePx, resolve_placement_in};
use crate::scale_then_merge;
use crate::seat::{GhostSeatId, seat_ghost_name};
use crate::seat_windows::{seat_state, seat_state_mut, seat_windows, seat_windows_mut};
use crate::spawn::{ScopeOrigin, ScopeWindows, spawn_scope_windows};
use crate::{AuthorDpi, measure_dpi, primary_monitor, scope_scaling, square_dpi, work_area_px};

/// 足す 1 スコープの材料（背景のスレッドが読んで UI へ運ぶ）。
#[derive(Debug, Clone)]
pub struct AddedScope {
    pub scope: usize,
    pub origin: ScopeOrigin,
    /// 倍率を掛ける前の元の大きさ（窓を作る時に席の今の表示倍率で掛ける）。
    pub sizes: ScopeInput,
    /// バルーンの `windowposition`（読めなかったら `None`）。
    pub windowposition: Option<(WindowPosition, WindowPositionRaw)>,
    /// 位置の記憶（ほかのスコープの項目があっても読まない）。
    pub restored: Vec<(PersistKey, String)>,
}

/// [`add_scope_windows`] が窓を作らなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ScopeAddError {
    #[error("席の窓の表が無い")]
    NoGhostWindows,
    #[error("標準の位置の材料が無い")]
    NoDefaultBasis,
    #[error("主モニタが無い")]
    NoPrimaryMonitor,
    #[error("作業領域の写しが無い")]
    NoMonitorSnapshot,
    #[error("そのスコープの窓はもうある")]
    AlreadyOpen,
    #[error("元の大きさに倍率を掛けられない")]
    Unscalable,
}

impl ScopeAddError {
    fn reason(self) -> &'static str {
        match self {
            Self::NoGhostWindows => "no_ghost_windows",
            Self::NoDefaultBasis => "no_default_basis",
            Self::NoPrimaryMonitor => "no_primary_monitor",
            Self::NoMonitorSnapshot => "no_monitor_snapshot",
            Self::AlreadyOpen => "already_open",
            Self::Unscalable => "unscalable",
        }
    }
}

/// 席へ 1 スコープの窓を作って表へ足す。位置は起動と同じ式で、連なりの出発点だけを席の今の窓
/// （隠れた窓を含む）から取る。記憶に位置があれば起動と同じ手続きで戻し、無ければ置いた位置を記憶へ書く。
/// ほかのスコープの窓の位置と大きさは変えない。
pub fn add_scope_windows(
    world: &mut World,
    seat: GhostSeatId,
    added: AddedScope,
) -> Result<ScopeWindows, ScopeAddError> {
    let scope = added.scope;
    add_scope_windows_inner(world, seat, added).inspect_err(|e| {
        let ghost = seat_ghost_name(world, seat);
        let reason = e.reason();
        if *e == ScopeAddError::AlreadyOpen {
            warn!(
                event = "scope_add_skipped",
                seat = %seat,
                ghost,
                scope,
                reason,
                "スコープの窓はもうあるので足さない"
            );
        } else {
            error!(
                event = "scope_add_skipped",
                seat = %seat,
                ghost,
                scope,
                reason,
                "スコープの窓を足す材料が無いので窓を作らない（{e}）"
            );
        }
    })
}

fn add_scope_windows_inner(
    world: &mut World,
    seat: GhostSeatId,
    added: AddedScope,
) -> Result<ScopeWindows, ScopeAddError> {
    let scope = added.scope;
    let gw = seat_windows(world, seat).ok_or(ScopeAddError::NoGhostWindows)?;
    if gw.char_window(scope).is_some() {
        return Err(ScopeAddError::AlreadyOpen);
    }
    let below: Vec<_> = gw
        .scopes()
        .filter_map(|s| {
            let window = gw.char_window(s)?;
            let Some(anchored) = world.get::<Anchored>(window) else {
                warn_neighbor_skipped(world, seat, scope, s, "no_anchored");
                return None;
            };
            let wp = world.get::<WindowPos>(window);
            let Some(pos) = wp.and_then(|p| p.position) else {
                warn_neighbor_skipped(world, seat, scope, s, "no_position");
                return None;
            };
            let Some(size) = wp.and_then(|p| p.size) else {
                warn_neighbor_skipped(world, seat, scope, s, "no_size");
                return None;
            };
            Some((
                s,
                anchored.0,
                PointPx { x: pos.x, y: pos.y },
                SizePx {
                    w: size.width,
                    h: size.height,
                },
            ))
        })
        .collect();
    let mut basis = seat_state::<DefaultPlacementBasis>(world, seat)
        .cloned()
        .ok_or(ScopeAddError::NoDefaultBasis)?;
    let monitors: Vec<Monitor> = world.query::<&Monitor>().iter(world).cloned().collect();
    let primary = primary_monitor(&monitors).ok_or(ScopeAddError::NoPrimaryMonitor)?;
    let snapshot = world
        .get_resource::<MonitorSnapshot>()
        .cloned()
        .ok_or(ScopeAddError::NoMonitorSnapshot)?;

    if let Some(wp) = added.windowposition {
        basis.balloon.windowpositions.insert(scope, wp);
    }
    let mut cfg = basis.placement_config();
    cfg.scopes.entry(scope).or_default();
    let author_dpi = AuthorDpi {
        shell: basis.source.shell_author_dpi(),
        balloon: basis.balloon.author_dpi,
    };
    let dpi = measure_dpi(Some(primary.dpi), author_dpi);
    // スコープの番号は窓の上限の内なので u32 に収まる。
    let zooms = seat_display_scaling(world, seat).zooms(scope as u32);
    let scaling = scope_scaling(dpi, author_dpi, zooms);
    let sizes = scale_scope_input(added.sizes, &scaling).map_err(|_| ScopeAddError::Unscalable)?;
    scale_then_merge(&mut cfg, &basis.balloon.windowpositions, &[scope], &|_| {
        scaling
    });
    let areas = DesktopAreas {
        primary: work_area_px(primary),
        monitors: snapshot.clone(),
    };
    let mut placements = resolve_placement_in(
        &cfg,
        &areas,
        &[sizes],
        square_dpi(dpi),
        ChainSeed::before(scope, below, &areas),
    );
    for p in &mut placements {
        p.balloon_offset_base = p.balloon_offset_base.with_zoom(zooms.shell);
    }
    // 記憶を重ねる前の配置から側を答える。
    let settled = BalloonSettled::of(&cfg.scopes[&scope], &placements[0], areas.primary);
    // 渡す配置はこのスコープだけなので組の寄せは 1 窓の束になり、ほかの窓の記憶とは組まない。
    let restored = added.restored;
    let (merged, _) = restore_and_judge(placements, &restored, &snapshot);
    let merged = apply_balloon_limit(merged, &snapshot);
    let marks = restored_scope_marks(&restored, &merged);
    let p = merged
        .into_iter()
        .next()
        .expect("解き・戻し・関門はどれも 1 件を入れて 1 件を返す");

    let dontmove = read_balloon_dontmove(&basis.source.ghost_kv, &basis.source.shell_kv, &[scope]);
    let title = basis.source.titles.title(scope).to_owned();
    if let Some(mut stored) = seat_state_mut::<DefaultPlacementBasis>(world, seat) {
        stored.balloon.windowpositions = basis.balloon.windowpositions;
    }
    let mut windows = spawn_scope_windows(world, seat, &p, &title, added.origin);
    let natives = standard_sizes(added.sizes);
    world
        .entity_mut(windows.char_window)
        .insert((natives.char, natives));
    world
        .entity_mut(windows.balloon_window)
        .insert(natives.balloon);
    record_settled(world, windows.char_window, settled);
    if let Some(&mark) = marks.get(&scope) {
        windows.default_char_pos = None;
        windows.remembered_adjacency = mark;
    }
    if let Some(mut gw) = seat_windows_mut(world, seat) {
        gw.add_scope(scope, windows);
    }
    if dontmove.contains(&(scope as u32))
        && let Some(mut ledger) = seat_state_mut::<BalloonLockLedger>(world, seat)
    {
        ledger.lock_descript(scope as u32);
    }
    begin_descript_osuwari(world, seat);
    sync_drag_writer(world);
    sync_balloon_drag_writer(world);

    let remembered = marks.contains_key(&scope);
    if !remembered {
        let saved = char_pos_to_origin_x(p.anchor, p.char_pos, p.char_size);
        persist_entries(world, seat, char_pos_entries(scope as u32, saved));
    }
    info!(
        event = "scope_added",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        origin = ?added.origin,
        remembered,
        char_x = p.char_pos.x,
        char_y = p.char_pos.y,
        "スコープの窓を足した"
    );
    Ok(windows)
}

fn warn_neighbor_skipped(
    world: &World,
    seat: GhostSeatId,
    scope: usize,
    neighbor: usize,
    reason: &'static str,
) {
    warn!(
        event = "scope_add_neighbor_skipped",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        neighbor,
        reason,
        "足す窓の連なりの出発点から、位置の読めない席の窓を外す"
    );
}

/// 席の 1 スコープの窓（キャラクターとバルーン）を片付け、標準の位置の材料と動かせない指定の帳簿から
/// そのスコープを外す。位置の記憶は消さない。窓が無ければ `false`。
pub fn remove_scope_windows(world: &mut World, seat: GhostSeatId, scope: usize) -> bool {
    let Some(gw) = seat_windows(world, seat) else {
        return false;
    };
    let (Some(char_window), Some(balloon_window)) =
        (gw.char_window(scope), gw.balloon_window(scope))
    else {
        return false;
    };
    world.despawn(balloon_window);
    world.despawn(char_window);
    if let Some(mut basis) = seat_state_mut::<DefaultPlacementBasis>(world, seat) {
        basis.balloon.windowpositions.remove(&scope);
    }
    if let Some(mut ledger) = seat_state_mut::<BalloonLockLedger>(world, seat) {
        ledger.forget_scope(scope as u32);
    }
    debug!(seat = %seat, scope, "スコープの窓を片付けた");
    true
}

#[cfg(test)]
#[path = "scope_add_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "scope_add_scenes_tests.rs"]
mod scenes_tests;

#[cfg(test)]
#[path = "scope_add_scaling_tests.rs"]
mod scaling_tests;
