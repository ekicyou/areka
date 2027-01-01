//! 印の下線（位置と太さ・面の端での寄せ・覚えの鍵・途中の字の濃さと動きと継ぎ目）と、途中の字の下の矩形と枠の濃さの檻。

use std::cell::Cell;
use std::ops::Range;
use std::sync::Arc;

use windows_numerics::Matrix3x2;

use super::ViewboxExecutor;
use super::fade::{ReplacedEffect, line_pieces, round_seams};
use super::test_support::{
    Rig, build, choice_canvas_from, glyph_items, live_diff_model_font, table_with,
};
use super::underline::RowFaces;
use crate::TextLayerError;
use crate::actor::test_support::physical;
use crate::canvas::{ChoiceLineContent, ChoiceRowSegment, ContentCanvas, ResidentContent};
use crate::color::{ChoicePaint, MarkerPen};
use crate::draw::{LineLayoutStore, ResolvedFont};
use crate::layout::VisibleWindow;
use crate::look::{StyleId, StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextItem;
use crate::surface::TextSurface;
use crate::underline::StrokeRect;
use crate::viewbox::{GlyphPose, LineGlyphFade, LineOverhang, PosedGlyph};
use crate::writing::WritingMode;

pub(super) const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];

const RED: (u8, u8, u8) = (255, 0, 0);
const RED_BGRA: [u8; 4] = [0, 0, 255, 255];

const FILL: (u8, u8, u8) = (200, 210, 240);
const FRAME: (u8, u8, u8) = (90, 60, 20);

/// 塗りと枠だけの印。
const BOXED: ChoicePaint = ChoicePaint {
    fill: Some(FILL),
    text: None,
    frame: Some(FRAME),
    underline: None,
};

const fn bgra((r, g, b): (u8, u8, u8)) -> [u8; 4] {
    [b, g, r, 255]
}

/// どの画素も 1 階調以内で同じか。
fn near(got: &[u8], want: &[u8]) -> bool {
    got.iter().zip(want).all(|(g, w)| g.abs_diff(*w) <= 1)
}

/// `got` のどの画素も、不透明度 `opacity` の `under` の上に同じ不透明度の `over` を重ねた値と 1 階調以内か
/// （2 枚が重なる画素は、置くたびに 8 ビットへ丸めるので、不透明度 × 半階調だけ広く取る）。
fn stacked(got: &[u8], under: &[u8], over: &[u8], opacity: f32) -> bool {
    let px = |bytes| <[u8]>::as_chunks::<4>(bytes).0;
    px(got)
        .iter()
        .zip(px(under).iter().zip(px(over)))
        .all(|(got, (under, over))| {
            let seen_through = 1.0 - f32::from(over[3]) / 255.0 * opacity;
            let shared = over[3] != 0 && under[3] != 0;
            let limit = if shared { 1.0 + opacity / 2.0 } else { 1.0 };
            (0..4).all(|c| {
                let want = (f32::from(over[c]) + f32::from(under[c]) * seen_through) * opacity;
                (f32::from(got[c]) - want).abs() <= limit
            })
        })
}

/// 行の中の向きへも交わる向きへも動いた、不透明度 `opacity` の字。
pub(super) fn hopping(glyphs: Range<u32>, opacity: f32) -> Vec<PosedGlyph> {
    let pose = GlyphPose {
        offset: (3.0, -4.0),
        tilt: 0.0,
        center: (0.0, 0.0),
    };
    glyphs
        .map(|glyph| PosedGlyph {
            glyph,
            opacity,
            pose,
        })
        .collect()
}

/// 線だけの印。
fn lined(pen: (u8, u8, u8)) -> ChoicePaint {
    ChoicePaint {
        underline: Some(MarkerPen::Fixed(pen)),
        ..Default::default()
    }
}

/// 全角の行だけの台詞と、作者の下線だけを足した見た目 1 つ。
pub(super) struct Lines {
    mode: WritingMode,
    image: (u32, u32),
    em: u32,
    pub(super) font: ResolvedFont,
    pub(super) styles: StyleTable,
    authored: StyleId,
    canvas: ContentCanvas,
    window: VisibleWindow,
}

