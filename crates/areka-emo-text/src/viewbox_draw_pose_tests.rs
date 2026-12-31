//! 動く字の置き方と切り抜きのテスト。

use super::*;

use windows_core::{HSTRING, Interface};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{ComposeMode, brush_color, prepare_dc};
use wintf::ecs::types::ColorF;

use super::super::glyphs::{ColorPath, GlyphTarget, MarkShift, draw_layout_split_at};
use super::super::pictures::GlyphClass;
use super::super::render::text_points;
use super::super::test_support::{draw_offscreen_in, live_diff_model_font};
use super::super::underline::FAIL_MEASURING;
use crate::bindings::{
    D2D_RECT_F, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, DWRITE_TEXT_RANGE, ID2D1Bitmap1, IDWriteFontFace,
};
use crate::draw::{FontCatalog, ResolvedFont, text_format};
use areka_sakura::cluster::clusters;

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
const VERTICAL: WritingMode = WritingMode::VerticalRl;

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PxRect {
    PxRect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn a_glyph_goes_to_the_first_picture_where_no_cell_overlaps() {
    let row = |spans: &[(i32, i32)]| -> Vec<PxRect> {
        spans.iter().map(|&(a, b)| rect(a, 0, b, 20)).collect()
    };
    let column = |spans: &[(i32, i32)]| -> Vec<PxRect> {
        spans.iter().map(|&(a, b)| rect(0, a, 20, b)).collect()
    };
    let apart = [(0, 10), (10, 20), (25, 30)];
    let neighbours = [(0, 12), (9, 22), (19, 32), (29, 42)];
    let wide = [(0, 30), (9, 22), (19, 32), (31, 42), (33, 50)];
    for (what, spans, want) in [
        ("字が無い", &[][..], &[][..]),
        ("縁が接するだけ", &apart[..], &[0, 0, 0][..]),
        ("隣だけ重なる", &neighbours[..], &[0, 1, 0, 1][..]),
        ("3 枚要る", &wide[..], &[0, 1, 2, 0, 1][..]),
    ] {
        assert_eq!(share_pictures(&row(spans)), want, "横書き・{what}");
        assert_eq!(share_pictures(&column(spans)), want, "縦書き・{what}");
    }
}

#[test]
fn a_cell_covers_the_advance_and_the_ink_across_the_whole_line() {
    let range = rect(-5, -3, 200, 100);
    let ink = |left, top, right, bottom, color_em| GlyphInk {
        bounds: Some(D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        }),
        color_em,
    };
    let cell = |mode, advance, ink: &GlyphInk| glyph_cell(range, 1.5, mode, advance, ink);
    let blank = GlyphInk::default();
    assert_eq!(
        cell(HORIZONTAL, (10.0, 20.0), &blank),
        rect(14, -3, 31, 100),
        "インクの無い字は送りの幅だけ"
    );
    let inside = ink(16.0, 40.0, 29.0, 50.0, 0.0);
    assert_eq!(
        cell(HORIZONTAL, (10.0, 20.0), &inside),
        rect(14, -3, 31, 100)
    );
    let spilling = ink(8.5, 12.5, 33.5, 60.25, 0.0);
    assert_eq!(
        cell(HORIZONTAL, (10.0, 20.0), &spilling),
        rect(7, -3, 35, 100)
    );
    assert_eq!(
        cell(VERTICAL, (10.0, 20.0), &spilling),
        rect(-5, 11, 200, 62)
    );
    let colored = ink(16.0, 40.0, 29.0, 50.0, 8.0);
    assert_eq!(
        cell(HORIZONTAL, (10.0, 20.0), &colored),
        rect(8, -3, 37, 100),
        "色つきの字は両側へ字の大きさの半分"
    );
    assert_eq!(
        cell(HORIZONTAL, (-40.0, 400.0), &blank),
        range,
        "行の範囲で切る"
    );
}

