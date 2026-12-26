//! 追記の始まり（`\C` の合図）の適用のテスト（模擬時刻・純粋層）。
//!
//! 切る位置、並びのそろい、境目、引き継ぐ物、区切りの覚えを確かめる。配置の覚えは実 GPU の
//! `actor_frame_memo_tests.rs` が見る。

use areka_parsers::sakura::MARKER_COMMAND;
use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::cue::TalkCue;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::{CapturedEvent, capture};

use super::route_tests::{boxed, select, show, state_with_boxes};
use super::test_support::REVEAL_INTERVAL;
use super::test_support::{applied, at, cue, cue_dur, font, items_of, reveal_times_of, spans};
use super::*;
use crate::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use crate::segment::{BreakMemo, segment_plan};

/// 台詞の頭から `at_ms` ミリ秒に届く文字（1 字 250ms）。
fn text_at(actor: &str, at: u32, s: &str) -> TalkCue {
    cue(actor, ms(at), CueCommand::Text(s.into()))
}

/// `at` ミリ秒に始まる追記の合図。
fn append(at: u32) -> TalkCue {
    cue(
        "0",
        ms(at),
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
    )
}

fn choice_at(actor: &str, at: u32, id: &str, s: &str) -> TalkCue {
    cue_dur(
        actor,
        ms(at),
        REVEAL_INTERVAL.mul_div(areka_sakura::cluster::cluster_count(s) as u64, 1),
        CueCommand::Choice {
            id: id.to_owned(),
            text: s.to_owned(),
            references: Vec::new(),
        },
    )
}

fn anchor_open(at: u32, id: &str) -> TalkCue {
    cue(
        "0",
        ms(at),
        CueCommand::AnchorBegin {
            id: id.to_owned(),
            references: Vec::new(),
        },
    )
}

fn new_line(at: u32) -> TalkCue {
    cue("0", ms(at), CueCommand::NewLine { ratio: 1.0 })
}

fn cursor(at: u32) -> TalkCue {
    cue(
        "0",
        ms(at),
        CueCommand::Cursor {
            x: "10".into(),
            y: String::new(),
        },
    )
}

fn fade_tag(at: u32, length: &str) -> TalkCue {
    cue(
        "0",
        ms(at),
        CueCommand::command_carrier(
            TEXT_COMMAND,
            vec![REVEAL_ARG.into(), "fade".into(), length.into()],
        ),
    )
}

fn balloon(actor: &str) -> PlaceKey {
    at(actor, TextPlace::Balloon)
}

fn place<'a>(state: &'a TextLayerState, key: &PlaceKey) -> &'a ActorTextState {
    state.place_state(key).expect("場所がある")
}

/// 項目の列を読みやすい 1 行にする（字はそのまま、改行は `/`、カーソルは `@`、境目は `|残り|`）。
fn shape_of(items: &[TextItem]) -> String {
    items
        .iter()
        .map(|item| match item {
            TextItem::Glyph { text } => text.to_string(),
            TextItem::LineBreak { .. } => "/".into(),
            TextItem::CursorMove { .. } => "@".into(),
            TextItem::Seam { tail } => {
                let tail: String = tail.iter().map(|(text, _)| &**text).collect();
                format!("|{tail}|")
            }
        })
        .collect()
}

fn shape(state: &TextLayerState, actor: &str) -> String {
    shape_of(items_of(state, actor))
}

/// 字の数がすべての並びで同じこと。
fn assert_aligned(state: &TextLayerState, key: &PlaceKey) {
    let s = place(state, key);
    let glyphs = s
        .items()
        .iter()
        .filter(|i| matches!(i, TextItem::Glyph { .. }))
        .count();
    assert_eq!(s.reveal().times().len(), glyphs, "字の時刻");
    assert_eq!(s.glyph_styles().len(), glyphs, "装飾の番号");
    assert!(
        s.choices().iter().all(|c| c.glyph_range.end <= glyphs),
        "範囲が字の数を越えない: {:?}",
        s.choices()
    );
}

// ── 切る位置 ──

#[test]
fn glyphs_after_the_start_time_are_cut_from_every_column() {
    let state = applied(&[text_at("0", 0, "あいうえ"), append(300)]);
    assert_eq!(shape(&state, "0"), "あい|うえ|");
    assert_eq!(reveal_times_of(&state, "0"), [at_ms(0), at_ms(250)]);
    assert_aligned(&state, &balloon("0"));
}

