//! お座りの位置の幾何（基準のモニタ・基準の矩形・仮の矩形・2 つの点を重ねる式）。

use std::cmp::Reverse;

use super::super::osuwari_args::{
    Margin, OriginX, OriginY, OsuwariArea, OsuwariSide, OsuwariSpec, OsuwariTarget, TargetX,
    TargetY, resolved_target_origin,
};
use super::super::resolver::{clamp_axis, virtual_desktop_union};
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
    /// 窓の今の矩形。中心が入るモニタ、どこにも入らなければ重なる面積がいちばん大きいモニタ。
    OfWindow(RectPx),
    /// 相手の矩形と重なる面積がいちばん大きいモニタ（重なりが無ければ中心からいちばん近いモニタ）。
    OfTarget(RectPx),
}

/// 基準のモニタを選んだ段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorPick {
    SameHandle,
    SameBounds,
    ContainsCenter,
    PointInside,
    Overlaps,
    OfTarget,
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
        MonitorChoice::OfWindow(window) => frame_containing(frames, center_of(window))
            .map(|f| (*f, MonitorPick::PointInside))
            .or_else(|| {
                frame_of_target(frames, window)
                    .filter(|f| overlap(f.bounds, window) > 0)
                    .map(|f| (*f, MonitorPick::Overlaps))
            }),
        MonitorChoice::OfTarget(target) => {
            frame_of_target(frames, target).map(|f| (*f, MonitorPick::OfTarget))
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

fn frame_of_target(frames: &[MonitorFrame], target: RectPx) -> Option<&MonitorFrame> {
    let center = center_of(target);
    let gap = |v: i32, lo: i32, hi: i32| i128::from(v) - i128::from(clamp_axis(v, lo, hi));
    frames.iter().min_by_key(|f| {
        let b = f.bounds;
        let dx = gap(center.x, b.left, b.right);
        let dy = gap(center.y, b.top, b.bottom);
        (Reverse(overlap(b, target)), dx * dx + dy * dy)
    })
}

pub(super) fn center_of(r: RectPx) -> PointPx {
    PointPx {
        x: r.left.midpoint(r.right),
        y: r.top.midpoint(r.bottom),
    }
}

/// 2 つの矩形が重なる面積。
fn overlap(a: RectPx, b: RectPx) -> i128 {
    let w = i128::from(a.right.min(b.right)) - i128::from(a.left.max(b.left));
    let h = i128::from(a.bottom.min(b.bottom)) - i128::from(a.top.max(b.top));
    w.max(0) * h.max(0)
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

/// 原寸の点を窓の大きさへ写す（四捨五入）。`mirrored` なら反対の端から測る。`native_len` が 0 なら 0。
pub fn scale_point(native: i32, native_len: u32, len: i32, mirrored: bool) -> i32 {
    if native_len == 0 {
        return 0;
    }
    let den = i128::from(native_len) * 2;
    let num = i128::from(native) * i128::from(len) * 2;
    let scaled = (num + num.signum() * i128::from(native_len)) / den;
    let at = if mirrored {
        i128::from(len) - scaled
    } else {
        scaled
    };
    at.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

fn midpoint(lo: i32, hi: i32) -> i32 {
    lo.saturating_add(hi.saturating_sub(lo) / 2)
}

/// 動かせる範囲の中の比率（offset ÷ range・0 ≤ offset ≤ range・range > 0）。小数を使わず整数の組で持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisRatio {
    pub offset: i32,
    pub range: i32,
}

/// 向きごとの覚えた比率。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AxisRatios {
    pub x: Option<AxisRatio>,
    pub y: Option<AxisRatio>,
}

/// お座りの 1 回の計算の原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatCause {
    Resit,
    /// 動かされた位置 `raw`。`remember` が偽なら比率を覚え直さない。
    Moved {
        raw: PointPx,
        remember: bool,
    },
}

