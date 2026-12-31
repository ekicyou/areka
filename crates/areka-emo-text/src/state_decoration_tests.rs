//! スコープの装飾状態と番号の配管（[`super::Decoration`]・`state.rs` の腕）の決定論テスト。
//!
//! 「戻す操作」の公開・装着時の 2 層の差し込み・記録の 1 度化は
//! 子モジュール [`reset`]（`state_decoration_reset_tests.rs`）が担う——1 ファイル
//! 1,000 行の見張りに余裕を残すためのファイル分けで、本ファイルの補助を共有する。
//!
//! **零は明示的に書く**——「改行では戻らない」「カーソル移動では戻らない」「内容の消去では
//! 戻らない」は互いに独立した事実なので、1 本の試験にまとめず別々に断言する。
//!
//! 装飾は描画に触れずに観測する——番号列 [`super::ActorTextState::glyph_styles`] を
//! 装飾の表 [`super::ActorTextState::styles`] で引き直した [`crate::look::TextLook`] が観測点で、
//! DirectWrite も GPU も要らない。

use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand};

use super::super::test_support::{choice, close, cue, font, open, spans, text};
use super::super::{ActorTextState, TextItem, TextLayerState};
use crate::anchor_look::MarkerOverrides;
use crate::color::{CursorText, MarkerShape};
use crate::look::{StyleId, TextLook};

fn st<'a>(state: &'a TextLayerState, actor: &str) -> &'a ActorTextState {
    state
        .actor_state(&ActorKey::from(actor))
        .expect("actor state should exist")
}

/// グリフ序数の見た目——番号列を装飾の表で引き直したもの（配置層と同じ引き方）。
fn look_of<'a>(state: &'a TextLayerState, actor: &str, ordinal: usize) -> &'a TextLook {
    let actor_state = st(state, actor);
    actor_state.styles().resolve(
        actor_state.glyph_styles()[ordinal],
        &actor_state.look_layers().default,
    )
}

/// 「太字を 1 度指定して 2 文字」の最小の台本（多くの試験の下敷き）。
fn state_with_bold_then_text() -> TextLayerState {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "あい"));
    state
}

// ------------------------------------------------- スコープごとに独立

/// 本体側（`\0`）の `\f[bold,1]` は相方側（`\1`）の装飾状態に効かない。
#[test]
fn decoration_state_is_independent_per_scope() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&text("1", "い"));

    assert!(st(&state, "0").current_look().bold, "本体側は太字になる");
    assert!(
        !st(&state, "1").current_look().bold,
        "相方側は本体側の指定を受け取らない"
    );
    assert!(look_of(&state, "0", 0).bold, "本体側の文字は太字");
    assert!(!look_of(&state, "1", 0).bold, "相方側の文字は太字でない");
}

/// 相方側の指定も本体側へ漏れない（逆向きも独立・対称であることを別に断言する）。
#[test]
fn decoration_from_kero_does_not_leak_into_sakura() {
    let mut state = TextLayerState::default();
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&font("1", &["italic", "1"]));
    state.apply_cue(&text("1", "い"));

    assert!(!st(&state, "0").current_look().italic);
    assert!(st(&state, "1").current_look().italic);
}

/// 装飾状態は届いた `\f` の actor のスコープにだけ生まれる（未知スコープの lazily 生成）。
#[test]
fn font_tag_creates_scope_lazily() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("2", &["bold", "1"]));

    assert!(st(&state, "2").current_look().bold);
    assert!(
        state.actor_state(&ActorKey::from("0")).is_none(),
        "他のスコープは生まれない"
    );
}

// ------------------------------- 以降の文字にだけ効く

/// 指定より前に追記済みの文字は既定のまま、後の文字だけが太字になる。
#[test]
fn font_tag_applies_only_to_glyphs_appended_after_it() {
    let mut state = TextLayerState::default();
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "い"));

    assert_eq!(st(&state, "0").glyph_styles().len(), 2);
    assert_eq!(
        st(&state, "0").glyph_styles()[0],
        StyleId::DEFAULT,
        "指定前の文字は既定の番号 0 のまま"
    );
    assert!(
        !look_of(&state, "0", 0).bold,
        "指定前の文字は太字にならない"
    );
    assert!(look_of(&state, "0", 1).bold, "指定後の文字だけが太字");
}