#[test]
fn a_glyph_at_exactly_the_start_time_stays() {
    let state = applied(&[text_at("0", 0, "あいうえ"), append(500)]);
    assert_eq!(shape(&state, "0"), "あいう|え|");
}

#[test]
fn a_talk_shown_to_the_end_loses_nothing() {
    let state = applied(&[text_at("0", 0, "あいう"), append(5_000)]);
    assert_eq!(shape(&state, "0"), "あいう||");
}

/// 切る字より後ろの改行とカーソルも消える。切る字より前の改行は、もう書かれているので残る。
#[test]
fn items_behind_the_first_cut_glyph_go_and_items_before_it_stay() {
    let talk = [
        text_at("0", 0, "あ"),
        new_line(250),
        text_at("0", 250, "いうえ"),
        new_line(1_000),
        cursor(1_000),
        text_at("0", 1_000, "お"),
    ];
    let cut = |at: u32| {
        let mut state = applied(&talk);
        state.apply_cue(&append(at));
        assert_aligned(&state, &balloon("0"));
        shape(&state, "0")
    };
    assert_eq!(cut(300), "あ/い|うえ|", "残りは同じひと続きの字だけ");
    assert_eq!(cut(0), "あ/", "次に足す字は次の行から始まる");
    assert_eq!(
        cut(900),
        "あ/いうえ/@",
        "改行とカーソルの後ろの字だけが消える"
    );
}

#[test]
fn every_scope_and_box_is_cut_at_the_same_time() {
    let mut state = state_with_boxes();
    show(&mut state, "1", 0);
    for c in [
        text_at("0", 0, "あいうえ"),
        text_at("1", 0, "かきくけ"),
        text_at("2", 0, "さしすせ"),
        append(300),
    ] {
        state.apply_cue(&c);
    }
    for (key, want) in [
        (balloon("0"), "あい|うえ|"),
        (at("1", boxed("a")), "かき|くけ|"),
        (balloon("2"), "さし|すせ|"),
    ] {
        assert_eq!(shape_of(place(&state, &key).items()), want, "{key:?}");
        assert_aligned(&state, &key);
    }
}

// ── 境目 ──

#[test]
fn repeated_appends_without_text_change_nothing() {
    let mut state = applied(&[text_at("0", 0, "あいう"), append(1_000)]);
    let once = place(&state, &balloon("0")).clone();
    for t in [1_000, 2_000, 3_000] {
        state.apply_cue(&append(t));
    }
    assert_eq!(place(&state, &balloon("0")), &once);
    assert_eq!(shape(&state, "0"), "あいう||");
}

#[test]
fn each_append_that_adds_text_gets_its_own_seam() {
    let state = applied(&[
        text_at("0", 0, "あ"),
        append(1_000),
        text_at("0", 1_000, "い"),
        append(2_000),
        text_at("0", 2_000, "う"),
    ]);
    assert_eq!(shape(&state, "0"), "あ||い||う");
}

#[test]
fn no_seam_where_nothing_was_said_or_the_last_item_is_not_a_glyph() {
    // 装飾だけを受けた場所は、作られていても空のまま。
    let mut state = applied(&[font("1", &["bold", "1"]), new_line(0), append(0)]);
    assert_eq!(shape(&state, "0"), "/");
    assert_eq!(shape(&state, "1"), "", "前の台詞が無い場所には置かない");
    assert!(
        state.actor_state(&ActorKey::from("2")).is_none(),
        "場所を新しく作らない"
    );
    state.apply_cue(&cursor(0));
    state.apply_cue(&append(0));
    assert_eq!(shape(&state, "0"), "/@");
}

/// 前の境目の後ろの字を全部切ったら、前の境目が元の残りを持ったまま最後に残る。
#[test]
fn cutting_everything_after_a_seam_keeps_that_seam_and_its_rest() {
    let state = applied(&[
        text_at("0", 0, "あいうえ"),
        append(300),
        text_at("0", 1_000, "かき"),
        append(900),
    ]);
    assert_eq!(shape(&state, "0"), "あい|うえ|");
}

/// 前の境目より前で切ったら、前の境目が持っていた残りも同じひと続きに数える。
#[test]
fn cutting_before_a_seam_takes_over_its_rest() {
    let state = applied(&[
        text_at("0", 0, "あいうえ"),
        append(300),
        text_at("0", 1_000, "か"),
        append(0),
    ]);
    assert_eq!(shape(&state, "0"), "あ|いうえ|");
}

