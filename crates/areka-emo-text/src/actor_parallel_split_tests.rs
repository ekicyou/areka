//! 字が 1 つずつ現れている途中に当たる、流れの `\s` の檻。
//!
//! 比べる相手は、同じ時刻の所に `\s` を書いた主のトークの台本。違ってよいのは境目（`TextItem::Seam`）だけ。

use std::cell::RefCell;
use std::collections::BTreeMap;

use areka_emo_compose::FontFollow;
use areka_sakura::contract::{APPEND_TAG_CARRIER, FONT_TAG_CARRIER};
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use tracing::Level;

use super::parallel_tests::{
    boxed, cue, glyphs, put_boxes, runtime, send, send_cues, surface, text,
};
use crate::actor::lookahead_tests::{
    ANCHOR, Delivery, NINE_WIDE, Rig, Stage, budoux_model, reveal_violations, show,
};
use crate::actor::test_support::{balloon, capture_checked, level_count, pump_until_idle};
use crate::actor::{ResolvedBalloonText, TextLayerRuntime};
use crate::anchor_look::MarkerOverrides;
use crate::color::MarkerShape;
use crate::look::{LookLayers, StyleId, TextLook};
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::RevealMode;
use crate::sink::TextMsg;
use crate::state::{BoxTraits, ChoiceSpan, SpanKind, TextItem, TextLayerState};

/// 全角 40 字が 1 行に入る幅。
const WIDE: (u32, u32) = (810, 200);

/// 1 つの場所の中身（境目を除く）: 項目・字の時刻・見た目・現れ方・範囲。
#[derive(Debug, PartialEq)]
pub(super) struct Content {
    items: Vec<TextItem>,
    times: Vec<TimePoint>,
    looks: Vec<TextLook>,
    modes: Vec<RevealMode>,
    spans: Vec<(SpanKind, String, std::ops::Range<usize>, MarkerOverrides)>,
    look: TextLook,
}

/// 範囲の、自分の種類の印の上書きだけ（ほかの種類の欄は、描くときに読まない）。
pub(super) fn own_marker(span: &ChoiceSpan) -> MarkerOverrides {
    let mut own = span.marker;
    match span.kind {
        SpanKind::Choice => own.anchor = Default::default(),
        SpanKind::Anchor => own.choice = Default::default(),
    }
    own
}

pub(super) fn contents(state: &TextLayerState) -> BTreeMap<PlaceKey, Content> {
    let places = state.places().filter(|(_, s)| !s.is_empty());
    places
        .map(|(key, s)| {
            let default = &s.look_layers().default;
            let items = s.items().iter();
            let items: Vec<_> = items
                .filter(|i| !matches!(i, TextItem::Seam { .. }))
                .cloned()
                .collect();
            let times = s.reveal().times().to_vec();
            let modes = (0..times.len())
                .map(|i| s.reveal().mode_of(i, RevealMode::default()))
                .collect();
            let looks = s.glyph_styles().iter();
            let content = Content {
                items,
                times,
                looks: looks
                    .map(|&id| s.styles().resolve(id, default).clone())
                    .collect(),
                modes,
                spans: s
                    .choices()
                    .iter()
                    .map(|c| (c.kind, c.id.clone(), c.glyph_range.clone(), own_marker(c)))
                    .collect(),
                look: s.current_look().clone(),
            };
            (key.clone(), content)
        })
        .collect()
}

/// 時刻ごとの、場所の行の列。
type Rows = Vec<(TimeSpan, Vec<String>)>;

/// 流した結果: 場所ごとの段階と、最後の状態の中身。
struct Played {
    stages: BTreeMap<PlaceKey, Vec<Stage>>,
    contents: Vec<BTreeMap<PlaceKey, Content>>,
    rig: Rig,
}

impl Played {
    fn rows(&self, place: &PlaceKey) -> Rows {
        let stages = self.stages[place].iter();
        stages.map(|s| (s.time, show(&s.rows))).collect()
    }
}

fn place_of(place: TextPlace) -> PlaceKey {
    PlaceKey {
        actor: ActorKey::from("0"),
        place,
    }
}

