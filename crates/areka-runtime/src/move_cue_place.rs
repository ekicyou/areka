//! `\![move]` の UI スレッドでの適用。
//!
//! 基準を World から解いて [`BaseFrame`] にし、純粋な計算（[`compute_move_target`]）で吸い付きの
//! 前の位置を求め、対象の窓の [`Anchored`] で振り分け口（[`place_anchored`]）に通してから
//! [`move_window_to`] で書く。位置の記憶・`Anchored`・既定の位置・バルーンのずらしは変えない
//! （バルーンは今のずらしで付いて動く）。ほかに、窓へ `ScriptPlaced` を付け、組の相手を連れ動かし、
//! 絶対の位置へ書いた軸の面の `move` のずれを当て直す。
//!
//! どの失敗も panic せずトークを止めない: 動かせないときは `move_skipped`、基準を置き換えたときは
//! `move_frame_substituted`、`Anchored` が無いときは `move_anchor_missing` の `warn!` を残す。

use bevy_ecs::prelude::{Entity, World};
use tracing::{info, warn};
use wintf::ecs::WindowPos;
use wintf::ecs::window::monitor::Monitor;

use areka_emo_compose::ScaleRatio;

use super::geometry::{BaseFrame, FrameNote, canon_basepos, compute_move_target};
use super::{AxisSpec, MoveBase, MoveDirective, RefPoint, other_ghost};
use areka_placement::chain_finalize::ScriptPlaced;
use areka_placement::follow::{
    Anchored, MonitorSnapshot, PlaceCause, SeatCommit, StickyStep, commit_osuwari_move,
    follow_sticky_move, log_sticky_ignored, move_window_to, place_anchored, rebase_shift_axes,
    work_area_for_window,
};
use areka_placement::resolver::{Anchor, PointPx, RectPx, SizePx};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_placement::{primary_monitor, work_area_px};

/// 窓の今の矩形（位置と正の大きさが揃うときだけ）。
fn window_rect(world: &World, seat: GhostSeatId, scope: u32) -> Option<RectPx> {
    let gw = seat_windows(world, seat)?;
    let wp = world.get::<WindowPos>(gw.char_window(scope as usize)?)?;
    let (p, s) = (wp.position?, wp.size?);
    (s.width > 0 && s.height > 0).then(|| RectPx {
        left: p.x,
        top: p.y,
        right: p.x.saturating_add(s.width),
        bottom: p.y.saturating_add(s.height),
    })
}

fn window_frame(rect: RectPx) -> BaseFrame {
    BaseFrame::Window {
        rect,
        basepos: canon_basepos(rect),
    }
}

/// `screen`: 動かす窓の中心のモニタ（外れたら最近傍）の作業領域。
fn screen_frame(world: &World, target: RectPx) -> Result<BaseFrame, MoveSkip> {
    world
        .get_resource::<MonitorSnapshot>()
        .and_then(|snap| work_area_for_window(snap, target))
        .map(BaseFrame::Area)
        .ok_or(MoveSkip::NoWorkArea)
}

/// 基準の枠を解く。`base` は [`other_ghost::base_seat`] で `base_seat` の席のものへ解いた基準。
fn resolve_frame(
    world: &mut World,
    base_seat: GhostSeatId,
    base: &MoveBase,
    directive: &MoveDirective,
    target: RectPx,
    notes: &mut Vec<FrameNote>,
) -> Result<BaseFrame, MoveSkip> {
    match *base {
        MoveBase::Scope(n) => match window_rect(world, base_seat, n) {
            Some(rect) => Ok(window_frame(rect)),
            None => {
                // 基準の窓が無い → screen へ倒す。
                if directive.x != AxisSpec::Fix || directive.y != AxisSpec::Fix {
                    notes.push(FrameNote::MissingBaseScope { scope: n });
                }
                screen_frame(world, target)
            }
        },
        MoveBase::Me => Ok(window_frame(target)),
        MoveBase::Screen => screen_frame(world, target),
        MoveBase::PrimaryScreen => {
            let monitors: Vec<Monitor> = world.query::<&Monitor>().iter(world).cloned().collect();
            let primary = primary_monitor(&monitors).ok_or(MoveSkip::NoPrimaryMonitor)?;
            Ok(BaseFrame::Area(work_area_px(primary)))
        }
        MoveBase::Global => Ok(BaseFrame::Origin),
        MoveBase::OtherGhost { .. } => Err(MoveSkip::OtherGhostBase),
    }
}

fn log_substitutions(scope: u32, notes: &[FrameNote]) {
    for note in notes {
        warn!(
            event = "move_frame_substituted",
            scope,
            ?note,
            "\\![move] の基準を置き換えた"
        );
    }
}