#[test]
fn a_cell_is_cut_at_the_edges_of_each_tile() {
    let cell = rect(8, 0, 22, 30);
    let parts = [0, 10, 20, 30].map(|x| cell.intersect(rect(x, 0, x + 10, 20)));
    let part = |left, right| Some(rect(left, 0, right, 20));
    assert_eq!(parts, [part(8, 10), part(10, 20), part(20, 22), None]);
}

#[test]
fn only_a_tilted_pose_is_interpolated_and_the_rest_moves_by_whole_pixels() {
    let at = |offset, tilt| {
        let center = (20.0, 12.0);
        posed(
            &GlyphPose {
                offset,
                tilt,
                center,
            },
            1.25,
        )
    };
    let nearest = D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR;
    assert_eq!(at((0.0, 0.0), 0.0), (Matrix3x2::identity(), nearest));
    assert_eq!(
        at((3.0, -3.0), 0.0),
        (Matrix3x2::translation(4.0, -4.0), nearest)
    );
    let (turned, how) = at((3.0, -3.0), 90.0);
    assert_eq!(how, D2D1_INTERPOLATION_MODE_LINEAR);
    // 中心 (25, 15) の 10 右の点は、時計回りの 90 度で 10 下へ回り、(3.75, -3.75) ずれる。
    let (x, y) = (35.0, 15.0);
    let x_to = x * turned.m11 + y * turned.m21 + turned.m31;
    let y_to = x * turned.m12 + y * turned.m22 + turned.m32;
    assert!((x_to - 28.75).abs() < 1e-3 && (y_to - 21.25).abs() < 1e-3);
}

#[derive(Clone, Copy)]
struct Sample {
    font: &'static str,
    px: u32,
    text: &'static str,
    italic: bool,
    mode: WritingMode,
    /// 送りの幅の枠の外へ 1 物理ピクセルより多くインクが出る。
    spills: bool,
}

const fn sample(font: &'static str, px: u32, text: &'static str) -> Sample {
    Sample {
        font,
        px,
        text,
        italic: false,
        mode: HORIZONTAL,
        spills: false,
    }
}

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}\u{1f600}";
const ORIGIN: Vector2 = Vector2 { x: 60.3, y: 60.6 };
const SIZE: (u32, u32) = (480, 480);
/// 測ったインクが描いたインクより広くてよい量（物理ピクセル）。
const LOOSEST: f32 = 3.0;

fn samples() -> Vec<Sample> {
    let italic = |s: Sample| Sample { italic: true, ..s };
    let spills = |s: Sample| Sample { spills: true, ..s };
    let vertical = |s: Sample| Sample {
        mode: VERTICAL,
        ..s
    };
    vec![
        sample("ＭＳ ゴシック", 12, "あいう、漢"),
        sample("Segoe UI", 24, "AVATAR To"),
        spills(italic(sample("Segoe UI", 24, "Wafj fQ"))),
        italic(sample("Yu Gothic UI", 24, "あいfj")),
        spills(sample("Gabriola", 32, "Qfgjyf")),
        spills(sample("Segoe Script", 24, "fgjQy")),
        sample("Yu Gothic UI", 24, "あ\u{1f600}g\u{1f34e}漢"),
        sample("Segoe UI Emoji", 24, FAMILY),
        vertical(sample("Yu Gothic UI", 24, "あ漢、Ag（ー")),
        vertical(italic(sample("Yu Gothic UI", 24, "あいfj"))),
        spills(vertical(sample("Gabriola", 32, "Qfgjyf"))),
        vertical(sample("Yu Gothic UI", 24, "あ\u{1f600}漢\u{1f34e}")),
    ]
}

struct Bench {
    context: D2D1DeviceContext,
    factory: IDWriteFactory2,
    fonts: FontCatalog,
}

/// 字ごとに見分けの筆を差した行。
struct Row {
    draw: LineDraw,
    brushes: Vec<ID2D1SolidColorBrush>,
    advances: Vec<(f32, f32)>,
}

impl Row {
    fn marked(&self) -> Vec<MarkedGlyph<'_>> {
        self.brushes
            .iter()
            .zip(&self.advances)
            .map(|(brush, &advance)| MarkedGlyph { brush, advance })
            .collect()
    }
}