/// 見切れの状態（相手の窓か矩形が変わったら、呼び手が `Clear` に戻す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipState {
    #[default]
    Clear,
    /// 見切れた。`dpi` は最初に見切れたときのキャラクターの窓の DPI。
    Clipped { dpi: u32 },
    /// 見切れた後、違う DPI で収まって相手へ戻った。
    Returned { clipped_dpi: u32 },
    /// 相手と基準の行き来を止めている。
    Held,
}

/// 相手の窓と基準の矩形のどちらに座ったか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatedOn {
    Target,
    Base,
}

/// お座りの 1 回の計算の入力。
#[derive(Debug, Clone, Copy)]
pub struct SeatInput<'a> {
    pub frames: &'a [MonitorFrame],
    pub monitor: MonitorChoice,
    /// 相手の窓の矩形（相手が無ければ `None`）。
    pub target: Option<RectPx>,
    pub size: SizePx,
    pub points: WindowPoints,
    pub spec: &'a OsuwariSpec,
    /// 物理 px。
    pub offset_px: PointPx,
    pub ratio: AxisRatios,
    pub last_placed: Option<PointPx>,
    /// 前の計算の後の見切れの状態。
    pub clip: ClipState,
    /// キャラクターの窓の DPI（分からなければ 0）。
    pub window_dpi: u32,
}

/// お座りの 1 回の計算の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatOutcome {
    pub position: PointPx,
    pub monitor: MonitorKey,
    pub pick: MonitorPick,
    pub target: RectPx,
    /// 覚え直した分を含む計算の後の比率。
    pub ratio: AxisRatios,
    pub seated: SeatedOn,
    /// 計算の後の見切れの状態。
    pub clip: ClipState,
}

/// お座りの計算を断った理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatRefusal {
    NoMonitor,
    NonPositiveSize,
}

fn axis_range(lo: i32, hi: i32, len: i32) -> i32 {
    hi.saturating_sub(lo).saturating_sub(len)
}

/// 動かした窓の 1 軸を求める（範囲が正なら相手の中へ収める）。
pub fn moved_axis(
    raw: i32,
    lo: i32,
    hi: i32,
    len: i32,
    default: i32,
    remembered: Option<AxisRatio>,
) -> i32 {
    let range = axis_range(lo, hi, len);
    if range > 0 {
        raw.clamp(lo, lo.saturating_add(range))
    } else if remembered.is_some() {
        lo
    } else {
        default
    }
}

/// 覚えた比率の 1 軸を新しい範囲の位置へ写す（四捨五入・範囲が 0 以下なら左端／上端）。
pub fn ratio_axis(lo: i32, hi: i32, len: i32, ratio: AxisRatio) -> i32 {
    let range = axis_range(lo, hi, len);
    if range <= 0 || ratio.range <= 0 {
        return lo;
    }
    let offset = i64::from(ratio.offset.clamp(0, ratio.range));
    let (new_range, old_range) = (i64::from(range), i64::from(ratio.range));
    let rounded = (offset * new_range * 2 + old_range) / (old_range * 2);
    lo.saturating_add(i32::try_from(rounded).unwrap_or(range))
}

/// 位置から動かせる範囲の中の比率を作る。範囲が 0 以下なら `None`。
pub fn ratio_of(pos: i32, lo: i32, hi: i32, len: i32) -> Option<AxisRatio> {
    let range = axis_range(lo, hi, len);
    (range > 0).then(|| AxisRatio {
        offset: pos.saturating_sub(lo).clamp(0, range),
        range,
    })
}

/// 見切れか（全モニタを囲む矩形を `margin` だけ外へ広げて、窓の全体が収まるかを見る）。
pub fn is_clipped(frames: &[MonitorFrame], at: PointPx, size: SizePx, margin: Margin) -> bool {
    let bounds: Vec<RectPx> = frames.iter().map(|f| f.bounds).collect();
    virtual_desktop_union(&bounds).is_none_or(|all| {
        at.x < all.left.saturating_sub(margin.left)
            || at.y < all.top.saturating_sub(margin.top)
            || at.x.saturating_add(size.w) > all.right.saturating_add(margin.right)
            || at.y.saturating_add(size.h) > all.bottom.saturating_add(margin.bottom)
    })
}

