//! SHIORI を通る道（emo2 の実の台本・汎用のトーク・トークの無い毎秒の往復）の残骸 0 と高水位。
//!
//! 足場（トークの終わりを数える門・温め・数える区間・記録を残さない偽の SHIORI）は `alloc_talk_test_support.rs` にある。

use alloc_count_kit::AllocTally;
use areka_kanade::{KanadeMsg, ShioriMethod};
use dola::TimePoint;

use super::alloc_talk_test_support::{
    CageWiring, CountingTable, Drive, NO_TIMEOUT, SHORT, WARM_ROUNDS, long_talk, rig_with,
};

const SHORT_ID: &str = "OnMouseDoubleClick";
const LONG_ID: &str = "OnMouseMove";
const SECOND_ID: &str = "OnSecondChange";
const TRANSLATE_ID: &str = "OnTranslate";

/// emo2 の 1 時間の走りの台本と同じ形の 1 本（台詞ごとに着せ替えの bind を 6 個・待ち・段の改行・
/// スコープの切り替え・名前のサーフェス）。名前は 1 つの面にだけ解ける物を選ぶ（2 つの面に解ける名は
/// 選びが乱数で、数が揺れる）。
const EMO2_SHORT: &str = concat!(
    r"\0\s[1000]\![bind,腕,伸び,1]\![bind,紅,差し,0]\![bind,口,にこっ,1]",
    r"\![bind,眉,通常,1]\![bind,目,通常,1]\![bind,まばたき,通常,1]",
    r"ひまやなあ。\_w[300]なんかおもろいことないん？\n[150]",
    r"\p[1]\s[笑顔]……別に。\_w[200]\n[150]",
    r"\p[0]\s[1000]\![bind,腕,組み,1]\![bind,紅,差し,1]\![bind,口,む？,1]",
    r"\![bind,眉,オコ,1]\![bind,目,ジトー,1]\![bind,まばたき,ジトー,1]",
    r"つれへんなあ。\e",
);
/// [`EMO2_SHORT`] と同じ着せ替えの往復（一気に出す長いトークで重ねる）。一気に出すトークでも待ちは
/// 実時計で待つので、待ちは短くする（長いと止まりの打ち切りに掛かる）。
const EMO2_ROUND: &str = concat!(
    r"\p[0]\s[1000]\![bind,腕,伸び,1]\![bind,紅,差し,0]\![bind,口,にこっ,1]",
    r"\![bind,眉,通常,1]\![bind,目,通常,1]\![bind,まばたき,通常,1]",
    r"ひまやなあ。\_w[10]\n[150]",
    r"\p[1]\s[笑顔]……別に。\_w[10]\n[150]",
    r"\p[0]\s[1000]\![bind,腕,組み,1]\![bind,紅,差し,1]\![bind,口,む？,1]",
    r"\![bind,眉,オコ,1]\![bind,目,ジトー,1]\![bind,まばたき,ジトー,1]",
    r"つれへんなあ。\n[150]",
);
/// 温まりのトーク（16 往復）の 4 倍。
const EMO2_ROUNDS: usize = 64;

fn emo2_long() -> String {
    format!(r"\_q{}\_q\e", EMO2_ROUND.repeat(EMO2_ROUNDS))
}

fn raise(id: &str) -> KanadeMsg {
    KanadeMsg::RaiseEvent {
        id: id.to_owned(),
        references: Vec::new(),
        method: ShioriMethod::Get,
        reply: None,
    }
}

fn raise_short(_now: TimePoint) -> KanadeMsg {
    raise(SHORT_ID)
}

fn raise_long(_now: TimePoint) -> KanadeMsg {
    raise(LONG_ID)
}

fn second_change(now: TimePoint) -> KanadeMsg {
    KanadeMsg::Tick { now }
}

/// 短いトークと長いトークを返す表。
fn talk_table(short: &str, long: &str) -> CountingTable {
    CountingTable::from([
        (SHORT_ID, Some(format!("{NO_TIMEOUT}{short}"))),
        (LONG_ID, Some(format!("{NO_TIMEOUT}{long}"))),
        (TRANSLATE_ID, None),
    ])
}

fn second_table() -> CountingTable {
    CountingTable::from([(SECOND_ID, None)])
}

fn wiring(table: CountingTable) -> CageWiring {
    CageWiring {
        table,
        piled_shiori_talks: true,
        ..CageWiring::default()
    }
}