impl Lines {
    /// `size` は（行の中の向き, 行送りの向き）の面の寸。
    pub(super) fn new(mode: WritingMode, size: (u32, u32), em: u32, rows: &[&str]) -> Lines {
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
    pub(super) fn with(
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
    pub(super) fn fresh(&self, rig: &mut Rig, canvas: &ContentCanvas, k: f32) -> Vec<u8> {
        self.midway(rig, canvas, k, (Vec::new(), Vec::new()))
    }

    /// 先頭の行が途中の字（薄れている字, 動いている字）を持つ [`Self::fresh`]。
    pub(super) fn midway(
        &self,
        rig: &mut Rig,
        canvas: &ContentCanvas,
        k: f32,
        (glyphs, moving): (Vec<(usize, f32)>, Vec<PosedGlyph>),
    ) -> Vec<u8> {
        let mut surface = rig.attach(self.image, k);
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        exec.set_line_fades(vec![LineGlyphFade {
            line: 0,
            glyphs,
            moving,
        }]);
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

/// 下線の太さは、行の原点が画素のどこに在っても欠けない。作者の下線の行も、同じだけ広く描く。
#[test]
fn an_underline_keeps_its_thickness_in_every_row() {
    let mut rig = Rig::new();
    let mut cut = Vec::new();
    for mode in [
        WritingMode::HorizontalTb,
        WritingMode::VerticalRl,
        WritingMode::VerticalLr,
    ] {
        for (em, k) in [16, 24, 27]
            .into_iter()
            .flat_map(|em| [1.0, 1.25, 1.5].map(|k| (em, k)))
        {
            let lines = Lines::new(mode, (100, 301), em, &["・・"; 6]);
            let mut surface = rig.attach(lines.image, k);
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            for row in 0..6 {
                let marked = lines.with(row, 0..0, &[(0..2, lined(RED))]);
                let pixels = lines.render(&mut rig, (&mut exec, &mut surface), &marked, k);
                let [stroke] = exec.line_store.marker_strokes(row) else {
                    panic!("線は 1 本のはず");
                };
                let horizontal = mode == WritingMode::HorizontalTb;
                let want = k * if horizontal {
                    stroke.bottom - stroke.top
                } else {
                    stroke.right - stroke.left
                };
                // 線を横切る画素の並びで、線の色の濃さを足す。
                let width = surface.region_size().0 as usize;
                let across = (em as f32 * k / 4.0) as usize;
                let (from, step, count) = if horizontal {
                    (across, width, surface.region_size().1 as usize)
                } else {
                    (across * width, 1, width)
                };
                let px = pixels.as_chunks::<4>().0[from..].iter().step_by(step);
                let drawn: f32 = px.take(count).map(|p| f32::from(p[2]) / 255.0).sum();
                if (drawn - want).abs() > 0.02 {
                    cut.push(format!(
                        "{mode:?} {em} k={k} 行 {row}: {drawn:.2} / {want:.2}"
                    ));
                }
                let overhang = exec.line_store.overhang(row);
                let authored = lines.with(row, 0..2, &[]);
                lines.render(&mut rig, (&mut exec, &mut surface), &authored, k);
                assert_eq!(
                    exec.line_store.overhang(row),
                    overhang,
                    "{mode:?} {em} k={k}"
                );
            }
            rig.keep(exec);
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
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

/// 途中の字の行では、色の違う 2 つの選択肢も不透明度 1 なら焼き分けない行と一致し、下線は上の字の濃さと動きに従う。
/// 字が見える前は、矩形も枠も下線も見えない。
#[test]
fn a_marker_follows_the_opacity_of_its_glyphs_and_its_underline_their_motion() {
    let mut rig = Rig::new();
    let first = ChoicePaint {
        text: Some((20, 160, 60)),
        ..lined(RED)
    };
    let second = ChoicePaint {
        text: Some((200, 30, 200)),
        ..lined((30, 60, 210))
    };
    let all = |opacity: f32| ((0..3).map(|i| (i, opacity)).collect(), Vec::new());
    for mode in MODES {
        let lines = Lines::new(mode, (100, 60), 20, &["・・・"]);
        for k in [1.0, 1.25] {
            let two = lines.with(0, 0..0, &[(0..1, first), (1..3, second)]);
            let instant = lines.fresh(&mut rig, &two, k);
            for fades in [all(1.0), (vec![(1, 1.0)], Vec::new())] {
                assert!(
                    lines.midway(&mut rig, &two, k, fades) == instant,
                    "{mode:?} k={k}: 不透明度 1 の重ねは焼き分けない行と同じ"
                );
            }

            let faded = lines.midway(&mut rig, &two, k, all(0.5));
            let (solid, half) = (instant.as_chunks::<4>().0, faded.as_chunks::<4>().0);
            assert!(solid.contains(&RED_BGRA), "前提: {mode:?} k={k} 線が見える");
            assert!(
                solid
                    .iter()
                    .zip(half)
                    .filter(|(p, _)| **p == RED_BGRA)
                    .all(|(_, p)| p[..2] == [0, 0] && p[2].abs_diff(128) <= 1 && p[2] == p[3]),
                "{mode:?} k={k}: 下線は字と同じ濃さ"
            );

            let (across, along) = match mode {
                WritingMode::HorizontalTb => (7.0, 0.0),
                _ => (0.0, 7.0),
            };
            let moving = (0..3).map(|glyph| PosedGlyph {
                glyph,
                opacity: 1.0,
                pose: GlyphPose {
                    offset: (across, along),
                    tilt: 0.0,
                    center: (0.0, 0.0),
                },
            });
            let moved = lines.midway(&mut rig, &two, k, (Vec::new(), moving.collect()));
            let width = physical(lines.image, k).0 as usize;
            let step = (across * k).round() as usize + (along * k).round() as usize * width;
            let moved = moved.as_chunks::<4>().0;
            assert!(
                moved[step..] == solid[..solid.len() - step],
                "{mode:?} k={k}: 下線は字と一緒に動く"
            );

            let paint = ChoicePaint {
                underline: Some(MarkerPen::Fixed(RED)),
                ..BOXED
            };
            let hidden = lines.with(0, 0..0, &[(0..3, paint)]);
            let moving = (Vec::new(), hopping(0..3, 0.0));
            for fades in [all(0.0), moving] {
                assert!(
                    lines
                        .midway(&mut rig, &hidden, k, fades)
                        .iter()
                        .all(|v| *v == 0),
                    "{mode:?} k={k}: 字の見える前は何も見えない"
                );
            }
        }
    }
}

/// 矩形と枠は、選択肢ごとに、その最も濃い字の濃さで描かれ、字が動いても動かない（3 方式・2 倍率）。
#[test]
fn a_box_has_the_opacity_of_its_most_opaque_glyph_and_never_moves() {
    let mut rig = Rig::new();
    let paint = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        ..BOXED
    };
    let still = |glyphs: &[(usize, f32)]| (glyphs.to_vec(), Vec::new());
    for mode in MODES {
        let lines = Lines::new(mode, (100, 60), 20, &["・・・"]);
        let blank = Lines::new(mode, (100, 60), 20, &["\u{3000}\u{3000}\u{3000}"]);
        for k in [1.0, 1.25] {
            let one = lines.with(0, 0..0, &[(0..3, paint)]);
            let instant = lines.fresh(&mut rig, &one, k);
            for color in [FILL, FRAME, RED] {
                assert!(
                    instant.as_chunks::<4>().0.contains(&bgra(color)),
                    "前提: {mode:?} k={k} {color:?} が見える"
                );
            }
            let mut row = |opacity: f32| {
                let fades = still(&[(0, opacity), (1, opacity), (2, opacity)]);
                lines.midway(&mut rig, &one, k, fades)
            };
            assert!(row(1.0) == instant, "{mode:?} k={k}: 不透明度 1");
            let half = row(0.5);
            let box_only = blank.fresh(&mut rig, &blank.with(0, 0..0, &[(0..3, BOXED)]), k);
            let glyphs = lines.fresh(&mut rig, &lines.with(0, 0..0, &[(0..3, lined(RED))]), k);
            assert!(
                stacked(&half, &box_only, &glyphs, 0.5),
                "{mode:?} k={k}: 塗り・枠・下線・字が同じ濃さで、下線と字が上に重なる"
            );

            let boxes = |choices: &[Range<usize>]| {
                let choices: Vec<_> = choices.iter().map(|c| (c.clone(), BOXED)).collect();
                blank.with(0, 0..0, &choices)
            };
            let parts = [0..1, 1..3].map(|c| blank.fresh(&mut rig, &boxes(&[c]), k));
            let each = [
                (still(&[(0, 0.25), (1, 0.75), (2, 0.5)]), [0.25, 0.75]),
                (still(&[(0, 0.25), (1, 0.5)]), [0.25, 1.0]),
                (still(&[(1, 0.5), (2, 0.5)]), [1.0, 0.5]),
                ((Vec::new(), hopping(0..3, 0.5)), [0.5, 0.5]),
                ((vec![(0, 0.0)], hopping(1..3, 1.0)), [0.0, 1.0]),
                (
                    (vec![(0, 0.25), (1, 0.25)], hopping(2..3, 0.75)),
                    [0.25, 0.75],
                ),
            ];
            for (fades, opacities) in each {
                let what = format!("{mode:?} k={k} {fades:?}");
                let got = blank.midway(&mut rig, &boxes(&[0..1, 1..3]), k, fades);
                let want: Vec<f32> = (0..got.len())
                    .map(|at| (0..2).map(|c| f32::from(parts[c][at]) * opacities[c]).sum())
                    .collect();
                assert!(
                    got.iter()
                        .zip(&want)
                        .all(|(g, w)| (f32::from(*g) - w).abs() <= 1.0),
                    "{what}"
                );
            }
        }
    }
}

/// 選択肢の画素は、同じ行に濃さの違う字が在っても無くても変わらない（3 方式・2 倍率）。
#[test]
fn a_fading_choice_looks_the_same_beside_a_glyph_of_another_opacity() {
    let mut rig = Rig::new();
    let paint = ChoicePaint {
        underline: Some(MarkerPen::Fixed(RED)),
        ..BOXED
    };
    for mode in MODES {
        let lines = Lines::new(mode, (100, 60), 20, &["・・・"]);
        let canvas = lines.with(0, 0..0, &[(0..2, paint)]);
        for k in [1.0, 1.25] {
            let mut row = |own: f32, other: f32| {
                let glyphs = vec![(0, own), (1, own), (2, other)];
                lines.midway(&mut rig, &canvas, k, (glyphs, Vec::new()))
            };
            let beside = row(0.0, 1.0);
            for own in [0.25, 0.5, 0.75, 1.0] {
                let alone = row(own, own);
                for other in [0.0, 0.1, 0.9] {
                    let got = row(own, other);
                    let mut compared = 0;
                    for (at, beside) in beside.as_chunks::<4>().0.iter().enumerate() {
                        if *beside != [0; 4] {
                            continue;
                        }
                        let (a, b) = (&alone[at * 4..][..4], &got[at * 4..][..4]);
                        assert!(
                            near(a, b),
                            "{mode:?} k={k} 画素 {at}: 不透明度 {own} の選択肢が {a:?}・不透明度 {other} の字の隣で {b:?}"
                        );
                        compared += usize::from(a[3] != 0);
                    }
                    assert!(compared > 0, "前提: {mode:?} k={k} 選択肢が見える");
                }
            }
        }
    }
}

/// 途中の字の矩形は、ほかの字と、動いた自分の字を隠さない（3 方式・2 倍率）。
#[test]
fn a_fading_box_stays_below_every_glyph() {
    let mut rig = Rig::new();
    for mode in MODES {
        let lines = Lines::new(mode, (100, 60), 20, &["・・・"]);
        // 先頭の字は選択肢に入らないが、そのインクの半分は矩形の中に在る。
        let half = |paint| {
            let mut canvas = lines.with(0, 0..0, &[(0..3, paint)]);
            let ResidentContent::Choice(line) = &mut canvas.residents[0].content else {
                panic!("選択肢の行のはず");
            };
            Arc::make_mut(&mut line.segments)[0].inline_range.0 = lines.em as f32 * 0.5;
            canvas
        };
        let (boxed, bare) = (half(BOXED), half(ChoicePaint::default()));
        let own = bgra(lines.font.color);
        for k in [1.0, 1.25] {
            let instant = lines.fresh(&mut rig, &boxed, k);
            let after = vec![(1, 1.0), (2, 1.0)];
            let apart = vec![(0, 0.999), (1, 1.0), (2, 1.0)];
            for glyphs in [after, apart] {
                let what = format!("{mode:?} k={k} {glyphs:?}");
                let got = lines.midway(&mut rig, &boxed, k, (glyphs, Vec::new()));
                assert!(near(&got, &instant), "{what}");
            }
            let mut moved =
                |canvas| lines.midway(&mut rig, canvas, k, (Vec::new(), hopping(1..3, 1.0)));
            let (over, alone) = (moved(&boxed), moved(&bare));
            let ink = alone.as_chunks::<4>().0.iter().map(|p| *p == own);
            assert!(
                ink.clone().any(|own| own),
                "前提: {mode:?} k={k} 字が見える"
            );
            assert!(
                over.as_chunks::<4>()
                    .0
                    .iter()
                    .zip(ink)
                    .all(|(p, ink)| !ink || *p == own),
                "{mode:?} k={k}: 字は矩形の上"
            );
        }
    }
}

/// 濃さと姿だけのフレームでは矩形の絵も焼き直さず、字が落ち着くと絵を手放す。
#[test]
fn the_picture_of_a_box_is_kept_while_only_opacity_changes() {
    let mut rig = Rig::new();
    let lines = Lines::new(WritingMode::HorizontalTb, (100, 60), 20, &["・・・"]);
    let canvas = lines.with(0, 0..0, &[(1..3, BOXED)]);
    let mut surface = rig.attach(lines.image, 1.0);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut frame = |exec: &mut ViewboxExecutor, opacity: f32| {
        exec.set_line_fades(vec![LineGlyphFade {
            line: 0,
            glyphs: vec![(1, opacity)],
            moving: hopping(2..3, opacity * 0.5),
        }]);
        lines.render(&mut rig, (exec, &mut surface), &canvas, 1.0);
        exec.fade_bakes()
    };
    let first = frame(&mut exec, 0.3);
    let boxes: Vec<_> = exec.fade_pictures.rows[&0]
        .box_pictures
        .iter()
        .flatten()
        .map(|p| p.hold.watch())
        .collect();
    assert_eq!(boxes.len(), 1, "矩形の絵");
    assert_eq!(frame(&mut exec, 0.6), first, "焼き直さない");
    assert_eq!(boxes[0].strong_count(), 3, "控え・行の覚え・節が持つ");
    lines.render(&mut rig, (&mut exec, &mut surface), &canvas, 1.0);
    assert_eq!(boxes[0].strong_count(), 1, "控えだけが持つ");
    rig.keep(exec);
}

/// 見分けの筆が割った継ぎ目は、線の色と字の元の効果の両方が同じ 2 片だけがつながる。
#[test]
fn only_same_pen_and_same_effect_pieces_of_a_fading_row_join() {
    const K: f32 = 1.13;
    const BLUE: (u8, u8, u8) = (30, 60, 210);
    let mut rig = Rig::new();
    let texted = |text| ChoicePaint {
        text: Some(text),
        ..lined(BLUE)
    };
    for mode in MODES {
        let mut lines = Lines::new(mode, (60, 30), 10, &["・・・"]);
        let default = &lines.font.looks.default;
        let look = TextLook {
            color: RED,
            ..default.clone()
        };
        let red = lines.styles.intern(&look, default);
        type Row<'a> = (
            &'a str,
            StyleId,
            Range<usize>,
            &'a [(Range<usize>, ChoicePaint)],
            usize,
        );
        let plain = StyleId::DEFAULT;
        let rows: [Row; 7] = [
            ("赤い字の選択肢", red, 0..0, &[(0..3, lined(BLUE))], 2),
            ("赤い字と赤い線", red, 0..0, &[(0..3, lined(RED))], 2),
            (
                "線の色が違う 2 つの選択肢",
                plain,
                0..0,
                &[(0..1, lined(RED)), (1..3, lined(BLUE))],
                1,
            ),
            (
                "作者の下線の隣",
                plain,
                0..1,
                &[(1..3, lined(lines.font.color))],
                1,
            ),
            ("字の色の在る印", plain, 0..0, &[(0..3, texted(RED))], 2),
            (
                "字の色が違う 2 つの選択肢",
                plain,
                0..0,
                &[(0..1, texted(RED)), (1..3, texted((20, 160, 60)))],
                1,
            ),
            (
                "作者の色と同じ字の色の印の隣",
                red,
                0..0,
                &[(0..1, lined(BLUE)), (1..3, texted(RED))],
                1,
            ),
        ];
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        let format = exec.ensure_format(&lines.font, mode).expect("書式");
        for (what, style, authored, choices, joined) in rows {
            let mut canvas = lines.with(0, authored, choices);
            let ResidentContent::Choice(line) = &mut canvas.residents[0].content else {
                panic!("選択肢の行のはず");
            };
            if style != plain {
                for g in Arc::make_mut(&mut line.run.glyphs) {
                    g.style = style;
                }
            }
            exec.set_line_fades(vec![LineGlyphFade {
                line: 0,
                glyphs: vec![(1, 0.5)],
                moving: Vec::new(),
            }]);
            let resident = &canvas.residents[0];
            let draw = exec
                .line_draw(
                    0,
                    resident,
                    &format,
                    &lines.font,
                    mode,
                    &lines.styles,
                    K,
                    0.0,
                    None,
                )
                .expect("描きの部品")
                .expect("字のある行");
            let scale = Matrix3x2 {
                m11: K,
                m22: K,
                ..Matrix3x2::identity()
            };
            let ids = exec.marker_text_ids(resident).expect("筆の同一性");
            let mut pieces = line_pieces(&draw, Vec::new(), scale, &ids).expect("片");
            assert_eq!(
                pieces.len(),
                3,
                "前提: {mode:?} {what} 途中の字の両側で割れる"
            );
            let edges = |pieces: &[super::fade::LinePiece]| -> Vec<f32> {
                let rects = pieces.iter().map(|p| p.rect);
                rects
                    .flat_map(|r| [r.left, r.top, r.right, r.bottom])
                    .collect()
            };
            let before = edges(&pieces);
            round_seams(&mut pieces, mode == WritingMode::HorizontalTb);
            let after = edges(&pieces);
            let changed = before.iter().zip(&after).filter(|(b, a)| b != a).count();
            assert_eq!(
                changed,
                joined * 2,
                "{mode:?} {what}: {before:?} → {after:?}"
            );
        }
        rig.keep(exec);
    }
}

/// 同じ濃さの字でも、印の決めた文字の色が違えば別の見分けの筆になる。
#[test]
fn fading_glyphs_of_two_choices_keep_their_own_colors() {
    let mut rig = Rig::new();
    let lines = Lines::new(WritingMode::HorizontalTb, (100, 60), 20, &["・・・"]);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let format = exec.ensure_format(&lines.font, lines.mode).expect("書式");
    let texted = |text| ChoicePaint {
        text: Some(text),
        ..Default::default()
    };
    let green = (0, 255, 0);
    let canvas = lines.with(0, 0..0, &[(0..1, texted(RED)), (1..2, texted(green))]);
    exec.set_line_fades(vec![LineGlyphFade {
        line: 0,
        glyphs: (0..3).map(|i| (i, 0.5)).collect(),
        moving: Vec::new(),
    }]);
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
    let marks: Vec<_> = draw.marks.iter().map(|m| (m.group, m.replaced)).collect();
    let bits =
        |rgb: [f32; 3]| ReplacedEffect::Marker([rgb[0], rgb[1], rgb[2], 1.0].map(f32::to_bits));
    assert_eq!(
        marks,
        [
            (0, bits([1.0, 0.0, 0.0])),
            (0, bits([0.0, 1.0, 0.0])),
            (0, ReplacedEffect::None)
        ]
    );
    rig.keep(exec);
}