/// スコープ 0 の普通のバルーンと箱 a を同じ幅で据え、台本を流す。`flows`（時刻・絵の鍵）は、同じ時刻の主の合図の後に
/// 当てる。10 ミリ秒ごとに行の列を取る。
fn play(script: &str, flows: &[(u32, &str)], image: (u32, u32)) -> Played {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), image);
    let places = [balloon("0"), place_of(boxed("a"))];
    {
        let mut rt = rig.runtime.borrow_mut();
        put_boxes(&mut rt);
        // 箱の既定の見た目を、普通のバルーンと違う値にする。
        let mut looks = LookLayers::default();
        looks.default.italic = true;
        let TextPlace::Box(name) = boxed("a") else {
            unreachable!()
        };
        let traits = BoxTraits {
            looks,
            follow: Default::default(),
        };
        rt.state.set_box_traits(BTreeMap::from([(name, traits)]));
        rt.layout_input.insert(
            places[1].clone(),
            ResolvedBalloonText::resolve(&budoux_model(), image),
        );
    }
    let mut talk = rig.play(script, ANCHOR, Delivery::Staged);
    let end = talk.times.last().expect("合図が在る").as_ticks() / ms(1).as_ticks() + 100;
    let mut stages: BTreeMap<_, Vec<Stage>> = BTreeMap::new();
    let mut seen = Vec::new();
    for t in (0..=end as u32).step_by(10) {
        let time = ms(t);
        talk.tick(time);
        for (_, key) in flows.iter().filter(|(at, _)| *at == t) {
            let command = CueCommand::Emote {
                key: (*key).to_owned(),
            };
            let cue = TalkCue::scheduled(ANCHOR, time, "0".into(), command, TimeSpan::ZERO);
            send(&rig.runtime, TextMsg::ParallelSurface(cue));
        }
        for place in &places {
            let rows = rig.rows(place, talk.at(time));
            stages
                .entry(place.clone())
                .or_default()
                .push(Stage { time, rows });
        }
        seen.push(contents(rig.runtime.borrow().state()));
    }
    drop(talk);
    pump_until_idle();
    Played {
        stages,
        contents: seen,
        rig,
    }
}

/// 流れの `\s` が当たった後は、同じ所に `\s` を書いた主のトークと、場所ごとの字・時刻・見た目・現れ方と行の列が
/// 同じになる。字の間（30・120）でも、字の現れる時刻ちょうど（150）でも。箱の在る絵へも、箱の無い絵へも。
#[test]
fn the_unrevealed_rest_of_a_run_follows_a_flow_surface() {
    for (from, to) in [("2", "0"), ("0", "2")] {
        for (at, head, rest) in [
            (0, "", "ABCDEFGHIJ"),
            (30, "A", "BCDEFGHIJ"),
            (120, "ABC", "DEFGHIJ"),
            (150, "ABC", "DEFGHIJ"),
            (450, "ABCDEFGHI", "J"),
            (460, "ABCDEFGHIJ", ""),
        ] {
            let tail = r"\_w[100]KLM\n\f[bold,1]NOP";
            let (flow, events) = capture_checked(|| {
                play(
                    &format!(r"\0\s[{from}]{head}{rest}{tail}"),
                    &[(at, to)],
                    WIDE,
                )
            });
            let talk = play(
                &format!(r"\0\s[{from}]{head}\s[{to}]{rest}{tail}"),
                &[],
                WIDE,
            );
            let case = format!("{from} → {to}・{at}");
            assert_eq!(flow.contents.last(), talk.contents.last(), "{case}");
            for place in [balloon("0"), place_of(boxed("a"))] {
                assert_eq!(flow.rows(&place), talk.rows(&place), "{case}・{place:?}");
            }
            assert_eq!(level_count(&events, Level::WARN), 0, "{case}: {events:?}");
        }
    }
}

/// 選択肢の印の指定の後の普通の字は、流れの `\s` で移っても、移った先の既定の見た目のまま。印の指定は付いていく。
#[test]
fn moved_glyphs_after_a_marker_override_keep_the_default_look() {
    const FONT: &str = r"\f[cursorstyle,underline]\f[cursornotselectcolor,red]";
    let flow = play(&format!(r"\0\s[2]{FONT}ABCDEF"), &[(120, "0")], WIDE);
    let talk = play(&format!(r"\0\s[2]{FONT}ABC\s[0]DEF"), &[], WIDE);
    assert_eq!(flow.contents.last(), talk.contents.last());

    let rt = flow.rig.runtime.borrow();
    assert_eq!(glyphs(&rt, boxed("a")), "DEF", "前提");
    for place in [balloon("0"), place_of(boxed("a"))] {
        let state = rt.state().place_state(&place).expect("場所");
        assert_eq!(state.glyph_styles(), [StyleId::DEFAULT; 3], "{place:?}");
        assert!(state.styles().is_empty(), "{place:?}");
        let marker = state.current_look().marker;
        assert_eq!(marker.choice.selected.shape, Some(MarkerShape::Underline));
        assert_eq!(marker.choice.not_selected.brush, Some((255, 0, 0)));
    }
}

/// 移った字は、後から届く続きまで知っている折り返しで箱に並び、残った字は動かない。
#[test]
fn the_moved_rest_wraps_as_a_talk_surface_would_wrap_it() {
    let rest = r"イイジャン！\_w[450]‥\_w[150]‥\_w[150]ええと、";
    let flow = play(&format!(r"\0\s[2]はい、{rest}"), &[(150, "0")], NINE_WIDE);
    let talk = play(&format!(r"\0\s[2]はい、\s[0]{rest}"), &[], NINE_WIDE);
    let boxed = place_of(boxed("a"));
    assert_eq!(flow.rows(&boxed), talk.rows(&boxed));
    assert_eq!(
        flow.rows(&boxed).last().expect("段階").1,
        ["イイジャン！", "‥‥ええと、"]
    );
    for (place, stages) in &flow.stages {
        assert_eq!(reveal_violations(stages), Vec::<String>::new(), "{place:?}");
    }
    // 移った字の最後のまとまりが、後の合図の字へ続く。
    let rest = r"イイジャン！‥\_w[150]ええと、";
    let flow = play(&format!(r"\0\s[2]はい、{rest}"), &[(150, "0")], NINE_WIDE);
    let talk = play(&format!(r"\0\s[2]はい、\s[0]{rest}"), &[], NINE_WIDE);
    assert_eq!(flow.rows(&boxed), talk.rows(&boxed));
    assert_eq!(
        flow.rows(&boxed).last().expect("段階").1,
        ["イイジャン！", "‥ええと、"]
    );
}