/// 同じ入れ方を温まりの後に 3 回回し、3 回目の区間の数と SHIORI の呼び出しの数を返す。
fn residue(
    table: CountingTable,
    send: &dyn Fn(TimePoint) -> KanadeMsg,
    keep: Option<&mut Option<Box<[u8; 40]>>>,
) -> (AllocTally, usize) {
    let (session, _channels, mut rig) = rig_with(true, wiring(table));
    rig.warm_up(&session);
    // 着せ替えを行き来するトークは、2 本目に 48 B を 1 つ残す（その後は残さない）。
    for _ in 0..2 {
        rig.counted_via_shiori(&session, &[Drive::Kanade(send)], None);
    }
    let calls = rig.shiori_calls();
    let tally = rig.counted_via_shiori(&session, &[Drive::Kanade(send)], keep);
    let calls = rig.shiori_calls() - calls;
    rig.shutdown();
    (tally, calls)
}

/// 短い → 短いと、長い → 短いを同じ温まりの後に SHIORI から回し、それぞれの区間の数を返す。
fn after_short_and_after_long(table: CountingTable) -> (AllocTally, AllocTally) {
    let (session, _channels, mut rig) = rig_with(true, wiring(table));
    rig.warm_up(&session);
    let short = || Drive::Kanade(&raise_short);
    rig.counted_via_shiori(&session, &[short()], None);
    rig.counted_via_shiori(&session, &[short()], None);
    let short_short = rig.counted_via_shiori(&session, &[short(), short()], None);
    let long_short = rig.counted_via_shiori(&session, &[Drive::Kanade(&raise_long), short()], None);
    rig.shutdown();
    (short_short, long_short)
}

fn line_breaks(script: &str) -> usize {
    script.matches(r"\n").count()
}

/// 長いトークの行は、温まりの 4 倍の行を持つ足場の長いトークより少なくない。
fn assert_long_beyond_warm_up(long: &str) {
    // 温まりの 1 往復は改行 2 つ。
    let floor = 4 * WARM_ROUNDS * 2;
    assert!(
        line_breaks(long) >= floor,
        "長いトークの行 {} < 温まりの 4 倍 {floor}",
        line_breaks(long)
    );
}

fn assert_high_water(short: &str, long: &str) {
    assert_long_beyond_warm_up(long);
    let (short_short, long_short) = after_short_and_after_long(talk_table(short, long));
    assert!(
        long_short.live_delta() <= short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}

#[test]
fn a_second_emo2_talk_through_shiori_leaves_no_live_bytes() {
    let (tally, calls) = residue(talk_table(EMO2_SHORT, &emo2_long()), &raise_short, None);
    assert_eq!(calls, 2, "イベントと OnTranslate の 2 回");
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

#[test]
fn one_allocation_carried_out_of_the_second_emo2_talk_turns_its_cage_red() {
    let mut kept = None;
    let (tally, _) = residue(
        talk_table(EMO2_SHORT, &emo2_long()),
        &raise_short,
        Some(&mut kept),
    );
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}

#[test]
fn a_long_emo2_talk_through_shiori_leaves_nothing_beyond_a_short_one() {
    assert_high_water(EMO2_SHORT, &emo2_long());
}

#[test]
fn a_second_talk_through_shiori_leaves_no_live_bytes() {
    let (tally, calls) = residue(talk_table(SHORT, &long_talk()), &raise_short, None);
    assert_eq!(calls, 2, "イベントと OnTranslate の 2 回");
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

#[test]
fn one_allocation_carried_out_of_the_second_talk_through_shiori_turns_its_cage_red() {
    let mut kept = None;
    let (tally, _) = residue(
        talk_table(SHORT, &long_talk()),
        &raise_short,
        Some(&mut kept),
    );
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}

#[test]
fn a_long_talk_through_shiori_leaves_nothing_beyond_a_short_one() {
    assert_high_water(SHORT, &long_talk());
}

#[test]
fn a_second_silent_second_change_round_trip_leaves_no_live_bytes() {
    let (tally, calls) = residue(second_table(), &second_change, None);
    assert_eq!(calls, 1, "OnSecondChange の 1 回");
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

#[test]
fn one_allocation_carried_out_of_the_second_change_round_trip_turns_its_cage_red() {
    let mut kept = None;
    let (tally, _) = residue(second_table(), &second_change, Some(&mut kept));
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}
