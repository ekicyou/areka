//! 選択肢・字の装飾・箱の文字・バルーンの時間切れの道で、トークを続けても前のトークの物が残らないこと（残骸 0）と、長いトークの山が後に残らないこと。
//!
//! 台本は記録を残さない偽の SHIORI から返す（足場は `alloc_talk_test_support.rs`）。

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use alloc_count_kit::{AllocSession, AllocTally};
use areka_emo_compose::{EmoWorld, fold_boxes};
use areka_input::user_response::{self, KindSet, PER_KIND_CAP, ResponseBody, ResponseKind};
use areka_kanade::{ChoiceInput, KanadeMsg, ShioriMethod};
use areka_parsers::shell::{parse, parse_boxes};
use areka_runtime::shell_box_assets::ShellBoxAssets;
use dola::TimePoint;
use tracing::dispatcher::DefaultGuard;

use super::alloc_talk_test_support::{
    CageWiring, CountingTable, Drive, NO_TIMEOUT, SHORT, TalkRig, WARM_ROUNDS, long_talk, rig_with,
};

const SHORT_ID: &str = "OnMouseDoubleClick";
const LONG_ID: &str = "OnMouseClick";
const LONG_ROUNDS: usize = 4 * WARM_ROUNDS;

/// 選択待ちの時間切れを切る（足場の時刻は実時計より先へ進むので、既定の時間切れが区間に来うる）。
const NO_CHOICE_TIMEOUT: &str = r"\![set,choicetimeout,0]";
const CHOSEN: &str = "c0";
const CHOSEN_LABEL: &str = "はい0";
const DECORATED_ROUND: &str = r"\0\s[0]\f[bold,true]ひま\f[color,255,0,0]やなあ。\f[default]\n\s[1000]\1\s[10]\f[bold,true]……\f[default]なに。\n";

/// サーフェス 0 に箱 `talk`（emo2 のシェルは箱を持たない）。
const BOX_SHELL: &str = "\
balloon.talk
{
size,100,40
}
surface0
{
element1,balloon,talk,10,10
}
";
/// \0 は箱のあるサーフェス 0 のまま、\1 は箱の無いサーフェス 10 で話す。
const BOX_ROUND: &str = r"\0\s[0]ひまやなあ。\n\1\s[10]……なに。\n";
/// [`BOX_ROUND`] の \0 が往復ごとに箱の無い 1000 を経る形（長いトークの間に面の指令が出ないと、
/// 足場の進みが止まって見える）。
const BOX_LONG_ROUND: &str = r"\0\s[1000]\s[0]ひまやなあ。\n\1\s[10]……なに。\n";

const TIMED_ID: &str = "OnMouseWheel";
const TIMEOUT_ID: &str = "OnBalloonTimeout";
/// 足場の時刻が実時計より先へ出る幅（時間切れを待たせる 1 本のトークと、その後の落ち着かせの間）より長い。
const BALLOON_TIMEOUT: Duration = Duration::from_millis(1000);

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

/// 時間切れの計り始め（トークの終わり）は実時計なので、足場の時刻に実時計が追いついてから送る
/// （前の時間切れで足場の時刻を先へ進めたままだと、トークの終わった直後に時間切れが来る）。
fn raise_timed(now: TimePoint) -> KanadeMsg {
    if let Some(ahead) = now.span_since(dola::now()) {
        std::thread::sleep(ahead.to_std());
    }
    raise(TIMED_ID)
}

fn timed_talk() -> String {
    format!(
        r"\![set,balloontimeout,{}]\_q{SHORT}",
        BALLOON_TIMEOUT.as_millis()
    )
}

fn box_talk(round: &str, rounds: usize) -> String {
    format!(r"{NO_TIMEOUT}\_q{}\_q\e", round.repeat(rounds))
}

