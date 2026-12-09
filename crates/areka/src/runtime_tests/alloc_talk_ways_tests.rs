//! 選択肢と字の装飾の道で、トークを続けても前のトークの物が残らないこと（残骸 0）と、長いトークの山が後に残らないこと。
//!
//! 台本は記録を残さない偽の SHIORI から返す（足場は `alloc_talk_test_support.rs`）。

use alloc_count_kit::{AllocSession, AllocTally};
use areka_kanade::{ChoiceInput, KanadeMsg, ShioriMethod};
use dola::TimePoint;
use tracing::dispatcher::DefaultGuard;

use super::alloc_talk_test_support::{
    CageWiring, CountingTable, Drive, NO_TIMEOUT, SHORT, TalkRig, WARM_ROUNDS, rig_with,
};

const SHORT_ID: &str = "OnMouseDoubleClick";
const LONG_ID: &str = "OnMouseClick";
const LONG_ROUNDS: usize = 4 * WARM_ROUNDS;

/// 選択待ちの時間切れを切る（足場の時刻は実時計より先へ進むので、既定の時間切れが区間に来うる）。
const NO_CHOICE_TIMEOUT: &str = r"\![set,choicetimeout,0]";
const CHOSEN: &str = "c0";
const DECORATED_ROUND: &str = r"\0\s[0]\f[bold,true]ひま\f[color,255,0,0]やなあ。\f[default]\n\s[1000]\1\s[10]\f[bold,true]……\f[default]なに。\n";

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

fn choice_talk(choices: usize) -> String {
    let mut script = format!(r"{NO_TIMEOUT}{NO_CHOICE_TIMEOUT}\0\s[0]\_q");
    for i in 0..choices {
        // 見出しの字は短いトークと同じ物だけにする（新しい字は、字の幅の控えを育てて山に見える）。
        script.push_str(&format!(r"\q[はい{},c{i}]\n", i % 2));
    }
    script.push_str(r"\_q\e");
    script
}

fn decorated_talk(rounds: usize) -> String {
    let mut script = format!(r"{NO_TIMEOUT}\_q");
    for _ in 0..rounds {
        script.push_str(DECORATED_ROUND);
    }
    script.push_str(r"\_q\e");
    script
}

#[derive(Clone, Copy)]
enum Way {
    /// 選択肢を出し、本番の選び方で選び、選んだ先の `OnChoiceSelectEx` が短い台本を返す。
    Choice,
    /// 太字・色・既定へ戻す装飾を切り替える。
    Decoration,
}

impl Way {
    fn short_script(self) -> String {
        match self {
            Way::Choice => choice_talk(2),
            Way::Decoration => decorated_talk(1),
        }
    }

    fn long_script(self) -> String {
        match self {
            Way::Choice => choice_talk(LONG_ROUNDS),
            Way::Decoration => decorated_talk(LONG_ROUNDS),
        }
    }

    fn table(self) -> CountingTable {
        let mut table = CountingTable::from([
            (SHORT_ID, Some(self.short_script())),
            (LONG_ID, Some(self.long_script())),
            ("OnTranslate", None),
        ]);
        if let Way::Choice = self {
            table.insert("OnChoiceSelectEx", Some(format!("{NO_TIMEOUT}{SHORT}")));
        }
        table
    }

    /// 1 本のトークを区間へ入れる物（選択肢の道は、選ぶところまで）。
    fn talk(self, long: bool) -> Vec<Drive<'static>> {
        let raised = Drive::Kanade(if long { &raise_long } else { &raise_short });
        match self {
            Way::Choice => vec![
                raised,
                Drive::Choose(ChoiceInput {
                    id: CHOSEN.to_owned(),
                    label: String::from("はい0"),
                    scope: 0,
                    references: Vec::new(),
                }),
            ],
            Way::Decoration => vec![raised],
        }
    }
}

fn rig_for(way: Way) -> (AllocSession, DefaultGuard, TalkRig) {
    rig_with(
        true,
        CageWiring {
            table: way.table(),
            ..CageWiring::default()
        },
    )
}

/// 温めの後に同じ短いトークを 2 回回し、2 回目の区間の数と SHIORI の呼び出しの数を返す。
fn residue(way: Way, keep: Option<&mut Option<Box<[u8; 40]>>>) -> (AllocTally, usize) {
    let (session, _channels, mut rig) = rig_for(way);
    rig.warm_up(&session);
    rig.counted_via_shiori(&session, &way.talk(false), None);
    let calls = rig.shiori_calls();
    let tally = rig.counted_via_shiori(&session, &way.talk(false), keep);
    let calls = rig.shiori_calls() - calls;
    rig.shutdown();
    (tally, calls)
}

/// 短い → 短いと、長い → 短いを同じ温まりの後に回し、それぞれの区間の数を返す。
fn after_short_and_after_long(way: Way) -> (AllocTally, AllocTally) {
    let (session, _channels, mut rig) = rig_for(way);
    rig.warm_up(&session);
    rig.counted_via_shiori(&session, &way.talk(false), None);
    rig.counted_via_shiori(&session, &way.talk(false), None);
    let two = |first_long| {
        [way.talk(first_long), way.talk(false)]
            .into_iter()
            .flatten()
    };
    let short_short = rig.counted_via_shiori(&session, &two(false).collect::<Vec<_>>(), None);
    let long_short = rig.counted_via_shiori(&session, &two(true).collect::<Vec<_>>(), None);
    rig.shutdown();
    (short_short, long_short)
}

fn assert_long_beyond_warm_up(way: Way) {
    let mark = match way {
        Way::Choice => r"\q[",
        Way::Decoration => r"\f[default]",
    };
    assert!(
        way.long_script().matches(mark).count() >= 4 * WARM_ROUNDS,
        "長いトークは温めの 4 倍の {mark} を持つ"
    );
}

fn assert_no_residue(way: Way, calls_per_talk: usize) {
    let (tally, calls) = residue(way, None);
    assert_eq!(calls, calls_per_talk, "SHIORI の呼び出しの数");
    assert_eq!(tally.live_delta(), 0, "{tally:?}");
}

fn assert_calibration_red(way: Way) {
    let mut kept = None;
    let (tally, _) = residue(way, Some(&mut kept));
    assert_eq!(tally.live_delta(), 40, "{tally:?}");
}

fn assert_high_water(way: Way) {
    assert_long_beyond_warm_up(way);
    let (short_short, long_short) = after_short_and_after_long(way);
    assert!(
        long_short.live_delta() <= short_short.live_delta(),
        "長い → 短い {long_short:?}\n短い → 短い {short_short:?}"
    );
}

#[test]
fn a_second_choice_talk_through_shiori_leaves_no_live_bytes() {
    assert_no_residue(Way::Choice, 4);
}

#[test]
fn one_allocation_carried_out_of_the_choice_talk_turns_the_residue_cage_red() {
    assert_calibration_red(Way::Choice);
}

#[test]
fn a_long_choice_talk_leaves_nothing_beyond_a_short_one() {
    assert_high_water(Way::Choice);
}

#[test]
fn a_second_decorated_talk_through_shiori_leaves_no_live_bytes() {
    assert_no_residue(Way::Decoration, 2);
}

#[test]
fn one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red() {
    assert_calibration_red(Way::Decoration);
}

#[test]
fn a_long_decorated_talk_leaves_nothing_beyond_a_short_one() {
    assert_high_water(Way::Decoration);
}