/// 戻す指定（`\f[default]`）も同じく以降の文字にだけ効く。
#[test]
fn reset_applies_only_to_glyphs_appended_after_it() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&font("0", &["default"]));
    state.apply_cue(&text("0", "う"));

    assert!(look_of(&state, "0", 0).bold, "戻す前の文字は太字のまま");
    assert!(look_of(&state, "0", 1).bold);
    assert!(!look_of(&state, "0", 2).bold, "戻した後の文字は既定");
    assert_eq!(st(&state, "0").glyph_styles()[2], StyleId::DEFAULT);
}

/// リビール中（文字が 1 文字ずつ現れる途中）に届いた `\f` も、リビール時刻を変えない。
#[test]
fn font_tag_does_not_change_reveal_times() {
    let mut baseline = TextLayerState::default();
    baseline.apply_cue(&text("0", "あい"));
    baseline.apply_cue(&text("0", "うえ"));

    let mut styled = TextLayerState::default();
    styled.apply_cue(&text("0", "あい"));
    styled.apply_cue(&font("0", &["bold", "1"]));
    styled.apply_cue(&text("0", "うえ"));

    assert_eq!(
        st(&styled, "0").reveal().times(),
        st(&baseline, "0").reveal().times(),
        "`\\f` は再生時間 0——リビール時刻列を 1 つも動かさない"
    );
    assert!(!look_of(&styled, "0", 1).bold);
    assert!(look_of(&styled, "0", 2).bold);
}

/// 同じ見た目が続く限り番号は同じ（表は種類数だけ増え、文字数では増えない）。
#[test]
fn same_look_folds_into_one_style_number() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "うえ"));

    assert_eq!(st(&state, "0").styles().len(), 1, "太字は 1 種類だけ");
    let ids = st(&state, "0").glyph_styles();
    assert_eq!(ids, &[ids[0]; 4], "4 文字とも同じ番号");
    assert_ne!(ids[0], StyleId::DEFAULT);
}

// ------------------------------------- 番号列とグリフ序数の 1 対 1

/// 番号列の長さは items のグリフ数に等しい（改行・カーソル移動は序数を消費しない）。
#[test]
fn glyph_style_count_matches_glyph_count() {
    let mut state = TextLayerState::default();
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::NewLine { ratio: 1.0 },
    ));
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::Cursor {
            x: "5em".to_owned(),
            y: String::new(),
        },
    ));
    state.apply_cue(&text("0", "いう"));

    let glyphs = st(&state, "0")
        .items()
        .iter()
        .filter(|it| matches!(it, TextItem::Glyph { .. }))
        .count();
    assert_eq!(glyphs, 3);
    assert_eq!(st(&state, "0").glyph_styles().len(), glyphs);
}

/// 選択肢（`\q`）の表示文字列にも、そのときの装飾状態が与えられる。
#[test]
fn choice_glyphs_carry_current_decoration() {
    let mut state = TextLayerState::default();
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&font("0", &["italic", "1"]));
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::Choice {
            id: "OnPick".to_owned(),
            text: "はい".to_owned(),
            references: Vec::new(),
        },
    ));

    assert_eq!(st(&state, "0").glyph_styles().len(), 3);
    assert!(!look_of(&state, "0", 0).italic);
    assert!(look_of(&state, "0", 1).italic, "選択肢の文字も斜体");
    assert!(look_of(&state, "0", 2).italic);
}

