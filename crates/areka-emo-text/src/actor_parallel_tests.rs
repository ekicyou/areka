//! パラレルの流れの `\s` の当て方: 字の行き先だけを、主のトークの `\s` と同じに決め直す。
//!
//! 伝言は UI の取り出しと同じ口（[`receive_msg`]）へ渡す。比べる相手は、同じ時刻の同じ合図を主のトークの
//! [`TextMsg::Cue`] で渡した文字の層。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::ControlFlow;
use std::sync::LazyLock;

use areka_emo_compose::BoxName;
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue, TimePoint, TimeSpan};
use dola::time::testing::{at_ms, ms};
use tracing::Level;
use wintf::ecs::world::tick_waker::testing;

use super::receive_msg;
use crate::actor::TextLayerRuntime;
use crate::actor::lookahead_tests::{
    ANCHOR, Delivery, NINE_WIDE, Rig, Stage, Talk, budoux_model, reveal_violations, show,
};
use crate::actor::test_support::{
    balloon, box_in, box_index, box_layout, capture_checked, fake_resolver, items_at, level_count,
    pump_until_idle, reveal_duration,
};
use crate::place::{PlaceKey, TextPlace};
use crate::sink::TextMsg;
use crate::state::{TextItem, TextLayerConfig};

/// サーフェス 0 は箱 a・b、1 は箱 b だけ、2 と 3 は箱なし。
const SHELL: &str = "\
balloon.a
{
size,100,50
}
balloon.b
{
size,80,40
}
surface0
{
element1,balloon,a,0,0
element2,balloon,b,0,60
}
surface1
{
element1,balloon,b,0,0
}
";

static INDEX: LazyLock<BTreeMap<u32, Vec<BoxName>>> =
    LazyLock::new(|| box_index(&box_layout(SHELL), 0..=3));

/// 合図を伝言にする包み（主のトークの [`TextMsg::Cue`]・流れの [`TextMsg::ParallelSurface`]）。
type Wrap = fn(TalkCue) -> TextMsg;

fn boxed(name: &str) -> TextPlace {
    TextPlace::Box(box_in(&INDEX, name))
}

fn put_boxes(rt: &mut TextLayerRuntime) {
    rt.state.set_box_index(INDEX.clone());
    rt.set_surface_resolver(fake_resolver());
}

fn runtime() -> RefCell<TextLayerRuntime> {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    put_boxes(&mut rt);
    RefCell::new(rt)
}

fn cue(actor: &str, at: i64, command: CueCommand) -> TalkCue {
    let duration = match &command {
        CueCommand::Text(t) => reveal_duration(t),
        _ => TimeSpan::ZERO,
    };
    TalkCue::scheduled(at_ms(at), ms(0), ActorKey::from(actor), command, duration)
}

fn surface(at: i64, key: &str) -> TalkCue {
    cue("0", at, CueCommand::Emote { key: key.into() })
}

fn text(at: i64, t: &str) -> TalkCue {
    cue("0", at, CueCommand::Text(t.into()))
}

fn send(rt: &RefCell<TextLayerRuntime>, msg: TextMsg) {
    assert_eq!(receive_msg(rt, msg), Ok(ControlFlow::Continue(())));
}

fn send_cues(rt: &RefCell<TextLayerRuntime>, cues: &[TalkCue]) {
    for c in cues {
        send(rt, TextMsg::Cue(c.clone()));
    }
}

