//! 状態機械のテストの組み立て（席に結んだ鍵と開始）。

use areka_kanade::talk::{StartKind, StartTalk, TalkId};
use dola::TimePoint;

use super::{Admitted, Board, GateKey, SwitchCause, Turn};
use crate::seat_roster::tests::seats;

pub(super) const PASS: Admitted = Admitted::Pass { superseded: None };

/// 交代モードが切の Board と、別々の席に結んだ、起動を終えた鍵。
pub(super) fn board_off<const N: usize>() -> (Board, [GateKey; N]) {
    let mut board = Board::default();
    let seats = seats(N);
    let keys = std::array::from_fn(|i| {
        let key = board.enroll();
        let _ = board.bind(key, seats[i]);
        board.booted(key);
        key
    });
    (board, keys)
}

/// 交代モードが入で、最初の鍵が表示中の Board。
pub(super) fn board_on<const N: usize>() -> (Board, [GateKey; N]) {
    let (mut board, keys) = board_off();
    board.enter(keys[0]);
    (board, keys)
}

pub(super) fn start(talk_id: u64, script: &str, kind: StartKind) -> StartTalk {
    StartTalk {
        kind,
        ..StartTalk::new(TalkId(talk_id), script)
    }
}

/// 話していないときだけ始まる開始（時刻のイベントの返事など）。
pub(super) fn idle(talk_id: u64) -> StartTalk {
    start(talk_id, "x", StartKind::WhenIdle)
}

/// 今のトークを置き換える開始（利用者の操作の返事など）。
pub(super) fn replacing(talk_id: u64) -> StartTalk {
    start(talk_id, "x", StartKind::Replacing)
}

pub(super) fn hold(position: usize) -> Admitted {
    Admitted::Hold {
        position,
        superseded: None,
    }
}

/// 同じ場所で古い開始 `old` と入れ替わる答え。
pub(super) fn superseding(position: usize, old: u64) -> Admitted {
    Admitted::Hold {
        position,
        superseded: Some(TalkId(old)),
    }
}

/// 待ち行列の台本の番で表示を替える番。
pub(super) fn switch(from: GateKey, to: GateKey, talk_id: u64) -> Turn {
    Turn::Switch {
        from: Some(from),
        to,
        release: Some(TalkId(talk_id)),
        cause: SwitchCause::Queue,
    }
}

/// 表示中のゴーストが `talk_id` を話し、`end` に終える。
pub(super) fn talk_until(board: &mut Board, key: GateKey, talk_id: u64, end: TimePoint) {
    assert_eq!(board.admit(key, &replacing(talk_id), end), PASS);
    assert!(board.ended(key, TalkId(talk_id), end));
}