/// 0 文字の追記（空の `Text`）は番号列も装飾の表も増やさない——**到達する**経路の述語。
///
/// `Text` の腕は 0 文字を上位で分岐せず [`super::ActorTextState::push_current_style`] を
/// 無条件に呼ぶので、ガードが無ければ「既定と異なる見た目をグリフ 0 個で表へ積む」が実際に
/// 起きる。空の `Text` は上流に実在する（`state_reveal_tests.rs` の空チャンクの試験が流して
/// いる）。ゆえにこの述語は `push_current_style` の 0 文字ガードを踏む（空の `Text` を流す試験は
/// ほかに `state_decoration_reset_tests.rs` の `appending_zero_glyphs_records_nothing` がある）。
#[test]
fn empty_text_appends_no_style_number() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", ""));

    assert!(
        st(&state, "0").glyph_styles().is_empty(),
        "0 文字の追記は番号を 1 つも並べない"
    );
    assert!(
        st(&state, "0").styles().is_empty(),
        "文字が 1 つも無いのに既定と異なる見た目を表へ積まない"
    );

    // ガードは追記そのものを止めていない——後続の実文字は通常どおり番号を得る。
    state.apply_cue(&text("0", "あ"));
    assert_eq!(st(&state, "0").glyph_styles().len(), 1);
    assert_eq!(
        st(&state, "0").styles().len(),
        1,
        "表に載るのは今の 1 種類だけ"
    );
    assert!(look_of(&state, "0", 0).bold);
}

/// 空の選択肢（グリフを 1 つも追記しない縮退）も番号列と装飾の表を増やさない。
///
/// こちらは `Choice` の腕が 0 文字を**上位で分岐**して [`super::ActorTextState::push_current_style`]
/// を呼ばないことによる——`push_current_style` の 0 文字ガードには到達しない。すなわち
/// 「表を汚さない」ことの二重の保証のうち、呼び手側の分岐を押さえる述語である
/// （ガード側は上の `empty_text_appends_no_style_number` が押さえる）。
#[test]
fn empty_choice_appends_no_style_number() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::Choice {
            id: "OnPick".to_owned(),
            text: String::new(),
            references: Vec::new(),
        },
    ));

    assert!(st(&state, "0").glyph_styles().is_empty());
    assert!(
        st(&state, "0").styles().is_empty(),
        "文字が 1 つも無いのに表へ登録しない"
    );
}

// ----------------------------------------- 消去・改行・カーソルで戻らない

/// 内容の消去（`\c`）は内容だけを消し、装飾状態を保つ。
#[test]
fn content_clear_keeps_decoration() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::Clear));

    assert!(st(&state, "0").items().is_empty(), "内容は消える");
    assert!(
        st(&state, "0").glyph_styles().is_empty(),
        "番号列も内容と同じ寿命"
    );
    assert!(st(&state, "0").styles().is_empty(), "装飾の表も空になる");
    assert!(
        st(&state, "0").current_look().bold,
        "現在の見た目（装飾状態）は保たれる"
    );

    state.apply_cue(&text("0", "う"));
    assert!(look_of(&state, "0", 0).bold, "消去後に置いた文字も太字");
}

/// 改行（`\n`）では装飾が戻らない。
#[test]
fn newline_keeps_decoration() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::NewLine { ratio: 1.0 },
    ));
    state.apply_cue(&text("0", "う"));

    assert!(st(&state, "0").current_look().bold);
    assert!(look_of(&state, "0", 2).bold, "改行の後の文字も太字");
}

/// カーソル移動（`\_l`）では装飾が戻らない。
#[test]
fn cursor_move_keeps_decoration() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::Cursor {
            x: "0".to_owned(),
            y: "1lh".to_owned(),
        },
    ));
    state.apply_cue(&text("0", "う"));

    assert!(st(&state, "0").current_look().bold);
    assert!(look_of(&state, "0", 2).bold, "カーソル移動の後の文字も太字");
}

/// 内容の消去は所有外キーの保持も消さない（消えるのは内容だけ）。
#[test]
fn content_clear_keeps_unowned_vocabulary() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["align", "center"]));
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::Clear));

    assert_eq!(
        st(&state, "0")
            .unowned_vocab()
            .get("align")
            .map(Vec::as_slice),
        Some(["center".to_owned()].as_slice())
    );
}

// --------------------------------------------- 台本の先頭で戻る

/// 台本の先頭の全消去（`ClearAll`）は内容を消したうえで装飾も既定へ戻す。
#[test]
fn clear_all_resets_decoration_to_default() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&font("0", &["align", "center"]));
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::ClearAll));

    let actor = st(&state, "0");
    assert!(actor.items().is_empty());
    assert!(actor.glyph_styles().is_empty());
    assert_eq!(
        actor.current_look(),
        &actor.look_layers().default,
        "現在の見た目が既定へ戻る"
    );
    assert!(
        actor.unowned_vocab().is_empty(),
        "所有外キーの保持も戻す操作に含まれる"
    );
}

