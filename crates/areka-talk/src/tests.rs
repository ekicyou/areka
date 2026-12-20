//! [`StartTalk::new`] の既定（出どころがゴースト・厳しくない・置き換える）を見るテスト。

use super::*;

/// 従来形コンストラクタ `StartTalk::new` は出どころにゴースト自身を入れる。
#[test]
fn start_talk_new_origin_is_ghost() {
    let msg = StartTalk::new(TalkId(1), "hi");
    assert_eq!(msg.origin, ScriptOrigin::GHOST);
}

/// 従来形コンストラクタ `StartTalk::new` は strict の印を立てない
/// （kanade が自分で始める台本へ strict は及ばない）。
#[test]
fn start_talk_new_is_not_strict() {
    let msg = StartTalk::new(TalkId(1), "hi");
    assert!(!msg.strict);
}

/// 従来形コンストラクタ `StartTalk::new` の種類は「置き換える」。
#[test]
fn start_talk_new_is_replacing() {
    let msg = StartTalk::new(TalkId(1), "hi");
    assert_eq!(msg.kind, StartKind::Replacing);
}

/// 取っ手で解くと、持っているトークの番号と渡した時刻で解く指示を送り口へ 1 つ入れる。
#[test]
fn release_handle_sends_release_wait_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let line = ReleaseLine::new(move |talk_id, at| tx.send((talk_id, at)).is_ok());
    let handle = ReleaseHandle::new(TalkId(7), line);
    assert_eq!(handle.talk_id(), TalkId(7));

    handle.release(dola::time::testing::at_ms(1200)).unwrap();

    let sent: Vec<(TalkId, TimePoint)> = rx.try_iter().collect();
    assert_eq!(sent, [(TalkId(7), dola::time::testing::at_ms(1200))]);
}

/// 受け箱が止まった後の送りは失敗を返すだけで、panic しない。
#[test]
fn release_after_receiver_stopped_returns_error() {
    let (tx, rx) = std::sync::mpsc::channel::<(TalkId, TimePoint)>();
    drop(rx);
    let line = ReleaseLine::new(move |talk_id, at| tx.send((talk_id, at)).is_ok());
    let handle = ReleaseHandle::new(TalkId(7), line);

    assert!(handle.release(dola::time::testing::at_ms(0)).is_err());
}
