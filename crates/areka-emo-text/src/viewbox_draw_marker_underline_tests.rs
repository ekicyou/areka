//! 印の下線（位置と太さ・面の端での寄せ・覚えの鍵）の檻。

use std::cell::Cell;
use std::ops::Range;
use std::sync::Arc;

use super::ViewboxExecutor;
use super::test_support::{
    Rig, build, choice_canvas_from, glyph_items, live_diff_model_font, table_with,
};
use super::underline::RowFaces;
use crate::TextLayerError;
use crate::canvas::{ChoiceLineContent, ChoiceRowSegment, ContentCanvas, ResidentContent};
use crate::color::ChoicePaint;
use crate::draw::{LineLayoutStore, ResolvedFont};
use crate::layout::VisibleWindow;
use crate::look::{StyleId, StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextItem;
use crate::surface::TextSurface;
use crate::underline::StrokeRect;
use crate::viewbox::LineOverhang;
use crate::writing::WritingMode;

const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];

const RED: (u8, u8, u8) = (255, 0, 0);
const RED_BGRA: [u8; 4] = [0, 0, 255, 255];

/// 線だけの印。
fn lined(pen: (u8, u8, u8)) -> ChoicePaint {
    ChoicePaint {
        underline: Some(pen),
        ..Default::default()
    }
}

/// 全角の行だけの台詞と、作者の下線だけを足した見た目 1 つ。
struct Lines {
    mode: WritingMode,
    image: (u32, u32),
    em: u32,
    font: ResolvedFont,
    styles: StyleTable,
    authored: StyleId,
    canvas: ContentCanvas,
    window: VisibleWindow,
}

impl Lines {
    /// `size` は（行の中の向き, 行送りの向き）の面の寸。
    fn new(mode: WritingMode, size: (u32, u32), em: u32, rows: &[&str]) -> Lines {
        let image = match mode {
            WritingMode::HorizontalTb => size,
            _ => (size.1, size.0),
        };
        let model = live_diff_model_font(Some("Yu Gothic UI"), Some(em));
        let font = ResolvedFont::resolve(&model);
        let region = TextRegion::resolve(&model, image, mode);
        let mut items = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            if at > 0 {
                items.push(TextItem::LineBreak { ratio: 1.0 });
            }
            items.extend(glyph_items(row));
        }
        let (canvas, window) = build(&items, &region, mode, em as f32);
        let default = &font.looks.default;
        let look = TextLook {
            underline: true,
            ..default.clone()
        };
        let (styles, authored) = table_with(&look, default);
        Lines {
            mode,
            image,
            em,
            font,
            styles,
            authored,
            canvas,
            window,
        }
    }

    /// 行 `row` の字の番号 `authored` に作者の下線を引き、`choices` の字を選択肢にした台詞（どの行も選択肢の行）。
    fn with(
        &self,
        row: usize,
        authored: Range<usize>,
        choices: &[(Range<usize>, ChoicePaint)],
    ) -> ContentCanvas {
        let em = self.em as f32;
        let mut canvas = choice_canvas_from(&self.canvas, |run| ChoiceLineContent {
            run: run.clone(),
            segments: Vec::new().into(),
            band_extent: em,
            band_offset: 0.0,
        });
        let ResidentContent::Choice(line) = &mut canvas.residents[row].content else {
            panic!("選択肢の行のはず");
        };
        for g in &mut Arc::make_mut(&mut line.run.glyphs)[authored] {
            g.style = self.authored;
        }
        line.segments = (0..)
            .zip(choices)
            .map(|(ordinal, (glyphs, paint))| ChoiceRowSegment {
                ordinal,
                inline_range: (glyphs.start as f32 * em, glyphs.end as f32 * em),
                paint: *paint,
            })
            .collect();
        canvas
    }

    fn render(
        &self,
        rig: &mut Rig,
        (exec, surface): (&mut ViewboxExecutor, &mut TextSurface),
        canvas: &ContentCanvas,
        k: f32,
    ) -> Vec<u8> {
        exec.render_styled(
            canvas,
            &self.window,
            &self.font,
            self.mode,
            &ScaleContract::new(k),
            surface,
            rig.tree_world(),
            &self.styles,
        )
        .expect("render_styled 失敗");
        rig.read(surface)
    }

    /// 新しい区画と実行部へ 1 フレームだけ描いた画素。
    fn fresh(&self, rig: &mut Rig, canvas: &ContentCanvas, k: f32) -> Vec<u8> {
        let mut surface = rig.attach(self.image, k);
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        let pixels = self.render(rig, (&mut exec, &mut surface), canvas, k);
        rig.keep(exec);
        pixels
    }
}