fn next_clip(state: ClipState, seated: SeatedOn, window_dpi: u32) -> ClipState {
    match (state, seated) {
        (ClipState::Held, _) => ClipState::Held,
        (ClipState::Returned { clipped_dpi }, SeatedOn::Base) if clipped_dpi == window_dpi => {
            ClipState::Held
        }
        (ClipState::Clipped { .. }, SeatedOn::Base) => state,
        (_, SeatedOn::Base) => ClipState::Clipped { dpi: window_dpi },
        (
            ClipState::Clipped { dpi: clipped_dpi } | ClipState::Returned { clipped_dpi },
            SeatedOn::Target,
        ) if clipped_dpi != window_dpi => ClipState::Returned { clipped_dpi },
        (_, SeatedOn::Target) => ClipState::Clear,
    }
}

/// お座りの 1 回の計算。相手に座ると見切れるなら基準の矩形で 1 回だけ求め直す。
/// 行き来を止めている間は、見切れを調べずに基準の矩形に座る。
/// モニタが無いか大きさが 0 以下なら断る。
pub fn seat_position(input: &SeatInput<'_>, cause: SeatCause) -> Result<SeatOutcome, SeatRefusal> {
    let (frame, pick) = pick_monitor(input.frames, input.monitor).ok_or(SeatRefusal::NoMonitor)?;
    let size = input.size;
    if size.w <= 0 || size.h <= 0 {
        return Err(SeatRefusal::NonPositiveSize);
    }
    let spec = input.spec;
    let wanted = input.target.filter(|_| spec.target != OsuwariTarget::Fix);
    let on_target = wanted
        .filter(|_| input.clip != ClipState::Held)
        .map(|target| (target, seat_in(input, target, cause)))
        .filter(|(_, (at, _))| spec.noclip || !is_clipped(input.frames, *at, size, spec.margin));
    let seated = if on_target.is_some() {
        SeatedOn::Target
    } else {
        SeatedOn::Base
    };
    let clip = wanted.map_or(ClipState::Clear, |_| {
        next_clip(input.clip, seated, input.window_dpi)
    });
    let (target, (position, ratio)) = on_target.unwrap_or_else(|| {
        let base = side_rect(base_rect(&frame, spec.area), spec.side);
        (base, seat_in(input, base, cause))
    });
    Ok(SeatOutcome {
        position,
        monitor: MonitorKey {
            id: frame.id,
            bounds: frame.bounds,
        },
        pick,
        target,
        ratio,
        seated,
        clip,
    })
}

/// 座る矩形 1 つの中の位置と、計算の後の比率。
fn seat_in(input: &SeatInput<'_>, target: RectPx, cause: SeatCause) -> (PointPx, AxisRatios) {
    let (spec, size) = (input.spec, input.size);
    let default = default_position(target, size, input.points, spec, input.offset_px);
    let mut ratio = input.ratio;
    let position = match cause {
        SeatCause::Resit => PointPx {
            x: ratio.x.map_or(default.x, |r| {
                ratio_axis(target.left, target.right, size.w, r)
            }),
            y: ratio.y.map_or(default.y, |r| {
                ratio_axis(target.top, target.bottom, size.h, r)
            }),
        },
        SeatCause::Moved { raw, remember } => {
            let x = if spec.xmove {
                moved_axis(raw.x, target.left, target.right, size.w, default.x, ratio.x)
            } else {
                default.x
            };
            let y = if spec.ymove {
                moved_axis(raw.y, target.top, target.bottom, size.h, default.y, ratio.y)
            } else {
                default.y
            };
            let position = PointPx { x, y };
            if remember && input.last_placed != Some(position) {
                if spec.xmove {
                    ratio.x = ratio_of(x, target.left, target.right, size.w).or(ratio.x);
                }
                if spec.ymove {
                    ratio.y = ratio_of(y, target.top, target.bottom, size.h).or(ratio.y);
                }
            }
            position
        }
    };
    (position, ratio)
}
