//! 既定の位置への並べ直し。
//!
//! `\![execute,resetwindowpos]`・右クリックのメニューの「シェル位置初期化」・位置初期化の近道
//! （メニューと同じ `OnResetWindowPos` の往復を通る）の 3 つの入口が呼ぶ。位置の記憶が
//! 無いときに起動で並べるのと同じ配置の規則（[`resolve_placement_in`](super::resolver::resolve_placement_in)）を、**今表示している窓の
//! 大きさ**で 1 度解き、全スコープのキャラクターの窓をその位置へ書く。拡大率の値は読まない——
//! 今の大きさがすでに今の拡大率で描いた大きさなので、DPI でも将来の倍率でも構造的に追従する。
//!
//! 書込は起動の連鎖の確定と同じ 3 手——[`move_window_to`]（`MoveCue`・バルーンは今のずらしで
//! 付いて動く）→ 既定の位置を自分で記し、台本の印 `ScriptPlaced` を外す →
//! [`persist_unremembered_char_positions`] で記憶へ書く。確定と違い、並べた位置を面の `move` の
//! ずれの新しい元の位置にし（`rebase_shift`）、拡大率の後の詰め直しが寄せない窓として記す
//! （[`note_script_moved`]）。
//! `Anchored`・バルーンのずらし・吸い付きの設定は変えない（SSP 2.9.18 の実測 M9 と同じ）。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::WindowPos;
use wintf::ecs::window::monitor::Monitor;

use super::chain_finalize::ScriptPlaced;
use super::chain_realign::note_script_moved;
use super::config::{PlacementConfig, build_placement_config_layered};
use super::default_pos::DesktopAreas;
use super::diag::PlacementRoute;
use super::follow::MonitorSnapshot;
use super::follow::{
    OsuwariSeat, move_window_to, rebase_shift, rejudge_all_balloons, resit_osuwari,
};
use super::persist::persist_unremembered_char_positions;
use super::reseed::BalloonPlacementInputs;
use super::resolver::{ChainSeed, ScopeInput, ScopePlacement, SizePx, resolve_placement_in};
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_windows, seat_windows_mut};
use super::source::DescriptSource;
use super::spawn::GhostWindows;
use super::{primary_monitor, square_dpi, work_area_px};

/// 標準の位置の材料——窓の組の descript の値と走っているバルーンの配置の値。
///
/// 窓の組ごとに 1 つ。起動の準備とシェルの切り替えの後始末が同じ形で置き、バルーンの
/// 面が変わると面の `windowposition` の置き直し（`face_windowposition`）がその面の値へ入れ替える。
/// バルーンの切り替えは、作者の DPI が替わるとき新しいバルーンの値を入れる（areka-runtime の `finish_balloon`）。
/// 並べ直し（[`reset_window_positions`]）は descript の値から配置の設定を組んで読む。
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct DefaultPlacementBasis {
    pub source: DescriptSource,
    pub balloon: BalloonPlacementInputs,
    /// SHIORI リソースで答えた既定位置の値。鍵は descript と同じ綴り（`sakura.defaultx` など）で、空の値は入れない。
    pub shiori_kv: BTreeMap<String, String>,
}

impl DefaultPlacementBasis {
    /// 3 層（SHIORI＞シェル＞ゴースト）から配置の設定を組む。全部の道がこれを使う。
    pub fn placement_config(&self) -> PlacementConfig {
        build_placement_config_layered(
            &self.source.ghost_kv,
            &self.source.shell_kv,
            &self.shiori_kv,
        )
    }
}