/// 全消去は保持している**全**スコープの装飾を戻す（本体側だけではない）。
#[test]
fn clear_all_resets_every_scope() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&font("1", &["italic", "1"]));
    state.apply_cue(&text("1", "い"));
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::ClearAll));

    assert!(!st(&state, "0").current_look().bold);
    assert!(!st(&state, "1").current_look().italic);
}

/// 一括の戻し（`\f[default]`）も装飾状態を既定へ戻す（内容は消さない）。
#[test]
fn font_default_resets_look_without_clearing_content() {
    let mut state = state_with_bold_then_text();
    state.apply_cue(&font("0", &["align", "center"]));
    state.apply_cue(&font("0", &["default"]));

    let actor = st(&state, "0");
    assert_eq!(actor.current_look(), &actor.look_layers().default);
    assert!(actor.unowned_vocab().is_empty());
    assert_eq!(actor.items().len(), 2, "内容は消えない");
}

// --------------------------------------- 所有外キーと自己選別

/// 所有外のキー（寄せ・影）は値を保持し、表示を変えない。
#[test]
fn unowned_keys_are_retained_without_changing_the_look() {
    let mut state = TextLayerState::default();
    state.apply_cue(&text("0", "あ"));
    let before = st(&state, "0").current_look().clone();

    state.apply_cue(&font("0", &["align", "center"]));
    state.apply_cue(&font("0", &["shadowcolor", "255", "0", "0"]));

    let actor = st(&state, "0");
    assert_eq!(actor.current_look(), &before, "見た目は 1 項目も変わらない");
    assert_eq!(
        actor.unowned_vocab().get("align").map(Vec::as_slice),
        Some(["center".to_owned()].as_slice())
    );
    assert_eq!(
        actor.unowned_vocab().get("shadowcolor").map(Vec::as_slice),
        Some(["255".to_owned(), "0".to_owned(), "0".to_owned()].as_slice()),
        "引数列は記述順のまま保つ"
    );
}

/// 同じ所有外キーが 2 度来たら最新の引数列を保つ。
#[test]
fn unowned_key_keeps_the_latest_arguments() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["valign", "top"]));
    state.apply_cue(&font("0", &["valign", "bottom"]));

    assert_eq!(
        st(&state, "0")
            .unowned_vocab()
            .get("valign")
            .map(Vec::as_slice),
        Some(["bottom".to_owned()].as_slice())
    );
}

/// 名前の違う運搬（`\!` の他コマンド）は従来どおり読み飛ばす——装飾状態を触らない。
#[test]
fn carrier_with_another_name_is_ignored() {
    let mut state = state_with_bold_then_text();
    let before = state.clone();
    state.apply_cue(&cue(
        "0",
        TimeSpan::ZERO,
        CueCommand::command_carrier("raise", vec!["OnTest".to_owned()]),
    ));

    assert_eq!(state, before, "装飾・内容・記録の覚えのどれも変わらない");
}

/// 不正な指定（未知のキー・キー無し）は当該項目を変えず、解析も再生も中断しない。
#[test]
fn malformed_font_tag_leaves_the_look_unchanged() {
    let mut state = state_with_bold_then_text();
    let before = st(&state, "0").current_look().clone();

    state.apply_cue(&font("0", &["nosuchkey", "1"]));
    state.apply_cue(&font("0", &[]));
    state.apply_cue(&font("0", &["bold", "yes"]));

    assert_eq!(st(&state, "0").current_look(), &before);
}

// ------------------------------- 選択肢とアンカーの印の上書き

/// 選択肢の 2 つの状態と、アンカーの 3 つの状態と `anchor.font.color` を上書きした状態。
fn state_with_marker() -> TextLayerState {
    let mut state = TextLayerState::default();
    for args in [
        ["cursorstyle", "underline"],
        ["cursornotselectpencolor", "red"],
        ["anchorstyle", "square"],
        ["anchornotselectfontcolor", "blue"],
        ["anchorvisitedmethod", "black"],
        ["anchor.font.color", "lime"],
    ] {
        state.apply_cue(&font("0", &args));
    }
    state
}

