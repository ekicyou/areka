//! 拡大率の処理を待つ間に届いた、バルーンを据え直す操作の列（預けて、待ちの終わりに当てる）。
//!
//! 待ちの間は 2 つの窓の大きさと拡大率の時点がそろわないので、その場で据えると、待ちの後に同じ操作を
//! したときと違う位置になる。操作は、届いたときの席の材料と、そのとき 2 つの窓に着いていた面の
//! 大きさで当てる。後から替わった材料や面の大きさで当てると、利用者のずらしを測る相手が替わる。

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::{info, warn};
use wintf::ecs::SizeI;

use super::balloon_lock::balloon_dragged;
use super::balloon_settled::{BalloonSettled, record_settled};
use super::face_windowposition::{BalloonUserMoved, mark_user_moved, place_by_face};
use super::follow::rederive_keyword_on_landing;
use super::layout_basis::{
    Face, face_without_hold, landed_face, layout_size, scope_waits, solve_with_sizes,
};
use super::reseed::{place_waited_shell_balloon, resolve_standard_scopes};
use super::reset_balloon_pos::{BalloonResetTrigger, reset_waited_balloon};
use super::reset_pos::DefaultPlacementBasis;
use super::script_balloon::{
    Command, is_script_placed, note_landing, place_script_balloon, put_script_value,
    reanchor_keeping_sizes,
};
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{put_seat_state, seat_state, seat_state_mut, seat_windows};
use super::spawn::{BalloonLimit, GhostWindows};

/// 預けた操作の列（キャラクターの窓に付き、届いた順に並ぶ。空の列は付けない）。
#[derive(Component, Debug, Default)]
pub struct WaitingBalloonOps {
    ops: Vec<Waiting>,
    /// 預けた面の値のうち、席の材料にまだ入っていない最後のもの（列を当て終えたら材料へ入れる）。
    kept_face: Option<(WindowPosition, WindowPositionRaw)>,
}

/// 預けた操作と、それが届いたときの席の状態。
#[derive(Debug)]
struct Waiting {
    op: WaitingBalloonOp,
    /// 操作が届いた後の席の材料に、預けた面の値を入れたもの。
    basis: Option<DefaultPlacementBasis>,
    /// 操作が届いたときに、待たなければバルーンの窓の大きさが映していた面。
    landed: Option<Face>,
    /// 同じときの、キャラクターの窓の面。
    char_landed: Option<Face>,
}

/// 待ちの間に席の材料が入れ替わる前の写し（待つスコープのキャラクターの窓に付く）。
///
/// 位置はまだ入れ替える前の材料で据えたままなので、利用者のずらしは写しの標準から測る。
#[derive(Component, Debug, Clone)]
pub(crate) struct BasisBeforeSwap(pub(crate) DefaultPlacementBasis);

#[derive(Debug)]
pub(crate) enum WaitingBalloonOp {
    Script {
        command: Command,
        landed: bool,
    },
    /// `side_auto` は、決め直す側が自動で決まるか（据えたときの控えは、ドラッグ中の命令で古くなりうる）。
    Reset {
        trigger: BalloonResetTrigger,
        side_auto: bool,
    },
    /// `side_auto` は、この面の値で据えると側が自動で決まるか。
    Face {
        wp: (WindowPosition, WindowPositionRaw),
        side_auto: bool,
    },
    /// `restored` は、そのスコープの記憶のずらしの鍵と値だけを持つ。`side_auto` は、新しいシェルで側が
    /// 自動で決まるか。
    Shell {
        restored: Vec<(PersistKey, String)>,
        side_auto: bool,
    },
}

impl WaitingBalloonOp {
    fn name(&self) -> &'static str {
        match self {
            Self::Script { command, .. } => command.name(),
            Self::Reset { .. } => "balloon_pos_reset",
            Self::Face { .. } => "balloon_face_windowposition",
            Self::Shell { .. } => "shell_switch",
        }
    }

    /// バルーンの左右を自動で決める操作か。
    fn makes_side_auto(&self) -> bool {
        match self {
            Self::Script { command, .. } => command.makes_side_auto(),
            Self::Reset { side_auto, .. }
            | Self::Face { side_auto, .. }
            | Self::Shell { side_auto, .. } => *side_auto,
        }
    }
}