#[test]
fn the_rest_keeps_the_style_numbers_of_the_cut_glyphs() {
    let mut state = applied(&[text_at("0", 0, "あい"), font("0", &["bold", "1"])]);
    state.apply_cue(&text_at("0", 500, "うえ"));
    let styles = place(&state, &balloon("0")).glyph_styles().to_vec();
    let table = place(&state, &balloon("0")).styles().clone();
    assert_ne!(styles[1], styles[2], "対照: 途中で装飾が変わる");
    state.apply_cue(&append(0));
    let Some(TextItem::Seam { tail }) = items_of(&state, "0").last() else {
        panic!("最後は境目");
    };
    let got: Vec<StyleId> = tail.iter().map(|(_, id)| *id).collect();
    assert_eq!(got, styles[1..]);
    assert_eq!(
        place(&state, &balloon("0")).styles(),
        &table,
        "装飾の表は切らない"
    );
}

/// 残りの源に区間の全文を渡すと、まだ届いていない字も残りに入る。
#[test]
fn the_rest_comes_from_the_full_text_when_it_is_given() {
    let arrived = [text_at("0", 0, "あいう")];
    let full = applied(&[
        text_at("0", 0, "あいう"),
        text_at("0", 750, "えお"),
        new_line(1_250),
        text_at("0", 1_250, "か"),
    ]);
    for (t, want) in [(300, "あい|うえお|"), (700, "あいう|えお|")] {
        let mut state = applied(&arrived);
        state.apply_append(|_| at_ms(t), |key| full.place_state(key));
        assert_eq!(shape(&state, "0"), want, "{t}ms");
    }
}

/// 全文だけが持つ見た目は、自分の表へ登録してから残りに持つ（後から足す字の番号と重ならない）。
#[test]
fn looks_only_the_full_text_has_are_entered_in_this_table() {
    let arrived = [
        font("0", &["bold", "1"]),
        text_at("0", 0, "あ"),
        font("0", &["bold", "0"]),
    ];
    let mut full = applied(&arrived);
    for c in [
        text_at("0", 250, "い"),
        font("0", &["height", "40"]),
        text_at("0", 500, "う"),
        font("0", &["height", "50"]),
        font("0", &["bold", "1"]),
        text_at("0", 750, "え"),
    ] {
        full.apply_cue(&c);
    }
    let mut state = applied(&arrived);
    state.apply_append(|_| at_ms(0), |key| full.place_state(key));
    let after_append = state.clone();
    for c in [font("0", &["height", "60"]), text_at("0", 1_000, "か")] {
        state.apply_cue(&c);
    }

    let s = place(&state, &balloon("0"));
    let default = &s.look_layers().default;
    let look = |id: StyleId| {
        let look = s.styles().resolve(id, default);
        (look.height, look.bold)
    };
    let Some(TextItem::Seam { tail }) = s.items().get(1) else {
        panic!("2 つ目は境目: {:?}", s.items());
    };
    let looks: Vec<_> = tail.iter().map(|(_, id)| look(*id)).collect();
    assert_eq!(
        looks,
        [(default.height, false), (40.0, false), (50.0, true)]
    );
    assert_eq!(tail[0].1, StyleId::DEFAULT, "既定の見た目は既定のまま");
    assert_eq!(look(s.glyph_styles()[0]), (default.height, true));
    assert_eq!(look(s.glyph_styles()[1]), (60.0, false), "足した字");

    // 字の無い追記をくり返しても表は増えない。
    let mut again = after_append.clone();
    again.apply_append(|_| at_ms(0), |key| full.place_state(key));
    assert_eq!(
        place(&again, &balloon("0")),
        place(&after_append, &balloon("0"))
    );
}

// ── 次の塊の頭 ──

