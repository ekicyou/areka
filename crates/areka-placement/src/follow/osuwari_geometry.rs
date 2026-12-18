//! お座りの位置の幾何（基準のモニタ・基準の矩形・仮の矩形・2 つの点を重ねる式）。

use super::super::osuwari_args::{
    OriginX, OriginY, OsuwariArea, OsuwariSide, OsuwariSpec, TargetX, TargetY,
    resolved_target_origin,
};
use super::work_area::frame_containing;
use super::{MonitorFrame, MonitorId, PointPx, RectPx, SizePx};

/// 仮の矩形の厚さ（物理 px・拡大率を掛けない）。
pub const SIDE_THICKNESS_PX: i32 = 100;

/// 基準のモニタの控え。HMONITOR は表示の構成の変化で作り直されることがあるので、矩形と組で持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorKey {
    pub id: MonitorId,
    pub bounds: RectPx,
}

/// 基準のモニタの選び方（控えから選び直すか、点を含むモニタを選ぶか）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorChoice {
    /// 控えたモニタ。`center` は窓の今の中心。
    Kept {
        key: MonitorKey,
        center: PointPx,
    },
    At(PointPx),
}

/// 基準のモニタを選んだ段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorPick {
    SameHandle,
    SameBounds,
    ContainsCenter,
    PointInside,
    Primary,
}

/// 窓の左上からの合わせる点（基準位置とお座りの点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPoints {
    pub base: PointPx,
    pub osuwari: PointPx,
}

/// 基準のモニタを選ぶ。列が空なら `None`。
pub fn pick_monitor(
    frames: &[MonitorFrame],
    choice: MonitorChoice,
) -> Option<(MonitorFrame, MonitorPick)> {
    let found = match choice {
        MonitorChoice::Kept { key, center } => frames
            .iter()
            .find(|f| f.id == key.id)
            .map(|f| (*f, MonitorPick::SameHandle))
            .or_else(|| {
                frames
                    .iter()
                    .find(|f| f.bounds == key.bounds)
                    .map(|f| (*f, MonitorPick::SameBounds))
            })
            .or_else(|| {
                frame_containing(frames, center).map(|f| (*f, MonitorPick::ContainsCenter))
            }),
        MonitorChoice::At(point) => {
            frame_containing(frames, point).map(|f| (*f, MonitorPick::PointInside))
        }
    };
    found.or_else(|| {
        frames
            .iter()
            .find(|f| f.is_primary)
            .or_else(|| frames.first())
            .map(|f| (*f, MonitorPick::Primary))
    })
}

/// `--area=` の基準の矩形。
pub fn base_rect(frame: &MonitorFrame, area: OsuwariArea) -> RectPx {
    match area {
        OsuwariArea::WorkArea => frame.work_area,
        OsuwariArea::Desktop => frame.bounds,
    }
}

/// `--side=` の座る相手の矩形（基準そのものか、辺の外側の仮の矩形）。
pub fn side_rect(base: RectPx, side: OsuwariSide) -> RectPx {
    let t = SIDE_THICKNESS_PX;
    match side {
        OsuwariSide::Center => base,
        OsuwariSide::Bottom => RectPx {
            top: base.bottom,
            bottom: base.bottom.saturating_add(t),
            ..base
        },
        OsuwariSide::Top => RectPx {
            top: base.top.saturating_sub(t),
            bottom: base.top,
            ..base
        },
        OsuwariSide::Left => RectPx {
            left: base.left.saturating_sub(t),
            right: base.left,
            ..base
        },
        OsuwariSide::Right => RectPx {
            left: base.right,
            right: base.right.saturating_add(t),
            ..base
        },
    }
}

/// 相手の点 − 窓の点 + ずれ（軸ごと・物理 px）で窓の左上を求める。
pub fn default_position(
    target: RectPx,
    size: SizePx,
    points: WindowPoints,
    spec: &OsuwariSpec,
    offset_px: PointPx,
) -> PointPx {
    let target_origin = resolved_target_origin(spec);
    let target_x = match target_origin.x {
        TargetX::Left => target.left,
        TargetX::Right => target.right,
        TargetX::Center => midpoint(target.left, target.right),
    };
    let target_y = match target_origin.y {
        TargetY::Top => target.top,
        TargetY::Bottom => target.bottom,
        TargetY::Center => midpoint(target.top, target.bottom),
    };
    let window_x = match spec.origin.x {
        OriginX::Left => 0,
        OriginX::Right => size.w,
        OriginX::Center => size.w / 2,
        OriginX::Base => points.base.x,
        OriginX::Osuwari => points.osuwari.x,
    };
    let window_y = match spec.origin.y {
        OriginY::Top => 0,
        OriginY::Bottom => size.h,
        OriginY::Center => size.h / 2,
        OriginY::Base => points.base.y,
        OriginY::Osuwari => points.osuwari.y,
    };
    PointPx {
        x: target_x
            .saturating_sub(window_x)
            .saturating_add(offset_px.x),
        y: target_y
            .saturating_sub(window_y)
            .saturating_add(offset_px.y),
    }
}

fn midpoint(lo: i32, hi: i32) -> i32 {
    lo.saturating_add(hi.saturating_sub(lo) / 2)
}
