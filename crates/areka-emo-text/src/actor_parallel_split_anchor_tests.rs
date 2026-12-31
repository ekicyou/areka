//! 流れの `\s` で別の場所へ移るアンカーと選択肢の、印の上書きと字の書体の檻。
//!
//! 比べる相手は、同じ時刻の所に `\s` を書いた主のトークの台本。

use std::cell::RefCell;
use std::collections::BTreeMap;

use areka_emo_compose::FontFollow;
use areka_parsers::balloon::parse_str;
use dola::cue::{CueCommand, TalkCue};
use dola::time::testing::at_ms;

use super::parallel_split_tests::{choice, contents, font, markers, runtime_with_box};
use super::parallel_tests::{boxed, cue, glyphs, runtime, send, send_cues, surface, text};
use crate::actor::TextLayerRuntime;
use crate::anchor_look::MarkerOverrides;
use crate::color::MarkerShape;
use crate::draw::ResolvedFont;
use crate::look::{LookLayers, TextLook};
use crate::place::TextPlace;
use crate::sink::TextMsg;
use crate::state::BoxTraits;

const FOLLOWS: [FontFollow; 2] = [FontFollow::Scope, FontFollow::Balloon];

fn open(at: i64, id: &str) -> TalkCue {
    let command = CueCommand::AnchorBegin {
        id: id.into(),
        references: vec![],
    };
    cue("0", at, command)
}

fn close(at: i64) -> TalkCue {
    cue("0", at, CueCommand::AnchorEnd)
}

/// 時刻 `at` の流れの `\s` を送り、`until` まで進める。
fn flow(rt: &RefCell<TextLayerRuntime>, at: i64, key: &str, until: i64) {
    send(rt, TextMsg::ParallelSurface(surface(at, key)));
    rt.borrow_mut().advance(at_ms(until));
}

/// 場所の範囲ごとの、非選択中の形状。
fn shapes(rt: &RefCell<TextLayerRuntime>, place: TextPlace) -> Vec<Option<MarkerShape>> {
    let own = markers(rt, place).into_iter();
    own.map(|m| m.anchor.not_selected.shape).collect()
}

/// 移ったアンカーの上書きは、閉じていても開いていても、本文に `\s` を書いた台本と同じになる。
/// 元の場所に残るアンカーは変わらない。
#[test]
fn a_moved_anchor_takes_the_marker_override_of_its_new_place() {
    for follow in FOLLOWS {
        for closed in [true, false] {
            let head = [
                surface(1000, "0"),
                font(1000, "anchornotselectstyle", "none"),
                surface(1000, "2"),
                font(1000, "anchorcolor", "disable"),
                font(1000, "anchor.font.color", "disable"),
                open(1000, "残る"),
                text(1000, "あ"),
                close(1000),
            ];
            let mut rest = vec![open(1100, "移る"), text(1100, "い")];
            rest.extend(closed.then(|| close(1100)));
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
            let case = format!("{follow:?}・閉じた {closed}");
            assert_eq!(
                contents(flow.borrow().state()),
                contents(talk.borrow().state()),
                "{case}"
            );
            let [moved] = markers(&flow, boxed("a"))[..] else {
                panic!("アンカーが 1 つ移る: {case}")
            };
            let color = (follow == FontFollow::Scope).then_some((1, 2, 3));
            let mut want = MarkerOverrides::default();
            want.anchor.not_selected.shape = Some(MarkerShape::None);
            want.anchor.selected.brush = color;
            want.anchor.font = color;
            assert_eq!(moved, want, "{case}");
            let [kept] = markers(&flow, TextPlace::Balloon)[..] else {
                panic!("アンカーが 1 つ残る: {case}")
            };
            assert!(kept.anchor.font.is_some_and(|c| c != (1, 2, 3)), "{case}");
        }
    }
}

/// 移る前に `\f[anchor*]` を書き替えたアンカーは、開いたときの値を保つ。
#[test]
fn a_moved_anchor_keeps_a_marker_override_that_is_no_longer_current() {
    for follow in FOLLOWS {
        let rt = runtime_with_box(follow);
        send_cues(
            &rt,
            &[
                surface(1000, "2"),
                font(1000, "anchornotselectstyle", "square"),
                open(1100, "前"),
                text(1100, "あ"),
                close(1100),
                font(1100, "anchornotselectstyle", "underline"),
                open(1100, "後"),
                text(1100, "い"),
            ],
        );
        flow(&rt, 1050, "0", 1200);
        let current = (follow == FontFollow::Scope).then_some(MarkerShape::Underline);
        assert_eq!(
            shapes(&rt, boxed("a")),
            [Some(MarkerShape::Square), current],
            "{follow:?}"
        );
    }
}

