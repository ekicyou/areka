//! 既定位置（`defaultx`／`defaulty`／`defaultleft`／`defaulttop`）の値の型・書式の読み・軸の解き。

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

#[cfg(test)]
#[path = "default_pos_tests.rs"]
mod tests;