fn glyphs(rt: &TextLayerRuntime, place: TextPlace) -> String {
    items_at(rt, "0", place)
        .iter()
        .filter_map(|item| match item {
            TextItem::Glyph { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn dest(rt: &RefCell<TextLayerRuntime>) -> TextPlace {
    rt.borrow().state().destination(&ActorKey::from("0"))
}

/// 箱の在る絵・別の箱の絵・箱の無い絵・非表示・解けない鍵のどれへ替えても、後の字の行き先と状態の全部が、
/// 主のトークの `\s` と同じになる。
#[test]
fn a_flow_surface_moves_later_glyphs_as_a_talk_surface_does() {
    let show_id = |id| cue("0", 1100, CueCommand::ShowSurface { id });
    for (from, to, place) in [
        ("2", surface(1100, "0"), boxed("a")),
        ("2", show_id(0), boxed("a")),
        ("0", surface(1100, "1"), boxed("b")),
        ("0", surface(1100, "2"), TextPlace::Balloon),
        ("0", show_id(2), TextPlace::Balloon),
        ("0", surface(1100, "-1"), TextPlace::Balloon),
        ("0", surface(1100, "知らない"), boxed("a")),
    ] {
        let run = |wrap: Wrap| {
            let rt = runtime();
            send_cues(&rt, &[surface(1000, from), text(1000, "あい")]);
            send(&rt, wrap(to.clone()));
            send_cues(&rt, &[text(1100, "うえ")]);
            rt.borrow_mut().advance(at_ms(1100));
            rt.into_inner()
        };
        let flow = run(TextMsg::ParallelSurface);
        assert!(glyphs(&flow, place).ends_with("うえ"), "{from} → {to:?}");
        assert_eq!(flow.state(), run(TextMsg::Cue).state(), "{from} → {to:?}");
    }
}

/// 先に届いて時刻を待つ主のトークの字の間に当たり、当たるのは自分の発火時刻のフレーム。
#[test]
fn a_flow_surface_waits_for_its_own_fire_time_between_talk_cues() {
    let rt = runtime();
    send_cues(&rt, &[surface(1000, "2"), text(1000, "あ")]);
    send(&rt, TextMsg::ParallelSurface(surface(1050, "0")));
    send_cues(&rt, &[text(1100, "い")]);

    assert_eq!(rt.borrow_mut().advance(at_ms(1049)), Some(at_ms(1050)));
    assert_eq!(dest(&rt), TextPlace::Balloon, "発火時刻の前は替えない");
    assert_eq!(rt.borrow_mut().advance(at_ms(1050)), Some(at_ms(1100)));
    assert_eq!(dest(&rt), boxed("a"));
    assert_eq!(rt.borrow_mut().advance(at_ms(1100)), None);
    let rt = rt.borrow();
    assert_eq!(glyphs(&rt, TextPlace::Balloon), "あ");
    assert_eq!(glyphs(&rt, boxed("a")), "い");
}

/// 後の時刻の字より後に届いた `\s` は、届いた順のまま、その字の後に当たる（seriko も届いた順に当てるので、
/// 2 つの行き先がそろう）。
#[test]
fn a_flow_surface_that_arrives_after_a_later_glyph_keeps_the_arrival_order() {
    let run = |wrap: Wrap| {
        let rt = runtime();
        send_cues(&rt, &[surface(1000, "2"), text(1100, "あ")]);
        send(&rt, wrap(surface(1050, "0")));
        send_cues(&rt, &[text(1100, "い")]);
        rt.borrow_mut().advance(at_ms(1100));
        rt.into_inner()
    };
    let flow = run(TextMsg::ParallelSurface);
    assert_eq!(glyphs(&flow, TextPlace::Balloon), "あ");
    assert_eq!(glyphs(&flow, boxed("a")), "い");
    assert_eq!(flow.state(), run(TextMsg::Cue).state());
}

/// 替わるのはその合図のスコープだけ。
#[test]
fn a_flow_surface_moves_only_its_own_scope() {
    let rt = runtime();
    send(&rt, TextMsg::ParallelSurface(surface(1000, "0")));
    send_cues(&rt, &[cue("1", 1000, CueCommand::Text("い".into()))]);
    let mut rt = rt.borrow_mut();
    rt.advance(at_ms(1000));
    assert_eq!(items_at(&rt, "1", TextPlace::Balloon).len(), 1);
    assert_eq!(rt.state().destination(&"0".into()), boxed("a"));
}

/// 話していない時の流れの `\s` は、文字の場所も見える字も作らず、次のトークの行き先だけを決める。
/// トークの終わりをまたいでも、出ている字は動かない。
#[test]
fn a_flow_outside_a_talk_shows_nothing_and_keeps_the_shown_glyphs() {
    let rt = runtime();
    send(&rt, TextMsg::ParallelSurface(surface(1000, "0")));
    rt.borrow_mut().advance(at_ms(1000));
    assert_eq!(rt.borrow().state().places().count(), 0);
    assert_eq!(dest(&rt), boxed("a"));

    send_cues(&rt, &[text(1100, "あい")]);
    send(&rt, TextMsg::TalkEnded);
    send(&rt, TextMsg::ParallelSurface(surface(1120, "2")));
    rt.borrow_mut().advance(at_ms(1200));
    assert_eq!(dest(&rt), TextPlace::Balloon);
    let rt = rt.borrow();
    assert_eq!(rt.state().places().count(), 1);
    assert_eq!(glyphs(&rt, boxed("a")), "あい");
}

/// 主のトークの途中で流れが絵を替えても、替わった先の字は先渡しの全文で折り返す: 見えていた字は動かず、
/// 行の列は主のトークに書いた `\s` と同じで、食い違いの警告も出ない。
#[test]
fn glyphs_after_a_flow_surface_wrap_as_after_a_talk_surface() {
    let run = |script: &str, injected: Option<&str>| {
        let mut rig = Rig::new();
        rig.attach("0", &budoux_model(), NINE_WIDE);
        put_boxes(&mut rig.runtime.borrow_mut());
        let mut talk = rig.play(script, ANCHOR, Delivery::Staged);
        let mut injected = injected.map(|key| {
            TalkCue::scheduled(
                ANCHOR,
                ms(100),
                ActorKey::from("0"),
                CueCommand::Emote { key: key.into() },
                TimeSpan::ZERO,
            )
        });
        let mut stages = Vec::new();
        for t in talk.times.clone() {
            if t >= ms(100)
                && let Some(cue) = injected.take()
            {
                send(&rig.runtime, TextMsg::ParallelSurface(cue));
            }
            talk.tick(t);
            stages.push(Stage {
                time: t,
                rows: rig.rows(&balloon("0"), talk.at(t)),
            });
        }
        assert!(injected.is_none(), "流れの \\s を届けた");
        stages
    };
    const REST: &str = r"イイジャン！\_w[450]‥\_w[150]‥\_w[150]ええと、";
    let (flow, events) = capture_checked(|| run(&format!(r"\0\s[0]\_w[100]{REST}"), Some("2")));
    assert_eq!(reveal_violations(&flow), Vec::<String>::new());
    let rows = |stages: &[Stage]| -> Vec<(TimeSpan, Vec<String>)> {
        stages.iter().map(|s| (s.time, show(&s.rows))).collect()
    };
    let talk = run(&format!(r"\0\s[0]\_w[100]\s[2]{REST}"), None);
    assert_eq!(rows(&flow), rows(&talk));
    assert_eq!(
        show(&flow.last().expect("段階").rows).len(),
        2,
        "2 行に折り返す"
    );
    assert_eq!(level_count(&events, Level::WARN), 0, "{events:?}");
}

/// 台本 [`HELD_BACK`] で「‥」が出終わった段階の番号。
const FIRST_DOTS: usize = 3;
/// 続きの「‥‥ええと、」を知っているので「‥」が 2 行目の頭に出る台本（9 字の幅・行き先は普通のバルーン）。
const HELD_BACK: &str = r"イイジャン！\_w[450]‥\_w[150]‥\_w[150]ええと、";
const HELD_BACK_SHOWN: [&str; 2] = ["イイジャン！", "‥"];

/// スコープ 0・1 を 9 字の幅で装着し、スコープ 0 を箱の無い絵 2 にした土台。
fn wrapping_rig() -> Rig {
    let mut rig = Rig::new();
    for scope in ["0", "1"] {
        rig.attach(scope, &budoux_model(), NINE_WIDE);
    }
    put_boxes(&mut rig.runtime.borrow_mut());
    rig
}

/// 台本を `until` 番目の判定の時刻まで流し、`flows`（段階の番号・絵の鍵）の流れの `\s` を、その段階の後に
/// スコープ 0 へ当てる。流したトークと、当てた後も含む段階を返す。
fn walk_flows(
    rig: &Rig,
    script: &str,
    place: &PlaceKey,
    until: usize,
    flows: &[(usize, &str)],
) -> (Talk, Vec<Stage>) {
    let mut talk = rig.play(script, ANCHOR, Delivery::Staged);
    let mut stages = Vec::new();
    for (i, t) in talk.times.clone().into_iter().enumerate().take(until + 1) {
        talk.tick(t);
        let mut look = || {
            stages.push(Stage {
                time: t,
                rows: rig.rows(place, talk.at(t)),
            });
        };
        look();
        for (_, key) in flows.iter().filter(|(at, _)| *at == i) {
            flow(rig, talk.at(t), key);
            look();
        }
    }
    (talk, stages)
}

/// スコープ 0 へ流れの `\s` を届ける（当たるのは次に行の列を取る時）。
fn flow(rig: &Rig, at: TimePoint, key: &str) {
    let command = CueCommand::Emote { key: key.into() };
    send(
        &rig.runtime,
        TextMsg::ParallelSurface(TalkCue::scheduled(
            at,
            ms(0),
            ActorKey::from("0"),
            command,
            TimeSpan::ZERO,
        )),
    );
}

/// 文節の途中で止まったトークの字は、後から流れが箱の列を替えても動かない（同じスコープでも別のスコープでも）。
/// 次のトークの先渡しだけが届いて、まだ始まっていない間も同じ。
#[test]
fn a_flow_surface_after_an_interrupted_talk_keeps_the_shown_rows() {
    for scope in ["0", "1"] {
        for next_talk_waits in [false, true] {
            let rig = wrapping_rig();
            let place = balloon(scope);
            let script = format!(r"\0\s[2]\{scope}{HELD_BACK}");
            let (talk, stages) = walk_flows(&rig, &script, &place, FIRST_DOTS, &[]);
            let at = talk.at(talk.times[FIRST_DOTS]);
            assert_eq!(show(&stages[FIRST_DOTS].rows), HELD_BACK_SHOWN, "前提");
            drop(talk);
            pump_until_idle();
            let _next = next_talk_waits.then(|| rig.play(r"\0次", at, Delivery::Staged));
            assert_eq!(show(&rig.rows(&place, at)), HELD_BACK_SHOWN, "前提");
            let before = rig.runtime.borrow().lookahead_rev;

            flow(&rig, at, "0");
            assert_eq!(
                show(&rig.rows(&place, at)),
                HELD_BACK_SHOWN,
                "スコープ {scope}・次のトークが待つ={next_talk_waits}"
            );
            assert_eq!(
                rig.runtime.borrow().lookahead_rev != before,
                next_talk_waits,
                "届いていない合図が無ければ、全文を求め直さない"
            );
            assert_eq!(
                rig.runtime.borrow().state().current_surface(&"0".into()),
                Some(0)
            );
        }
    }
}

/// トークの途中で流れが行き先を箱へ移しても、普通のバルーンに残った字は動かない。流れが行き先を戻し、
/// 前に知らせた続きと違う字がそこへ足されても動かない。
#[test]
fn a_flow_surface_keeps_the_rows_of_the_place_it_leaves_and_returns_to() {
    let place = balloon("0");
    let left = r"\0\s[2]イイジャン！\_w[450]‥\_w[150]‥ええと、\_w[150]う";
    for (flows, text) in [
        (&[(FIRST_DOTS, "0")][..], "イイジャン！‥"),
        (&[(FIRST_DOTS, "0"), (5, "2")][..], "イイジャン！‥う"),
    ] {
        let rig = wrapping_rig();
        let (_talk, stages) = walk_flows(&rig, left, &place, 7, flows);
        assert_eq!(show(&stages[FIRST_DOTS].rows), HELD_BACK_SHOWN, "前提");
        assert_eq!(show(&stages.last().expect("段階").rows).concat(), text);
        assert_eq!(
            reveal_violations(&stages),
            Vec::<String>::new(),
            "{flows:?}"
        );
    }
}

/// 流れが置いた境目の後へ `\C` で書き足しても、見えていた字は動かず、書き足した字が直後に続く。
#[test]
fn an_append_after_a_flow_surface_keeps_the_shown_rows() {
    let place = balloon("0");
    let rig = wrapping_rig();
    let script = format!(r"\0\s[2]{HELD_BACK}");
    let (talk, mut stages) = walk_flows(&rig, &script, &place, FIRST_DOTS, &[(FIRST_DOTS, "0")]);
    let at = talk.at(talk.times[FIRST_DOTS]);
    let key = ActorKey::from("0");
    let seams = || {
        let rt = rig.runtime.borrow();
        let items = items_at(&rt, "0", TextPlace::Balloon);
        items
            .iter()
            .filter(|i| matches!(i, TextItem::Seam { .. }))
            .count()
    };
    assert_eq!(seams(), 1, "前提: 流れが境目を置いた");
    drop(talk);
    pump_until_idle();
    flow(&rig, at, "2");
    let mut append = rig.play(r"\C\0う", at, Delivery::Staged);
    for t in append.times.clone() {
        append.tick(t);
        stages.push(Stage {
            time: t,
            rows: rig.rows(&place, append.at(t)),
        });
    }
    assert_eq!(
        rig.runtime.borrow().state().destination(&key),
        TextPlace::Balloon
    );
    assert_eq!(
        show(&stages.last().expect("段階").rows).concat(),
        "イイジャン！‥う"
    );
    assert_eq!(reveal_violations(&stages), Vec::<String>::new());
    assert_eq!(seams(), 1, "境目は重ねない");
}

/// 流れが絵を替えても、行き先の替わらないスコープの字は、流れの無い時と同じ行に出る。
#[test]
fn a_flow_surface_leaves_the_rows_of_another_talking_scope_as_without_it() {
    let place = balloon("1");
    let script = format!(r"\0\s[2]\1{HELD_BACK}");
    let run = |flows: &[(usize, &str)]| {
        let (_talk, stages) = walk_flows(&wrapping_rig(), &script, &place, 7, flows);
        assert_eq!(reveal_violations(&stages), Vec::<String>::new());
        show(&stages.last().expect("段階").rows)
    };
    assert_eq!(run(&[(FIRST_DOTS, "0")]), run(&[]));
}

/// 行き先の箱が替わらない `\s` でも、今の絵の箱の列が替われば先渡しの全文を求め直す: 後の `\b[a]` は
/// 箱 a の無い絵 1 では効かず、字は箱 b に出る。
#[test]
fn a_flow_surface_that_keeps_the_box_still_refreshes_the_full_text() {
    let select = |at, key: &str| cue("0", at, CueCommand::BalloonSurface { key: key.into() });
    let rt = runtime();
    let talk = [
        surface(1000, "0"),
        select(1000, "b"),
        text(1000, "あ"),
        select(1200, "a"),
        text(1200, "い"),
    ];
    send(&rt, TextMsg::Upcoming(talk.to_vec()));
    send_cues(&rt, &talk[..3]);
    send(&rt, TextMsg::ParallelSurface(surface(1100, "1")));
    send_cues(&rt, &talk[3..]);
    let mut rt = rt.borrow_mut();
    rt.advance(at_ms(1200));
    assert_eq!(glyphs(&rt, boxed("b")), "あい");
    let place = PlaceKey {
        actor: ActorKey::from("0"),
        place: boxed("b"),
    };
    let arrived = rt.state().place_state(&place).expect("届いた字");
    assert!(rt.lookahead.full_text(&place, arrived).is_some());
}

/// 箱の列の同じ絵どうしの `\s`（口や表情の動き）は、長い台本でも空回しをやり直さない。
#[test]
fn a_flow_surface_with_the_same_boxes_does_not_rehearse_again() {
    let rt = runtime();
    send(&rt, TextMsg::ParallelSurface(surface(1000, "2")));
    rt.borrow_mut().advance(at_ms(1000));
    send(&rt, TextMsg::Upcoming(vec![text(2000, "あ")]));
    let before = rt.borrow().lookahead_rev;
    send(&rt, TextMsg::ParallelSurface(surface(1010, "3")));
    rt.borrow_mut().advance(at_ms(1010));
    assert_eq!(rt.borrow().state().current_surface(&"0".into()), Some(3));
    assert_eq!(rt.borrow().lookahead_rev, before);
}

/// 受け取りは列へ足して次のフレームを起こす。借用中なら `Err` を返して何も足さない。
#[test]
fn receipt_wakes_the_next_frame_and_fails_while_borrowed() {
    let rt = runtime();
    testing::clear();
    send(&rt, TextMsg::ParallelSurface(surface(1000, "0")));
    assert!(testing::woken());
    assert_eq!(dest(&rt), TextPlace::Balloon, "受け取りでは当てない");
    rt.borrow_mut().advance(TimePoint::MAX);

    let busy = rt.borrow();
    assert!(receive_msg(&rt, TextMsg::ParallelSurface(surface(1000, "2"))).is_err());
    drop(busy);
    assert!(rt.borrow().held.is_empty());
}