/// 預けた操作が残っているか。
pub(crate) fn has_waiting_ops(world: &World, char_window: Entity) -> bool {
    world.get::<WaitingBalloonOps>(char_window).is_some()
}

/// 預けてある操作（届いた順）。
pub(crate) fn waiting_ops(
    world: &World,
    char_window: Entity,
) -> impl DoubleEndedIterator<Item = &WaitingBalloonOp> {
    world
        .get::<WaitingBalloonOps>(char_window)
        .into_iter()
        .flat_map(|queue| queue.ops.iter().map(|waiting| &waiting.op))
}

/// 預けた面の値のうち、席の材料にまだ入っていない最後のもの。
pub(crate) fn waiting_face(
    world: &World,
    char_window: Entity,
) -> Option<&(WindowPosition, WindowPositionRaw)> {
    world
        .get::<WaitingBalloonOps>(char_window)?
        .kept_face
        .as_ref()
}

/// バルーンを今の位置に据えた材料。待ちの間に席の材料が入れ替わったスコープは、入れ替わる前の写し。
pub(crate) fn placed_basis(
    world: &World,
    seat: GhostSeatId,
    char_window: Entity,
) -> Option<&DefaultPlacementBasis> {
    match world.get::<BasisBeforeSwap>(char_window) {
        Some(BasisBeforeSwap(before)) => Some(before),
        None => seat_state(world, seat),
    }
}

/// そのスコープの操作が、拡大率の処理を待つ窓を待つか。`makes_side_auto` は、左右を自動で決める操作か。
///
/// 左右が自動のバルーンの側は、ほかのスコープの幅で替わるので、席の全部の待ちが終わるまで待つ。
pub(crate) fn op_waits(
    world: &World,
    windows: &GhostWindows,
    scope: usize,
    char_window: Entity,
    makes_side_auto: bool,
) -> bool {
    let side_auto = makes_side_auto
        || world
            .get::<BalloonSettled>(char_window)
            .is_some_and(|settled| settled.by_auto);
    scope_waits(world, windows, scope)
        || (side_auto && windows.scopes().any(|s| scope_waits(world, windows, s)))
}

/// 操作を列の終わりに預ける。席の今の材料に預けた面の値を入れたものを、その操作を当てる材料として控える。
///
/// 初期化とシェルの切り替えが両方あれば、届いた順によらず、切り替えに記憶のずらしを重ねない。
/// 資産づくりが初期化の前に読んだ記憶だと、消したずらしが戻る。
pub(crate) fn defer_op(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    op: WaitingBalloonOp,
) {
    let basis = seat_state::<DefaultPlacementBasis>(world, seat).cloned();
    defer_op_with(world, seat, scope, char_window, op, basis);
}

/// 操作を、それを当てる材料 `basis` と一緒に列の終わりに預ける。
///
/// シェルの切り替えは、呼び手が席の材料を後から替えるので、新しいシェルの材料を渡す。その材料は
/// 今出している面の値を持つので、預けた面の値は重ねない。
pub(crate) fn defer_op_with(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    mut op: WaitingBalloonOp,
    mut basis: Option<DefaultPlacementBasis>,
) {
    let landed = seat_windows(world, seat)
        .and_then(|windows| windows.balloon_window(scope))
        .and_then(|balloon| face_without_hold(world, balloon));
    let char_landed = face_without_hold(world, char_window);
    info!(
        event = "balloon_op_deferred",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        op = op.name(),
        "拡大率の処理を待つ間に届いたバルーンの操作を預けた"
    );
    let mut entity = world.entity_mut(char_window);
    let mut queue = entity.entry::<WaitingBalloonOps>().or_default();
    let WaitingBalloonOps {
        ops,
        kept_face: kept,
    } = &mut *queue.get_mut();
    match &op {
        WaitingBalloonOp::Face { wp, .. } => *kept = Some(wp.clone()),
        WaitingBalloonOp::Shell { .. } => *kept = None,
        WaitingBalloonOp::Script { .. } | WaitingBalloonOp::Reset { .. } => {}
    }
    if let (Some(basis), Some(wp)) = (&mut basis, &*kept) {
        basis.balloon.windowpositions.insert(scope, wp.clone());
    }
    match &mut op {
        WaitingBalloonOp::Reset { .. } => {
            for queued in ops.iter_mut() {
                if let WaitingBalloonOp::Shell { restored, .. } = &mut queued.op {
                    restored.clear();
                }
            }
        }
        WaitingBalloonOp::Shell { restored, .. } => {
            if ops
                .iter()
                .any(|queued| matches!(queued.op, WaitingBalloonOp::Reset { .. }))
            {
                restored.clear();
            }
        }
        WaitingBalloonOp::Script { .. } | WaitingBalloonOp::Face { .. } => {}
    }
    ops.push(Waiting {
        op,
        basis,
        landed,
        char_landed,
    });
}