/// `\![move]` を当てなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveSkip {
    NoGhostWindows,
    NoTargetWindow,
    NoTargetPosition,
    NoWorkArea,
    NoPrimaryMonitor,
    OtherGhostBase,
    WriteRefused,
}

impl MoveSkip {
    /// `move_skipped` の `reason` の欄の値。
    pub fn reason(self) -> &'static str {
        match self {
            Self::NoGhostWindows => "no_ghost_windows",
            Self::NoTargetWindow => "no_target_window",
            Self::NoTargetPosition => "no_target_position",
            Self::NoWorkArea => "no_work_area",
            Self::NoPrimaryMonitor => "no_primary_monitor",
            Self::OtherGhostBase => "unresolved_other_ghost_base",
            Self::WriteRefused => "write_refused",
        }
    }
}

/// `move_applied` に残す、行き先を求めたときの材料。
#[derive(Debug, Clone, PartialEq)]
pub struct MoveLogFields {
    pub base: MoveBase,
    pub base_offset_used: RefPoint,
    pub move_offset: RefPoint,
    pub anchor: Option<Anchor>,
    pub k: ScaleRatio,
    pub base_rect: RectPx,
    pub script: PointPx,
    /// 時間つきの移動の終わり。真のときだけ `move_applied` に `timed=true` を足す。
    pub timed: bool,
}

/// `\![move]` の行き先（窓へはまだ書いていない）。
#[derive(Debug, Clone, PartialEq)]
pub struct MoveDestination {
    pub window: Entity,
    pub scope: u32,
    pub from: PointPx,
    pub to: PointPx,
    pub size: SizePx,
    /// お座りの窓の確定の種。書けたときだけ [`land_move`] が確定する。
    pub commit: Option<SeatCommit>,
    /// 面の `move` のずれを当て直す軸（絶対の位置へ書いた軸）。
    pub absolute_axes: (bool, bool),
    /// 台本が値を書いた軸（`fix` でない軸）。
    pub written_axes: (bool, bool),
    pub ignore_sticky_window: bool,
    pub log: MoveLogFields,
}

fn log_skip(world: &World, seat: GhostSeatId, scope: u32, skip: MoveSkip) {
    warn!(
        event = "move_skipped",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        reason = skip.reason(),
        "\\![move] の材料が無いので動かさない"
    );
}