impl Bench {
    fn new() -> Bench {
        let core = GraphicsCore::new().expect("装置");
        let factory = core
            .dwrite_factory()
            .expect("dwrite")
            .as_interface::<IDWriteFactory2>()
            .clone();
        Bench {
            context: core
                .d2d_device()
                .expect("d2d")
                .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .expect("dc"),
            fonts: FontCatalog::new(&factory).expect("書体の台帳"),
            factory,
        }
    }

    fn dc(&self) -> &ID2D1DeviceContext {
        self.context.as_interface()
    }

    fn row(&self, s: &Sample, compose: ComposeMode) -> Row {
        assert!(
            self.fonts.family_for(&[s.font.to_string()]).is_some(),
            "書体 {} がこの機械に無い",
            s.font
        );
        let mut font = ResolvedFont::resolve(&live_diff_model_font(Some(s.font), Some(s.px)));
        font.looks.default.italic = s.italic;
        let format = text_format(&self.factory, &self.fonts.pick(&font), s.mode).expect("書式");
        let vertical = s.mode != HORIZONTAL;
        let wide = HSTRING::from(s.text);
        let length = wide.len() as u32;
        let size = if vertical {
            (40.0, 400.0)
        } else {
            (400.0, 40.0)
        };
        // SAFETY: 呼び出しの間だけ借りる文字列と、生きている書式から行を作るだけ。
        let layout = unsafe {
            self.factory
                .CreateTextLayout(wide.as_ptr(), length, &format, size.0, size.1)
        }
        .expect("行");
        let text_brush = self
            .context
            .create_solid_color_brush(&brush_color(INK, compose))
            .expect("筆");
        let before = text_points(&layout, length).expect("差す前の点");
        let inline = |at: u32| {
            let (point, origin) = (before[at as usize], ORIGIN);
            if vertical {
                point.y + origin.y
            } else {
                point.x + origin.x
            }
        };
        let (mut brushes, mut advances) = (Vec::new(), Vec::new());
        let mut start = 0;
        for text in clusters(s.text) {
            let length = text.encode_utf16().count() as u32;
            let brush = self
                .context
                .create_solid_color_brush(&brush_color(INK, compose))
                .expect("見分けの筆")
                .as_interface::<ID2D1SolidColorBrush>()
                .clone();
            let range = DWRITE_TEXT_RANGE {
                startPosition: start,
                length,
            };
            // SAFETY: 生きている行の区間へ生きている筆を差す。
            unsafe { layout.SetDrawingEffect(&brush, range) }
                .ok()
                .expect("筆を差す");
            brushes.push(brush);
            advances.push((inline(start), inline(start + length)));
            start += length;
        }
        let after = text_points(&layout, length).expect("差した後の点");
        Row {
            draw: LineDraw {
                origin: ORIGIN,
                layout,
                text_brush,
                bands: Vec::new(),
                strokes: Vec::new(),
                markers: Vec::new(),
                marks: Vec::new(),
                shift: MarkShift::new(&before, &after, vertical),
            },
            brushes,
            advances,
        }
    }

    fn inks(&self, row: &Row, k: f32) -> Vec<GlyphInk> {
        let marks: Vec<_> = row.brushes.iter().collect();
        let draw = &row.draw;
        let origin = (draw.origin.x, draw.origin.y);
        let (dc, factory) = (self.dc(), &self.factory);
        glyph_inks(
            dc,
            factory,
            &draw.layout,
            k,
            origin,
            &draw.shift,
            &marks,
            &mut plain,
        )
        .expect("測れる")
        .0
    }