#[test]
fn the_next_chunk_starts_at_its_own_head() {
    let talk = [text_at("0", 0, "あいう")];
    let added = |cues: &[TalkCue]| {
        let mut state = applied(&talk);
        for c in cues {
            state.apply_cue(c);
        }
        reveal_times_of(&state, "0")[3..].to_vec()
    };
    let next = text_at("0", 600, "かき");
    assert_eq!(
        added(std::slice::from_ref(&next)),
        [at_ms(750), at_ms(1_000)],
        "対照: ふつうは前の字（500ms）からの間隔を取る"
    );
    assert_eq!(
        added(&[append(600), next.clone()]),
        [at_ms(600), at_ms(850)]
    );
    assert_eq!(
        added(&[append(600), text_at("0", 600, ""), next.clone()]),
        [at_ms(600), at_ms(850)],
        "字の無い塊は塊の頭を使い切らない"
    );
    assert_eq!(
        added(&[append(600), next, text_at("0", 1_000, "く")]),
        [at_ms(600), at_ms(850), at_ms(1_100)],
        "2 つ目の塊からは間隔を取る"
    );
}

#[test]
fn text_already_shown_keeps_its_times() {
    let mut state = applied(&[text_at("0", 0, "あいう")]);
    let before = reveal_times_of(&state, "0");
    state.apply_cue(&append(5_000));
    state.apply_cue(&text_at("0", 5_000, "え"));
    assert_eq!(reveal_times_of(&state, "0")[..3], before);
    assert_eq!(state.visible_glyphs(&ActorKey::from("0"), at_ms(4_999)), 3);
}

// ── 選択肢とアンカー ──

fn ranges(state: &TextLayerState) -> Vec<(String, core::ops::Range<usize>)> {
    spans(state, "0")
        .into_iter()
        .map(|s| (s.id, s.glyph_range))
        .collect()
}

#[test]
fn spans_are_trimmed_to_the_glyphs_that_stay() {
    let talk = [
        text_at("0", 0, "あ"),
        choice_at("0", 250, "一", "いう"),
        choice_at("0", 750, "空", ""),
        choice_at("0", 750, "二", "えお"),
        choice_at("0", 1_250, "三", "か"),
    ];
    let cut = |t: u32| {
        let mut state = applied(&talk);
        state.apply_cue(&append(t));
        assert_aligned(&state, &balloon("0"));
        ranges(&state)
    };
    let span = |id: &str, r: core::ops::Range<usize>| (id.to_owned(), r);
    assert_eq!(
        cut(5_000),
        [
            span("一", 1..3),
            span("空", 3..3),
            span("二", 3..5),
            span("三", 5..6)
        ],
        "字を切らなければ範囲はそのまま"
    );
    assert_eq!(
        cut(750),
        [span("一", 1..3), span("空", 3..3), span("二", 3..4)]
    );
    assert_eq!(cut(500), [span("一", 1..3)], "切った所から始まる範囲は外す");
    assert_eq!(cut(250), [span("一", 1..2)]);
    assert_eq!(cut(0), []);
}

/// 字が全部見えていれば、最後の字の後ろに開いた空の範囲も残る。
#[test]
fn an_empty_span_at_the_end_stays_when_nothing_is_cut() {
    let state = applied(&[
        text_at("0", 0, "あ"),
        choice_at("0", 250, "空", ""),
        append(1_000),
    ]);
    assert_eq!(ranges(&state), [("空".to_owned(), 1..1)]);
}

/// 済みの境目が外した選択肢の分だけ先に残ると、足した選択肢が始めから済みになる。
#[test]
fn choices_added_after_cut_choices_are_not_settled() {
    let mut state = applied(&[
        choice_at("0", 0, "一", "あ"),
        choice_at("0", 250, "二", "い"),
    ]);
    state.settle_all_choices();
    state.apply_cue(&append(0));
    state.apply_cue(&choice_at("0", 1_000, "三", "う"));
    let s = place(&state, &balloon("0"));
    let settled: Vec<(&str, usize, bool)> = s
        .choices()
        .iter()
        .map(|c| (c.id.as_str(), c.ordinal, s.is_settled_choice(c)))
        .collect();
    assert_eq!(settled, [("一", 0, true), ("三", 1, false)]);
}

#[test]
fn an_open_anchor_is_closed_and_takes_no_added_text() {
    let mut state = applied(&[
        text_at("0", 0, "あ"),
        anchor_open(250, "x"),
        text_at("0", 250, "いう"),
        append(1_000),
        text_at("0", 1_000, "えお"),
    ]);
    let anchor = |state: &TextLayerState| {
        let s = &spans(state, "0")[0];
        (s.glyph_range.clone(), s.label.clone())
    };
    assert_eq!(anchor(&state), (1..3, "いう".to_owned()));
    let s = place(&state, &balloon("0"));
    let underlined = |i: usize| {
        s.styles()
            .resolve(s.glyph_styles()[i], s.current_look())
            .underline
    };
    assert_eq!(
        [1, 2, 3, 4].map(underlined),
        [true, true, false, false],
        "足した字にアンカーの下線が付かない"
    );
    state.apply_cue(&cue("0", ms(2_000), CueCommand::AnchorEnd));
    assert_eq!(anchor(&state), (1..3, "いう".to_owned()));
}

