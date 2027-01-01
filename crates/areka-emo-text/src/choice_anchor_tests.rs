//! 選択肢とアンカーが同じ列に並ぶときの当たりの檻。
//!
//! 行の注釈（[`annotate_lines`]）と当たりの行（[`derive_hit_rows`]）は範囲の位置と通し番号しか
//! 読まないので、種類がアンカーでも選択肢と同じに働く。ここではそれを、合図（`AnchorBegin`／
//! `Text`／`Choice`／`AnchorEnd`）から組んだ範囲の列と、決まった字幅の配置（`FixedMetrics`）で
//! 固定する。範囲の記録そのもの（位置・文字・通し番号）の檻は `state_anchor_tests.rs`。
//! 同じ配置で、状態ごとの描く結果（[`choice_paints`]）が行のどの区間に載るかも固定する。
//!
//! 共通の配置: 横書き・字の丈 10（全角 1 字の送り幅も 10）・描画範囲は原点 (0,0)・幅 40
//! （全角 4 字で折り返す）。行送りは 12（丈 10＋行間 2）。当たりの帯は行ごとに丈 12・寄せ 1
//! （行ボックス 13.3 を行送り 12 で頭打ちにして中央へ寄せる）なので、ブロック軸は
//! 1 行目 1..13・2 行目 13..25・3 行目 25..37。

use super::test_support::region_in;
use super::*;
use crate::color::MarkerPen;
use crate::layout::{FixedMetrics, LayoutEngine, WrapPlan};
use crate::look::TextLook;
use crate::state::test_support::{applied, choice, close, font, open, spans};
use crate::state::{SpanKind, TextLayerState};
use areka_parsers::balloon::parse_str;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use dola::{TimePoint, TimeSpan};

const ACTOR: &str = "0";

/// 時刻 `at` に届き、`duration` かけて表示される合図。
fn cue_at(at: TimeSpan, duration: TimeSpan, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        TimePoint::ZERO,
        at,
        ActorKey::from(ACTOR),
        command,
        duration,
    )
}

/// 届いた時点で全部の字が出る文字（`state::test_support::text` は字数に応じた再生時間を持つので使わない）。
fn text(s: &str) -> TalkCue {
    cue_at(TimeSpan::ZERO, TimeSpan::ZERO, CueCommand::Text(s.into()))
}

