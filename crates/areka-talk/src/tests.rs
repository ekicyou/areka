//! [`StartTalk::new`] の既定（出どころがゴースト・厳しくない）を見るテスト。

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