/// 印の下線は作者の下線と同じ位置と太さで引かれ、重なる所では線の色の 1 本だけになる（3 方式・2 倍率）。
#[test]
fn a_marker_underline_is_the_authored_underline_in_the_pen_color() {
    let mut rig = Rig::new();
    let pixels = |px: &[u8], color: [u8; 4]| {
        px.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == color)
            .count()
    };
    for mode in MODES {
        let lines = Lines::new(mode, (100, 60), 20, &["・・・"]);
        let own = lines.font.color;
        for k in [1.0, 1.25] {
            let mut shoot = |authored, choices: &[(Range<usize>, ChoicePaint)]| {
                lines.fresh(&mut rig, &lines.with(0, authored, choices), k)
            };
            let plain = shoot(0..0, &[(0..3, ChoicePaint::default())]);
            let authored = shoot(0..3, &[(0..3, ChoicePaint::default())]);
            assert_ne!(authored, plain, "前提: {mode:?} k={k} 作者の線が見える");
            assert!(
                shoot(0..0, &[(0..3, lined(own))]) == authored,
                "{mode:?} k={k}: 位置と太さが作者の下線と一致する"
            );

            let red = shoot(0..0, &[(0..3, lined(RED))]);
            assert!(pixels(&red, RED_BGRA) > 0, "{mode:?} k={k}: 線の色");
            assert!(
                shoot(0..3, &[(0..3, lined(RED))]) == red,
                "{mode:?} k={k}: 作者の下線と重なっても 1 本"
            );
            assert!(
                shoot(0..3, &[(1..2, lined(RED))])
                    == shoot(
                        0..3,
                        &[(0..1, lined(own)), (1..2, lined(RED)), (2..3, lined(own))]
                    ),
                "{mode:?} k={k}: 印の外の作者の下線は残る"
            );
            assert!(
                shoot(0..3, &[(0..3, lined(own)), (1..2, lined(RED))])
                    == shoot(0..3, &[(1..2, lined(RED))]),
                "{mode:?} k={k}: 重なる 2 つの選択肢では後ろの線 1 本"
            );

            let white = ChoicePaint {
                text: Some((255, 255, 255)),
                ..lined(RED)
            };
            assert_eq!(
                pixels(&shoot(0..0, &[(0..3, white)]), RED_BGRA),
                pixels(&red, RED_BGRA),
                "{mode:?} k={k}: 線は文字の色に従わない"
            );
        }
    }
}

/// 面の端へ寄せられる行でも、乗ったフレームは作者の下線と同じ線になり、離れた後は乗る前と 1 画素も違わない。
/// その間、行の TextLayout は組み直さない。
#[test]
fn leaving_a_choice_at_the_surface_edge_restores_every_pixel_without_relayout() {
    let mut rig = Rig::new();
    for mode in MODES {
        let lines = Lines::new(mode, (200, 99), 48, &["あいう", "えおか"]);
        // 横書きの下端の行・縦書きの左端の列。
        let edge = match mode {
            WritingMode::VerticalLr => 0,
            _ => 1,
        };
        let idle = lines.with(edge, 0..0, &[(1..3, ChoicePaint::default())]);
        let hovered = lines.with(edge, 0..0, &[(1..3, lined(lines.font.color))]);
        let authored = lines.with(edge, 1..3, &[(1..3, ChoicePaint::default())]);
        for k in [1.0, 1.25] {
            let want = lines.fresh(&mut rig, &authored, k);
            let mut surface = rig.attach(lines.image, k);
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            let mut shown = Vec::new();
            for canvas in [&idle, &hovered, &idle, &hovered, &idle] {
                let pixels = lines.render(&mut rig, (&mut exec, &mut surface), canvas, k);
                shown.push((pixels, exec.stats().line_layout_creations));
                if shown.len() == 2 {
                    let (dx, dy) = lines.canvas.residents[edge].transform.offset();
                    let strokes = exec.line_store.marker_strokes(edge);
                    assert!(
                        strokes.iter().any(|s| match mode {
                            WritingMode::HorizontalTb => dy + s.bottom > lines.image.1 as f32,
                            _ => dx + s.left < 0.0,
                        }),
                        "前提: {mode:?} k={k} 寄せる前の線は面の外へ出る {strokes:?}"
                    );
                }
            }
            for (at, (pixels, created)) in shown.iter().enumerate() {
                let (what, expected) = match at % 2 {
                    0 => ("離れた後は乗る前と同じ", &shown[0].0),
                    _ => ("乗っている間は作者の下線と同じ", &want),
                };
                assert!(pixels == expected, "{mode:?} k={k} フレーム {at}: {what}");
                assert_eq!(*created, 2, "{mode:?} k={k} フレーム {at}: 組んだ行の数");
            }
            assert_ne!(shown[0].0, shown[1].0, "前提: {mode:?} k={k} 線が見える");
            rig.keep(exec);
        }
    }
}