/// 普通のバルーンの場所の範囲の列（種類と位置だけ）。
fn kinds_and_ranges(state: &TextLayerState) -> Vec<(SpanKind, core::ops::Range<usize>)> {
    spans(state, ACTOR)
        .into_iter()
        .map(|s| (s.kind, s.glyph_range))
        .collect()
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LineRect {
    LineRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 時刻 `t` に出ている字までを配置し、行の注釈と当たりの行を出す（提示と同じ順: 配置 → 注釈 →
/// 帯 → 当たりの行）。当たりの行には、通し番号で引いた元の範囲の種類を添える。
fn hit(
    state: &TextLayerState,
    t: TimePoint,
) -> (Vec<LineChoiceSegment>, Vec<(SpanKind, usize, LineRect)>) {
    hit_in(state, t, WritingMode::HorizontalTb)
}

/// 時刻 `t` に出ている字までを決まった字幅で配置した行の列と、その描画範囲。
fn arranged(
    state: &TextLayerState,
    t: TimePoint,
    mode: WritingMode,
) -> (Vec<PositionedLine>, TextRegion) {
    let actor = ActorKey::from(ACTOR);
    let place = state.actor_state(&actor).expect("場所の状態");
    let region = region_in(mode, 0, 0, 40, 200);
    let lines = LayoutEngine::layout(
        place.items(),
        state.visible_glyphs(&actor, t),
        &region,
        mode,
        10.0,
        &FixedMetrics,
        WrapPlan::CharByChar,
    );
    (lines, region)
}

/// [`hit`] の書字方向を選べる形。範囲・帯・当たりの行は本番の提示と同じ関数で出す。
fn hit_in(
    state: &TextLayerState,
    t: TimePoint,
    mode: WritingMode,
) -> (Vec<LineChoiceSegment>, Vec<(SpanKind, usize, LineRect)>) {
    let (lines, region) = arranged(state, t, mode);
    let spans = state
        .actor_state(&ActorKey::from(ACTOR))
        .expect("場所の状態")
        .choices();
    let ranges = crate::actor::choice_ranges(&lines, spans, mode, &region, &FixedMetrics);
    let rows = ranges
        .hit_rows()
        .iter()
        // 通し番号は列の添字に等しい（崩れていればここで落ちる）。
        .map(|row| (spans[row.ordinal].kind, row.ordinal, row.rect))
        .collect();
    (ranges.segments, rows)
}

/// 折り返しをまたぐアンカーの範囲は、またいだ行ごとに当たりの区間を 1 つずつ持つ。
/// 範囲の外の字（前の「あい」・後ろの「き」）は当たりに入らない。
#[test]
fn anchor_across_a_wrap_has_a_hit_segment_on_each_line() {
    // 「あい」＋アンカー「うえおか」＋「き」: 1 行目＝あいうえ・2 行目＝おかき。
    let state = applied(&[
        text("あい"),
        open(ACTOR, "x", &[]),
        text("うえおか"),
        close(ACTOR),
        text("き"),
    ]);
    let (segments, rows) = hit(&state, TimePoint::ZERO);
    assert_eq!(
        segments,
        vec![
            LineChoiceSegment {
                line_index: 0,
                ordinal: 0,
                inline_range: (20.0, 40.0), // 1 行目の「うえ」
            },
            LineChoiceSegment {
                line_index: 1,
                ordinal: 0,
                inline_range: (0.0, 20.0), // 2 行目の「おか」
            },
        ]
    );
    assert_eq!(
        rows,
        vec![
            (SpanKind::Anchor, 0, rect(20.0, 1.0, 40.0, 13.0)),
            (SpanKind::Anchor, 0, rect(0.0, 13.0, 20.0, 25.0)),
        ]
    );
}

/// 1 字ずつ出ている途中の当たりは、出た字までで打ち切られる。
/// 範囲の記録は最初から全文ぶんで、切るのは配置の側。
#[test]
fn hit_area_stops_at_what_has_been_revealed() {
    // アンカーを開いて 6 字を 1 秒に 1 字（字 i は時刻 1 + i 秒に出る）。話している最中なので、
    // 閉じはまだ届いていない。
    let mut state = applied(&[
        open(ACTOR, "x", &[]),
        cue_at(ms(1000), ms(6000), CueCommand::Text("あいうえおか".into())),
    ]);
    assert_eq!(kinds_and_ranges(&state), vec![(SpanKind::Anchor, 0..6)]);
    // 出た字の数 → 当たりの行（1 行目は 4 字まで・5 字目から 2 行目）。
    let line0 = |n: f32| (SpanKind::Anchor, 0, rect(0.0, 1.0, 10.0 * n, 13.0));
    let line1 = |n: f32| (SpanKind::Anchor, 0, rect(0.0, 13.0, 10.0 * n, 25.0));
    let expected = [
        vec![],
        vec![line0(1.0)],
        vec![line0(2.0)],
        vec![line0(3.0)],
        vec![line0(4.0)],
        vec![line0(4.0), line1(1.0)],
        vec![line0(4.0), line1(2.0)],
    ];
    for (shown, want) in expected.iter().enumerate() {
        // 字 i は時刻 1000 + 1000×i ms に出るので、時刻 1000×shown + 500 ms には shown 字が出ている。
        let (_, rows) = hit(&state, TimePoint::ZERO + ms(1000 * shown as u32 + 500));
        assert_eq!(&rows, want, "出た字 {shown}");
    }
    // 全部出た後に閉じが届いても、当たりは変わらない。
    state.apply_cue(&close(ACTOR));
    assert_eq!(hit(&state, TimePoint::MAX).1, expected[6]);
}

/// 選択肢とアンカーが混ざる列でも、当たりの矩形と種類は範囲ごとに合う。
#[test]
fn mixed_choices_and_anchors_keep_their_rects_and_kinds() {
    // 選択肢「はい」＋「か」＋アンカー「あい」＋選択肢「いいえ」:
    // 1 行目＝はいかあ・2 行目＝いいいえ。アンカーだけが折り返しをまたぐ。
    let state = applied(&[
        choice(ACTOR, "yes", "はい"),
        text("か"),
        open(ACTOR, "x", &[]),
        text("あい"),
        close(ACTOR),
        choice(ACTOR, "no", "いいえ"),
    ]);
    assert_eq!(
        hit(&state, TimePoint::ZERO).1,
        vec![
            (SpanKind::Choice, 0, rect(0.0, 1.0, 20.0, 13.0)),
            (SpanKind::Anchor, 1, rect(30.0, 1.0, 40.0, 13.0)),
            (SpanKind::Anchor, 1, rect(0.0, 13.0, 10.0, 25.0)),
            (SpanKind::Choice, 2, rect(10.0, 13.0, 40.0, 25.0)),
        ]
    );
}

/// 同じ種類の範囲は重ならない。アンカーは選択肢を包んでよく、そのときは両方が当たりの行を持つ
/// （どちらを採るかは押下の側が決める）。
#[test]
fn same_kind_ranges_are_disjoint_and_an_anchor_may_wrap_a_choice() {
    // アンカー a「あ＋選択肢『はい』＋い」＋選択肢「いいえ」＋アンカー b「うえ」:
    // 1 行目＝あはいい・2 行目＝いいえう・3 行目＝え。
    let state = applied(&[
        open(ACTOR, "a", &[]),
        text("あ"),
        choice(ACTOR, "yes", "はい"),
        text("い"),
        close(ACTOR),
        choice(ACTOR, "no", "いいえ"),
        open(ACTOR, "b", &[]),
        text("うえ"),
        close(ACTOR),
    ]);
    let spans = kinds_and_ranges(&state);
    // アンカー a（0..4）が選択肢「はい」（1..3）を包む。
    assert_eq!(
        spans,
        vec![
            (SpanKind::Anchor, 0..4),
            (SpanKind::Choice, 1..3),
            (SpanKind::Choice, 4..7),
            (SpanKind::Anchor, 7..9),
        ],
        "同じ種類の範囲は重ならない"
    );
    assert_eq!(
        hit(&state, TimePoint::ZERO).1,
        vec![
            (SpanKind::Anchor, 0, rect(0.0, 1.0, 40.0, 13.0)),
            (SpanKind::Choice, 1, rect(10.0, 1.0, 30.0, 13.0)), // アンカー a の行の中
            (SpanKind::Choice, 2, rect(0.0, 13.0, 30.0, 25.0)),
            (SpanKind::Anchor, 3, rect(30.0, 13.0, 40.0, 25.0)),
            (SpanKind::Anchor, 3, rect(0.0, 25.0, 10.0, 37.0)),
        ]
    );
}

/// 縦書きのアンカーの当たりの帯は、同じ字の範囲の選択肢の帯と同じ形。
/// 帯は厚み＝列の em 10・寄せは em の箱を列の箱の真ん中に置いた値の丸め＝右から左 round(−1.65)＝−2・
/// 左から右 round(1.65)＝2（列の箱 13.3 が em を越える分 s＝3.3・列は右から左で 30..40・左から右で 0..10）。
/// 期待値を数で書くので、`line_bands` の縦書きの枝を戻すと赤になる。
#[test]
fn vertical_anchor_band_has_the_same_shape_as_a_choice() {
    // 「か」＋範囲「あいう」＋「き」を、範囲がアンカーのときと選択肢のときで並べる。
    let anchor = applied(&[
        text("か"),
        open(ACTOR, "x", &[]),
        text("あいう"),
        close(ACTOR),
        text("き"),
    ]);
    let as_choice = applied(&[text("か"), choice(ACTOR, "x", "あいう"), text("き")]);
    for (mode, want) in [
        (WritingMode::VerticalRl, (28.0, 38.0)),
        (WritingMode::VerticalLr, (2.0, 12.0)),
    ] {
        let (_, a) = hit_in(&anchor, TimePoint::ZERO, mode);
        let (_, c) = hit_in(&as_choice, TimePoint::ZERO, mode);
        assert_eq!(a.len(), 1, "{mode:?}: アンカーの当たりの行");
        assert_eq!(c.len(), 1, "{mode:?}: 選択肢の当たりの行");
        let ((ak, _, ar), (ck, _, cr)) = (a[0], c[0]);
        assert_eq!((ak, ck), (SpanKind::Anchor, SpanKind::Choice), "{mode:?}");
        assert_eq!(ar, cr, "{mode:?}: アンカーと選択肢の帯");
        assert_eq!((ar.left, ar.right), want, "{mode:?}: ブロック軸の範囲");
    }
}

/// 縦書きで列をまたぐ選択肢は、またいだ列ごとに当たりの行を 1 つずつ持ち、どの行の帯もその列の
/// 行矩形の左辺＋寄せから厚み em。列は 20 字（描画範囲の丈 200 ÷ 字の丈 10）なので、
/// 前置き 19 字の後の選択肢「はいいえ」は 1 列目に「は」・2 列目に「いいえ」。列の左辺は
/// 右から左で 1 列目 30・2 列目 18（列送り 12）、左から右で 0・12。寄せは右から左 −2・左から右 ＋2
/// （上の `vertical_anchor_band_has_the_same_shape_as_a_choice` と同じ）。期待値を数で書くので、
/// 列ごとの行矩形を読まない、または縦書きの枝を横書きの式へ戻すと赤になる。
#[test]
fn vertical_choice_across_columns_has_a_band_on_each_column() {
    let state = applied(&[
        text("あいうえおかきくけこさしすせそたちつて"),
        choice(ACTOR, "x", "はいいえ"),
    ]);
    for (mode, first, second) in [
        // 右から左: 30 − 2 ＝ 28・18 − 2 ＝ 16。
        (WritingMode::VerticalRl, (28.0, 38.0), (16.0, 26.0)),
        // 左から右: 0 ＋ 2 ＝ 2・12 ＋ 2 ＝ 14。
        (WritingMode::VerticalLr, (2.0, 12.0), (14.0, 24.0)),
    ] {
        let (segments, rows) = hit_in(&state, TimePoint::ZERO, mode);
        assert_eq!(
            segments.iter().map(|s| s.line_index).collect::<Vec<_>>(),
            vec![0, 1],
            "{mode:?}: 選択肢が 2 列にまたがる"
        );
        assert_eq!(
            rows,
            vec![
                (SpanKind::Choice, 0, rect(first.0, 190.0, first.1, 200.0)),
                (SpanKind::Choice, 0, rect(second.0, 0.0, second.1, 30.0)),
            ],
            "{mode:?}: 列ごとの当たりの帯"
        );
    }
}

/// 強調へ渡す帯（`ranges.bands`）とクリックを受ける範囲のブロック軸は同じ帯から出る。
/// 期待値は帯と行の矩形から組み直すので、片方の帯だけをずらすと決まった字幅のまま赤になる。
#[test]
fn highlight_bands_and_hit_rows_share_one_band_in_every_writing_mode() {
    let horizontal = applied(&[text("あい"), choice(ACTOR, "x", "うえおか"), text("き")]);
    let vertical = applied(&[
        text("あいうえおかきくけこさしすせそたちつて"),
        choice(ACTOR, "x", "はいいえ"),
    ]);
    for (mode, state) in [
        (WritingMode::HorizontalTb, &horizontal),
        (WritingMode::VerticalRl, &vertical),
        (WritingMode::VerticalLr, &vertical),
    ] {
        let (lines, region) = arranged(state, TimePoint::ZERO, mode);
        let spans = state
            .actor_state(&ActorKey::from(ACTOR))
            .expect("場所の状態")
            .choices();
        let ranges = crate::actor::choice_ranges(&lines, spans, mode, &region, &FixedMetrics);
        let hit_rows = ranges.hit_rows();
        // 2 行目（列）の帯を見ないまま緑になるのを防ぐ。
        assert!(
            ranges
                .segments
                .iter()
                .any(|s| s.line_index != ranges.segments[0].line_index),
            "{mode:?}: 選択肢が 2 行（列）以上にまたがる"
        );
        assert_eq!(
            hit_rows.len(),
            ranges.segments.len(),
            "{mode:?}: 当たりの行は範囲ごとに 1 つ"
        );
        for (seg, row) in ranges.segments.iter().zip(&hit_rows) {
            let band = ranges.bands[seg.line_index];
            let line = lines[seg.line_index].rect;
            let (near, far) = match mode {
                WritingMode::HorizontalTb => (row.rect.top, row.rect.bottom),
                _ => (row.rect.left, row.rect.right),
            };
            let expected_near = match mode {
                WritingMode::HorizontalTb => line.top + band.offset - region.top(),
                _ => line.left + band.offset - region.left(),
            };
            assert_eq!(
                (row.ordinal, near, far),
                (seg.ordinal, expected_near, expected_near + band.extent),
                "{mode:?}: 行 {} の当たりのブロック軸は強調の帯から出る",
                seg.line_index
            );
        }
    }
}

/// 3 つの状態の形と文字の色が違う定義（普通の文字は黒・選択肢は選択中だけが矩形）。
const DEFINITION: &str = "cursor.style,square
cursor.brush.color.r,1\ncursor.brush.color.g,1\ncursor.brush.color.b,1
cursor.font.color.r,2\ncursor.font.color.g,2\ncursor.font.color.b,2
anchor.style,underline
anchor.pen.color.r,10\nanchor.pen.color.g,10\nanchor.pen.color.b,10
anchor.font.color.r,11\nanchor.font.color.g,11\nanchor.font.color.b,11
anchor.notselect.style,underline
anchor.notselect.pen.color.r,20\nanchor.notselect.pen.color.g,20\nanchor.notselect.pen.color.b,20
anchor.notselect.font.color.r,21\nanchor.notselect.font.color.g,21\nanchor.notselect.font.color.b,21
anchor.visited.style,underline
anchor.visited.pen.color.r,30\nanchor.visited.pen.color.g,30\nanchor.visited.pen.color.b,30
anchor.visited.font.color.r,31\nanchor.visited.font.color.g,31\nanchor.visited.font.color.b,31
";

/// [`DEFINITION`] のアンカーの描く結果（線が `pen`・文字がその次の明るさ）。
const fn lined(pen: u8) -> ChoicePaint {
    ChoicePaint {
        fill: None,
        frame: None,
        underline: Some(MarkerPen::Fixed((pen, pen, pen))),
        text: Some((pen + 1, pen + 1, pen + 1)),
    }
}
const HOVERED: ChoicePaint = lined(10);
const UNVISITED: ChoicePaint = lined(20);
const VISITED: ChoicePaint = lined(30);
/// 乗っていない選択肢。
const IDLE_CHOICE: ChoicePaint = ChoicePaint {
    fill: None,
    frame: None,
    underline: None,
    text: None,
};
/// 乗った選択肢。
const HOVERED_CHOICE: ChoicePaint = ChoicePaint {
    fill: Some((1, 1, 1)),
    frame: Some((2, 2, 2)),
    underline: None,
    text: Some((2, 2, 2)),
};

/// 時刻 `t` に出ている字を提示と同じ順で装飾した、行ごとの（通し番号, 行内の範囲, 描く結果）。
fn painted(
    state: &TextLayerState,
    t: TimePoint,
    definition: &str,
    hover: Option<usize>,
    visited: &VisitedAnchors,
) -> Vec<Vec<(usize, (f32, f32), ChoicePaint)>> {
    let mode = WritingMode::HorizontalTb;
    let (lines, region) = arranged(state, t, mode);
    let place = state
        .actor_state(&ActorKey::from(ACTOR))
        .expect("場所の状態");
    let model = parse_str(definition, None);
    let default = TextLook::ukadoc_default();
    let style =
        ResolvedChoiceStyle::resolve(model.cursor(), model.cursor_notselect(), default.color);
    let paints = choice_paints(
        place.choices(),
        hover,
        &style,
        &AnchorStyle::resolve(model.anchor(), style.selected, default.color),
        visited,
        &GlyphStyles {
            table: place.styles(),
            ids: place.glyph_styles(),
            default: &default,
        },
    );
    let ranges = crate::actor::choice_ranges(&lines, place.choices(), mode, &region, &FixedMetrics);
    decorate_canvas(
        ContentCanvas::from_layout(&lines, &region, mode),
        &ranges.segments,
        &paints,
        &region,
        mode,
        &ranges.bands,
    )
    .residents
    .iter()
    .map(|resident| match &resident.content {
        ResidentContent::Choice(line) => line
            .segments
            .iter()
            .map(|s| (s.ordinal, s.inline_range, s.paint))
            .collect(),
        _ => vec![],
    })
    .collect()
}

fn visited(anchors: &[(&str, &[&str])]) -> VisitedAnchors {
    let mut all = VisitedAnchors::default();
    for (id, references) in anchors {
        let references: Vec<String> = references.iter().map(|r| r.to_string()).collect();
        assert!(all.insert(id, &references));
    }
    all
}

/// 1 行に並ぶ 2 つのアンカーと選択肢は、それぞれの状態の印になる。乗っていれば選択中、ID と引数が
/// 全部同じ飛び先を覚えていれば訪問済み、ほかは非選択中。選択肢は飛び先の覚えで変わらない。
#[test]
fn each_range_on_one_line_takes_its_own_state() {
    let state = applied(&[
        open(ACTOR, "x", &["1", "2"]),
        text("あ"),
        close(ACTOR),
        open(ACTOR, "y", &[]),
        text("い"),
        close(ACTOR),
        choice(ACTOR, "x", "う"),
    ]);
    let none = VisitedAnchors::default();
    let other = visited(&[("x", &["2", "1"]), ("x", &["1"]), ("y", &["1"])]);
    let x = visited(&[("x", &["1", "2"]), ("x", &[])]);
    for (hover, visited, want) in [
        (None, &none, [UNVISITED, UNVISITED, IDLE_CHOICE]),
        (None, &other, [UNVISITED, UNVISITED, IDLE_CHOICE]),
        (None, &x, [VISITED, UNVISITED, IDLE_CHOICE]),
        (Some(0), &x, [HOVERED, UNVISITED, IDLE_CHOICE]),
        (Some(1), &x, [VISITED, HOVERED, IDLE_CHOICE]),
        (Some(2), &x, [VISITED, UNVISITED, HOVERED_CHOICE]),
    ] {
        assert_eq!(
            painted(&state, TimePoint::ZERO, DEFINITION, hover, visited),
            [vec![
                (0, (0.0, 10.0), want[0]),
                (1, (10.0, 20.0), want[1]),
                (2, (20.0, 30.0), want[2]),
            ]],
            "{hover:?} {visited:?}"
        );
    }
}

/// 折り返したアンカーは行ごとに同じ印を持ち、包んだ選択肢の印はアンカーの印の後（上）に載る。
#[test]
fn a_wrapped_anchor_is_marked_on_each_row_under_the_choice_inside() {
    let state = applied(&[
        open(ACTOR, "x", &[]),
        text("あ"),
        choice(ACTOR, "yes", "はい"),
        text("いうえ"),
        close(ACTOR),
    ]);
    let x = visited(&[("x", &[])]);
    for (hover, anchor, choice) in [
        (None, VISITED, IDLE_CHOICE),
        (Some(0), HOVERED, IDLE_CHOICE),
        (Some(1), VISITED, HOVERED_CHOICE),
    ] {
        assert_eq!(
            painted(&state, TimePoint::ZERO, DEFINITION, hover, &x),
            [
                vec![(0, (0.0, 40.0), anchor), (1, (10.0, 30.0), choice)],
                vec![(0, (0.0, 20.0), anchor)],
            ],
            "{hover:?}"
        );
    }
}

/// 途中の字の間、印は出た字までにだけ載る。
#[test]
fn the_marker_covers_only_the_revealed_glyphs() {
    let state = applied(&[
        open(ACTOR, "x", &[]),
        cue_at(ms(1000), ms(3000), CueCommand::Text("あいう".into())),
    ]);
    for shown in 0..=3u32 {
        let rows = painted(
            &state,
            TimePoint::ZERO + ms(1000 * shown + 500),
            DEFINITION,
            None,
            &VisitedAnchors::default(),
        );
        let rows: Vec<_> = rows.into_iter().flatten().collect();
        let want = (shown > 0).then_some((0, (0.0, 10.0 * shown as f32), UNVISITED));
        assert_eq!(rows, Vec::from_iter(want), "出た字 {shown}");
    }
}

/// 塗りと同じ色の字が範囲の途中に 1 字でも在れば、アンカーの文字は塗りの補色になる。範囲の外の字は見ない。
/// 書かれていない線の色は、範囲の先頭の字の色になる。
#[test]
fn the_original_colors_come_from_the_glyphs_of_the_range() {
    let definition = "anchor.notselect.style,square+underline
anchor.notselect.brush.color.r,255\nanchor.notselect.brush.color.g,0\nanchor.notselect.brush.color.b,0";
    let blue = || font(ACTOR, &["color", "0", "0", "255"]);
    let red = || font(ACTOR, &["color", "255", "0", "0"]);
    for (inside, text_color) in [(true, Some((0, 255, 255))), (false, None)] {
        let mut cues = vec![red(), text("あ"), open(ACTOR, "x", &[]), blue(), text("い")];
        if inside {
            cues.extend([red(), text("う"), blue()]);
        }
        cues.extend([text("え"), close(ACTOR), red(), text("お")]);
        let rows = painted(
            &applied(&cues),
            TimePoint::ZERO,
            definition,
            None,
            &VisitedAnchors::default(),
        );
        let paint = rows[0][0].2;
        assert_eq!(paint.text, text_color, "範囲の中に赤い字: {inside}");
        assert_eq!(paint.frame, Some((0, 0, 255)));
        assert_eq!(paint.underline, Some(MarkerPen::Fixed((0, 0, 255))));
    }
}

/// 台本の指定は、アンカーでは状態ごとの自分の側だけに効く。
#[test]
fn script_overrides_reach_only_their_own_state() {
    let state = applied(&[
        font(ACTOR, &["anchorfontcolor", "1", "0", "0"]),
        font(ACTOR, &["anchornotselectfontcolor", "2", "0", "0"]),
        font(ACTOR, &["anchorvisitedfontcolor", "3", "0", "0"]),
        open(ACTOR, "x", &[]),
        text("あ"),
        close(ACTOR),
    ]);
    let (none, x) = (VisitedAnchors::default(), visited(&[("x", &[])]));
    for (hover, visited, paint, red) in [
        (Some(0), &x, HOVERED, 1),
        (None, &none, UNVISITED, 2),
        (None, &x, VISITED, 3),
    ] {
        let want = ChoicePaint {
            text: Some((red, 0, 0)),
            ..paint
        };
        assert_eq!(
            painted(&state, TimePoint::ZERO, DEFINITION, hover, visited),
            [vec![(0, (0.0, 10.0), want)]],
            "{hover:?} {red}"
        );
    }
}
