//! 席の表示倍率の設定（表示倍率・バルーンも連携する・連動の強制）と、その値の読み。

use std::collections::BTreeMap;
use std::path::Path;

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::*;
use tracing::{error, info, warn};

use crate::descript_window_keys::{BalloonSyncScale, read_balloon_syncscale};
use crate::persist::load_restored_state;
use crate::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name, seat_scope};
use crate::source::DescriptSource;

/// 席の表示倍率の設定（席の entity の Component）。
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct DisplayScaling {
    pub shell: DisplayZoom,
    pub balloon_sync: bool,
    pub forced: BalloonSyncScale,
}

/// 1 つのスコープのシェルとバルーンへ掛ける表示倍率。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeZooms {
    pub shell: DisplayZoom,
    pub balloon: DisplayZoom,
}

impl ScopeZooms {
    /// シェルもバルーンも 100%。
    pub const FULL: ScopeZooms = ScopeZooms {
        shell: DisplayZoom::FULL,
        balloon: DisplayZoom::FULL,
    };
}

/// 標準の位置を解いたときの元の大きさ（キャラクターの窓の Component）。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardSizes {
    pub char: NativeExtent,
    pub balloon: NativeExtent,
}

/// 起動の準備から窓を作る所まで運ぶ、席の表示倍率の設定とスコープごとの元の大きさ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayScalingSeed {
    pub scaling: DisplayScaling,
    pub natives: BTreeMap<usize, StandardSizes>,
}

impl DisplayScaling {
    /// そのスコープのシェルとバルーンへ掛ける表示倍率。
    pub fn zooms(&self, scope: u32) -> ScopeZooms {
        let balloon = if self.balloon_linked(scope) {
            self.shell
        } else {
            DisplayZoom::FULL
        };
        ScopeZooms {
            shell: self.shell,
            balloon,
        }
    }

    /// そのスコープのバルーンがシェルの倍率に連動するか（「バルーンも連携する」か連動の強制）。
    pub fn balloon_linked(&self, scope: u32) -> bool {
        self.balloon_sync || self.forced.is_synced(scope)
    }
}

impl Default for DisplayScaling {
    fn default() -> Self {
        DisplayScaling {
            shell: DisplayZoom::FULL,
            balloon_sync: true,
            forced: BalloonSyncScale::default(),
        }
    }
}

/// 表示倍率の書式の読み（2〜3 桁の半角の数字だけ・先頭の 0 なし・25〜400）。
pub fn parse_zoom(text: &str) -> Option<DisplayZoom> {
    let well_formed = (2..=3).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_digit())
        && !text.starts_with('0');
    if !well_formed {
        return None;
    }
    DisplayZoom::new(text.parse().ok()?)
}

