//! 台本のバルーン位置の値（ずらし・向き）の型と引数の読み。

use areka_emo_present::DisplayZoom;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use tracing::{debug, info, warn};
use wintf::ecs::SizeI;

use crate::balloon_lock::balloon_dragged;
use crate::config::{BalloonSide, BalloonXMode, ScopeConfig};
use crate::diag::PlacementRoute;
use crate::display_scaling::{char_window_zoom, write_standard_sizes};
use crate::face_windowposition::{BalloonUserMoved, mark_user_moved};
use crate::follow::{BalloonFollow, OffsetRescale, rescale_follow_offset};
use crate::layout_basis::layout_dpi;
use crate::reseed::{
    Layer, SideRule, SizeSource, StandardScope, install_balloon, resolve_descript_scopes,
    resolve_scopes, resolve_standard_scopes,
};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{OffsetBase, PointPx};
use crate::seat::{GhostSeatId, seat_ghost_name};
use crate::seat_windows::{seat_state, seat_windows};
use crate::spawn::GhostWindows;
use crate::waiting_balloon_ops::{
    WaitingBalloonOp, defer_op, forget_basis_before_swap, has_waiting_ops, op_waits, placed_basis,
};

/// 台本のずらしの 1 軸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetAxis {
    /// 符号つきの整数（descript のずらしの代わり）。
    Absolute(i32),
    /// 頭に `@` の符号つきの整数（descript のずらしからの相対）。
    Relative(i32),
}

/// 台本のずらし（x・y の軸ごとに絶対か相対）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptOffset {
    pub x: OffsetAxis,
    pub y: OffsetAxis,
}

/// 台本の向き（ukadoc の 6 語と上記以外）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptAlign {
    Left,
    Right,
    Center,
    Top,
    Bottom,
    None,
    /// 6 語以外（受け取った字のまま）。
    Unknown(String),
}

/// ずらしの引数が読めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetArgReason {
    MissingAxis,
    NotANumber,
    AtWithoutNumber,
}

/// ずらしの引数が読めなかった結果（理由と受け取った字）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffsetArgError {
    pub reason: OffsetArgReason,
    pub raw: Vec<String>,
}

fn parse_axis(raw: &str) -> Result<OffsetAxis, OffsetArgReason> {
    let s = raw.trim();
    let (rest, relative) = match s.strip_prefix('@') {
        Some(rest) => (rest.trim(), true),
        None => (s, false),
    };
    if relative && rest.is_empty() {
        return Err(OffsetArgReason::AtWithoutNumber);
    }
    let n: i32 = rest.parse().map_err(|_| OffsetArgReason::NotANumber)?;
    Ok(if relative {
        OffsetAxis::Relative(n)
    } else {
        OffsetAxis::Absolute(n)
    })
}

/// ずらしの命令の引数（x・y）を読む。どちらかが読めなければ両軸とも採らない。
///
/// 3 つ目以降の引数は `debug!` だけで読まない。
pub fn parse_balloon_offset(args: &[&str]) -> Result<ScriptOffset, OffsetArgError> {
    let fail = |reason| OffsetArgError {
        reason,
        raw: args.iter().map(|s| (*s).to_string()).collect(),
    };
    let [x, y, extra @ ..] = args else {
        return Err(fail(OffsetArgReason::MissingAxis));
    };
    if !extra.is_empty() {
        debug!(
            event = "balloon_offset_extra_args",
            ?extra,
            "ずらしの命令の 3 つ目以降の引数は読まない"
        );
    }
    match (parse_axis(x), parse_axis(y)) {
        (Ok(x), Ok(y)) => Ok(ScriptOffset { x, y }),
        (Err(reason), _) | (_, Err(reason)) => Err(fail(reason)),
    }
}

/// 向きの命令の ID を読む。`None` は ID が無い（引数が無い・空・空白だけ）。
///
/// 2 つ目以降の引数は `debug!` だけで読まない。
pub fn parse_balloon_align(args: &[&str]) -> Option<ScriptAlign> {
    if args.len() > 1 {
        debug!(
            event = "balloon_align_extra_args",
            extra = ?&args[1..],
            "向きの命令の 2 つ目以降の引数は読まない"
        );
    }
    let raw = args.first()?.trim();
    if raw.is_empty() {
        return None;
    }
    Some(match raw.to_ascii_lowercase().as_str() {
        "left" => ScriptAlign::Left,
        "right" => ScriptAlign::Right,
        "center" => ScriptAlign::Center,
        "top" => ScriptAlign::Top,
        "bottom" => ScriptAlign::Bottom,
        "none" => ScriptAlign::None,
        _ => ScriptAlign::Unknown(raw.to_string()),
    })
}

