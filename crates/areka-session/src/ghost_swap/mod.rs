//! 交代モード（起きているゴーストのうち 1 体だけを出し、台本の順に入れ替える）。

pub(crate) mod board;
mod director;
pub(crate) mod gate;
pub(crate) mod handover;
mod memory;
pub(crate) mod windows;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use areka_runtime::talk_clock::TalkClock;
use bevy_ecs::prelude::*;
use wintf::ecs::world::TickWaker;

use crate::seat_closing::{is_closing, refusal_all};
use board::{Board, GateKey, Held, Mode};
pub use handover::name_candidate;
pub use memory::{read_remembered, set_remembered};

/// 交代モードの置き場（ゴーストごとの門と状態機械を分け合う）。
#[derive(Resource)]
struct GhostSwap {
    board: Arc<Mutex<Board>>,
    clock: TalkClock,
    /// 起こした実行系の鍵（席を据えるまで預かる）。
    pending: Option<GateKey>,
}

/// 交代モードの置き場を据え、進行役の系を登録する（切で始まる・系の登録のときに 1 回）。
pub fn install(world: &mut World) {
    world.insert_resource(GhostSwap {
        board: Arc::default(),
        clock: TalkClock::new(Arc::new(dola::now)),
        pending: None,
    });
    director::register(world);
}

fn lock(board: &Mutex<Board>) -> MutexGuard<'_, Board> {
    board.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 起きた順の席の全部。
fn seats(world: &World) -> Vec<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()
        .into_iter()
        .flat_map(|index| index.in_boot_order())
        .collect()
}

/// 入の間と、入から全員の終了に入った後の表示中の席（切の間と、席が既に降りている時は `None`）。
///
/// 注文の宛先・後始末・MCP の省略が使う。
pub fn displayed_seat(world: &World) -> Option<GhostSeatId> {
    let seat = lock(&world.get_resource::<GhostSwap>()?.board).displayed_seat()?;
    seats(world).contains(&seat).then_some(seat)
}

/// 交代モードが入か（全員の終了に入った後は切。メニューの印が読む）。
pub fn is_on(world: &World) -> bool {
    world
        .get_resource::<GhostSwap>()
        .is_some_and(|swap| matches!(lock(&swap.board).mode(), Mode::On))
}

/// 窓を隠している席か（全員の終了に入った後も答えは続く・門の無い席は隠さないので偽）。
pub(crate) fn is_hidden(world: &World, seat: GhostSeatId) -> bool {
    world.get_resource::<GhostSwap>().is_some_and(|swap| {
        let board = lock(&swap.board);
        board.is_hidden(seat) && board.key_at(seat).is_some()
    })
}

/// 台本が順番待ちの隠れているゴーストの席か（真なら時刻のほかのイベントを送らない）。
pub(crate) fn withholds_events(world: &World, seat: GhostSeatId) -> bool {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return false;
    };
    let board = lock(&swap.board);
    board.is_hidden(seat)
        && board
            .key_at(seat)
            .is_some_and(|key| board.held_by(key).is_some())
}

/// 台本が順番待ちの隠れているゴーストの席なら、送らないイベント `name` を記録して真を返す（後から送らない）。
pub fn withhold_event(world: &World, seat: GhostSeatId, name: &str) -> bool {
    let withheld = withholds_events(world, seat);
    if withheld {
        tracing::info!(
            event = "ghost_swap_event_withheld",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            name,
            "[ghost_swap] 台本が順番待ちのゴーストへイベントを送らない"
        );
    }
    withheld
}

/// 席のゴーストが起動の途中か（台本をまだ渡していない）。交代モードの入り切りによらない。
/// 席に門が無い（SHIORI へ結べずに起きた）ときと、置き場が無いときは偽。
pub fn is_booting(world: &World, seat: GhostSeatId) -> bool {
    world.get_resource::<GhostSwap>().is_some_and(|swap| {
        let board = lock(&swap.board);
        board.key_at(seat).is_some_and(|key| board.is_booting(key))
    })
}

/// 交代モードを入り切りし、入ったら真を返す。入る時は操作した席 `operated` を表示中にする。
///
/// 全員の終了の最中と、門の無い席からの入りは、記録して断る。
pub fn toggle(world: &mut World, operated: GhostSeatId) -> bool {
    let Some(board) = world
        .get_resource::<GhostSwap>()
        .map(|s| Arc::clone(&s.board))
    else {
        refuse(world, operated, "not_installed");
        return false;
    };
    let mode = lock(&board).mode();
    let entered = match mode {
        Mode::Suspended { .. } => Err("closing"),
        _ if refusal_all(world).is_some() => Err("closing"),
        Mode::Off => enter(world, &board, operated).map(|()| true),
        Mode::On => {
            leave(world, &board, operated);
            Ok(false)
        }
    };
    match entered {
        Ok(entered) => {
            memory::remember(world, entered);
            TickWaker::new().wake();
            entered
        }
        Err(reason) => {
            refuse(world, operated, reason);
            false
        }
    }
}