/// 戻って来た残りの字が、もう出ている字のまとまりへ続いても、出ている字は次の行へ動かない。
#[test]
fn the_returned_rest_does_not_pull_the_shown_glyphs_along() {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), NINE_WIDE);
    put_boxes(&mut rig.runtime.borrow_mut());
    let rows = |at| show(&rig.rows(&balloon("0"), at_ms(at)));
    let flow = |at, key: &str| {
        send(&rig.runtime, TextMsg::ParallelSurface(surface(at, key)));
        rig.runtime.borrow_mut().advance(at_ms(at));
    };
    send_cues(
        &rig.runtime,
        &[surface(1000, "2"), text(1000, "イイジャン！‥")],
    );
    rig.runtime.borrow_mut().advance(at_ms(1300));
    assert_eq!(rows(1300), ["イイジャン！‥"], "前提");
    flow(1360, "0");
    send_cues(&rig.runtime, &[text(1400, "‥ええと、")]);
    rig.runtime.borrow_mut().advance(at_ms(1400));
    flow(1410, "2");
    assert_eq!(rows(1410), ["イイジャン！‥"]);
    assert_eq!(rows(2000).concat(), "イイジャン！‥ええと、");
    assert!(
        rows(2000)[0].starts_with("イイジャン！‥"),
        "{:?}",
        rows(2000)
    );
}

/// 折り返しの待ちで次の行へ送られていた字の途中で流れが行き先を移しても、残った字は送られた行のまま動かない。
/// 先渡しの無いトークでも、終わったトークの残りの字でも同じ。
#[test]
fn the_revealed_head_keeps_the_rows_it_was_shown_in() {
    // 「ええと、」は「イイジャン！」の後ろに入らないので、「え」は 2 行目に出る。
    const LINE: &str = r"\0\s[2]イイジャン！‥‥ええと、";
    for (delivery, ended) in [
        (Delivery::Staged, false),
        (Delivery::Staged, true),
        (Delivery::WithoutPreview, false),
    ] {
        let mut rig = Rig::new();
        rig.attach("0", &budoux_model(), NINE_WIDE);
        put_boxes(&mut rig.runtime.borrow_mut());
        let mut talk = rig.play(LINE, ANCHOR, delivery);
        talk.tick(ms(0));
        let at = ANCHOR + ms(310);
        let before = show(&rig.rows(&balloon("0"), at));
        assert_eq!(before, ["イイジャン！", "‥"], "前提");
        if ended {
            drop(talk);
            pump_until_idle();
        }
        let flow = |at: TimePoint, key: &str| {
            let command = CueCommand::Emote { key: key.into() };
            let cue = TalkCue::scheduled(at, ms(0), "0".into(), command, TimeSpan::ZERO);
            send(&rig.runtime, TextMsg::ParallelSurface(cue));
        };
        flow(at, "0");
        assert_eq!(show(&rig.rows(&balloon("0"), at)), before, "{delivery:?}");
        let later = ANCHOR + ms(410);
        assert_eq!(show(&rig.rows(&balloon("0"), later)), before);
        flow(later, "2");
        let rows = show(&rig.rows(&balloon("0"), later));
        assert_eq!(rows, before, "{delivery:?}");
        let last = show(&rig.rows(&balloon("0"), ANCHOR + ms(2_000)));
        assert_eq!(last.concat(), "イイジャン！‥えと、", "{delivery:?}");
        assert!(last[1].starts_with('‥'), "{last:?}");
        assert_eq!(glyphs(&rig.runtime.borrow(), boxed("a")), "‥え");
    }
}

/// 一度に現れる字（選択肢・印）は、現れた時刻ちょうどの流れの `\s` では動かない（主のトークで後ろに書いた `\s` と
/// 同じ）。1 字ずつ現れる字は、頭の字の時刻ちょうどの `\s` で頭から移る。
#[test]
fn glyphs_revealed_at_once_stay_at_their_own_time() {
    for (script, at, talk) in [
        (
            r"\0\s[2]AB\q[はい,yes]\_w[200]C",
            100,
            r"\0\s[2]AB\q[はい,yes]\s[0]\_w[200]C",
        ),
        (
            r"\0\s[2]AB\![*]\_w[200]C",
            100,
            r"\0\s[2]AB\![*]\s[0]\_w[200]C",
        ),
        (r"\0\s[2]AB\_w[200]CDE", 300, r"\0\s[2]AB\_w[200]\s[0]CDE"),
    ] {
        let flow = play(script, &[(at, "0")], WIDE);
        let talk = play(talk, &[], WIDE);
        assert_eq!(flow.contents.last(), talk.contents.last(), "{script}");
    }
    // 選択肢の直後の字は 1 字ぶん遅れて現れる。その字の時刻ちょうどの `\s` は、主のトークでは字の後ろに在る。
    let flow = play(r"\0\s[2]\q[は,yes]あいう", &[(100, "0")], WIDE);
    let rt = flow.rig.runtime.borrow();
    assert_eq!(glyphs(&rt, TextPlace::Balloon), "はあい");
    assert_eq!(glyphs(&rt, boxed("a")), "う");
}

