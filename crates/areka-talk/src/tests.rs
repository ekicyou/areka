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

/// 取っ手で解くと、持っているトークの番号と渡した時刻で `ReleaseWait` を話し手へ 1 つ送る。
#[test]
fn release_handle_sends_release_wait_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = ReleaseHandle::new(TalkId(7), tx);
    assert_eq!(handle.talk_id(), TalkId(7));

    handle.release(dola::time::testing::at_ms(1200)).unwrap();

    let sent: Vec<TalkCommand> = rx.try_iter().collect();
    assert!(
        matches!(
            sent.as_slice(),
            [TalkCommand::ReleaseWait { talk_id: TalkId(7), at }] if *at == dola::time::testing::at_ms(1200)
        ),
        "{sent:?}"
    );
}