fn marker(state: &TextLayerState, actor: &str) -> MarkerOverrides {
    st(state, actor).current_look().marker
}

/// 印の指定だけでは字の見た目は変わらない——番号は 0 のままで、装飾の表は空のまま。
/// ほかの装飾と並べても、表に印の値は入らない。
#[test]
fn a_marker_override_does_not_style_ordinary_glyphs() {
    let mut state = state_with_marker();
    state.apply_cue(&text("0", "あ"));
    assert_eq!(st(&state, "0").glyph_styles(), [StyleId::DEFAULT]);
    assert!(st(&state, "0").styles().is_empty());

    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&text("0", "い"));
    let bold = look_of(&state, "0", 1);
    assert!(bold.bold);
    assert_eq!(bold.marker, MarkerOverrides::default());
    assert_ne!(marker(&state, "0"), MarkerOverrides::default());
}

/// 開いているアンカーの中でも、印の指定は字に効かない（下線が付くだけ）。
#[test]
fn a_marker_override_does_not_style_glyphs_in_an_open_anchor() {
    let mut state = state_with_marker();
    state.apply_cue(&open("0", "x", &[]));
    state.apply_cue(&text("0", "あ"));
    let underlined = TextLook {
        underline: true,
        ..st(&state, "0").look_layers().default.clone()
    };
    assert_eq!(look_of(&state, "0", 0), &underlined);
}

/// 選択肢もアンカーも、足したときの上書きを持つ。アンカーが開いた後の `\f`（一括の戻しも）と別のスコープの `\f` は、
/// 足した範囲を変えない。
#[test]
fn a_range_keeps_the_marker_override_of_its_time() {
    let mut state = state_with_marker();
    let first = marker(&state, "0");
    state.apply_cue(&open("0", "x", &[]));
    state.apply_cue(&choice("0", "a", "あ"));
    state.apply_cue(&font("0", &["anchorstyle", "none"]));
    state.apply_cue(&close("0"));
    state.apply_cue(&font("0", &["anchor.font.color", "default"]));
    state.apply_cue(&font("1", &["cursorstyle", "none"]));
    state.apply_cue(&font("1", &["anchorstyle", "underline"]));
    state.apply_cue(&font("0", &["cursorstyle", "square"]));
    let second = marker(&state, "0");
    state.apply_cue(&choice("0", "b", ""));
    state.apply_cue(&font("0", &["default"]));
    state.apply_cue(&choice("0", "c", "う"));

    assert_ne!(first, second);
    let none = MarkerOverrides::default();
    let kept: Vec<_> = spans(&state, "0").iter().map(|s| s.marker).collect();
    assert_eq!(kept, [first, first, second, none]);
}

/// 一括の戻し 2 つと台本の先頭は、選択肢とアンカーの上書きを全部消す。
#[test]
fn every_reset_clears_the_marker_override() {
    for reset in [
        font("0", &["default"]),
        font("0", &["disable"]),
        cue("0", TimeSpan::ZERO, CueCommand::ClearAll),
    ] {
        let mut state = state_with_marker();
        assert_ne!(marker(&state, "0"), MarkerOverrides::default());
        state.apply_cue(&reset);
        assert_eq!(marker(&state, "0"), MarkerOverrides::default(), "{reset:?}");
    }
}

/// 内容の消去（`\c`）は上書きを保つ。
#[test]
fn content_clear_keeps_the_marker_override() {
    let mut state = state_with_marker();
    let before = marker(&state, "0");
    assert_eq!(before.choice.selected.shape, Some(MarkerShape::Underline));
    assert_eq!(before.choice.not_selected.pen, Some((255, 0, 0)));
    assert_eq!(before.anchor.selected.shape, Some(MarkerShape::Square));
    assert_eq!(before.anchor.font, Some((0, 255, 0)));
    state.apply_cue(&text("0", "あ"));
    state.apply_cue(&cue("0", TimeSpan::ZERO, CueCommand::Clear));
    assert_eq!(marker(&state, "0"), before);
}