/// 流れの `\s` より後の時刻の字がもう届いていても（遅れたフレーム）、分かれ目は、その時刻に現れた字の現れ方だけで決まる。
/// 選択肢の字は全部が同じ側に在る。
#[test]
fn a_later_run_does_not_change_which_side_a_glyph_is_on() {
    let head = || vec![surface(1000, "2"), text(1000, "AB")];
    let append = |at| {
        cue(
            "0",
            at,
            CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]),
        )
    };
    for (at, before, after) in [
        (1100, vec![choice(1100, 0, "はい")], vec![text(1150, "字")]),
        (1050, vec![], vec![text(1050, "B"), choice(1100, 0, "はい")]),
        (
            1050,
            vec![],
            vec![text(1050, "B"), append(1100), text(1100, "字")],
        ),
        (
            1050,
            vec![text(1050, "B"), append(1050)],
            vec![text(1100, "字")],
        ),
    ] {
        let run = |in_talk: bool| {
            let rt = runtime();
            let mut cues = head();
            if at == 1050 {
                cues[1] = text(1000, "A");
            }
            cues.extend(before.iter().cloned());
            if in_talk {
                cues.push(surface(at, "0"));
            }
            cues.extend(after.iter().cloned());
            send_cues(&rt, &cues);
            if !in_talk {
                send(&rt, TextMsg::ParallelSurface(surface(at, "0")));
            }
            rt.borrow_mut().advance(at_ms(1200));
            contents(rt.borrow().state())
        };
        assert_eq!(run(false), run(true), "{at}: {before:?} / {after:?}");
    }
}

/// 範囲の途中で移ると、選択肢もアンカーも両方の場所で押せ、ID と引数と題を保つ。戻った字は元の範囲へつながる。
#[test]
fn a_range_cut_by_a_flow_surface_stays_clickable_on_both_sides() {
    let choice = CueCommand::Choice {
        id: "yes".into(),
        text: "かきくけ".into(),
        references: vec!["r".into()],
    };
    let anchor = CueCommand::AnchorBegin {
        id: "link".into(),
        references: vec!["r".into()],
    };
    for (kind, id, cues) in [
        (
            SpanKind::Choice,
            "yes",
            vec![TalkCue {
                duration: ms(200),
                ..cue("0", 1000, choice)
            }],
        ),
        (
            SpanKind::Anchor,
            "link",
            vec![cue("0", 1000, anchor), text(1000, "かきくけ")],
        ),
    ] {
        let rt = runtime();
        send_cues(&rt, &[surface(990, "2")]);
        send_cues(&rt, &cues);
        let spans = |place: TextPlace| {
            let rt = rt.borrow();
            let state = rt.state().place_state(&place_of(place)).expect("場所");
            let spans = state.choices().iter().enumerate();
            spans
                .map(|(i, s)| {
                    assert_eq!((s.ordinal, s.kind, s.id.as_str()), (i, kind, id));
                    assert_eq!(s.references, ["r"]);
                    (s.label.clone(), s.glyph_range.clone())
                })
                .collect::<Vec<_>>()
        };
        let flow = |at: i64, key: &str| {
            send(&rt, TextMsg::ParallelSurface(surface(at, key)));
            rt.borrow_mut().advance(at_ms(at));
        };
        let label = || "かきくけ".to_owned();
        flow(1010, "0");
        assert_eq!(spans(TextPlace::Balloon), [(label(), 0..1)]);
        assert_eq!(spans(boxed("a")), [(label(), 0..3)]);
        flow(1060, "2");
        assert_eq!(spans(TextPlace::Balloon), [(label(), 0..3)]);
        assert_eq!(spans(boxed("a")), [(label(), 0..1)]);
        assert_eq!(glyphs(&rt.borrow(), TextPlace::Balloon), "かくけ");
        assert_eq!(glyphs(&rt.borrow(), boxed("a")), "き");
    }
}

/// 箱 a の既定の無効表示の色を普通のバルーンと違う値にして、箱の種類を選んだ文字の層。
pub(super) fn runtime_with_box(follow: FontFollow) -> RefCell<TextLayerRuntime> {
    let rt = runtime();
    let mut looks = LookLayers::default();
    looks.disable.color = (1, 2, 3);
    let TextPlace::Box(name) = boxed("a") else {
        unreachable!()
    };
    let traits = BoxTraits { looks, follow };
    rt.borrow_mut()
        .state
        .set_box_traits(BTreeMap::from([(name, traits)]));
    rt
}

