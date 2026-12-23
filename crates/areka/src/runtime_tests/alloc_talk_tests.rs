//! トークを続けても前のトークの物が残らないこと（残骸 0）と、長いトークの山が後に残らないこと。
//!
//! 足場（トークの終わりを数える門・温め・数える区間）は `alloc_talk_test_support.rs` にある。

use alloc_count_kit::AllocTally;
use areka_kanade::{KanadeMsg, ShioriMethod};

use super::alloc_talk_test_support::{
    CageWiring, CountingTable, Drive, NO_TIMEOUT, SHORT, Talk, long_talk, rig, rig_with,
};

fn residue(keep: Option<&mut Option<Box<[u8; 40]>>>) -> AllocTally {
    let (session, _channels, mut rig) = rig(true);
    rig.warm_up(&session);
    rig.counted(&session, &[Talk::Framed(SHORT)], None);
    let tally = rig.counted(&session, &[Talk::Framed(SHORT)], keep);
    rig.shutdown();
    tally
}

#[test]
fn a_second_identical_talk_leaves_no_live_bytes() {
    let tally = residue(None);
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

#[test]
fn one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red() {
    let mut kept = None;
    let tally = residue(Some(&mut kept));
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}

/// 短い → 短いと、長い → 短いを同じ温まりの後に回し、それぞれの区間の生きている量を返す。
/// 長いトークは、山に積む形とフレームごとに捌く形の 2 通りを続けて回す。
fn after_short_and_after_long(talk_lane: bool) -> (AllocTally, AllocTally) {
    let (session, _channels, mut rig) = rig(talk_lane);
    let long = long_talk();
    rig.warm_up(&session);
    let short = Talk::Framed(SHORT);
    rig.counted(&session, &[short], None);
    rig.counted(&session, &[short], None);
    let short_short = rig.counted(&session, &[short, short], None);
    let long_short = rig.counted(
        &session,
        &[Talk::Piled(&long), Talk::Framed(&long), short],
        None,
    );
    rig.shutdown();
    (short_short, long_short)
}

#[test]
fn a_long_talk_leaves_nothing_beyond_a_short_one() {
    let (short_short, long_short) = after_short_and_after_long(true);
    assert_eq!(
        long_short.live_delta(),
        short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}

#[test]
fn talk_commands_kept_on_the_steady_lane_turn_the_high_water_cage_red() {
    let (short_short, long_short) = after_short_and_after_long(false);
    assert!(
        long_short.live_delta() > short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}

const RAISED: &str = "OnMouseDoubleClick";

fn raise(_now: dola::TimePoint) -> KanadeMsg {
    KanadeMsg::RaiseEvent {
        id: RAISED.to_owned(),
        references: Vec::new(),
        method: ShioriMethod::Get,
        reply: None,
    }
}

/// SHIORI を通る同じトークを 2 回回し、2 回目の区間の数と SHIORI の呼び出しの数を返す。
fn residue_through_shiori() -> (AllocTally, usize) {
    let table = CountingTable::from([
        (RAISED, Some(format!("{NO_TIMEOUT}{SHORT}"))),
        ("OnTranslate", None),
    ]);
    let (session, _channels, mut rig) = rig_with(
        true,
        CageWiring {
            table,
            ..CageWiring::default()
        },
    );
    rig.warm_up(&session);
    rig.counted_via_shiori(&session, &[Drive::Kanade(&raise)], None);
    let calls = rig.shiori_calls();
    let tally = rig.counted_via_shiori(&session, &[Drive::Kanade(&raise)], None);
    let calls = rig.shiori_calls() - calls;
    rig.shutdown();
    (tally, calls)
}

#[test]
fn a_second_identical_talk_through_the_counting_shiori_leaves_no_live_bytes() {
    let (tally, calls) = residue_through_shiori();
    assert_eq!(calls, 2, "イベントと OnTranslate の 2 回");
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}