/// `default` は、その 1 項目だけを後に開くアンカーから消す。
#[test]
fn a_default_value_drops_one_item_from_later_anchors() {
    let mut state = state_with_marker();
    let before = marker(&state, "0");
    state.apply_cue(&font("0", &["anchornotselectfontcolor", "default"]));
    state.apply_cue(&open("0", "x", &[]));
    let mut want = before;
    assert!(want.anchor.not_selected.font.take().is_some(), "前提");
    assert_eq!(spans(&state, "0")[0].marker, want);
}

/// 上書きはスコープごと。
#[test]
fn a_marker_override_stays_in_its_scope() {
    let mut state = state_with_marker();
    state.apply_cue(&text("1", "あ"));
    assert_eq!(marker(&state, "1"), MarkerOverrides::default());
}

/// 語で書いた色は、バルーンの 2 層が替わると新しい定義で決め直す。
#[test]
fn a_marker_color_word_follows_the_attached_layers() {
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["cursorfontcolor", "default.cursornotselect"]));
    assert_eq!(marker(&state, "0").choice.selected.font, Some((0, 0, 0)));
    state.set_look_layers(&ActorKey::from("0"), other_layers());
    assert_eq!(marker(&state, "0").choice.selected.font, Some((3, 2, 1)));
}

// ------------------------------- 系列の印と試験だけの数え

/// 系列の印は場所が生まれるたび（2 つの作り口）と一括の戻しのたびに新しい番号になり、
/// 比べには入らない（作りたてと同じかの判定を変えない）。
#[test]
fn lineage_is_fresh_per_birth_and_reset_and_ignored_by_equality() {
    let a = super::Decoration::default();
    let b = super::Decoration::default();
    let c = super::Decoration::with_layers(crate::look::LookLayers::default());
    assert_ne!(a.lineage.0, b.lineage.0, "既定の作り口は毎回新しい番号");
    assert_ne!(b.lineage.0, c.lineage.0, "2 層つきの作り口も新しい番号");
    assert_eq!(a, b, "印は装飾状態の比べに入らない");

    let mut state = ActorTextState::default();
    let born = state.decor.lineage.0;
    state.reset_look();
    let after_default = state.decor.lineage.0;
    state.reset_look_disabled();
    assert_ne!(born, after_default, "\\f[default] の戻しで新しい番号");
    assert_ne!(
        after_default, state.decor.lineage.0,
        "\\f[disable] の戻しで新しい番号"
    );
    state.reset_look();
    assert_eq!(
        state,
        ActorTextState::default(),
        "戻した後も作りたてと同じとみなす"
    );
}

/// 写しで当てた指定と当て直しで当てた指定を別々に数える（試験の作りだけ）。
#[test]
fn copy_and_rebase_count_applied_specs() {
    use super::{COPIED_SPECS, REBASED_SPECS, REPLAY_ALL};
    COPIED_SPECS.with(|c| c.set(0));
    REBASED_SPECS.with(|c| c.set(0));
    assert!(!REPLAY_ALL.with(|c| c.get()), "切り替えの既定は偽");
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&font("0", &["italic", "1"]));
    let actor = ActorKey::from("0");

    // 同じ値の 2 層は当て直さないので違う値を差す。
    state.set_look_layers(&actor, other_layers());
    assert_eq!(REBASED_SPECS.with(|c| c.get()), 2, "当て直しは指定 2 件");
    assert_eq!(COPIED_SPECS.with(|c| c.get()), 0);

    // 写しの先はまだ無い箱の場所（同じ場所への写しは差分が 0 件になる）。
    use crate::actor::test_support::{box_in, box_index, box_layout};
    let layout =
        box_layout("balloon.a\n{\nsize,10,10\n}\nsurface0\n{\nelement1,balloon,a,0,0\n}\n");
    let to = crate::place::TextPlace::Box(box_in(&box_index(&layout, 0..=0), "a"));
    state.copy_script(&actor, &crate::place::TextPlace::Balloon, &to);
    assert_eq!(COPIED_SPECS.with(|c| c.get()), 2, "写しは指定 2 件");
    assert_eq!(
        REBASED_SPECS.with(|c| c.get()),
        2,
        "写しは当て直しに数えない"
    );
}