pub(super) fn font(at: i64, key: &str, value: &str) -> TalkCue {
    let args = vec![key.to_owned(), value.to_owned()];
    cue("0", at, CueCommand::command_carrier(FONT_TAG_CARRIER, args))
}

pub(super) fn choice(at: i64, duration: u32, text: &str) -> TalkCue {
    let command = CueCommand::Choice {
        id: text.into(),
        text: text.into(),
        references: vec![],
    };
    TalkCue {
        duration: ms(duration),
        ..cue("0", at, command)
    }
}

pub(super) fn markers(rt: &RefCell<TextLayerRuntime>, place: TextPlace) -> Vec<MarkerOverrides> {
    let rt = rt.borrow();
    let state = rt.state().place_state(&place_of(place)).expect("場所");
    state.choices().iter().map(own_marker).collect()
}

/// 流れの `\s` で移った選択肢の印の上書きは、本文に `\s` を書いた台本と同じになる。スコープに従う箱でも、
/// 自分の指定を持つ箱に閉じる箱でも。アンカーには選択肢の上書きが付かない。
#[test]
fn a_moved_choice_takes_the_marker_override_of_its_new_place() {
    for follow in [FontFollow::Scope, FontFollow::Balloon] {
        let anchor = CueCommand::AnchorBegin {
            id: "link".into(),
            references: vec![],
        };
        let head = [
            surface(1000, "0"),
            font(1000, "cursorstyle", "none"),
            surface(1000, "2"),
            font(1000, "cursorcolor", "disable"),
            choice(1000, 0, "残る"),
        ];
        let rest = [
            cue("0", 1100, anchor),
            choice(1100, 0, "移る"),
            text(1100, "字"),
        ];
        let run = |in_talk: bool| {
            let rt = runtime_with_box(follow);
            send_cues(&rt, &head);
            if in_talk {
                send_cues(&rt, &[surface(1050, "0")]);
            }
            send_cues(&rt, &rest);
            if !in_talk {
                send(&rt, TextMsg::ParallelSurface(surface(1050, "0")));
            }
            rt.borrow_mut().advance(at_ms(1200));
            rt
        };
        let (flow, talk) = (run(false), run(true));
        assert_eq!(
            contents(flow.borrow().state()),
            contents(talk.borrow().state()),
            "{follow:?}"
        );
        let [link, moved] = markers(&flow, boxed("a"))[..] else {
            panic!("アンカーと選択肢が移る")
        };
        assert_eq!(link, MarkerOverrides::default(), "{follow:?}");
        assert_eq!(
            moved.choice.selected.shape,
            Some(MarkerShape::None),
            "{follow:?}"
        );
        let brush = (follow == FontFollow::Scope).then_some((1, 2, 3));
        assert_eq!(moved.choice.selected.brush, brush, "{follow:?}");
        assert_ne!(markers(&flow, TextPlace::Balloon), [moved], "{follow:?}");
    }
}

/// 移る前の場所の今の上書きと違う値を持つ選択肢は、移っても自分の値を保つ。
#[test]
fn a_moved_choice_keeps_a_marker_override_that_is_no_longer_current() {
    for follow in [FontFollow::Scope, FontFollow::Balloon] {
        let rt = runtime_with_box(follow);
        send_cues(
            &rt,
            &[
                surface(1000, "2"),
                font(1000, "cursorstyle", "square"),
                choice(1100, 0, "前"),
                font(1100, "cursorstyle", "underline"),
                choice(1100, 0, "後"),
            ],
        );
        send(&rt, TextMsg::ParallelSurface(surface(1050, "0")));
        rt.borrow_mut().advance(at_ms(1100));
        let shapes: Vec<_> = markers(&rt, boxed("a"))
            .iter()
            .map(|m| m.choice.selected.shape)
            .collect();
        let current = (follow == FontFollow::Scope).then_some(MarkerShape::Underline);
        assert_eq!(shapes, [Some(MarkerShape::Square), current], "{follow:?}");
    }
}

/// 途中で切れた選択肢は、残った側が自分の上書きを保つ。戻った字は、上書きが違っても残した範囲へつながり、
/// 残した側の値のままになる。
#[test]
fn a_returned_choice_joins_the_kept_side_and_its_marker_override() {
    let rt = runtime_with_box(FontFollow::Balloon);
    let flow = |at: i64, key: &str| {
        send(&rt, TextMsg::ParallelSurface(surface(at, key)));
        rt.borrow_mut().advance(at_ms(at));
    };
    let shapes = |place| -> Vec<_> {
        let markers = markers(&rt, place);
        markers.iter().map(|m| m.choice.selected.shape).collect()
    };
    send_cues(
        &rt,
        &[
            surface(990, "0"),
            font(990, "cursorstyle", "none"),
            surface(990, "2"),
            font(990, "cursorstyle", "square"),
            choice(1000, 200, "かきくけ"),
        ],
    );
    flow(1010, "0");
    assert_eq!(shapes(TextPlace::Balloon), [Some(MarkerShape::Square)]);
    assert_eq!(shapes(boxed("a")), [Some(MarkerShape::None)]);

    send_cues(&rt, &[font(1030, "cursorstyle", "underline")]);
    flow(1060, "2");
    assert_eq!(glyphs(&rt.borrow(), TextPlace::Balloon), "かくけ");
    assert_eq!(shapes(TextPlace::Balloon), [Some(MarkerShape::Square)]);
    assert_eq!(shapes(boxed("a")), [Some(MarkerShape::None)]);
}