fn box_shell() -> ShellBoxAssets {
    let text_world = EmoWorld::build(&parse(BOX_SHELL));
    let (layout, report) = fold_boxes(&parse_boxes(BOX_SHELL), &BTreeMap::new(), &text_world);
    assert_eq!(report.issues, vec![], "文面は誤りを持たない");
    ShellBoxAssets {
        layout,
        aliases: text_world.alias_snapshot(),
        surface_ids: BTreeSet::from([0, 10, 1000]),
        ..ShellBoxAssets::default()
    }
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
    /// シェルの箱へ字を出す。
    Box,
    /// トークの後に、短い時間切れの値のトークを出し、時間切れを越えさせる。時間切れの
    /// `OnBalloonTimeout` が短い台本を返す。
    Timeout,
}

impl Way {
    fn short_script(self) -> String {
        match self {
            Way::Choice => choice_talk(2),
            Way::Decoration => decorated_talk(1),
            Way::Box => box_talk(BOX_ROUND, 1),
            Way::Timeout => format!("{NO_TIMEOUT}{SHORT}"),
        }
    }

    fn long_script(self) -> String {
        match self {
            Way::Choice => choice_talk(LONG_ROUNDS),
            Way::Decoration => decorated_talk(LONG_ROUNDS),
            Way::Box => box_talk(BOX_LONG_ROUND, LONG_ROUNDS),
            Way::Timeout => format!("{NO_TIMEOUT}{}", long_talk()),
        }
    }

    fn table(self) -> CountingTable {
        let mut table = CountingTable::from([
            (SHORT_ID, Some(self.short_script())),
            (LONG_ID, Some(self.long_script())),
            ("OnTranslate", None),
        ]);
        match self {
            Way::Choice => {
                table.insert("OnChoiceSelectEx", Some(format!("{NO_TIMEOUT}{SHORT}")));
            }
            Way::Timeout => {
                table.insert(TIMED_ID, Some(timed_talk()));
                table.insert(TIMEOUT_ID, Some(format!("{NO_TIMEOUT}{SHORT}")));
            }
            Way::Decoration | Way::Box => {}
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
                    label: CHOSEN_LABEL.to_owned(),
                    scope: 0,
                    references: Vec::new(),
                }),
            ],
            Way::Decoration | Way::Box => vec![raised],
            Way::Timeout => vec![
                raised,
                Drive::Kanade(&raise_timed),
                Drive::AdvancePast(BALLOON_TIMEOUT),
            ],
        }
    }

    /// 足場の温め（[`TalkRig::warm_up`]）に、この道だけが持つ入れ物の温めを足す。
    ///
    /// 足場の温めは普通のバルーンにしか字を出さず、箱のあるサーフェスを降ろしもしないので、箱の道は
    /// 長いトークと同じ形の往復を温めの数だけ先に通す。
    fn warm_up(self, session: &AllocSession, rig: &mut TalkRig) {
        rig.warm_up(session);
        match self {
            Way::Box => {
                let warm = box_talk(BOX_LONG_ROUND, WARM_ROUNDS);
                rig.counted_via_shiori(session, &[Drive::Start(&warm)], None);
            }
            Way::Choice => fill_choice_history(session, rig),
            Way::Decoration | Way::Timeout => {}
        }
    }

    fn wiring(self) -> CageWiring {
        CageWiring {
            table: self.table(),
            seat_with_kanade: matches!(self, Way::Timeout),
            boxes: matches!(self, Way::Box).then(box_shell),
            // 面の切替か選択肢を `\_q` で一気に出す道。
            piled_shiori_talks: matches!(self, Way::Choice | Way::Decoration | Way::Box),
        }
    }
}