/// 足した後にほかの種類の印を書き替えても、移った範囲の上書きは本文に `\s` を書いた台本と同じ。
#[test]
fn a_later_marker_of_the_other_kind_does_not_change_the_moved_one() {
    let link = || vec![open(1100, "link"), text(1100, "あ"), close(1100)];
    for follow in FOLLOWS {
        for (key, range, later) in [
            ("cursorcolor", vec![choice(1100, 0, "はい")], "anchorstyle"),
            ("anchorcolor", link(), "cursorstyle"),
        ] {
            let run = |in_talk: bool| {
                let rt = runtime_with_box(follow);
                send_cues(&rt, &[surface(1000, "2"), font(1000, key, "disable")]);
                if in_talk {
                    send_cues(&rt, &[surface(1050, "0")]);
                }
                send_cues(&rt, &range);
                send_cues(&rt, &[font(1100, later, "square")]);
                if !in_talk {
                    send(&rt, TextMsg::ParallelSurface(surface(1050, "0")));
                }
                rt.borrow_mut().advance(at_ms(1200));
                markers(&rt, boxed("a"))
            };
            let moved = run(false);
            assert_eq!(moved, run(true), "{follow:?}・{key}");
            let [moved] = moved[..] else {
                panic!("範囲が 1 つ移る")
            };
            let brush = (follow == FontFollow::Scope).then_some((1, 2, 3));
            let mut want = MarkerOverrides::default();
            match key {
                "cursorcolor" => want.choice.selected.brush = brush,
                _ => want.anchor.selected.brush = brush,
            }
            assert_eq!(moved, want, "{follow:?}・{key}");
        }
    }
}

/// 戻った字は、アンカーの上書きが同じときだけ残した範囲へつながる。違えば別の範囲になり、それぞれの値を保つ。
#[test]
fn a_returned_anchor_joins_the_kept_side_only_with_the_same_override() {
    let square = Some(MarkerShape::Square);
    for (between, want) in [
        (None, vec![square]),
        (Some("cursornotselectstyle"), vec![square]),
        (
            Some("anchornotselectstyle"),
            vec![square, Some(MarkerShape::None)],
        ),
    ] {
        let rt = runtime_with_box(FontFollow::Balloon);
        send_cues(
            &rt,
            &[
                surface(990, "0"),
                font(990, "anchornotselectstyle", "none"),
                surface(990, "2"),
                font(990, "anchornotselectstyle", "square"),
                open(1000, "link"),
                text(1000, "かきくけ"),
            ],
        );
        flow(&rt, 1010, "0", 1010);
        assert_eq!(shapes(&rt, TextPlace::Balloon), [square], "{between:?}");
        assert_eq!(shapes(&rt, boxed("a")), [Some(MarkerShape::None)]);

        send_cues(
            &rt,
            &between.map_or(vec![], |key| vec![font(1030, key, "underline")]),
        );
        flow(&rt, 1060, "2", 1060);
        assert_eq!(glyphs(&rt.borrow(), TextPlace::Balloon), "かくけ");
        assert_eq!(shapes(&rt, TextPlace::Balloon), want, "{between:?}");
    }
}

/// 普通のバルーンと箱 a の既定の書体と大きさが違う文字の層と、箱の既定の見た目。
fn runtime_with_box_font(follow: FontFollow) -> (RefCell<TextLayerRuntime>, TextLook) {
    let rt = runtime();
    let definition = parse_str("font.name,箱の書体\nfont.height,40\n", None);
    let looks = ResolvedFont::resolve(&definition).looks;
    let default = looks.default.clone();
    let TextPlace::Box(name) = boxed("a") else {
        unreachable!()
    };
    let traits = BoxTraits { looks, follow };
    rt.borrow_mut()
        .state
        .set_box_traits(BTreeMap::from([(name, traits)]));
    (rt, default)
}

/// 場所の字ごとの見た目（場所が無ければ空）。
fn looks(rt: &RefCell<TextLayerRuntime>, place: TextPlace) -> Vec<TextLook> {
    let rt = rt.borrow();
    let key = crate::place::PlaceKey {
        actor: "0".into(),
        place,
    };
    let Some(state) = rt.state().place_state(&key) else {
        return vec![];
    };
    let default = &state.look_layers().default;
    let ids = state.glyph_styles().iter();
    ids.map(|&id| state.styles().resolve(id, default).clone())
        .collect()
}

/// 飾りの無いアンカーの字は、開いていても閉じていても、流れの `\s` の時にまだ現れていない字だけが箱の書体と
/// 大きさになる。現れた字と、流れの `\s` の無い台本の字は、普通のバルーンの書体のまま。アンカーの無い台本と同じ。
#[test]
fn only_the_unrevealed_anchor_glyphs_take_the_font_of_the_box() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Range {
        Absent,
        Open,
        Closed,
    }
    for follow in FOLLOWS {
        for range in [Range::Absent, Range::Open, Range::Closed] {
            // 流れの時刻までに現れる字の数。0 なら、アンカーの前の字も移る。
            for (at, shown) in [(None, 6), (Some(1110), 3), (Some(990), 0)] {
                let case = format!("{follow:?}・{range:?}・{at:?}");
                let (rt, in_box) = runtime_with_box_font(follow);
                let mut cues = vec![surface(980, "2"), text(1000, "前")];
                cues.extend((range != Range::Absent).then(|| open(1050, "link")));
                cues.push(text(1050, "かきくけこ"));
                cues.extend((range == Range::Closed).then(|| close(1050)));
                send_cues(&rt, &cues);
                if let Some(at) = at {
                    flow(&rt, at, "0", at);
                }
                rt.borrow_mut().advance(at_ms(1400));

                let plain = LookLayers::default().default;
                assert!(
                    plain.name != in_box.name && plain.height != in_box.height,
                    "前提: 書体と大きさが違う"
                );
                assert_eq!(
                    looks(&rt, TextPlace::Balloon),
                    vec![plain; shown],
                    "{case}・普通のバルーン"
                );
                assert_eq!(
                    looks(&rt, boxed("a")),
                    vec![in_box; 6 - shown],
                    "{case}・箱"
                );
            }
        }
    }
}