/// 作りたての 2 層（[`crate::look::LookLayers::default`]）と違う値の 2 層。
fn other_layers() -> crate::look::LookLayers {
    crate::look::LookLayers {
        cursor_text: CursorText {
            selected: (1, 2, 3),
            not_selected: (3, 2, 1),
        },
        ..Default::default()
    }
}

/// スコープ 0 の普通のバルーンに指定 2 件を当て、まだ無い箱 `a` へ写した状態と箱の名前。
fn balloon_and_box_with_two_specs() -> (TextLayerState, ActorKey, areka_emo_compose::BoxName) {
    use crate::actor::test_support::{box_in, box_index, box_layout};
    let mut state = TextLayerState::default();
    state.apply_cue(&font("0", &["bold", "1"]));
    state.apply_cue(&font("0", &["italic", "1"]));
    let actor = ActorKey::from("0");
    let layout =
        box_layout("balloon.a\n{\nsize,10,10\n}\nsurface0\n{\nelement1,balloon,a,0,0\n}\n");
    let name = box_in(&box_index(&layout, 0..=0), "a");
    let to = crate::place::TextPlace::Box(name.clone());
    state.copy_script(&actor, &crate::place::TextPlace::Balloon, &to);
    (state, actor, name)
}

fn box_traits_of(
    name: &areka_emo_compose::BoxName,
    looks: crate::look::LookLayers,
) -> std::collections::BTreeMap<areka_emo_compose::BoxName, super::BoxTraits> {
    let follow = areka_emo_compose::FontFollow::Scope;
    [(name.clone(), super::BoxTraits { looks, follow })].into()
}

/// 2 層の差し込み 2 か所は、値が同じなら当て直さず、違えば指定の数だけ当て直す。
#[test]
fn same_layers_skip_rebase_different_layers_rebase() {
    use super::REBASED_SPECS;
    let (mut state, actor, name) = balloon_and_box_with_two_specs();
    let rebased = || REBASED_SPECS.with(|c| c.get());
    REBASED_SPECS.with(|c| c.set(0));

    state.set_look_layers(&actor, crate::look::LookLayers::default());
    assert_eq!(rebased(), 0, "普通のバルーン: 同じ値では当て直さない");
    state.set_look_layers(&actor, other_layers());
    assert_eq!(rebased(), 2, "普通のバルーン: 違う値では指定 2 件");
    assert!(st(&state, "0").current_look().bold, "当て直しで指定が残る");
    state.set_look_layers(&actor, other_layers());
    assert_eq!(rebased(), 2, "普通のバルーン: 2 度目の同じ値では増えない");

    state.set_box_traits(box_traits_of(&name, crate::look::LookLayers::default()));
    assert_eq!(rebased(), 2, "箱: 同じ値では当て直さない");
    state.set_box_traits(box_traits_of(&name, other_layers()));
    assert_eq!(rebased(), 4, "箱: 違う値では指定 2 件");
    state.set_box_traits(box_traits_of(&name, other_layers()));
    assert_eq!(rebased(), 4, "箱: 2 度目の同じ値では増えない");
}

/// 試験だけの切り替えが真なら、2 層の差し込みは値に依らず当て直す。
#[test]
fn replay_all_rebases_same_layers() {
    use super::{REBASED_SPECS, REPLAY_ALL};
    let (mut state, actor, name) = balloon_and_box_with_two_specs();
    let rebased = || REBASED_SPECS.with(|c| c.get());
    REBASED_SPECS.with(|c| c.set(0));
    REPLAY_ALL.with(|c| c.set(true));

    state.set_look_layers(&actor, crate::look::LookLayers::default());
    assert_eq!(rebased(), 2, "普通のバルーン: 同じ値でも当て直す");
    state.set_box_traits(box_traits_of(&name, crate::look::LookLayers::default()));
    assert_eq!(rebased(), 4, "箱: 同じ値でも当て直す");
    REPLAY_ALL.with(|c| c.set(false));
}

#[path = "state_decoration_reset_tests.rs"]
mod reset;