/// 同じ ID・同じ題の選択肢が隣り合っていても、流れの `\s` で 1 つにまとまらず、それぞれの印の上書きを保つ。
/// 並んで移るときも、片方だけが移って戻るときも、本文に `\s` を書いた台本と同じ。
#[test]
fn adjacent_choices_with_the_same_id_stay_two_choices() {
    // 2 つとも移る（1 つめが現れる前の流れ）・2 つめだけが移って戻る。
    let both: &[(i64, &str)] = &[(990, "0")];
    let second: &[(i64, &str)] = &[(1050, "0"), (1060, "2")];
    for (label, flows, place) in [
        ("はい", both, boxed("a")),
        ("", both, boxed("a")),
        ("はい", second, TextPlace::Balloon),
    ] {
        let first = [
            font(1000, "cursorstyle", "none"),
            choice(1000, 0, label),
            font(1000, "cursorstyle", "square"),
        ];
        let rest = [choice(1100, 0, label), text(1100, "字")];
        let run = |in_talk: bool| {
            let rt = runtime_with_box(FontFollow::Scope);
            let surfaces: Vec<_> = flows.iter().map(|&(at, key)| surface(at, key)).collect();
            let (before, between) = surfaces.split_at(usize::from(flows[0].0 < 1000));
            send_cues(&rt, &[surface(980, "2")]);
            if in_talk {
                send_cues(&rt, before);
            }
            send_cues(&rt, &first);
            if in_talk {
                send_cues(&rt, between);
            }
            send_cues(&rt, &rest);
            if !in_talk {
                for (cue, &(at, _)) in surfaces.iter().zip(flows) {
                    send(&rt, TextMsg::ParallelSurface(cue.clone()));
                    rt.borrow_mut().advance(at_ms(at));
                }
            }
            rt.borrow_mut().advance(at_ms(1200));
            rt
        };
        let (flow, talk) = (run(false), run(true));
        let shapes: Vec<_> = markers(&flow, place.clone())
            .iter()
            .map(|m| m.choice.selected.shape)
            .collect();
        assert_eq!(
            shapes,
            [Some(MarkerShape::None), Some(MarkerShape::Square)],
            "「{label}」{flows:?}"
        );
        assert_eq!(
            contents(flow.borrow().state()),
            contents(talk.borrow().state()),
            "「{label}」{flows:?}"
        );
    }
}

/// 1 つの選択肢の字が何度も行き来しても、どちらの場所でも 1 つの範囲につながる。
#[test]
fn a_choice_cut_many_times_joins_into_one_range_in_each_place() {
    let rt = runtime();
    send_cues(&rt, &[surface(990, "2"), choice(1000, 300, "かきくけこさ")]);
    for (at, key) in [
        (1010, "0"),
        (1060, "2"),
        (1110, "0"),
        (1160, "2"),
        (1210, "0"),
    ] {
        send(&rt, TextMsg::ParallelSurface(surface(at, key)));
        rt.borrow_mut().advance(at_ms(at));
    }
    let rt = rt.borrow();
    for (place, text) in [(TextPlace::Balloon, "かくこ"), (boxed("a"), "きけさ")] {
        assert_eq!(glyphs(&rt, place.clone()), text);
        let state = rt.state().place_state(&place_of(place)).expect("場所");
        let ranges: Vec<_> = state.choices().iter().map(|s| &s.glyph_range).collect();
        assert_eq!(ranges, [&(0..3)], "{text}");
    }
}

/// 開いているアンカーの途中で移ると、後から届く字は移った先の範囲へ入り、元の範囲は伸びない。
#[test]
fn an_open_anchor_goes_on_where_the_rest_went() {
    let flow = play(
        r"\0\s[2]ab\_a[link]cdef\_w[100]gh\_aij",
        &[(200, "0")],
        WIDE,
    );
    let rt = flow.rig.runtime.borrow();
    let span = |place| {
        let state = rt.state().place_state(&place_of(place)).expect("場所");
        let [span] = state.choices() else {
            panic!("範囲は 1 つ: {:?}", state.choices())
        };
        let underlined = (0..state.glyph_styles().len()).filter(|&i| {
            let id = state.glyph_styles()[i];
            let default = &state.look_layers().default;
            state.styles().resolve(id, default).underline
        });
        assert_eq!(underlined.collect::<Vec<_>>(), {
            span.glyph_range.clone().collect::<Vec<_>>()
        });
        span.glyph_range.clone()
    };
    assert_eq!(glyphs(&rt, TextPlace::Balloon), "abcd");
    assert_eq!(glyphs(&rt, boxed("a")), "efghij");
    assert_eq!(span(TextPlace::Balloon), 2..4);
    assert_eq!(span(boxed("a")), 0..4);
}