/// 面の端へ寄せた印の下線は、マウスが乗ったまま送られると、送った後の位置で引き直される。
#[test]
fn a_marker_underline_pulled_to_the_edge_follows_a_scroll() {
    let mut rig = Rig::new();
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let shot = |rows: &[&str]| {
            let lines = Lines::new(mode, (200, 99), 48, rows);
            let canvas = lines.with(1, 0..0, &[(0..2, lined(RED))]);
            (lines, canvas)
        };
        let (two, before) = shot(&["あい", "うえ"]);
        let (three, after) = shot(&["あい", "うえ", "おか"]);
        assert_ne!(
            two.window.block_offset, three.window.block_offset,
            "前提: {mode:?} 3 行目で送る"
        );
        let mut surface = rig.attach(two.image, 1.0);
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        two.render(&mut rig, (&mut exec, &mut surface), &before, 1.0);
        let scrolled = three.render(&mut rig, (&mut exec, &mut surface), &after, 1.0);
        rig.keep(exec);
        assert!(
            scrolled.as_chunks::<4>().0.contains(&RED_BGRA),
            "前提: {mode:?} 線が見える"
        );
        assert!(
            scrolled == three.fresh(&mut rig, &after, 1.0),
            "{mode:?}: 1 フレームで描いた面と一致する"
        );
    }
}

/// 印の下線だけの行も、行の絵を寸ちょうどで借りる。下線の筆は線の色で、描く結果の空な選択肢の行は線を持たない。
#[test]
fn a_marker_underline_asks_for_an_exact_picture() {
    let mut rig = Rig::new();
    let lines = Lines::new(WritingMode::HorizontalTb, (100, 60), 20, &["・・・"]);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let format = exec.ensure_format(&lines.font, lines.mode).expect("書式");
    for (paint, count) in [(ChoicePaint::default(), 0), (lined(RED), 1)] {
        let canvas = lines.with(0, 0..0, &[(0..2, paint)]);
        let draw = exec
            .line_draw(
                0,
                &canvas.residents[0],
                &format,
                &lines.font,
                lines.mode,
                &lines.styles,
                1.0,
                0.0,
                None,
            )
            .expect("描きの部品")
            .expect("字のある行");
        assert_eq!(draw.strokes.len(), count);
        assert!(draw.strokes.iter().all(|s| s.pen.is_some()));
        assert!(draw.bands.is_empty(), "下線は帯を持たない");
        assert_eq!(draw.needs_exact(RowFaces::default()), count > 0);
    }
    rig.keep(exec);
}

/// 印の下線の幾何は、区間か拡大率が変わったときだけ測り直し、行の実測のはみ出しへ欄ごとに足す。
/// 区間が空になるか行を組み直すと消え、測りの失敗は行ごと捨てる。
#[test]
fn marker_strokes_are_measured_once_per_ranges_and_scale() {
    let mut rig = Rig::new();
    let lines = Lines::new(WritingMode::HorizontalTb, (100, 60), 20, &["あ"]);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let format = exec.ensure_format(&lines.font, lines.mode).expect("書式");
    let store = &mut exec.line_store;
    let lay = |store: &mut LineLayoutStore, text: &str| {
        store
            .line_layout(0, text, &format, 20.0, lines.mode)
            .expect("行");
    };
    lay(store, "あい");
    let own = store.overhang(0).expect("測ってある");
    let stroke = StrokeRect {
        left: 0.0,
        top: 20.0,
        right: 20.0,
        bottom: 60.0,
    };
    let wide = LineOverhang {
        bottom: 40.0,
        ..Default::default()
    };
    let measured = Cell::new(0);
    let mark = |store: &mut LineLayoutStore, ranges: &[(u32, u32)], k| {
        store
            .measure_marker_strokes(0, ranges, k, |_| {
                measured.set(measured.get() + 1);
                Ok((wide, vec![stroke]))
            })
            .expect("測れる");
    };
    type Step<'a> = (&'a [(u32, u32)], f32, i32);
    let steps: [Step; 7] = [
        (&[], 1.0, 0),
        (&[(0, 1)], 1.0, 1),
        (&[(0, 1)], 1.0, 1),
        (&[(0, 1)], 1.25, 2),
        (&[(0, 2)], 1.25, 3),
        (&[], 1.25, 3),
        (&[(0, 2)], 1.25, 4),
    ];
    for (at, (ranges, k, count)) in steps.into_iter().enumerate() {
        lay(store, "あい");
        mark(store, ranges, k);
        assert_eq!(measured.get(), count, "手順 {at}: 測った回数");
        let (strokes, bottom) = match ranges {
            [] => (&[][..], own.bottom),
            _ => (&[stroke][..], own.bottom.max(40.0)),
        };
        assert_eq!(store.marker_strokes(0), strokes, "手順 {at}");
        let want = LineOverhang { bottom, ..own };
        assert_eq!(store.overhang(0), Some(want), "手順 {at}");
    }
    assert_eq!(store.creations(), 1, "印の区間では行を組み直さない");

    lay(store, "あう");
    assert!(
        store.marker_strokes(0).is_empty(),
        "組み直した行には残らない"
    );
    let failed = store.measure_marker_strokes(0, &[(0, 1)], 1.0, |_| {
        Err(TextLayerError::Device {
            hresult: -1,
            context: "テストの失敗",
        })
    });
    assert!(failed.is_err());
    assert_eq!(store.overhang(0), None, "測り損ねた行は残さない");
    rig.keep(exec);
}