/// 題は残った字から作り直す。範囲に入っている目印の字は題に入れない。
#[test]
fn the_anchor_title_is_rebuilt_from_the_glyphs_that_stay() {
    let state = applied(&[
        text_at("0", 0, "あ"),
        anchor_open(250, "x"),
        text_at("0", 250, "い"),
        cue_dur(
            "0",
            ms(500),
            REVEAL_INTERVAL,
            CueCommand::command_carrier(MARKER_COMMAND, Vec::new()),
        ),
        text_at("0", 750, "うえ"),
        append(750),
    ]);
    let s = &spans(&state, "0")[0];
    assert_eq!((s.glyph_range.clone(), s.label.as_str()), (1..4, "いう"));
}

// ── 引き継ぐ物 ──

#[test]
fn decorations_carry_over_until_the_added_talk_changes_them() {
    let state = applied(&[
        font("0", &["bold", "1"]),
        text_at("0", 0, "あい"),
        append(0),
        text_at("0", 1_000, "う"),
        font("0", &["bold", "0"]),
        text_at("0", 2_000, "え"),
    ]);
    let s = place(&state, &balloon("0"));
    let bold: Vec<bool> = s
        .glyph_styles()
        .iter()
        .map(|&id| s.styles().resolve(id, s.current_look()).bold)
        .collect();
    assert_eq!(bold, [true, true, false], "あ・う・え");
}

/// 同じ誤りの警告は、追記の前後で 1 度だけ。
#[test]
fn a_decoration_warning_is_not_repeated_after_an_append() {
    let bad = font("0", &["height", "abc"]);
    let warns = |events: Vec<CapturedEvent>| {
        events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .count()
    };
    let (_, events) = capture(|| applied(&[bad.clone(), append(0), bad.clone()]));
    assert_eq!(warns(events), 1);
}

#[test]
fn the_destination_box_carries_over() {
    let mut state = state_with_boxes();
    show(&mut state, "0", 0);
    for c in [
        select("0", "b"),
        text_at("0", 0, "あ"),
        append(1_000),
        text_at("0", 1_000, "い"),
    ] {
        state.apply_cue(&c);
    }
    let boxed_b = at("0", boxed("b"));
    assert_eq!(shape_of(place(&state, &boxed_b).items()), "あ||い");
}

/// 現れ方の指示は続き、切った字の指示は残らない。
#[test]
fn reveal_directives_carry_over_and_cut_glyphs_leave_none() {
    let default = RevealMode::default();
    let length = |state: &TextLayerState, i: usize| {
        place(state, &balloon("0"))
            .reveal()
            .mode_of(i, default)
            .fade
    };
    let state = applied(&[
        fade_tag(0, "80"),
        text_at("0", 0, "あ"),
        append(1_000),
        text_at("0", 1_000, "い"),
    ]);
    assert_eq!(length(&state, 1), Some(ms(80)));

    let mut state = applied(&[
        text_at("0", 0, "あ"),
        fade_tag(250, "80"),
        text_at("0", 250, "い"),
        fade_tag(500, "90"),
        text_at("0", 500, "う"),
        append(0),
    ]);
    assert_eq!(state.reveal_override.and_then(|m| m.fade), Some(ms(90)));
    state.reveal_override = None;
    state.apply_cue(&text_at("0", 1_000, "え"));
    assert_eq!(length(&state, 1), None, "切った字の指示を引かない");
}

#[test]
fn the_instant_section_carries_over() {
    let mut state = applied(&[fade_tag(0, "80")]);
    state.set_instant_section(true);
    state.apply_cue(&append(0));
    assert!(state.instant_section);
}