fn refuse(world: &World, operated: GhostSeatId, reason: &'static str) {
    tracing::info!(
        event = "ghost_swap_switch_refused",
        seat = operated.get(),
        ghost = seat_ghost_name(world, operated),
        reason,
        "[ghost_swap] 交代モードの入り切りを断った"
    );
}

/// 操作した席を表示中にして入り、隠す側のトークを止めて窓を隠す。
fn enter(
    world: &mut World,
    board: &Mutex<Board>,
    operated: GhostSeatId,
) -> Result<(), &'static str> {
    let seats = seats(world);
    let closing: Vec<_> = seats.iter().filter(|&&s| is_closing(world, s)).collect();
    let (talking, hidden) = {
        let mut board = lock(board);
        let shown = board.key_at(operated).ok_or("no_gate")?;
        for &&seat in &closing {
            if let Some(key) = board.key_at(seat) {
                // 切の間は待ち行列も予約も空なので、外れる物は無い。
                let _ = board.mark_closing(key);
            }
        }
        let talking: Vec<_> = board
            .enter(shown)
            .into_iter()
            .map(|(key, talk_id)| (board.seat_of(key), talk_id))
            .collect();
        let hidden = seats
            .iter()
            .filter(|&&seat| board.is_hidden(seat) && board.key_at(seat).is_some())
            .count();
        (talking, hidden)
    };
    tracing::info!(
        event = "ghost_swap_entered",
        seat = operated.get(),
        ghost = seat_ghost_name(world, operated),
        hidden,
        "[ghost_swap] 交代モードに入った"
    );
    for (seat, talk_id) in talking {
        let delivered = director::send(world, seat, DispatcherMsg::CancelChoice { talk_id });
        tracing::info!(
            event = "ghost_swap_dropped",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |seat| seat_ghost_name(world, seat)),
            talk_id = talk_id.0,
            delivered,
            reason = "hidden_on_enter",
            "[ghost_swap] 隠すゴーストの再生中のトークを止めた"
        );
    }
    windows::sync_all(world);
    Ok(())
}

/// 切り、全員の窓を出してから、待っていた台本を届いた順に放す。
fn leave(world: &mut World, board: &Mutex<Board>, operated: GhostSeatId) {
    let (waiting, handover) = {
        let mut board = lock(board);
        let removed = board.leave();
        let waiting: Vec<_> = removed
            .held
            .iter()
            .map(|held| (board.seat_of(held.key), held.talk_id))
            .collect();
        let handover = removed
            .handover
            .map(|(to, cause)| (board.seat_of(to), cause));
        (waiting, handover)
    };
    if let Some((seat, cause)) = handover {
        let ghost = seat.map_or("", |seat| seat_ghost_name(world, seat));
        gate::record_handover_removed(cause, seat, ghost, "mode_left");
    }
    windows::sync_all(world);
    let mut released = 0;
    for (i, (seat, talk_id)) in waiting.into_iter().enumerate() {
        released += usize::from(director::release_held(world, seat, talk_id, i + 1));
    }
    tracing::info!(
        event = "ghost_swap_left",
        seat = operated.get(),
        ghost = seat_ghost_name(world, operated),
        released,
        "[ghost_swap] 交代モードを切った"
    );
}

/// 席のゴーストが起動を終えたことを伝え、進行役を起こす（この相手への予約の番が来る）。
pub(crate) fn boot_ended(world: &World, seat: GhostSeatId) {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return;
    };
    {
        let mut board = lock(&swap.board);
        let Some(key) = board.key_at(seat) else {
            return;
        };
        board.booted(key);
    }
    TickWaker::new().wake();
}

/// 1 体の終了を受け付けた席を止まりかけにし、待っていた開始と予約を捨てる（終了の指示を送る前に呼ぶ）。
///
/// 以後その席の開始（別れの台詞）は待たされず、表示中の席なら降りるまで表示を替えない。
pub(crate) fn mark_closing(world: &World, seat: GhostSeatId) {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return;
    };
    let removed = {
        let mut board = lock(&swap.board);
        let Some(key) = board.key_at(seat) else {
            return;
        };
        board.mark_closing(key)
    };
    for held in &removed.held {
        discard(world, Some(seat), held, "closing", None);
    }
    if let Some((_, cause)) = removed.handover {
        let ghost = seat_ghost_name(world, seat);
        gate::record_handover_removed(cause, Some(seat), ghost, "target_stopped");
    }
    TickWaker::new().wake();
}