/// 全スコープのキャラクターの窓を既定の位置へ並べ直し、記憶へ書く。並べ直した窓が 1 つでも
/// あれば `true`。
///
/// 材料（[`DefaultPlacementBasis`]・席の窓の正本・主モニタ）が無ければ
/// `warn!(event = "reset_window_pos_skipped")` を出して何もしない。窓の大きさが揃わない
/// スコープは同じ語の `warn!` で外し、残りで解く。
pub fn reset_window_positions(world: &mut World, seat: GhostSeatId) -> bool {
    let ghost = seat_ghost_name(world, seat).to_owned();
    let skipped = |reason: &str| {
        warn!(
            event = "reset_window_pos_skipped",
            seat = %seat,
            ghost = ghost.as_str(),
            reason, "並べ直しの材料が無いので何もしない"
        );
        false
    };
    // キャラクターの窓の位置（P1〜P4）はバルーンの欄を読まないので、材料の 3 層だけで組む。
    let Some(cfg) = seat_state::<DefaultPlacementBasis>(world, seat)
        .map(DefaultPlacementBasis::placement_config)
    else {
        return skipped("no_default_basis");
    };
    let (ghost_windows, placements) =
        match solve_seat_placements(world, seat, &cfg, "reset_window_pos_skipped") {
            Ok(solved) => solved,
            Err(reason) => return skipped(reason),
        };

    let mut moved = false;
    for p in placements {
        let Some(char_window) = ghost_windows.char_window(p.scope) else {
            continue;
        };
        if world.get::<OsuwariSeat>(char_window).is_some() {
            moved |= resit_osuwari(world, char_window, true, PlacementRoute::MoveCue);
            continue;
        }
        let from = world.get::<WindowPos>(char_window).and_then(|w| w.position);
        if !move_window_to(world, char_window, p.char_pos.x, p.char_pos.y) {
            continue;
        }
        // 並べた位置が面の `move` のずれの新しい元の位置（ずれは毎フレームの相がこの上へ当て直す）。
        rebase_shift(world, char_window);
        if let Some(mut gw) = seat_windows_mut(world, seat) {
            gw.set_default_char_pos(p.scope, p.char_pos);
        }
        // 既定へ戻した窓は台本の置いた窓ではない（起動の確定と記憶の判定が印を読む）。
        world.entity_mut(char_window).remove::<ScriptPlaced>();
        // ただし台本の指示で置いた窓なので、拡大率の後の詰め直しはこの窓を寄せない。
        note_script_moved(world, char_window);
        info!(
            event = "reset_window_pos",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope = p.scope,
            from_x = from.map(|f| f.x),
            from_y = from.map(|f| f.y),
            to_x = p.char_pos.x,
            to_y = p.char_pos.y,
            "キャラクターの窓を既定の位置へ並べ直した"
        );
        moved = true;
    }
    // 先に書いたスコープのバルーンは後から書いた窓を知らずに判定したので、全窓を書き終えた今の位置で判定し直す。
    rejudge_all_balloons(world, seat);
    persist_unremembered_char_positions(world, seat);
    moved
}

/// 席の窓を今の大きさで、全モニタの入口（準備と同じ規則）から解く。
///
/// 窓の正本か主モニタが無ければその理由を返す。窓の大きさが揃わないスコープは
/// `skip_event` の `warn!` で外し、残りで解く。
pub(crate) fn solve_seat_placements(
    world: &mut World,
    seat: GhostSeatId,
    cfg: &PlacementConfig,
    skip_event: &'static str,
) -> Result<(GhostWindows, Vec<ScopePlacement>), &'static str> {
    let Some(ghost_windows) = seat_windows(world, seat).cloned() else {
        return Err("no_ghost_windows");
    };
    let monitors: Vec<Monitor> = world.query::<&Monitor>().iter(world).cloned().collect();
    let Some(primary) = primary_monitor(&monitors) else {
        return Err("no_primary_monitor");
    };
    let areas = DesktopAreas {
        primary: work_area_px(primary),
        monitors: MonitorSnapshot::from_monitors(&monitors),
    };
    let primary_dpi = square_dpi(primary.dpi);

    let size_of = |entity: Option<Entity>| {
        let size = world.get::<WindowPos>(entity?)?.size?;
        Some(SizePx {
            w: size.width,
            h: size.height,
        })
    };
    let mut inputs = Vec::new();
    for scope in ghost_windows.scopes() {
        let char_size = size_of(ghost_windows.char_window(scope));
        let balloon_size = size_of(ghost_windows.balloon_window(scope));
        let (Some(char_size), Some(balloon_size)) = (char_size, balloon_size) else {
            warn!(
                event = skip_event,
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                reason = "no_window_size",
                "窓の大きさが揃わないスコープを外して解く"
            );
            continue;
        };
        inputs.push(ScopeInput {
            scope,
            char_size,
            balloon_size,
        });
    }
    let placements = resolve_placement_in(cfg, &areas, &inputs, primary_dpi, ChainSeed::default());
    Ok((ghost_windows, placements))
}

#[cfg(test)]
#[path = "reset_pos_tests.rs"]
pub(crate) mod reset_pos_tests;