/// 進める働きで不透明にした字を切った後、同じ序数に足した字は、ふつうに薄く現れ始める。
#[test]
fn glyphs_added_where_opaque_glyphs_were_cut_fade_again() {
    let mut state = applied(&[fade_tag(0, "80"), text_at("0", 0, "あいう")]);
    state.finish_fades();
    state.apply_cue(&append(0));
    state.apply_cue(&text_at("0", 1_000, "え"));
    let reveal = place(&state, &balloon("0")).reveal();
    let mode = |i| reveal.mode_of(i, RevealMode::default()).fade;
    assert_eq!([mode(0), mode(1)], [None, Some(ms(80))]);
}

#[test]
fn an_append_is_not_a_clear() {
    let mut state = applied(&[text_at("0", 0, "あいう"), append(0)]);
    let actor = ActorKey::from("0");
    assert_eq!(state.clear_count(&actor), 0);
    assert_eq!(state.cuts(), 1);
    state.apply_cue(&append(0));
    assert_eq!((state.clear_count(&actor), state.cuts()), (0, 2));
}

#[test]
fn a_clear_after_an_append_empties_the_place() {
    let state = applied(&[
        text_at("0", 0, "あい"),
        append(0),
        text_at("0", 1_000, "う"),
        cue("0", ms(1_250), CueCommand::Clear),
        text_at("0", 1_250, "え"),
    ]);
    assert_eq!(shape(&state, "0"), "え");
    assert_eq!(reveal_times_of(&state, "0"), [at_ms(1_250)]);
    assert_eq!(state.clear_count(&ActorKey::from("0")), 1);
}

// ── 区切りの覚え ──

/// 切って同じ数を足すと項目の数が元と同じになる。覚えは古い区切りを返さない。
#[test]
fn the_break_memo_does_not_answer_with_breaks_from_before_the_cut() {
    let key = balloon("0");
    let mut memo = BreakMemo::default();
    let mut state = applied(&[text_at("0", 0, "今日はいい天気ですね")]);
    let before = place(&state, &key).items().len();
    let stale = memo
        .plan(state.rewrites_at(&key), place(&state, &key).items())
        .clone();

    // 「今日」を残して切る。境目 1 つと字 7 つで元の 10 項目に戻る。
    state.apply_cue(&append(250));
    state.apply_cue(&text_at("0", 5_000, "明日も晴れかな"));
    let items = place(&state, &key).items();
    assert_eq!(items.len(), before, "対照: 項目の数は同じ");
    assert_ne!(segment_plan(items), stale, "対照: 区切りは変わる");
    assert_eq!(
        memo.plan(state.rewrites_at(&key), items),
        &segment_plan(items)
    );
}

// ── 見せた字を切らない ──

#[test]
fn glyphs_already_shown_are_pulled_back_to_the_start_time() {
    let mut state = applied(&[text_at("0", 0, "あいうえ"), text_at("1", 0, "かきくけ")]);
    let start = at_ms(300);
    state.fit_to_seen(start, |actor| {
        (*actor == ActorKey::from("0")).then_some(at_ms(500))
    });
    assert_eq!(
        reveal_times_of(&state, "0"),
        [at_ms(0), at_ms(250), start, at_ms(750)],
        "見せた時刻ちょうどの字も合わせ、まだの字は動かさない"
    );
    state.apply_cue(&append(300));
    assert_eq!(shape(&state, "0"), "あいう|え|");
    assert_eq!(
        shape(&state, "1"),
        "かき|くけ|",
        "見せていない場所はそのまま"
    );
}

// ── 記録 ──

#[test]
fn a_cut_is_recorded_with_its_place_and_counts() {
    let mut state = applied(&[text_at("0", 0, "あいうえ"), text_at("1", 0, "か")]);
    let cuts = |events: Vec<CapturedEvent>| -> Vec<CapturedEvent> {
        events
            .into_iter()
            .filter(|e| e.message().contains("まだ現れていない字を切った"))
            .collect()
    };
    let (_, events) = capture(|| state.apply_cue(&append(300)));
    let events = cuts(events);
    assert_eq!(events.len(), 1, "切った場所だけ: {events:?}");
    let e = &events[0];
    assert_eq!(e.level, tracing::Level::DEBUG);
    assert_eq!(e.field("actor"), Some("0"));
    assert_eq!(e.field("place"), Some("Balloon"));
    assert_eq!((e.field("kept"), e.field("cut")), (Some("2"), Some("2")));

    let (_, events) = capture(|| state.apply_cue(&append(5_000)));
    assert!(cuts(events).is_empty(), "字を切らなければ記録しない");
}