impl ScriptAlign {
    /// 左右（`None` は今の左右を変えない）と水平配置モード。
    pub fn side_and_mode(&self) -> (Option<BalloonSide>, BalloonXMode) {
        match self {
            Self::Left => (Some(BalloonSide::Left), BalloonXMode::Side),
            Self::Right => (Some(BalloonSide::Right), BalloonXMode::Side),
            Self::Center | Self::Top => (None, BalloonXMode::CenterTop),
            Self::Bottom => (None, BalloonXMode::CenterBottom),
            Self::None | Self::Unknown(_) => (Some(BalloonSide::Auto), BalloonXMode::Side),
        }
    }
}

/// キャラ窓に付く、そのスコープの台本のバルーン位置の値（欄ごとに独立）。
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(on_remove = log_script_balloon_dropped)]
pub struct ScriptBalloonPlacement {
    pub scope: usize,
    pub offset: Option<ScriptOffset>,
    pub align: Option<ScriptAlign>,
}

/// 着地の前に台本の値を当てたキャラ窓の印（着地した巡に解き直す）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptBalloonUnsettled {
    /// 仮の大きさで解いた標準のずらし（利用者のずらしを差の式で残すための前の標準）。
    pub(crate) provisional: PointPx,
}

fn log_script_balloon_dropped(world: DeferredWorld, hook: HookContext) {
    let Some(value) = world.get::<ScriptBalloonPlacement>(hook.entity) else {
        return;
    };
    info!(
        event = "script_balloon_dropped",
        scope = value.scope,
        "台本のバルーン位置の値を捨てた"
    );
}

/// 台本の値が効いているか（Component があるか）。
pub(crate) fn is_script_placed(world: &World, char_window: Entity) -> bool {
    world.get::<ScriptBalloonPlacement>(char_window).is_some()
}

/// ずらしを descript の生値へ重ねる（`scale_then_merge` の前に当てる）。
pub(crate) fn overlay_offset(sc: &mut ScopeConfig, offset: &ScriptOffset) {
    let (dx, dy) = sc.balloon_offset.unwrap_or((0, 0));
    let axis = |axis: OffsetAxis, d: i32| match axis {
        OffsetAxis::Absolute(v) => v,
        OffsetAxis::Relative(v) => d.saturating_add(v),
    };
    let (x, y) = (axis(offset.x, dx), axis(offset.y, dy));
    sc.balloon_offset = Some((x, y));
    sc.balloon_offset_descript_x = x;
}

/// 向きを合流の後の値へ重ねる（`windowposition.x` の語を上書きし返すため後に当てる）。
pub(crate) fn overlay_align(sc: &mut ScopeConfig, align: &ScriptAlign) {
    let (side, mode) = align.side_and_mode();
    if let Some(side) = side {
        sc.balloon_alignment = side;
    }
    sc.balloon_x_mode = mode;
}

/// 台本の値の分（台本ありの標準 − descript だけの標準）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptShare {
    /// 台本の値が無い（分は 0）。
    NotPlaced,
    /// キャラ窓の左上からの相対の差（物理 px・今の表示 DPI）。
    Share(PointPx),
    /// 解けなかった理由。
    Unresolved(&'static str),
}

/// そのスコープの台本の値の分を、今の窓の大きさと DPI で解く。
pub(crate) fn script_share(world: &World, seat: GhostSeatId, scope: usize) -> ScriptShare {
    let Some(windows) = seat_windows(world, seat) else {
        return ScriptShare::Unresolved("no_ghost_windows");
    };
    let Some(char_window) = windows.char_window(scope) else {
        return ScriptShare::Unresolved("no_char_window");
    };
    if !is_script_placed(world, char_window) {
        return ScriptShare::NotPlaced;
    }
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat) else {
        return ScriptShare::Unresolved("no_default_basis");
    };
    let offset_of = |solved: Vec<StandardScope>| {
        solved
            .into_iter()
            .find(|s| s.placement.scope == scope)
            .map(|s| s.placement.balloon_offset)
    };
    let script = offset_of(resolve_standard_scopes(
        world,
        windows,
        &basis.source,
        &basis.balloon,
    ));
    let descript = offset_of(resolve_descript_scopes(
        world,
        windows,
        &basis.source,
        &basis.balloon,
    ));
    match (script, descript) {
        (Some(a), Some(b)) => ScriptShare::Share(PointPx {
            x: a.x.saturating_sub(b.x),
            y: a.y.saturating_sub(b.y),
        }),
        _ => ScriptShare::Unresolved("not_resolved"),
    }
}