    /// 字 `glyph` だけを、行を焼くときの受け手で描いた画素。
    fn glyph_pixels(&self, row: &Row, glyph: usize, k: f32, compose: ComposeMode) -> Vec<u8> {
        let dc = self.dc();
        let world = Matrix3x2 {
            m11: k,
            m22: k,
            ..Matrix3x2::identity()
        };
        let color = match compose {
            ComposeMode::U8 => ColorPath::Direct,
            ComposeMode::F16 => ColorPath::Art,
        };
        prepare_dc(dc, compose);
        draw_offscreen_in(dc, SIZE, compose, || {
            let mut target = None;
            // SAFETY: 描いている最中の DC の的を局所の値へ写し、変換を置くだけ。
            unsafe {
                dc.GetTarget(&mut target);
                dc.SetTransform(&world);
            }
            let target: ID2D1Bitmap1 = target.expect("的").cast().expect("的の絵");
            let marked: Vec<_> = row
                .brushes
                .iter()
                .enumerate()
                .map(|(i, brush)| {
                    let to = if i == glyph {
                        GlyphTarget::Picture(&target)
                    } else {
                        GlyphTarget::Skip
                    };
                    (brush, to)
                })
                .collect();
            draw_layout_split_at(
                dc,
                &self.factory,
                &target,
                SIZE,
                &row.draw.layout,
                row.draw.origin,
                row.draw.text_brush.as_interface(),
                world,
                color,
                &marked,
                &row.draw.shift,
                None,
            )
            .expect("字を描く");
        })
    }
}

const INK: ColorF = ColorF {
    r: 0.5,
    g: 0.4,
    b: 0.3,
    a: 1.0,
};

/// インクのある画素の外接矩形（無ければ `None`）。
fn ink_rect(pixels: &[u8]) -> Option<PxRect> {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, p)| p[3] != 0)
        .map(|(i, _)| ((i as u32 % SIZE.0) as i32, (i as u32 / SIZE.0) as i32))
        .fold(None, |had: Option<PxRect>, (x, y)| {
            let had = had.unwrap_or(rect(x, y, x, y));
            Some(rect(
                had.left.min(x),
                had.top.min(y),
                had.right.max(x + 1),
                had.bottom.max(y + 1),
            ))
        })
}

/// 枠とインクは字形の種類に依らない。
fn plain(_: &IDWriteFontFace, _: u16) -> GlyphClass {
    GlyphClass::Plain
}