/// 「バルーンも連携する」の書式の読み（`true`・`false` だけ）。
pub fn parse_balloon_sync(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// 記憶と descript から席の表示倍率の設定を読む（起動の前・採寸の前）。
pub(crate) fn load_display_scaling(ghost_root: &Path, src: &DescriptSource) -> DisplayScaling {
    display_scaling_from_entries(&load_restored_state(ghost_root), src)
}

/// 読んだ記憶の並びと descript から組む。読めない値は警告を残して既定にし、使う値を記録する。
pub(crate) fn display_scaling_from_entries(
    entries: &[(PersistKey, String)],
    src: &DescriptSource,
) -> DisplayScaling {
    let ghost = src.ghost_kv.get("name").map_or("", String::as_str);
    let defaults = DisplayScaling::default();
    let shell =
        read_entry(entries, PersistKey::DisplayZoom, ghost, parse_zoom).unwrap_or(defaults.shell);
    let balloon_sync = read_entry(entries, PersistKey::BalloonSync, ghost, parse_balloon_sync)
        .unwrap_or(defaults.balloon_sync);
    info!(
        target: "areka::placement::display_scaling",
        event = "display_scaling_loaded",
        ghost,
        shell = shell.percent(),
        balloon_sync,
        "ゴーストの表示倍率を読んだ"
    );
    DisplayScaling {
        shell,
        balloon_sync,
        forced: read_balloon_syncscale(&src.ghost_kv, &src.shell_kv),
    }
}

/// 鍵の値を読む。在るが読めない値は警告を残して `None`。
fn read_entry<T>(
    entries: &[(PersistKey, String)],
    key: PersistKey,
    ghost: &str,
    parse: fn(&str) -> Option<T>,
) -> Option<T> {
    let value = entries.iter().find(|(k, _)| *k == key)?.1.as_str();
    let parsed = parse(value);
    if parsed.is_none() {
        warn!(
            target: "areka::placement::display_scaling",
            event = "display_scaling_unusable",
            ghost,
            key = %key.to_canonical_key(),
            value,
            "覚えた表示倍率の値が読めないので既定にする"
        );
    }
    parsed
}

/// 窓を作った直後に、席へ設定を、窓へ採寸の元の大きさと標準の位置の材料を据える。
pub(crate) fn seed_display_scaling(world: &mut World, seat: GhostSeatId, seed: DisplayScalingSeed) {
    crate::seat_windows::put_seat_state(world, seat, seed.scaling);
    let Some(windows) = crate::seat_windows::seat_windows(world, seat).cloned() else {
        error!(
            target: "areka::placement::display_scaling",
            event = "display_scaling_seed_no_windows",
            seat = seat.get(),
            "席に窓が無いので元の大きさを据えられない"
        );
        return;
    };
    for (scope, sizes) in seed.natives {
        if let Some(char_window) = windows.char_window(scope) {
            world.entity_mut(char_window).insert((sizes.char, sizes));
        }
        if let Some(balloon_window) = windows.balloon_window(scope) {
            world.entity_mut(balloon_window).insert(sizes.balloon);
        }
    }
}

/// 席の表示倍率の設定。席に部品が無ければ error を残して既定。
pub fn seat_display_scaling(world: &World, seat: GhostSeatId) -> DisplayScaling {
    let found = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
        .and_then(|entity| world.get::<DisplayScaling>(entity));
    match found {
        Some(scaling) => scaling.clone(),
        None => {
            error!(
                target: "areka::placement::display_scaling",
                event = "display_scaling_missing",
                seat = seat.get(),
                ghost = seat_ghost_name(world, seat),
                "席に表示倍率の設定が無いので既定で計算する"
            );
            DisplayScaling::default()
        }
    }
}

/// キャラクターの窓のスコープのシェルに掛ける表示倍率（ずれの基準に添える値）。
///
/// 席とスコープの印が無い窓は警告を残して 100%。
pub fn char_window_zoom(world: &World, char_window: Entity) -> DisplayZoom {
    char_window_zooms(world, char_window).shell
}

/// キャラクターの窓のスコープのシェルとバルーンに掛ける表示倍率。
///
/// 席とスコープの印が無い窓は警告を残して 100%。
pub fn char_window_zooms(world: &World, char_window: Entity) -> ScopeZooms {
    match seat_scope(world, char_window) {
        Some((seat, scope)) => {
            // スコープの番号は窓の上限の内なので u32 に収まる。
            seat_display_scaling(world, seat).zooms(scope as u32)
        }
        None => {
            warn!(
                target: "areka::placement::display_scaling",
                event = "display_scaling_window_unseated",
                entity = ?char_window,
                "窓に席とスコープの印が無いので、表示倍率を 100% とする"
            );
            ScopeZooms::FULL
        }
    }
}

/// キャラクターの窓とバルーンの窓の元の大きさを、標準の位置の材料としてキャラクターの窓に書く。
///
/// どちらかの窓に元の大きさが無ければ（窓を作る所が据え損ねた）、error を残して材料を今のまま残す。
pub(crate) fn write_standard_sizes(world: &mut World, char_window: Entity, balloon_window: Entity) {
    let native = |entity| world.get::<NativeExtent>(entity).copied();
    let (Some(char), Some(balloon)) = (native(char_window), native(balloon_window)) else {
        error!(
            target: "areka::placement::display_scaling",
            event = "standard_sizes_unwritten",
            entity = ?char_window,
            "窓の元の大きさが無いので、標準の位置の材料を今のまま残す"
        );
        return;
    };
    world
        .entity_mut(char_window)
        .insert(StandardSizes { char, balloon });
}

#[cfg(test)]
#[path = "display_scaling_tests.rs"]
mod tests;