/// ずらしの命令を `scope` に当て、出ているバルーンを新しい標準の位置（利用者が動かしていればそのずらしを保った位置）へ据え直す。値を持ったら真。
///
/// 拡大率の処理を待つ窓があれば預け（真を返す）、待ちの終わりに当てる。
///
/// `landed` はそのスコープのキャラ窓の表示が実表示寸へ着地したか（runtime の move drain が答える）。
pub fn apply_script_balloon_offset(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    offset: ScriptOffset,
    landed: bool,
) -> bool {
    apply_script_balloon(world, seat, scope, Command::Offset(offset), landed)
}

/// 向きの命令を `scope` に当て、出ているバルーンを新しい標準の位置（利用者が動かしていればそのずらしを保った位置）へ据え直す。値を持ったら真。
///
/// 拡大率の処理を待つ窓があれば預け（真を返す）、待ちの終わりに当てる。
///
/// `landed` はそのスコープのキャラ窓の表示が実表示寸へ着地したか（runtime の move drain が答える）。
pub fn apply_script_balloon_align(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    align: ScriptAlign,
    landed: bool,
) -> bool {
    apply_script_balloon(world, seat, scope, Command::Align(align), landed)
}

/// 台本のバルーン位置の命令。
#[derive(Debug)]
pub(crate) enum Command {
    Offset(ScriptOffset),
    Align(ScriptAlign),
}

impl Command {
    /// バルーンの左右を自動にする命令か。
    pub(crate) fn makes_side_auto(&self) -> bool {
        match self {
            Self::Offset(_) => false,
            Self::Align(align) => align.side_and_mode().0 == Some(BalloonSide::Auto),
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Offset(_) => "set,balloonoffset",
            Self::Align(_) => "set,balloonalign",
        }
    }
}

fn axis_parts(axis: OffsetAxis) -> (&'static str, i32) {
    match axis {
        OffsetAxis::Absolute(v) => ("absolute", v),
        OffsetAxis::Relative(v) => ("relative", v),
    }
}

fn apply_script_balloon(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    command: Command,
    landed: bool,
) -> bool {
    let name = command.name();
    let ghost = seat_ghost_name(world, seat).to_owned();
    let skipped = |reason: &str| {
        warn!(
            event = "script_balloon_skipped",
            seat = %seat,
            ghost = ghost.as_str(),
            scope,
            command = name,
            reason,
            "台本のバルーン位置の命令を当てる窓が無い"
        );
        false
    };
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return skipped("no_ghost_windows");
    };
    let index = scope as usize;
    let Some(char_window) = windows.char_window(index) else {
        return skipped("no_char_window");
    };

    // ドラッグ中は値だけを替えるので待たない。先に預けた操作があるときだけ、届いた順を保つために続ける。
    let dragged = script_balloon_dragged(world, &windows, index);
    let defers = has_waiting_ops(world, char_window)
        || (!dragged
            && op_waits(
                world,
                &windows,
                index,
                char_window,
                command.makes_side_auto(),
            ));
    let reseats = if defers {
        let op = WaitingBalloonOp::Script { command, landed };
        defer_op(world, seat, index, char_window, op);
        !dragged
            && seat_state::<DefaultPlacementBasis>(world, seat).is_some_and(|basis| {
                solve_script_scope(world, &windows, basis, index, None).is_some()
            })
    } else {
        let placed =
            place_script_balloon(world, seat, &windows, index, char_window, command, landed);
        if placed {
            forget_basis_before_swap(world, char_window);
        }
        placed
    };
    if reseats && let Some(balloon_window) = windows.balloon_window(index) {
        write_standard_sizes(world, char_window, balloon_window);
    }
    true
}

fn script_balloon_dragged(world: &World, windows: &GhostWindows, scope: usize) -> bool {
    windows
        .balloon_window(scope)
        .is_some_and(|b| balloon_dragged(world, b))
}

