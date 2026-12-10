//! 既定位置（`defaultx`／`defaulty`／`defaultleft`／`defaulttop`）の値の型・書式の読み・軸の解き。

use std::collections::BTreeMap;

use tracing::warn;
use wintf::ecs::window::monitor::Monitor;

use crate::follow::{MonitorSnapshot, work_area_for_window};
use crate::resolver::RectPx;

/// 既定位置の値の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultCoord {
    /// 画面の座標（負の値も取る）。
    Screen(i32),
    /// 遠い端（X は右端・Y は下端）からの距離。
    FromFarEdge(i32),
}

/// 窓のどこを既定位置に合わせるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// 基準点（X は窓の幅の中央・Y は窓の下端）。
    BasePoint,
    /// 窓の端（X は左端・Y は上端）。
    Edge,
}

/// 既定位置 1 つ（表記と値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultPos {
    pub mark: Mark,
    pub coord: DefaultCoord,
}

/// 解く軸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

/// 既定位置の書式を読む。`--N` は負の座標・`-N`（`-0` を含む）は遠い端からの距離・`N`（先頭の `+` 可）は画面の座標。
pub fn parse_default_coord(raw: &str) -> Option<DefaultCoord> {
    fn digits(s: &str) -> Option<i32> {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())?
    }
    if let Some(rest) = raw.strip_prefix("--") {
        return digits(rest).map(|n| DefaultCoord::Screen(-n));
    }
    if let Some(rest) = raw.strip_prefix('-') {
        return digits(rest).map(DefaultCoord::FromFarEdge);
    }
    let rest = raw.strip_prefix('+').unwrap_or(raw);
    digits(rest).map(DefaultCoord::Screen)
}

// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.defaulttop_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.defaulttop_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.defaulttop_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.defaulttop_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.defaulttop_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.defaultx_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.defaulty_2cY_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.defaultleft_2cX_5ea7_6a19:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.defaulttop_2cY_5ea7_6a19:1

/// 既定位置を探す 3 層の KV。
pub struct Layers<'a> {
    pub shiori: &'a BTreeMap<String, String>,
    pub shell: &'a BTreeMap<String, String>,
    pub ghost: &'a BTreeMap<String, String>,
}

/// 層と接頭辞と表記をまたいで既定位置を 1 つ選ぶ。
///
/// 層（SHIORI → シェル → ゴースト）が外・接頭辞（正典 → 別名）が中・表記（基準点 → 窓の端）が内。
/// 読めない候補は `warn!` を 1 行出して飛ばす。SHIORI の空の値は答えなしとして黙って飛ばす。
pub fn cascade(layers: &Layers<'_>, scope: usize, axis: Axis) -> Option<DefaultPos> {
    let marks = match axis {
        Axis::X => [("defaultx", Mark::BasePoint), ("defaultleft", Mark::Edge)],
        Axis::Y => [("defaulty", Mark::BasePoint), ("defaulttop", Mark::Edge)],
    };
    let (canon, alias) = crate::config::scope_prefixes(scope);
    let prefixes = [Some(canon.as_str()), alias];
    let order = [
        ("shiori", layers.shiori),
        ("shell", layers.shell),
        ("ghost", layers.ghost),
    ];
    for (layer, kv) in order {
        for prefix in prefixes.into_iter().flatten() {
            for (suffix, mark) in marks {
                let key = format!("{prefix}{suffix}");
                let Some(value) = kv.get(&key) else { continue };
                if layer == "shiori" && value.is_empty() {
                    continue;
                }
                match parse_default_coord(value) {
                    Some(coord) => return Some(DefaultPos { mark, coord }),
                    None => warn!(
                        scope,
                        key = key.as_str(),
                        value = value.as_str(),
                        layer,
                        "既定位置の値を読めない（次の候補へ）"
                    ),
                }
            }
        }
    }
    None
}

/// 窓の左上（1 軸）を解く。`size` は窓の幅か高さ、`far_edge` は主の作業領域の右端か下端。DPI は受けない。
pub fn resolve_axis(axis: Axis, pos: DefaultPos, size: i32, far_edge: i32) -> i32 {
    let anchor = match (axis, pos.mark) {
        (Axis::X, Mark::BasePoint) => size / 2,
        (Axis::Y, Mark::BasePoint) => size,
        (_, Mark::Edge) => 0,
    };
    match pos.coord {
        DefaultCoord::Screen(v) => v.saturating_sub(anchor),
        DefaultCoord::FromFarEdge(d) => {
            far_edge
                .saturating_sub(d)
                .saturating_sub(match (axis, pos.mark) {
                    (Axis::X, Mark::BasePoint) => size / 2,
                    _ => size,
                })
        }
    }
}

/// 収める先の候補になる作業領域（主と全モニタ・物理 px）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopAreas {
    pub primary: RectPx,
    pub monitors: MonitorSnapshot,
}

impl DesktopAreas {
    /// 作業領域 1 枚だけの構成。
    pub fn single(work_area: RectPx) -> Self {
        Self {
            primary: work_area,
            monitors: MonitorSnapshot {
                work_areas: vec![work_area],
            },
        }
    }

    /// モニタの一覧から組む。モニタが 0 枚なら `None`。
    pub fn from_monitors(monitors: &[Monitor]) -> Option<Self> {
        let primary = crate::work_area_px(crate::primary_monitor(monitors)?);
        Some(Self {
            primary,
            monitors: MonitorSnapshot::from_monitors(monitors),
        })
    }

    /// 窓の収める先の作業領域。`far_edge_axes` は (X, Y) が遠い端からの距離で決まったか。
    pub fn area_for(&self, window: RectPx, far_edge_axes: (bool, bool)) -> RectPx {
        let centre = |lo: i32, hi: i32| ((lo as i64 + hi as i64) / 2) as i32;
        // `-0` puts the centre exactly on the primary's far edge, which the half-open rule would hand to the next monitor.
        let inside = |c: i32, lo: i32, hi: i32| c.min(hi.saturating_sub(1)).max(lo);
        let mut cx = centre(window.left, window.right);
        let mut cy = centre(window.top, window.bottom);
        if far_edge_axes.0 {
            cx = inside(cx, self.primary.left, self.primary.right);
        }
        if far_edge_axes.1 {
            cy = inside(cy, self.primary.top, self.primary.bottom);
        }
        let point = RectPx {
            left: cx,
            top: cy,
            right: cx,
            bottom: cy,
        };
        work_area_for_window(&self.monitors, point).unwrap_or(self.primary)
    }
}

#[cfg(test)]
#[path = "default_pos_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "default_pos_cascade_tests.rs"]
mod cascade_tests;

#[cfg(test)]
#[path = "default_pos_areas_tests.rs"]
mod areas_tests;