/// 席の材料の作者の DPI を `author_dpi` へ入れ替え、面の `windowposition` を空ける。入れ替えたら前の値を返す。
///
/// 席に待つ窓があれば、先に材料の写しを控える（既に在る写しは残す）。新しい面で左右が自動になる
/// スコープも席の全部を待つので、どのスコープにも控え、待たずに据えるときと待ちの終わりに外す。
pub fn swap_balloon_author_dpi(
    world: &mut World,
    seat: GhostSeatId,
    author_dpi: u16,
) -> Option<u16> {
    let basis = seat_state::<DefaultPlacementBasis>(world, seat)?;
    if basis.balloon.author_dpi == author_dpi {
        return None;
    }
    if let Some(windows) = seat_windows(world, seat).cloned() {
        let seat_waits = windows.scopes().any(|s| scope_waits(world, &windows, s));
        for char_window in windows.scopes().filter_map(|s| windows.char_window(s)) {
            if seat_waits || has_waiting_ops(world, char_window) {
                keep_basis_before_swap(world, seat, char_window);
            }
            // 前のバルーンの面の値は、続く操作の材料に重ねない。
            if let Some(mut queue) = world.get_mut::<WaitingBalloonOps>(char_window) {
                queue.kept_face = None;
            }
        }
    }
    let mut basis = seat_state_mut::<DefaultPlacementBasis>(world, seat)?;
    basis.balloon.windowpositions.clear();
    Some(std::mem::replace(&mut basis.balloon.author_dpi, author_dpi))
}

/// 席の材料が入れ替わる前に、今の材料の写しを控える（既に在る写しは残す）。
pub(crate) fn keep_basis_before_swap(world: &mut World, seat: GhostSeatId, char_window: Entity) {
    if world.get::<BasisBeforeSwap>(char_window).is_none()
        && let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat).cloned()
    {
        world.entity_mut(char_window).insert(BasisBeforeSwap(basis));
    }
}

/// 位置を席の今の材料で据え直すので、入れ替える前の写しを外す。
pub(crate) fn forget_basis_before_swap(world: &mut World, char_window: Entity) {
    world.entity_mut(char_window).remove::<BasisBeforeSwap>();
}

/// 待ちの終わったスコープの列を、届いた順に当てて空にする。
///
/// 拡大率の相の最後に毎回呼ぶ。関門を通って待ちが終われば同じフレームで、待っていた窓が外されて
/// 終われば次の相で当たる。
///
/// 利用者が動かしている最中のバルーンは、待ちが残っていても値だけを当てる（[`apply_waiting_values`]）。
/// 掴んだまま動かさない間はドラッグの知らせが来ないので、列を残すと、待ちの終わりに手から離れる。
pub fn apply_waiting_ops(world: &mut World, seat: GhostSeatId) {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return;
    };
    for scope in windows.scopes() {
        let Some(char_window) = windows.char_window(scope) else {
            continue;
        };
        if !has_waiting_ops(world, char_window)
            && world.get::<BasisBeforeSwap>(char_window).is_none()
        {
            continue;
        }
        if windows
            .balloon_window(scope)
            .is_some_and(|b| balloon_dragged(world, b))
        {
            apply_waiting_values(world, seat, scope);
            continue;
        }
        let makes_side_auto =
            waiting_ops(world, char_window).any(WaitingBalloonOp::makes_side_auto);
        if op_waits(world, &windows, scope, char_window, makes_side_auto) {
            continue;
        }
        let before = world.entity_mut(char_window).take::<BasisBeforeSwap>();
        let Some(queue) = world.entity_mut(char_window).take::<WaitingBalloonOps>() else {
            continue;
        };
        replay(world, seat, &windows, scope, char_window, before, queue);
    }
}