/// 命令の値を、そのスコープの台本の値へ入れる（バルーンは据え直さない）。
pub(crate) fn put_script_value(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    command: Command,
    landed: bool,
) {
    let name = command.name();
    let user_moved = world.entity(char_window).contains::<BalloonUserMoved>();
    let mut value = world
        .get::<ScriptBalloonPlacement>(char_window)
        .cloned()
        .unwrap_or(ScriptBalloonPlacement {
            scope,
            offset: None,
            align: None,
        });
    match command {
        Command::Offset(offset) => {
            value.offset = Some(offset);
            let (x_kind, x) = axis_parts(offset.x);
            let (y_kind, y) = axis_parts(offset.y);
            info!(
                event = "script_balloon_offset_set",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                command = name,
                x_kind,
                x,
                y_kind,
                y,
                landed,
                user_moved,
                "台本のバルーンのずらしを受けた"
            );
        }
        Command::Align(align) => {
            let align = match align {
                ScriptAlign::Unknown(raw) => {
                    warn!(
                        event = "script_balloon_align_unknown",
                        seat = %seat,
                        ghost = seat_ghost_name(world, seat),
                        scope,
                        raw = raw.as_str(),
                        "台本のバルーンの向きが 6 語のどれでもないので none として当てる"
                    );
                    ScriptAlign::None
                }
                align => align,
            };
            info!(
                event = "script_balloon_align_set",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                command = name,
                align = ?align,
                landed,
                user_moved,
                "台本のバルーンの向きを受けた"
            );
            value.align = Some(align);
        }
    }
    world.entity_mut(char_window).insert(value);
}

/// 台本の値を持たせ、バルーンを据え直す。据え直したら真（値だけを替えたら偽）。
///
/// 標準の位置の材料（`StandardSizes`）は書かない。
pub(crate) fn place_script_balloon(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
    char_window: Entity,
    command: Command,
    landed: bool,
) -> bool {
    let name = command.name();
    let user_moved = world.entity(char_window).contains::<BalloonUserMoved>();
    let prev_standard = user_moved
        .then(|| seat_state::<DefaultPlacementBasis>(world, seat))
        .flatten()
        .and_then(|basis| {
            resolve_standard_scopes(world, windows, &basis.source, &basis.balloon)
                .into_iter()
                .find(|s| s.placement.scope == scope)
        })
        .map(|s| s.placement.balloon_offset);
    put_script_value(world, seat, scope, char_window, command, landed);

    if script_balloon_dragged(world, windows, scope) {
        info!(
            event = "script_balloon_reanchor_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            reason = "balloon_dragging",
            "ドラッグ中のバルーンは値だけを取り替えて置き直さない"
        );
        return false;
    }
    let ghost = seat_ghost_name(world, seat).to_owned();
    let deferred = |reason: &str| {
        warn!(
            event = "script_balloon_place_deferred",
            seat = %seat,
            ghost = ghost.as_str(),
            scope,
            command = name,
            reason,
            "台本のバルーン位置の値を持ったまま置き直さない"
        );
        false
    };
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat).cloned() else {
        return deferred("no_default_basis");
    };
    let Some(solved) = solve_script_scope(world, windows, &basis, scope, None) else {
        return deferred("not_resolved");
    };
    if user_moved && prev_standard.is_none() {
        return deferred("not_resolved");
    }
    let provisional = solved.placement.balloon_offset;
    if !reseat_keeping_sizes(world, solved, prev_standard) {
        return deferred("not_resolved");
    }
    note_landing(world, char_window, landed, provisional);
    true
}

/// 命令を着地の前に受けたなら、仮の標準 `provisional` を控えた印を付け、着地の後なら印を外す。
pub(crate) fn note_landing(
    world: &mut World,
    char_window: Entity,
    landed: bool,
    provisional: PointPx,
) {
    let mut entity = world.entity_mut(char_window);
    if landed {
        entity.remove::<ScriptBalloonUnsettled>();
    } else {
        entity.insert(ScriptBalloonUnsettled { provisional });
    }
}

fn solve_script_scope(
    world: &World,
    windows: &GhostWindows,
    basis: &DefaultPlacementBasis,
    scope: usize,
    balloon_size: Option<SizeI>,
) -> Option<StandardScope> {
    resolve_scopes(
        world,
        windows,
        &basis.source,
        &basis.balloon,
        Layer::Script,
        balloon_size.map_or(SizeSource::Window, |size| SizeSource::Balloon(scope, size)),
        SideRule::Keep,
    )
    .into_iter()
    .find(|s| s.placement.scope == scope)
}

/// [`reseat_keeping_sizes`] で据え、窓の元の大きさを標準の位置の材料（`StandardSizes`）へ書く。
fn reseat(world: &mut World, solved: StandardScope, prev: Option<PointPx>) -> bool {
    let (char_window, balloon_window) = (solved.running.char_window, solved.running.balloon_window);
    let seated = reseat_keeping_sizes(world, solved, prev);
    if seated {
        write_standard_sizes(world, char_window, balloon_window);
    }
    seated
}