/// 流れの後の `\C` は、移った先でまだ現れていない字を切り、続きを今の行き先へ足す。
#[test]
fn an_append_cuts_the_moved_rest() {
    let rt = runtime();
    send_cues(&rt, &[surface(1000, "2"), text(1000, "ABCDEFGHIJ")]);
    send(&rt, TextMsg::ParallelSurface(surface(1150, "0")));
    let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]);
    rt.borrow_mut().advance(at_ms(1150));
    send_cues(&rt, &[cue("0", 1220, append), text(1220, "xy")]);
    rt.borrow_mut().advance(at_ms(1220));
    let rt = rt.borrow();
    assert_eq!(glyphs(&rt, TextPlace::Balloon), "ABC");
    assert_eq!(glyphs(&rt, boxed("a")), "DExy");
    let state = rt.state().place_state(&place_of(boxed("a"))).expect("箱");
    assert_eq!(
        state.reveal().times(),
        [1150, 1200, 1220, 1270].map(at_ms),
        "続きは追記の時刻から現れる"
    );
}

/// `\C` が残した、ちょうどの時刻の字は、同じ時刻の流れの `\s` より前に在るので動かない。
#[test]
fn a_glyph_kept_by_an_append_stays_at_the_same_time() {
    let rt = runtime();
    let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]);
    send_cues(&rt, &[surface(1000, "2"), text(1000, "ABCD")]);
    rt.borrow_mut().advance(at_ms(1050));
    send_cues(&rt, &[cue("0", 1050, append)]);
    send(&rt, TextMsg::ParallelSurface(surface(1050, "0")));
    rt.borrow_mut().advance(at_ms(1050));
    assert_eq!(glyphs(&rt.borrow(), TextPlace::Balloon), "AB");
}

/// `\C`・その最初の字・流れの `\s` が同じ時刻に続いても、`\C` が残した字は動かず、足した字だけが移る。残した字が
/// ちょうどの時刻に現れた字でも、もう見せたので追記の時刻へ合わせた字でも。
#[test]
fn an_append_at_the_flow_instant_leaves_the_kept_glyphs() {
    for (append_at, frame) in [(1050, 1050), (1045, 1055)] {
        let rt = runtime();
        let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]);
        send_cues(&rt, &[surface(1000, "2"), text(1000, "ABCD")]);
        rt.borrow_mut().advance(at_ms(frame));
        send_cues(&rt, &[cue("0", append_at, append), text(append_at, "xy")]);
        send(&rt, TextMsg::ParallelSurface(surface(append_at, "0")));
        rt.borrow_mut().advance(at_ms(frame));
        assert_eq!(
            glyphs(&rt.borrow(), TextPlace::Balloon),
            "AB",
            "{append_at}"
        );
        assert_eq!(glyphs(&rt.borrow(), boxed("a")), "xy", "{append_at}");
    }
}

/// 追記の時刻・追記の前に見せた時刻・流れの時刻をずらして並べても、同じ所に `\s` を書いた主のトークと同じになる。
#[test]
fn an_append_near_the_flow_surface_matches_the_talk_surface() {
    const ADDED: &str = "xyzw";
    let run = |append_at: i64, seen: i64, flow: i64, in_talk: bool| {
        let rt = runtime();
        let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]);
        send_cues(&rt, &[surface(1000, "2"), text(1000, "ABCDE")]);
        rt.borrow_mut().advance(at_ms(seen));
        send_cues(&rt, &[cue("0", append_at, append)]);
        if in_talk {
            // ちょうどの時刻に現れる字は `\s` の後ろに在る。
            let before = (flow - append_at + 49) / 50;
            let (head, rest) = ADDED.split_at(before as usize);
            if !head.is_empty() {
                send_cues(&rt, &[text(append_at, head)]);
            }
            send_cues(&rt, &[surface(flow, "0")]);
            if !rest.is_empty() {
                send_cues(&rt, &[text(append_at + before * 50, rest)]);
            }
        } else {
            send_cues(&rt, &[text(append_at, ADDED)]);
            send(&rt, TextMsg::ParallelSurface(surface(flow, "0")));
        }
        send_cues(&rt, &[text(1600, "末")]);
        rt.borrow_mut().advance(at_ms(1600));
        contents(rt.borrow().state())
    };
    for append_at in (1000..=1250).step_by(5) {
        for seen in [append_at, append_at + 5, append_at + 60] {
            for flow in (append_at..=append_at + 200).step_by(10) {
                assert_eq!(
                    run(append_at, seen, flow, false),
                    run(append_at, seen, flow, true),
                    "追記 {append_at}・見せた {seen}・流れ {flow}"
                );
            }
        }
    }
}