/// 利用者がバルーンをドラッグしているので、列の操作から位置に関わらない分だけを当てて空にし、材料の写しも外す。
///
/// 残すのは、台本の値・面の値・画面の内に保つ指定・着地の前の印と、バルーンを置いた側である。側は、
/// 操作ごとに届いたときの材料で決める（後から替わった材料で決めると、待たなかったときと違う側になる）。
///
/// 追従の基準と記憶を書く前に呼ぶ。記憶から引く台本の分も、離した後のずらしも、待ちの後に効く値で測る。
pub(crate) fn apply_waiting_values(world: &mut World, seat: GhostSeatId, scope: usize) {
    let Some(char_window) = seat_windows(world, seat).and_then(|w| w.char_window(scope)) else {
        return;
    };
    forget_basis_before_swap(world, char_window);
    let Some(WaitingBalloonOps { ops, kept_face }) =
        world.entity_mut(char_window).take::<WaitingBalloonOps>()
    else {
        return;
    };
    let latest = latest_basis(world, seat, scope, kept_face);
    for Waiting { op, basis, .. } in ops {
        let name = op.name();
        if let (Some(basis), Some(_)) = (basis, &latest) {
            put_seat_state(world, seat, basis);
        }
        keep_value(world, seat, scope, char_window, op);
        info!(
            event = "balloon_op_value_kept",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            op = name,
            "利用者がバルーンをドラッグしているので、預けた操作は位置に関わらない値だけを当てた"
        );
    }
    if let Some(latest) = latest {
        put_seat_state(world, seat, latest);
    }
    mark_user_moved(world, char_window);
}

/// 預けた操作 1 つの、位置に関わらない分を席の今の材料で当てる。
fn keep_value(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    char_window: Entity,
    op: WaitingBalloonOp,
) {
    let mut script_landed = None;
    let mut restores = None;
    match op {
        WaitingBalloonOp::Script { command, landed } => {
            put_script_value(world, seat, scope, char_window, command, landed);
            script_landed = Some(landed);
        }
        // 動かした印が無ければ、標準を解くときに左右の側も決め直す。
        WaitingBalloonOp::Reset { .. } => {
            world.entity_mut(char_window).remove::<BalloonUserMoved>();
        }
        WaitingBalloonOp::Face { .. } => {}
        WaitingBalloonOp::Shell { restored, .. } => restores = Some(!restored.is_empty()),
    }
    let standard = seat_windows(world, seat)
        .zip(seat_state::<DefaultPlacementBasis>(world, seat))
        .and_then(|(windows, basis)| {
            resolve_standard_scopes(world, windows, &basis.source, &basis.balloon)
                .into_iter()
                .find(|s| s.running.input.scope == scope)
        });
    match standard {
        Some(standard) => {
            record_settled(world, char_window, standard.settled);
            world
                .entity_mut(standard.running.balloon_window)
                .insert(BalloonLimit(standard.placement.balloon_limit));
            if let Some(landed) = script_landed {
                note_landing(
                    world,
                    char_window,
                    landed,
                    standard.placement.balloon_offset,
                );
            }
        }
        None => warn!(
            event = "balloon_op_side_unnoted",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            reason = "not_resolved",
            "標準を解けないので、預けた操作の側と画面の内に保つ指定を当てない"
        ),
    }
    match restores {
        Some(true) => mark_user_moved(world, char_window),
        Some(false) => {
            world.entity_mut(char_window).remove::<BalloonUserMoved>();
        }
        None => {}
    }
}

