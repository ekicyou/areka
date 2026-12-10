//! SHIORI の既定位置の値の預かりと、材料への合流・最初に見せる前の置き直し。
//!
//! 起動の先読みの答えは窓より先に届くことがあるので、席の状態（[`PendingShioriDefaults`]）に
//! 預かり、窓と材料が揃ったフレームで [`apply_pending`] が材料（[`DefaultPlacementBasis`]）の
//! `shiori_kv` へ入れる。まだどの窓も絵を出していなければ、既定の位置のままの窓だけを新しい
//! 位置へ置き直す。記憶の書き込みと台本の印は触らない（起動の確定が後で書く）。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use tracing::{info, warn};

use crate::follow::{move_window_to, rejudge_all_balloons};
use crate::reset_pos::{DefaultPlacementBasis, solve_seat_placements};
use crate::seat::{GhostSeatId, seat_ghost_name};
use crate::seat_windows::{
    put_seat_state, seat_state, seat_state_mut, seat_windows, seat_windows_mut, take_seat_state,
};

/// 席に預かった、まだ材料へ入れていない SHIORI の既定位置の値（鍵は descript と同じ綴り）。
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct PendingShioriDefaults(pub BTreeMap<String, String>);

/// 既定位置の 4 語。
pub const DEFAULT_POSITION_WORDS: [&str; 4] = ["defaultx", "defaulty", "defaultleft", "defaulttop"];

const SAKURA_KEYS: [&str; 4] = [
    "sakura.defaultx",
    "sakura.defaulty",
    "sakura.defaultleft",
    "sakura.defaulttop",
];
const KERO_KEYS: [&str; 4] = [
    "kero.defaultx",
    "kero.defaulty",
    "kero.defaultleft",
    "kero.defaulttop",
];

/// SHIORI へ聞く既定位置の語 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryKey {
    /// `sakura.`／`kero.` の固定の名前。
    Fixed(&'static str),
    /// `char{n}.<word>`。
    Numbered(usize, &'static str),
}

impl QueryKey {
    /// descript と同じ綴りの鍵（`shiori_kv` の鍵）。
    pub fn key(&self) -> String {
        match *self {
            QueryKey::Fixed(name) => name.to_owned(),
            QueryKey::Numbered(scope, word) => format!("char{scope}.{word}"),
        }
    }
}

/// スコープの並びから照会の語の一覧を作る（0 は `sakura.`・`char0.`、1 は `kero.`・`char1.`、2 以上は `char{n}.`）。
pub fn query_keys(scopes: impl IntoIterator<Item = usize>) -> Vec<QueryKey> {
    let mut keys = Vec::new();
    for scope in scopes {
        let fixed = match scope {
            0 => Some(&SAKURA_KEYS),
            1 => Some(&KERO_KEYS),
            _ => None,
        };
        if let Some(fixed) = fixed {
            keys.extend(fixed.iter().map(|&name| QueryKey::Fixed(name)));
        }
        keys.extend(
            DEFAULT_POSITION_WORDS
                .iter()
                .map(|&word| QueryKey::Numbered(scope, word)),
        );
    }
    keys
}

fn non_empty(values: impl IntoIterator<Item = (String, String)>) -> BTreeMap<String, String> {
    values.into_iter().filter(|(_, v)| !v.is_empty()).collect()
}

/// 空の値を除いて席に預ける（窓や材料が無くてもよい・前の預かりは置き換わる）。
pub fn stash(world: &mut World, seat: GhostSeatId, values: Vec<(String, String)>) {
    put_seat_state(world, seat, PendingShioriDefaults(non_empty(values)));
}

/// 照会の答え（その時点の全部）で材料の `shiori_kv` を置き換える。窓は動かさない。
pub fn replace(world: &mut World, seat: GhostSeatId, values: BTreeMap<String, String>) {
    let values = non_empty(values);
    match seat_state_mut::<DefaultPlacementBasis>(world, seat) {
        Some(mut basis) => {
            if basis.shiori_kv != values {
                basis.shiori_kv = values;
            }
        }
        None => warn!(
            event = "shiori_default_positions_skipped",
            seat = %seat,
            reason = "no_default_basis",
            "材料が無いので SHIORI の既定位置の値を入れられない"
        ),
    }
}

/// 預かりと材料と窓の一式が揃っていれば、預かりを材料へ入れる。材料が変わったら `true`。
///
/// どの窓もまだ絵を出していない（`shown` が全スコープで偽）ときだけ、準備と同じ規則で全スコープを
/// 解き直し、既定の位置のままの窓を動かして既定の位置を書き直す。記憶から置いた窓は動かさない。
pub fn apply_pending(world: &mut World, seat: GhostSeatId, shown: &dyn Fn(usize) -> bool) -> bool {
    if seat_state::<PendingShioriDefaults>(world, seat).is_none()
        || seat_state::<DefaultPlacementBasis>(world, seat).is_none()
        || seat_windows(world, seat).is_none()
    {
        return false;
    }
    let Some(PendingShioriDefaults(values)) = take_seat_state(world, seat) else {
        return false;
    };
    let applied = values.len();
    let cfg = {
        let Some(mut basis) = seat_state_mut::<DefaultPlacementBasis>(world, seat) else {
            return false;
        };
        if basis.shiori_kv == values {
            return false;
        }
        basis.shiori_kv = values;
        basis.placement_config()
    };

    let any_shown = seat_windows(world, seat).is_none_or(|gw| gw.scopes().any(shown));
    let mut moved = 0usize;
    if !any_shown {
        match solve_seat_placements(world, seat, &cfg, "shiori_default_positions_skipped") {
            Ok((ghost_windows, placements)) => {
                for p in placements {
                    let Some(current) = ghost_windows.default_char_pos(p.scope) else {
                        continue;
                    };
                    let Some(char_window) = ghost_windows.char_window(p.scope) else {
                        continue;
                    };
                    if current == p.char_pos
                        || !move_window_to(world, char_window, p.char_pos.x, p.char_pos.y)
                    {
                        continue;
                    }
                    if let Some(mut gw) = seat_windows_mut(world, seat) {
                        gw.set_default_char_pos(p.scope, p.char_pos);
                    }
                    moved += 1;
                }
                if moved > 0 {
                    rejudge_all_balloons(world, seat);
                }
            }
            Err(reason) => warn!(
                event = "shiori_default_positions_skipped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                reason,
                "解く材料が無いので窓を置き直さない（値は材料へ入れた）"
            ),
        }
    }
    info!(
        event = "shiori_default_positions",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        applied,
        moved,
        "SHIORI の既定位置の値を材料へ入れた"
    );
    true
}

#[cfg(test)]
#[path = "shiori_defaults_tests.rs"]
mod tests;
