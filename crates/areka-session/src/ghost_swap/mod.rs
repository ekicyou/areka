//! 交代モード（起きているゴーストのうち 1 体だけを出し、台本の順に入れ替える）。

pub mod board;
mod director;
pub(crate) mod gate;
pub(crate) mod windows;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use areka_runtime::talk_clock::TalkClock;
use bevy_ecs::prelude::*;

use board::{Board, GateKey};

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

#[cfg(test)]
#[path = "rebind_tests.rs"]
mod rebind_tests;