/// 行を焼くときの受け手で 1 字ずつ描いたインクが、どの字でもその字の枠に入り、測ったインクは描いたインクから離れない。
#[test]
#[ignore = "real GPU"]
fn the_drawn_ink_of_every_glyph_stays_inside_its_cell() {
    let bench = Bench::new();
    let range = rect(0, 0, SIZE.0 as i32, SIZE.1 as i32);
    let mut failed = Vec::new();
    for s in samples() {
        let mut spilled = 0;
        for compose in [ComposeMode::U8, ComposeMode::F16] {
            let row = bench.row(&s, compose);
            for k in [1.0, 1.25, 1.5] {
                let (pictures, _) = glyph_pictures(
                    bench.dc(),
                    &bench.factory,
                    &row.draw,
                    k,
                    range,
                    s.mode,
                    &row.marked(),
                    &mut plain,
                )
                .expect("枠を測る");
                let inks = bench.inks(&row, k);
                for (i, text) in clusters(s.text).enumerate() {
                    let what = format!(
                        "{} {}px 斜体={} {:?} {compose:?} k={k} {i} 番目の {text}",
                        s.font, s.px, s.italic, s.mode
                    );
                    let Some(ink) = ink_rect(&bench.glyph_pixels(&row, i, k, compose)) else {
                        assert!(text.trim().is_empty(), "{what}: インクが出る");
                        continue;
                    };
                    let cell = pictures[i].cell;
                    let bounds = inks[i].bounds.expect("測ったインク");
                    let (ink, cell, measured) = match s.mode {
                        HORIZONTAL => (
                            (ink.left, ink.right),
                            (cell.left, cell.right),
                            (bounds.left, bounds.right),
                        ),
                        _ => (
                            (ink.top, ink.bottom),
                            (cell.top, cell.bottom),
                            (bounds.top, bounds.bottom),
                        ),
                    };
                    let loose = (ink.0 as f32 - measured.0).max(measured.1 - ink.1 as f32);
                    if inks[i].color_em == 0.0 && loose > LOOSEST {
                        failed.push(format!(
                            "{what}: 測り {measured:?} がインク {ink:?} より {loose} 広い"
                        ));
                    }
                    if ink.0 < cell.0 || ink.1 > cell.1 {
                        failed.push(format!("{what}: インク {ink:?} が枠 {cell:?} を出る"));
                    }
                    let (start, end) = row.advances[i];
                    let outside = (ink.0 as f32) < (start * k).floor() - 1.0
                        || ink.1 as f32 > (end * k).ceil() + 1.0;
                    spilled += usize::from(outside);
                }
            }
        }
        if s.spills {
            assert!(
                spilled > 0,
                "前提: {} {} のインクが送りの幅を出る",
                s.font,
                s.text
            );
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 色つきの字形を持つ顔の字だけに、字の大きさが返る。
#[test]
fn only_glyphs_of_a_color_face_report_their_size() {
    let bench = Bench::new();
    let row = bench.row(&sample("Yu Gothic UI", 24, "あ\u{1f600}"), ComposeMode::U8);
    let inks = bench.inks(&row, 1.0);
    let sizes: Vec<_> = inks.iter().map(|ink| ink.color_em).collect();
    assert_eq!(sizes[0], 0.0, "{sizes:?}");
    assert!(sizes[1] > 0.0, "{sizes:?}");
}

/// 描く範囲は、運んだ字の枠の外接矩形を外向きに丸めて 1 物理ピクセル広げた分だけ広がり、振れの大きさに頭打ちが無い。
#[test]
fn the_drawn_range_reaches_every_corner_of_the_carried_cell() {
    let line = rect(10, 100, 210, 140);
    let cell = rect(50, 100, 90, 140);
    let center = Vector2 { x: 70.0, y: 120.0 };
    // 40 の枠を 45 度回すと、対角の半分 28.28 だけ中心から届く。
    let turned = Matrix3x2::rotation_around(45.0, center);
    for (to, want) in [
        (Matrix3x2::identity(), rect(10, 99, 210, 141)),
        (
            Matrix3x2::translation(0.0, -300.0),
            rect(10, -201, 210, 140),
        ),
        (Matrix3x2::translation(500.0, 7.0), rect(10, 100, 591, 148)),
        (Matrix3x2::translation(-60.0, 0.0), rect(-11, 99, 210, 141)),
        (turned, rect(10, 90, 210, 150)),
        (
            turned * Matrix3x2::translation(-40.5, -30.5),
            rect(0, 60, 210, 140),
        ),
    ] {
        assert_eq!(reach(line, cell, &to), want, "{to:?}");
    }
}

/// 測れなければ記録を 1 行残して失敗を返し、DC の変換は元のまま。次の測りは通る。
#[test]
fn a_failed_measurement_is_logged_and_returned() {
    let bench = Bench::new();
    let row = bench.row(&sample("Yu Gothic UI", 24, "あい"), ComposeMode::U8);
    let range = rect(0, 0, SIZE.0 as i32, SIZE.1 as i32);
    let kept = Matrix3x2::translation(3.0, 4.0);
    // SAFETY: 生きている DC の変換を置くだけ。
    unsafe { bench.dc().SetTransform(&kept) };
    let measure = || {
        let marked = row.marked();
        let (dc, factory) = (bench.dc(), &bench.factory);
        log_capture_kit::count_levels(|| {
            glyph_pictures(
                dc, factory, &row.draw, 1.0, range, HORIZONTAL, &marked, &mut plain,
            )
        })
    };
    FAIL_MEASURING.set(true);
    let (failed, counts) = measure();
    FAIL_MEASURING.set(false);
    assert!(
        matches!(failed, Err(TextLayerError::Device { .. })),
        "失敗を返す"
    );
    assert_eq!(counts.error, 1, "error! は 1 行");
    let (measured, counts) = measure();
    assert_eq!(measured.expect("次は測れる").0.len(), 2);
    assert_eq!(counts.error, 0);
    let mut now = Matrix3x2::identity();
    // SAFETY: 生きている DC の変換を局所の値へ写すだけ。
    unsafe { bench.dc().GetTransform(&mut now) };
    assert_eq!(now, kept, "DC の変換を戻す");
}