/// 席の今の材料に、預けた面の値 `kept_face` を入れたもの。
fn latest_basis(
    world: &World,
    seat: GhostSeatId,
    scope: usize,
    kept_face: Option<(WindowPosition, WindowPositionRaw)>,
) -> Option<DefaultPlacementBasis> {
    let mut latest = seat_state::<DefaultPlacementBasis>(world, seat).cloned()?;
    if let Some(wp) = kept_face {
        latest.balloon.windowpositions.insert(scope, wp);
    }
    Some(latest)
}

/// 列を、待ちの後に同じ順で届いたときと同じ席の状態を 1 つずつ作りながら当てる。
///
/// 席の材料は操作ごとの控えに替え、終わったら今の材料へ戻す。操作が届いたときの面の大きさは、今の
/// 大きさを面どうしの見た目の大きさの比（元の大きさを作者の DPI で割った比）で直して求め、面が替わる
/// 所では、待ちの後に大きさが着いたときと同じ据え直しを挟む。待ちの間の位置は今の面の大きさで解いて
/// あるので、最初の据え直しがそれを戻す。
///
/// キャラクターの面も同じく直し、面が替わる所と列の終わりで、大きさが着いたときと同じに、言葉で決めた
/// 位置だけを出し直す。待ちの間の位置は、最初の操作が届いたときのキャラクターの面で解いてある
/// （[`char_size_before_waiting_ops`]）。
fn replay(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
    char_window: Entity,
    before: Option<BasisBeforeSwap>,
    WaitingBalloonOps { ops, kept_face }: WaitingBalloonOps,
) {
    let latest = latest_basis(world, seat, scope, kept_face);
    let balloon = windows.balloon_window(scope);
    let delivered =
        |window: Entity| Some((layout_size(world, window)?, landed_face(world, window)?));
    let (delivered, char_delivered) = (balloon.and_then(delivered), delivered(char_window));
    let carried = |delivered: Option<(SizeI, Face)>, face: Option<Face>| {
        let (size, shown) = delivered?;
        Some(face.map_or(size, |face| carry_size(size, face, shown)))
    };
    let size_of = |face| carried(delivered, face);
    let resize = |world: &mut World, from: Option<SizeI>, to: Option<SizeI>| {
        if let (Some(from), Some(to)) = (from, to)
            && from != to
        {
            reanchor_keeping_sizes(world, seat, scope as u32, from, to);
        }
        to
    };

    let char_size_of = |face| carried(char_delivered, face);
    // 解いた大きさと同じ大きさが着いたとみなされて見送られないよう、前の大きさを窓の大きさとして渡す。
    let land_char = |world: &mut World, balloon_at, from: Option<SizeI>, to: Option<SizeI>| {
        if let (Some(from), Some(to)) = (from, to)
            && from != to
        {
            let assumed = [balloon_at, Some((from, char_window))];
            solve_with_sizes(world, assumed, |world| {
                rederive_keyword_on_landing(world, char_window, from, to);
            });
        }
        to
    };

    let mut at = size_of(None);
    let mut char_at = ops
        .first()
        .and_then(|first| char_size_of(first.char_landed));
    if let (Some(BasisBeforeSwap(before)), Some(_)) = (before, &latest) {
        put_seat_state(world, seat, before);
    }
    for waiting in ops {
        let Waiting {
            op,
            basis,
            landed,
            char_landed,
        } = waiting;
        let name = op.name();
        char_at = land_char(world, at.zip(balloon), char_at, char_size_of(char_landed));
        let char_size = char_at.map(|size| (size, char_window));
        let mut to = None;
        solve_with_sizes(world, [None, char_size], |world| {
            to = resize(world, at, size_of(landed));
        });
        at = to;
        // 面の値が前と同じなら、待たずに届いたときと同じく何もしない。
        let same_face = matches!(op, WaitingBalloonOp::Face { .. })
            && seat_state::<DefaultPlacementBasis>(world, seat) == basis.as_ref();
        if let (Some(basis), Some(_)) = (basis, &latest) {
            put_seat_state(world, seat, basis);
        }
        // 台本の値が無い間の初期化・面・シェルは、バルーンの大きさが着いても据え直されないので、バルーン
        // だけは今の大きさで据える。キャラクターの大きさは、どの操作でも届いたときの面の大きさで解く。
        let sized =
            is_script_placed(world, char_window) || matches!(op, WaitingBalloonOp::Script { .. });
        let size = at.filter(|_| sized).zip(balloon);
        solve_with_sizes(world, [size, char_size], |world| match op {
            WaitingBalloonOp::Script { command, landed } => {
                // 標準の位置の材料（`StandardSizes`）は預けたときに書いてある。ここで書くと、
                // その後にシェルやバルーンの切り替えが採寸の値で書いた分を消す。
                place_script_balloon(world, seat, windows, scope, char_window, command, landed);
            }
            WaitingBalloonOp::Reset { trigger, .. } => {
                reset_waited_balloon(world, seat, windows, scope, trigger);
            }
            WaitingBalloonOp::Face { .. } => {
                if !same_face {
                    place_by_face(world, seat, windows, scope);
                }
            }
            WaitingBalloonOp::Shell { restored, .. } => {
                place_waited_shell_balloon(world, seat, windows, scope, &restored);
            }
        });
        info!(
            event = "balloon_op_applied",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            op = name,
            "預けたバルーンの操作を当てた"
        );
    }
    if let Some(latest) = latest {
        put_seat_state(world, seat, latest);
    }
    land_char(world, at.zip(balloon), char_at, char_size_of(None));
    resize(world, at, size_of(None));
}