/// 全員の終了に入り、順番の決まりを外して、待っていた開始と予約を全部捨てる（席を降ろし始める前に呼ぶ）。
///
/// 以後どの開始も待たされない。どの席が隠れているかの答えは変わらない。
pub(crate) fn suspend(world: &World, why: &'static str) {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return;
    };
    let (held, handover) = {
        let mut board = lock(&swap.board);
        let was_on = board.mode() == Mode::On;
        let removed = board.suspend();
        if !was_on {
            // 切の間と、もう全員の終了に入った後は、待っている物が無い。
            return;
        }
        let held: Vec<_> = removed
            .held
            .into_iter()
            .map(|held| (board.seat_of(held.key), held))
            .collect();
        let handover = removed
            .handover
            .map(|(to, cause)| (board.seat_of(to), cause));
        (held, handover)
    };
    tracing::info!(
        event = "ghost_swap_suspended",
        dropped = held.len(),
        reason = why,
        "[ghost_swap] 全員の終了に入り、順番の決まりを外した"
    );
    for (seat, held) in &held {
        discard(world, *seat, held, why, None);
    }
    if let Some((seat, cause)) = handover {
        let ghost = seat.map_or("", |seat| seat_ghost_name(world, seat));
        gate::record_handover_removed(cause, seat, ghost, why);
    }
}

/// トークの完了を待つ操作 `operation` を受け付けた席の、待っている開始を種類を問わず捨てる。
///
/// 捨てないと、操作は開始の完了を、進行役は操作の終わりを待って、互いに待ち合う。
pub(crate) fn drop_own_held(world: &World, seat: GhostSeatId, operation: &'static str) {
    let held = world.get_resource::<GhostSwap>().and_then(|swap| {
        let mut board = lock(&swap.board);
        let key = board.key_at(seat)?;
        board.drop_held(key)
    });
    if let Some(held) = held {
        discard(
            world,
            Some(seat),
            &held,
            "operation_started",
            Some(operation),
        );
        TickWaker::new().wake();
    }
}

/// 待ち行列から外した開始を、席の dispatcher にも捨てさせる（kanade へ中断の完了が届く）。
fn discard(
    world: &World,
    seat: Option<GhostSeatId>,
    held: &Held,
    reason: &'static str,
    operation: Option<&'static str>,
) {
    let talk_id = held.talk_id;
    let delivered = director::send(world, seat, DispatcherMsg::DropHeld { talk_id, reason });
    tracing::info!(
        event = "ghost_swap_dropped",
        seat = seat.map(GhostSeatId::get),
        ghost = seat.map_or("", |seat| seat_ghost_name(world, seat)),
        talk_id = talk_id.0,
        delivered,
        reason,
        operation,
        "[ghost_swap] 待っていた台本を再生せずに捨てた"
    );
}

/// 試験用: 起きている席の全部へ鍵を結び、`displayed` を表示中にして入にする（窓・台本は触らない）。
#[cfg(any(test, feature = "test-support"))]
pub fn enter_for_test(world: &mut World, displayed: GhostSeatId) {
    let seats = seats(world);
    let board = Arc::clone(&world.resource::<GhostSwap>().board);
    let mut board = lock(&board);
    for seat in seats {
        let key = board.enroll();
        let _ = board.bind(key, seat);
        if seat == displayed {
            board.enter(key);
        }
    }
}

/// 試験用: 隠れている席の台本を 1 本、待ち行列へ入れる。
#[cfg(any(test, feature = "test-support"))]
pub fn hold_for_test(world: &mut World, seat: GhostSeatId) {
    use areka_kanade::talk::{StartTalk, TalkId};
    let mut board = lock(&world.resource::<GhostSwap>().board);
    let key = board.key_at(seat).expect("席に鍵が結ばれている");
    let admitted = board.admit(key, &StartTalk::new(TalkId(1), "x"), dola::now());
    assert!(matches!(admitted, board::Admitted::Hold { .. }));
}

/// 試験用: 席に、起動の途中の実行系を結ぶ。
#[cfg(any(test, feature = "test-support"))]
pub fn mark_booting_for_test(world: &mut World, seat: GhostSeatId) {
    let mut board = lock(&world.resource::<GhostSwap>().board);
    let key = board.enroll();
    let _ = board.bind(key, seat);
}

/// 試験用: 席を止まりかけにする（`mark_closing` の口）。
#[cfg(any(test, feature = "test-support"))]
pub fn mark_closing_for_test(world: &World, seat: GhostSeatId) {
    mark_closing(world, seat);
}

#[cfg(test)]
#[path = "booting_tests.rs"]
mod booting_tests;

#[cfg(test)]
#[path = "close_all_tests.rs"]
mod close_all_tests;

#[cfg(test)]
#[path = "closing_tests.rs"]
mod closing_tests;

#[cfg(test)]
#[path = "displayed_seat_tests.rs"]
mod displayed_seat_tests;

#[cfg(test)]
#[path = "enter_tests.rs"]
mod enter_tests;

#[cfg(test)]
#[path = "off_mode_tests.rs"]
mod off_mode_tests;

#[cfg(test)]
#[path = "operation_tests.rs"]
mod operation_tests;

#[cfg(test)]
#[path = "rebind_tests.rs"]
mod rebind_tests;

#[cfg(test)]
#[path = "switch_flow_tests.rs"]
mod switch_flow_tests;

#[cfg(test)]
#[path = "vacancy_tests.rs"]
mod vacancy_tests;

#[cfg(test)]
#[path = "withhold_tests.rs"]
mod withhold_tests;
