//! 交代モードの盤（どの席の窓を隠し、どの台本を待たせているか）と、盤から読む答え。

pub mod board;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use board::Board;

/// 交代モードの盤の置き場（配送のスレッドも、複製した `Arc` から盤を書く）。
#[derive(Resource, Default)]
pub struct SwapBoard(pub Arc<Mutex<Board>>);

/// 盤の錠を取る（握ったスレッドが落ちていても、残った状態で続ける）。
pub fn lock(board: &Mutex<Board>) -> MutexGuard<'_, Board> {
    board.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 窓を隠している席か（全員の終了に入った後も答えは続く・門の無い席は隠さないので偽）。
pub fn is_hidden(world: &World, seat: GhostSeatId) -> bool {
    world.get_resource::<SwapBoard>().is_some_and(|swap| {
        let board = lock(&swap.0);
        board.is_hidden(seat) && board.key_at(seat).is_some()
    })
}

/// 門の在る席か（SHIORI へ結べずに起きたゴーストの席は偽）。
pub fn is_gated(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<SwapBoard>()
        .is_some_and(|swap| lock(&swap.0).key_at(seat).is_some())
}

/// イベントを止めている席か（隠れていて、台本が順番を待っている・真なら時刻のほかのイベントを送らない）。
pub fn withholds_events(world: &World, seat: GhostSeatId) -> bool {
    let Some(swap) = world.get_resource::<SwapBoard>() else {
        return false;
    };
    let board = lock(&swap.0);
    board.is_hidden(seat)
        && board
            .key_at(seat)
            .is_some_and(|key| board.held_by(key).is_some())
}

#[cfg(any(test, feature = "test-support"))]
impl SwapBoard {
    /// `seat` が隠れて台本を 1 本待たせている盤（テスト用・表示中の席は無い）。
    pub fn withholding_for_test(seat: GhostSeatId) -> Self {
        use areka_talk::{StartTalk, TalkId};
        let mut board = Board::default();
        let key = board.enroll();
        let _ = board.bind(key, seat);
        let unseated = board.enroll();
        board.enter(unseated);
        let admitted = board.admit(key, &StartTalk::new(TalkId(1), "x"), dola::now());
        assert!(matches!(admitted, board::Admitted::Hold { .. }));
        Self(Arc::new(Mutex::new(board)))
    }
}

#[cfg(test)]
#[path = "swap_board_tests.rs"]
mod tests;