/// 応答の履歴の選択肢の列を、この道の選びと同じ記録で上限まで埋める。
///
/// kanade は受けた答えをプロセスに 1 つの外の口（`areka_kanade::install_answer_outlet`）へ渡す。
/// 口はゴーストの入力の結線（`areka_input::wire_mouse_input`）が設置し、答えを応答の履歴へ積む。
/// 同じプロセスの別のテストが設置したかどうかで、選ぶたびに履歴が伸びるかが変わるので、ここで
/// 必ず設置し、上限（[`PER_KIND_CAP`] 件）まで埋めて、積むたびに同じ大きさの 1 件が出ていく形にする。
fn fill_choice_history(session: &AllocSession, rig: &mut TalkRig) {
    user_response::connect_kanade();
    let since = user_response::latest_id();
    rig.counted_via_shiori(session, &Way::Choice.talk(false), None);
    let choices = KindSet::default().with(ResponseKind::Choice);
    let chosen = user_response::snapshot(choices, since)
        .records
        .into_iter()
        .find(|record| match &record.body {
            ResponseBody::Answer(a) => a.id == CHOSEN && a.text == CHOSEN_LABEL,
            ResponseBody::Mouse(_) => false,
        })
        .expect("選んだ答えは応答の履歴に積まれる");
    let ResponseBody::Answer(answer) = &chosen.body else {
        unreachable!("選んだ答えの記録")
    };
    // 別のテストの答えが間に挟まったら埋め直す。
    loop {
        for _ in 0..PER_KIND_CAP {
            user_response::push_answer(&chosen.ghost, answer.clone());
        }
        let lane = user_response::snapshot(choices, 0).records;
        if lane
            .iter()
            .all(|record| record.ghost == chosen.ghost && record.body == chosen.body)
        {
            break;
        }
    }
}

fn rig_for(way: Way) -> (AllocSession, DefaultGuard, TalkRig) {
    rig_with(true, way.wiring())
}

/// 温めの後に同じ短いトークを 2 回回し、2 回目の区間の数と SHIORI の呼び出しの数を返す。
fn residue(way: Way, keep: Option<&mut Option<Box<[u8; 40]>>>) -> (AllocTally, usize) {
    let (session, _channels, mut rig) = rig_for(way);
    way.warm_up(&session, &mut rig);
    rig.counted_via_shiori(&session, &way.talk(false), None);
    let calls = rig.shiori_calls();
    let tally = rig.counted_via_shiori(&session, &way.talk(false), keep);
    let calls = rig.shiori_calls() - calls;
    if let Way::Box = way {
        assert_eq!(rig.shown_boxes(0), 1, "\\0 の字は箱に出ている");
    }
    rig.shutdown();
    (tally, calls)
}

/// 短い → 短いと、長い → 短いを同じ温まりの後に回し、それぞれの区間の数を返す。
fn after_short_and_after_long(way: Way) -> (AllocTally, AllocTally) {
    let (session, _channels, mut rig) = rig_for(way);
    way.warm_up(&session, &mut rig);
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
    // 温まりの 1 往復は改行 2 つ。
    let (mark, floor) = match way {
        Way::Choice => (r"\q[", 4 * WARM_ROUNDS),
        Way::Decoration => (r"\f[default]", 4 * WARM_ROUNDS),
        Way::Box | Way::Timeout => (r"\n", 4 * WARM_ROUNDS * 2),
    };
    assert!(
        way.long_script().matches(mark).count() >= floor,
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

#[test]
fn a_second_box_talk_through_shiori_leaves_no_live_bytes() {
    assert_no_residue(Way::Box, 2);
}

#[test]
fn one_allocation_carried_out_of_the_box_talk_turns_the_residue_cage_red() {
    assert_calibration_red(Way::Box);
}

#[test]
fn a_long_box_talk_leaves_nothing_beyond_a_short_one() {
    assert_high_water(Way::Box);
}

#[test]
fn a_second_balloon_timeout_through_shiori_leaves_no_live_bytes() {
    assert_no_residue(Way::Timeout, 6);
}

#[test]
fn one_allocation_carried_out_of_the_balloon_timeout_turns_the_residue_cage_red() {
    assert_calibration_red(Way::Timeout);
}

#[test]
fn a_balloon_timeout_after_a_long_talk_leaves_nothing_beyond_one_after_a_short_talk() {
    assert_high_water(Way::Timeout);
}