/// `prev` があれば今の追従の値に「`solved` の標準 − `prev`」を足して利用者のずらしを保って据え、無ければ標準で据える。
fn reseat_keeping_sizes(world: &mut World, solved: StandardScope, prev: Option<PointPx>) -> bool {
    let StandardScope {
        running,
        mut placement,
        settled,
    } = solved;
    let Some(prev) = prev else {
        install_balloon(
            world,
            &running,
            &placement,
            settled,
            PlacementRoute::Restore,
        );
        return true;
    };
    let Some(follow) = world.get::<BalloonFollow>(running.char_window) else {
        return false;
    };
    let current = follow.offset();
    let offset = PointPx {
        x: current
            .x
            .saturating_add(placement.balloon_offset.x.saturating_sub(prev.x)),
        y: current
            .y
            .saturating_add(placement.balloon_offset.y.saturating_sub(prev.y)),
    };
    placement.balloon_offset = offset;
    placement.balloon_offset_base = OffsetBase {
        offset,
        dpi: Some(running.dpi),
        zoom: char_window_zoom(world, running.char_window),
    };
    placement.balloon_keyword_base = None;
    install_balloon(
        world,
        &running,
        &placement,
        settled,
        PlacementRoute::Restore,
    );
    mark_user_moved(world, running.char_window);
    true
}

/// 着地前の印のあるスコープのうち `landed` が真と答えたものの印を外し、着地した大きさで解き直す。
///
/// 利用者が動かしていれば、仮の大きさの標準からの差を追従の値に足してそのずらしを残す。
/// ドラッグ中のバルーンは、離すまで待つ。
pub fn resettle_script_balloons(
    world: &mut World,
    seat: GhostSeatId,
    landed: &dyn Fn(u32) -> bool,
) {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return;
    };
    for scope in windows.scopes() {
        let Some(char_window) = windows.char_window(scope) else {
            continue;
        };
        let Some(marker) = world.get::<ScriptBalloonUnsettled>(char_window).copied() else {
            continue;
        };
        // ドラッグ中は印を残し、離した後の巡で解き直す。ここで据えると、掴んだバルーンが手から離れる。
        let dragged = windows
            .balloon_window(scope)
            .is_some_and(|b| balloon_dragged(world, b));
        if dragged || !landed(scope as u32) {
            continue;
        }
        world
            .entity_mut(char_window)
            .remove::<ScriptBalloonUnsettled>();
        let user_moved = world.entity(char_window).contains::<BalloonUserMoved>();
        let ghost = seat_ghost_name(world, seat).to_owned();
        let skipped = |reason: &str| {
            warn!(
                event = "script_balloon_resettle_skipped",
                seat = %seat,
                ghost = ghost.as_str(),
                scope, reason, "着地した大きさで台本のバルーン位置を解き直せない"
            );
        };
        let Some(basis) = placed_basis(world, seat, char_window).cloned() else {
            skipped("no_default_basis");
            continue;
        };
        let Some(solved) = solve_script_scope(world, &windows, &basis, scope, None) else {
            skipped("not_resolved");
            continue;
        };
        if !reseat(world, solved, user_moved.then_some(marker.provisional)) {
            skipped("not_resolved");
            continue;
        }
        info!(
            event = "script_balloon_resettled",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope, user_moved, "着地した大きさで台本のバルーン位置を解き直した"
        );
    }
}

/// 着地の前のキャラクターの窓の、控えてある仮の標準を、表示倍率 `from` から `to` への描く倍率の比で直す。
///
/// 直さないと、着地の時に古い倍率の仮の標準との差が利用者のずらしに足される。印の無い窓は何もしない。
pub fn rescale_unsettled_standard(
    world: &mut World,
    char_window: Entity,
    from: DisplayZoom,
    to: DisplayZoom,
) {
    let Some(marker) = world.get::<ScriptBalloonUnsettled>(char_window).copied() else {
        return;
    };
    let Some(dpi) = layout_dpi(world, char_window) else {
        warn!(
            event = "script_balloon_provisional_unscaled",
            entity = ?char_window,
            reason = "char_dpi_unknown",
            "窓の DPI が無いので着地の前の仮の標準を直さない"
        );
        return;
    };
    let base = OffsetBase {
        offset: marker.provisional,
        dpi: Some(dpi),
        zoom: from,
    };
    match rescale_follow_offset(&base, dpi, to) {
        OffsetRescale::Rescaled { offset, .. } => {
            world
                .entity_mut(char_window)
                .insert(ScriptBalloonUnsettled {
                    provisional: offset,
                });
        }
        OffsetRescale::Unchanged | OffsetRescale::Anchored { .. } => {}
        OffsetRescale::Unresolved { reason } => warn!(
            event = "script_balloon_provisional_unscaled",
            entity = ?char_window,
            reason = ?reason,
            "描く倍率の比を組めないので着地の前の仮の標準を直さない"
        ),
    }
}