/// 追記で足した字が箱へ移れば、箱へも足したと答える。描き直しの鍵は、字を移すたびに進む。
#[test]
fn moved_glyphs_count_as_added_to_the_box_and_renew_the_layout() {
    let rt = runtime();
    let append = CueCommand::command_carrier(APPEND_TAG_CARRIER, vec![]);
    send_cues(&rt, &[surface(1000, "2"), text(1000, "A")]);
    send_cues(&rt, &[cue("0", 1100, append), text(1100, "BC")]);
    send(&rt, TextMsg::ParallelSurface(surface(1120, "0")));
    rt.borrow_mut().advance(at_ms(1110));
    let cuts = rt.borrow().state().cuts();
    rt.borrow_mut().advance(at_ms(1120));
    let rt = rt.borrow();
    assert_eq!(glyphs(&rt, boxed("a")), "C");
    assert_eq!(rt.state().cuts(), cuts + 1);
    let added = rt.added_append_text(&"0".into()).expect("足した字が在る");
    assert!(added.in_box);
}

/// 選び終えた選択肢は、途中で移っても、両方の場所で選び終えたまま。
#[test]
fn a_settled_choice_stays_settled_on_both_sides() {
    let rt = runtime();
    let choice = CueCommand::Choice {
        id: "yes".into(),
        text: "かきくけ".into(),
        references: vec![],
    };
    let slow = TalkCue {
        duration: ms(200),
        ..cue("0", 1000, choice)
    };
    send_cues(&rt, &[surface(990, "2"), slow]);
    rt.borrow_mut().advance(at_ms(1000));
    assert!(rt.borrow_mut().state.settle_choices_at(&balloon("0")));
    send(&rt, TextMsg::ParallelSurface(surface(1060, "0")));
    rt.borrow_mut().advance(at_ms(1060));
    let rt = rt.borrow();
    for place in [balloon("0"), place_of(boxed("a"))] {
        let state = rt.state().place_state(&place).expect("場所");
        let settled: Vec<_> = state
            .choices()
            .iter()
            .map(|s| state.is_settled_choice(s))
            .collect();
        assert_eq!(settled, [true], "{place:?}");
    }
}

/// 決まった種の乱数（線形合同）。
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % n
    }
}

/// 種から、流れの無い台本・流れの `\s`・同じ所に `\s` を書いた台本を作る。
fn scripts(seed: u64) -> (String, Vec<(u32, &'static str)>, String) {
    let mut dice = Dice(seed);
    let mut letters = "今日はとても良い天気なので、公園まで散歩に行きました。帰りに本屋へ寄って、"
        .chars()
        .cycle();
    let (mut plain, mut talk) = (r"\0\s[2]".to_owned(), r"\0\s[2]".to_owned());
    let mut flows = Vec::new();
    let mut at = 0u32;
    for _ in 0..6 {
        for _ in 0..=dice.roll(7) {
            if dice.roll(4) == 0 {
                let key = ["2", "0", "1", "3"][dice.roll(4) as usize];
                // 前の字の間（10〜40 ミリ秒前）に当てても、行き先の分かれ目は同じ。
                let early = if plain.ends_with(|c: char| !c.is_ascii()) {
                    dice.roll(5) as u32 * 10
                } else {
                    0
                };
                flows.push((at - early, key));
                talk.push_str(&format!(r"\s[{key}]"));
            }
            let letter = letters.next().expect("終わらない");
            plain.push(letter);
            talk.push(letter);
            at += 50;
        }
        let (tag, wait) = [
            (r"\_w[100]", 100),
            (r"\n", 0),
            (r"\f[bold,1]", 0),
            (r"\f[cursorstyle,underline]", 0),
            (r"\f[cursornotselectcolor,disable]", 0),
            (r"\f[default]", 0),
            (r"\![text,reveal,fade,300]", 0),
            (r"\_w[100]\![*]\_w[50]", 150),
            (r"\_w[100]\c", 100),
            (r"\_w[100]\q[はい,yes]\_w[50]", 150),
        ][dice.roll(10) as usize];
        plain.push_str(tag);
        talk.push_str(tag);
        at += wait;
    }
    (plain, flows, talk)
}

/// 何度行き来しても、字は失われず、重ならず、順も時刻も見た目も、主のトークに書いた `\s` と同じになる。見えた字は
/// 動かない。
#[test]
fn any_number_of_flow_surfaces_match_the_talk_surfaces() {
    let mut moved = 0;
    for seed in 1..=60 {
        let (plain, flows, script) = scripts(seed);
        let case = format!("種 {seed}\n{plain}\n{flows:?}\n{script}");
        let flow = play(&plain, &flows, WIDE);
        let talk = play(&script, &[], WIDE);
        assert_eq!(flow.contents.last(), talk.contents.last(), "{case}");
        for (place, stages) in &flow.stages {
            let texts = |stages: &[Stage]| -> Vec<String> {
                stages.iter().map(|s| show(&s.rows).concat()).collect()
            };
            assert_eq!(texts(stages), texts(&talk.stages[place]), "{case}");
        }
        moved += usize::from(!flows.is_empty());
        if plain.contains(r"\c") {
            continue;
        }
        let narrow = play(&plain, &flows, NINE_WIDE);
        for (place, stages) in &narrow.stages {
            assert_eq!(
                reveal_violations(stages),
                Vec::<String>::new(),
                "{case}{place:?}"
            );
        }
    }
    assert!(moved > 40, "流れの在る種が多い: {moved}");
}