/// `\![move]` の行き先を求める。窓へは書かず、お座りの確定もしない。
///
/// 動かせないときは `move_skipped` の `warn!` を残して理由を返す。`k` の扱いは
/// [`apply_move_directive`] と同じ。
pub fn resolve_move_destination(
    world: &mut World,
    seat: GhostSeatId,
    directive: &MoveDirective,
    k: ScaleRatio,
) -> Result<MoveDestination, MoveSkip> {
    let scope = directive.scope;
    let skip = |world: &World, skip: MoveSkip| {
        log_skip(world, seat, scope, skip);
        Err(skip)
    };

    let Some(gw) = seat_windows(world, seat) else {
        return skip(world, MoveSkip::NoGhostWindows);
    };
    let Some(target) = gw.char_window(scope as usize) else {
        return skip(world, MoveSkip::NoTargetWindow);
    };
    let Some(target_rect) = window_rect(world, seat, scope) else {
        return skip(world, MoveSkip::NoTargetPosition);
    };

    let (base_seat, base) = other_ghost::base_seat(world, seat, scope, &directive.base);
    let mut notes = Vec::new();
    let frame = match resolve_frame(world, base_seat, &base, directive, target_rect, &mut notes) {
        Ok(frame) => frame,
        Err(reason) => {
            log_substitutions(scope, &notes);
            return skip(world, reason);
        }
    };

    let computed = compute_move_target(
        &frame,
        target_rect,
        canon_basepos(target_rect),
        directive,
        k,
    );
    notes.extend(computed.notes);
    log_substitutions(scope, &notes);

    let size = SizePx {
        w: target_rect.right - target_rect.left,
        h: target_rect.bottom - target_rect.top,
    };
    // 吸い付きの当て直し。`Anchored` が無ければ当て直さない（Free と同じ）。
    let script = computed.position;
    let anchor = world.get::<Anchored>(target).map(|a| a.0);
    let (to, commit) = match anchor {
        Some(anchor) => {
            let placed = place_anchored(world, target, anchor, script, size, PlaceCause::Script);
            (placed.position, placed.commit)
        }
        None => {
            warn!(
                event = "move_anchor_missing",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope, "\\![move] の窓に Anchored が無いので吸い付きを当て直さずに書く"
            );
            (script, None)
        }
    };

    let relative = base_seat == seat && (base == MoveBase::Me || base == MoveBase::Scope(scope));
    let absolute = |axis: AxisSpec| !relative && matches!(axis, AxisSpec::Px(_));
    let base_rect = match frame {
        BaseFrame::Window { rect, .. } | BaseFrame::Area(rect) => rect,
        BaseFrame::Origin => RectPx {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
    };
    Ok(MoveDestination {
        window: target,
        scope,
        from: PointPx {
            x: target_rect.left,
            y: target_rect.top,
        },
        to,
        size,
        commit,
        absolute_axes: (absolute(directive.x), absolute(directive.y)),
        written_axes: (directive.x != AxisSpec::Fix, directive.y != AxisSpec::Fix),
        ignore_sticky_window: directive.ignore_sticky_window,
        log: MoveLogFields {
            base: directive.base.clone(),
            base_offset_used: computed.base_offset_used,
            move_offset: directive.move_offset,
            anchor,
            k,
            base_rect,
            script,
            timed: false,
        },
    })
}

/// 求めた行き先へ窓を書き、お座りを確定し、連鎖の印・ずれの当て直し・記録・組の相方の随伴を行う。
///
/// 書けたら `true`。書けなければ `move_skipped` を残して何も確定せず、相方も動かさない。
/// 相方は、書く前の窓の位置から当て直した後の位置までの量だけ `sticky` の段で連れ動く。
pub fn land_move(
    world: &mut World,
    seat: GhostSeatId,
    dest: &MoveDestination,
    sticky: StickyStep,
) -> bool {
    let (target, scope) = (dest.window, dest.scope);
    let before = window_rect(world, seat, scope).map_or(dest.from, |r| PointPx {
        x: r.left,
        y: r.top,
    });
    if !move_window_to(world, target, dest.to.x, dest.to.y) {
        // 窓の書込口が受けなかった（窓ハンドルがまだ無い等）。
        log_skip(world, seat, scope, MoveSkip::WriteRefused);
        return false;
    }
    if let Some(commit) = dest.commit {
        commit_osuwari_move(world, target, commit);
    }
    // 起動時の確定が台本の置いた窓を引き戻さないための印（x が既定のままでも付ける）。
    world.entity_mut(target).insert(ScriptPlaced);
    // 絶対の位置へ書いた軸は、書いた位置が面の `move` のずれの新しい元の位置。
    rebase_shift_axes(world, target, dest.absolute_axes.0, dest.absolute_axes.1);
    // 連れ動きと記録は、ずれを当て直した後の位置で数える。
    let to = window_rect(world, seat, scope).map_or(dest.to, |r| PointPx {
        x: r.left,
        y: r.top,
    });
    let log = &dest.log;
    info!(
        event = "move_applied",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        base = ?log.base,
        base_offset = ?log.base_offset_used,
        move_offset = ?log.move_offset,
        anchor = ?log.anchor,
        // 拡大率の取り違えを後で測るための欄: 当てた拡大率と動かす窓の今の大きさ。
        k = ?log.k,
        target_w = dest.size.w,
        target_h = dest.size.h,
        base_left = log.base_rect.left,
        base_top = log.base_rect.top,
        base_right = log.base_rect.right,
        base_bottom = log.base_rect.bottom,
        from_x = dest.from.x,
        from_y = dest.from.y,
        script_x = log.script.x,
        script_y = log.script.y,
        to_x = to.x,
        to_y = to.y,
        timed = log.timed.then_some(true),
        "\\![move] で窓を動かした"
    );
    let delta = PointPx {
        x: to.x.saturating_sub(before.x),
        y: to.y.saturating_sub(before.y),
    };
    if dest.ignore_sticky_window {
        log_sticky_ignored(world, seat, scope);
    } else {
        follow_sticky_move(world, seat, scope, delta, sticky);
    }
    true
}

/// `\![move]` の [`MoveDirective`] を UI スレッドで窓へ書く。書いたら `true`。
///
/// 動かせなかったときは `warn!` のうえ `false`（トークは止めない）。`k` は対象のスコープの
/// シェルに今かかっている拡大率で、台本の X・Y（作者基準）を物理 px へ写すのにだけ使う。
/// 書いたら、組の相手を実際に動いた量だけ連れ動かす（`ignore_sticky_window` が真なら連れ動かさず
/// 記録だけ）。書けなければ連れ動かさない。
/// `Anchored` は読むだけで書かない。お座りの窓の比率と前回の位置は、書けたときだけ確定する。
pub fn apply_move_directive(
    world: &mut World,
    seat: GhostSeatId,
    directive: &MoveDirective,
    k: ScaleRatio,
) -> bool {
    resolve_move_destination(world, seat, directive, k)
        .is_ok_and(|dest| land_move(world, seat, &dest, StickyStep::Final))
}

#[cfg(test)]
#[path = "move_cue_place_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "move_cue_place_osuwari_tests.rs"]
mod osuwari_tests;