/// 預けた操作のあるスコープの、キャラクターの窓の大きさ `size` を、最初の操作が届いたときの面の大きさに直す。
///
/// 待ちの間の位置を、最初の操作が届いたときの面で解いたままにする。後から替わった面の分は、列を当てた後に足す。
pub(crate) fn char_size_before_waiting_ops(
    world: &World,
    char_window: Entity,
    size: SizeI,
) -> SizeI {
    let first = world
        .get::<WaitingBalloonOps>(char_window)
        .and_then(|queue| queue.ops.first()?.char_landed);
    match first.zip(landed_face(world, char_window)) {
        Some((face, shown)) => carry_size(size, face, shown),
        None => size,
    }
}

/// 台本の無いスコープに預けた操作があれば、バルーンの大きさ `size` を、最初の操作が届いたときの面の大きさに直す。
///
/// 言葉で決めた位置を待ちの間に出し直すとき、後から替わった面の大きさで解かないために使う。
/// 台本のバルーンは、列を当てるときに面の大きさの差を足し引きするので直さない。
pub(crate) fn size_before_waiting_ops(
    world: &World,
    char_window: Entity,
    balloon: Entity,
    size: SizeI,
) -> SizeI {
    let first = world
        .get::<WaitingBalloonOps>(char_window)
        .and_then(|queue| queue.ops.first()?.landed);
    match first.zip(landed_face(world, balloon)) {
        Some((face, shown)) if !is_script_placed(world, char_window) => {
            carry_size(size, face, shown)
        }
        _ => size,
    }
}

/// 面 `shown` の今の大きさ `size` から、同じ拡大率と表示倍率で面 `face` を描いたときの大きさを求める。
fn carry_size(size: SizeI, face: Face, shown: Face) -> SizeI {
    let carry = |len, face_len, shown_len| {
        carry(
            len,
            (face_len, face.author_dpi),
            (shown_len, shown.author_dpi),
        )
    };
    SizeI {
        width: carry(size.width, face.native.w, shown.native.w),
        height: carry(size.height, face.native.h, shown.native.h),
    }
}

/// 元の長さと作者の DPI の組どうしの比（見た目の長さの比）を `len` に掛ける。
fn carry(len: i32, (face, face_dpi): (u32, u16), (shown, shown_dpi): (u32, u16)) -> i32 {
    let num = i64::from(face) * i64::from(shown_dpi);
    let den = i64::from(shown) * i64::from(face_dpi);
    if num == den || den == 0 {
        return len;
    }
    i32::try_from((i64::from(len) * num + den / 2) / den).unwrap_or(i32::MAX)
}

#[cfg(test)]
#[path = "waiting_balloon_ops_tests.rs"]
mod tests;