/// バルーン窓の寸が `before` から `after` へ変わった直後に呼び、台本の値のあるスコープだけ寸の前後の標準の差を追従の値に足して据え直す。
///
/// 台本の値の無いスコープは何もしない。
pub fn reanchor_after_balloon_resize(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    before: SizeI,
    after: SizeI,
) {
    if let Some((char_window, balloon_window)) =
        reanchor_keeping_sizes(world, seat, scope, before, after)
    {
        write_standard_sizes(world, char_window, balloon_window);
    }
}

/// [`reanchor_after_balloon_resize`] の据え直しだけを行い、据え直した 2 つの窓を返す。
///
/// 標準の位置の材料（`StandardSizes`）は書かない。
pub(crate) fn reanchor_keeping_sizes(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    before: SizeI,
    after: SizeI,
) -> Option<(Entity, Entity)> {
    let ghost = seat_ghost_name(world, seat).to_owned();
    let skipped = |reason: &str| {
        warn!(
            event = "script_balloon_reanchor_skipped",
            seat = %seat,
            ghost = ghost.as_str(),
            scope, reason, "バルーン窓の寸の変化で台本のバルーン位置を据え直せない"
        );
        None
    };
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return skipped("no_ghost_windows");
    };
    let index = scope as usize;
    let Some(char_window) = windows.char_window(index) else {
        return skipped("no_char_window");
    };
    if !is_script_placed(world, char_window) {
        return None;
    }
    if script_balloon_dragged(world, &windows, index) {
        info!(
            event = "script_balloon_reanchor_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            reason = "balloon_dragging",
            "ドラッグ中のバルーンは寸の変化で置き直さない"
        );
        return None;
    }
    let Some(basis) = placed_basis(world, seat, char_window).cloned() else {
        return skipped("no_default_basis");
    };
    let (Some(prev), Some(solved)) = (
        solve_script_scope(world, &windows, &basis, index, Some(before)),
        solve_script_scope(world, &windows, &basis, index, Some(after)),
    ) else {
        return skipped("not_resolved");
    };
    let user_moved = world.entity(char_window).contains::<BalloonUserMoved>();
    let (prev, next) = (
        prev.placement.balloon_offset,
        solved.placement.balloon_offset,
    );
    let reseated = (solved.running.char_window, solved.running.balloon_window);
    if !reseat_keeping_sizes(world, solved, user_moved.then_some(prev)) {
        return skipped("not_resolved");
    }
    if let Some(mut marker) = world.get_mut::<ScriptBalloonUnsettled>(char_window) {
        // 同じフレームで先に届いたキャラクターの大きさの差は、着地の解き直しが足す。
        // 新しい標準で置き換えると、その差が失われる。
        let at = &mut marker.provisional;
        at.x = at.x.saturating_add(next.x.saturating_sub(prev.x));
        at.y = at.y.saturating_add(next.y.saturating_sub(prev.y));
    }
    info!(
        event = "script_balloon_reanchored",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        before_w = before.width,
        before_h = before.height,
        after_w = after.width,
        after_h = after.height,
        user_moved,
        "バルーン窓の寸の変化で台本のバルーン位置を据え直した"
    );
    Some(reseated)
}

#[cfg(test)]
#[path = "script_balloon_apply_tests.rs"]
mod apply_tests;

#[cfg(test)]
#[path = "script_balloon_args_tests.rs"]
mod args_tests;

#[cfg(test)]
#[path = "script_balloon_lifetime_tests.rs"]
mod lifetime_tests;

#[cfg(test)]
#[path = "script_balloon_overlay_tests.rs"]
mod overlay_tests;

#[cfg(test)]
#[path = "script_balloon_user_shift_tests.rs"]
mod user_shift_tests;

#[cfg(test)]
#[path = "script_balloon_scaling_tests.rs"]
mod scaling_tests;

#[cfg(test)]
#[path = "script_balloon_test_support.rs"]
mod test_support;
