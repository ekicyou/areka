//! 色つきの字形の鍵の材料（顔の同一性・色つきかの問い合わせ・2 つの道の変換と原点）の使い捨ての測り（実 GPU）。

use super::ink::SAMPLES;
use super::probes::{Axis, TALKS, by_position, mode_name};
use super::*;

use std::collections::{BTreeMap, BTreeSet};

use crate::bindings_font_face4::{IDWriteFontFace4, IDWriteFontFace4_Vtbl};
use crate::canvas::{ContentCanvas, ResidentContent};
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::layout::{PositionedLine, VisibleWindow, WrapPlan};
use crate::look::{StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::{TextItem, TextLayerConfig};
use crate::viewbox::{GlyphPose, LineFade, LineGlyphFade, PosedGlyph, collect_lines};
use crate::viewbox_draw::ViewboxExecutor;
use crate::viewbox_draw::record::LineInput;
use crate::viewbox_draw::render::LineDraw;
use crate::viewbox_draw::test_support::{Rig, layout_frame, live_diff_model_font, table_with};
use crate::writing::WritingMode;
use areka_sakura::cluster::clusters;

const FONTS: [&str; 3] = ["MS Gothic", "Yu Gothic UI", EMOJI_FONT];
const IMAGE: (u32, u32) = (300, 200);

fn face_id(unit: &Unit) -> usize {
    let face = unit.face.as_ref().expect("顔");
    face.cast::<IUnknown>().expect("同一性").as_raw() as usize
}

/// 描かずに、変換と色の分けだけを聞く描き手。
fn asker(b: &Bench, world: Matrix3x2) -> Painter {
    let row = b.target(DXGI_FORMAT_B8G8R8A8_UNORM, (8, 8));
    Painter::new(&b.dc, &b.factory, &row, &b.brush(ComposeMode::U8), world).expect("描き手")
}

fn has_color(painter: &Painter, unit: &Unit) -> bool {
    let parts = unit.with_run(|run| painter.translate(Vector2::zero(), run, None, unit.mode));
    match parts {
        Err(e) if e.code() == DWRITE_E_NOCOLOR => false,
        parts => parts.map(|_| true).expect("色の分け"),
    }
}

/// 1 つの書体と向きの、行を組む部品。
struct Page {
    font: ResolvedFont,
    writing: WritingMode,
    region: TextRegion,
    metrics: DWriteMetrics,
    styles: StyleTable,
    decorated: Option<crate::look::StyleId>,
}

impl Page {
    fn new(b: &Bench, name: &str, writing: WritingMode, (bold, italic): (bool, bool)) -> Page {
        let model = live_diff_model_font(Some(name), Some(16));
        let font = ResolvedFont::resolve(&model);
        let look = TextLook {
            bold,
            italic,
            ..font.looks.default.clone()
        };
        let (styles, decorated) = match bold || italic {
            true => {
                let (table, id) = table_with(&look, &font.looks.default);
                (table, Some(id))
            }
            false => (StyleTable::default(), None),
        };
        let config = TextLayerConfig::default();
        Page {
            region: TextRegion::resolve(&model, IMAGE, writing),
            metrics: DWriteMetrics::new(&b.factory, &font, writing, &config).expect("送り幅"),
            font,
            writing,
            styles,
            decorated,
        }
    }

    fn lay(
        &self,
        text: &str,
        visible: usize,
    ) -> (Vec<PositionedLine>, ContentCanvas, VisibleWindow) {
        let items: Vec<TextItem> = clusters(text)
            .map(|c| match c {
                "\n" => TextItem::LineBreak { ratio: 1.0 },
                c => TextItem::glyph(c),
            })
            .collect();
        let (lines, mut canvas, window) = layout_frame(
            &items,
            visible,
            &self.region,
            self.writing,
            16.0,
            &self.metrics,
            WrapPlan::CharByChar,
        );
        if let Some(id) = self.decorated {
            for resident in &mut canvas.residents {
                if let ResidentContent::GlyphRun(run) = &mut resident.content {
                    Arc::make_mut(&mut run.glyphs)
                        .iter_mut()
                        .for_each(|g| g.style = id);
                }
            }
        }
        (lines, canvas, window)
    }

    fn draw(
        &self,
        exec: &mut ViewboxExecutor,
        canvas: &ContentCanvas,
        index: usize,
        k: f32,
    ) -> LineDraw {
        let format = exec.ensure_format(&self.font, self.writing).expect("書式");
        exec.line_draw(
            index,
            &canvas.residents[index],
            &format,
            &self.font,
            self.writing,
            &self.styles,
            k,
            0.0,
            None,
        )
        .expect("描きの部品")
        .expect("字のある行")
    }
}

/// 台詞・行・描き手をまたいで届いた顔の物の数を、書体の見た目ごとに数える（届いた顔は持ち続ける）。
#[test]
#[ignore = "real GPU"]
fn the_same_look_delivers_the_same_font_face_object_across_talks() {
    let mut rig = Rig::new();
    let b = Bench::on(rig.core());
    let ask = asker(&b, scaled(1.0, (0.0, 0.0)));
    let mut all: BTreeMap<(bool, bool), BTreeSet<usize>> = BTreeMap::new();
    let mut held = Vec::new();
    for font in FONTS {
        b.require_font(font);
        for style in [(false, false), (true, false), (false, true), (true, true)] {
            let mut seen: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
            let mut runs = 0;
            for writing in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let page = Page::new(&b, font, writing, style);
                for _ in 0..2 {
                    let mut exec = ViewboxExecutor::new(rig.core()).expect("描き手");
                    for text in TALKS.iter().chain(&TALKS) {
                        let count = clusters(text).filter(|c| *c != "\n").count();
                        let (lines, canvas, _) = page.lay(text, count);
                        for (path, fading) in [("settled", false), ("fading", true)] {
                            for (index, line) in lines.iter().enumerate() {
                                if line.glyphs.is_empty() {
                                    continue;
                                }
                                let glyphs = (0..line.glyphs.len())
                                    .map(|i| (i, 1.0 / (i + 2) as f32))
                                    .collect();
                                exec.set_line_fades(match fading {
                                    true => vec![LineGlyphFade {
                                        line: index,
                                        glyphs,
                                        moving: Vec::new(),
                                    }],
                                    false => Vec::new(),
                                });
                                let draw = page.draw(&mut exec, &canvas, index, 1.0);
                                let world = scaled(1.0, (0.0, 0.0));
                                for (_, unit) in runs_of(&draw.layout, draw.origin, world) {
                                    if has_color(&ask, &unit) {
                                        runs += 1;
                                        seen.entry(path).or_default().insert(face_id(&unit));
                                        all.entry(style).or_default().insert(face_id(&unit));
                                        held.push(unit);
                                    }
                                }
                            }
                        }
                        exec.request_clear();
                    }
                    rig.keep(exec);
                }
            }
            let same = seen["settled"] == seen["fading"];
            eprintln!(
                "{font} bold,italic={style:?}: color runs={runs} faces settled={} fading={} same={same}",
                seen["settled"].len(),
                seen["fading"].len(),
            );
        }
    }
    for (style, ids) in &all {
        eprintln!("all fonts bold,italic={style:?}: faces={}", ids.len());
    }
    let distinct: BTreeSet<_> = all.values().flatten().collect();
    eprintln!("all looks: faces={}", distinct.len());
    assert!(
        distinct.len() > 1,
        "違う見た目の顔は別の物として見分けられる"
    );
}

/// 問い合わせる大きさ（ppem）の範囲。
const PPEM: [(u32, u32); 8] = [
    (0, u32::MAX),
    (EM as u32, EM as u32),
    (0, 0),
    (1, 1),
    (16, 16),
    (1, 255),
    (109, 109),
    (1, u32::MAX),
];
/// 書き込み先の始めの値。どの形式の答えとも重ならない。
const UNWRITTEN: i32 = 0x5a5a_5a5a;

/// 顔の全部の字形の番号で、形の問い合わせと色の分けの答えを並べ、食い違いを数える。
#[test]
#[ignore = "real GPU"]
fn glyph_image_formats_and_color_translation_agree_on_every_glyph() {
    let b = Bench::real_gpu();
    let ask = asker(&b, scaled(1.0, (0.0, 0.0)));
    let looks = [
        (EMOJI_FONT, false, false),
        (EMOJI_FONT, true, false),
        (EMOJI_FONT, false, true),
        (EMOJI_FONT, true, true),
        ("MS Gothic", false, false),
        ("Yu Gothic UI", false, false),
        ("Segoe UI Symbol", false, false),
        ("Arial", false, false),
        ("Cambria Math", false, false),
    ];
    let slot = std::mem::offset_of!(IDWriteFontFace4_Vtbl, GetGlyphImageFormats);
    eprintln!("vtable slot per glyph: {}", slot / size_of::<usize>());
    for look in looks {
        b.require_font(look.0);
        let run = b.runs("A", look, false).swap_remove(0).1;
        let face = run.face.as_ref().expect("顔");
        let face: IDWriteFontFace4 = face.cast().expect("字形の形を聞ける顔");
        // SAFETY: 生きている顔の、引数を取らない問い合わせ。
        let whole = unsafe { face.GetGlyphImageFormats2() };
        let (mut known, mut refused) = (0, 0);
        let mut counts = [[0usize; 2]; 2];
        let mut formats_seen: BTreeMap<i32, usize> = BTreeMap::new();
        let (mut wrong, mut by_size) = (Vec::new(), 0);
        for glyph in 0..=u16::MAX {
            let mut out = [UNWRITTEN; PPEM.len()];
            let answers: Vec<i32> = PPEM
                .iter()
                .zip(&mut out)
                // SAFETY: 生きている顔へ番号を聞くだけ。書き込み先は生きている局所の値。
                .map(|(&(low, high), out)| unsafe {
                    face.GetGlyphImageFormats(glyph, low, high, out).0
                })
                .collect();
            // 引数の無い方の口を呼んでいれば、`HRESULT` の所へ書体の形式が返る。
            if answers.iter().any(|a| *a != 0) {
                refused += 1;
                continue;
            }
            assert!(!out.contains(&UNWRITTEN), "書き込み先が書き換わる");
            known += 1;
            let any = out[0];
            *formats_seen.entry(any).or_default() += 1;
            by_size += usize::from(out.iter().any(|o| *o != any));
            let unit = Unit {
                glyphs: vec![glyph],
                advances: vec![EM],
                offsets: Vec::new(),
                ..run.clone()
            };
            let asked = any & COLOR_FORMATS != 0;
            let translated = has_color(&ask, &unit);
            counts[usize::from(asked)][usize::from(translated)] += 1;
            if asked != translated && wrong.len() < 10 {
                wrong.push((glyph, any));
            }
        }
        eprintln!(
            "{look:?}: font_formats={whole:#x} glyphs={known} refused={refused} both_color={} formats_only={} translate_only={} neither={} size_dependent={by_size} formats={formats_seen:x?} wrong={wrong:?}",
            counts[1][1], counts[1][0], counts[0][1], counts[0][0]
        );
        let colored = counts[0][1] + counts[1][1];
        assert_eq!(
            colored > 0,
            whole & COLOR_FORMATS != 0,
            "色つきの書体だけが色を持つ"
        );
    }
}

/// 鍵に入る色つきの字形 1 つ。
struct Found {
    unit: Unit,
    at: Vector2,
    turned: Matrix3x2,
    brush: [u32; 4],
}

impl Found {
    fn transform(&self) -> [f32; 6] {
        let t = &self.turned;
        [t.m11, t.m12, t.m21, t.m22, t.m31, t.m32]
    }

    fn material(&self) -> impl PartialEq + use<> {
        let u = &self.unit;
        let offsets: Vec<_> = u
            .offsets
            .iter()
            .map(|o| (o.advanceOffset.to_bits(), o.ascenderOffset.to_bits()))
            .collect();
        let advances: Vec<_> = u.advances.iter().map(|a| a.to_bits()).collect();
        (
            (face_id(u), u.glyphs.clone(), advances, offsets),
            (u.em.to_bits(), u.sideways.as_bool(), u.bidi, u.mode),
            self.brush,
        )
    }
}

/// 行の色つきの字形を、受け手に届く順に並べる（ずれは受け手と同じ所で戻す）。
fn found(b: &Bench, draw: &LineDraw, world: Matrix3x2) -> Vec<Found> {
    let ask = asker(b, world);
    let color = |brush: &ID2D1SolidColorBrush| {
        // SAFETY: 生きている筆の色を読むだけ。
        let c = unsafe { brush.GetColor() };
        [c.r, c.g, c.b, c.a].map(f32::to_bits)
    };
    let brush = match draw.marks.first() {
        Some(mark) => color(&mark.brush),
        None => color(draw.text_brush.as_interface()),
    };
    let mut out = Vec::new();
    for (origin, run) in runs_of(&draw.layout, draw.origin, world) {
        let origin = origin + draw.shift.at(run.position);
        let turned = ask
            .turned(origin, run.angle, run.sideways.as_bool())
            .expect("向き");
        for i in 0..run.glyphs.len() {
            let (unit, pen) = run.glyph(i);
            if has_color(&ask, &unit) {
                let at = Vector2 {
                    x: origin.x + pen,
                    y: origin.y,
                };
                out.push(Found {
                    unit,
                    at,
                    turned,
                    brush,
                });
            }
        }
    }
    out
}

/// 2 つの道の鍵の違い。
#[derive(Default, Clone, Copy)]
struct Gap {
    glyphs: usize,
    all_bits: usize,
    linear: usize,
    translation: usize,
    origin: usize,
    place: usize,
    fraction: usize,
    material: usize,
    translation_most: f32,
    origin_most: f32,
    device_most: f32,
    pictures: usize,
    pixels: usize,
}

impl Gap {
    fn note(
        &mut self,
        b: &Bench,
        (mode, size, world): (ComposeMode, (u32, u32), Matrix3x2),
        (a, c): (&Found, &Found),
    ) {
        assert_eq!(a.unit.glyphs, c.unit.glyphs, "同じ順に同じ字形が届く");
        let far = |p: &[f32], q: &[f32]| {
            let gaps = p.iter().zip(q).map(|(p, q)| (p - q).abs());
            gaps.fold(0.0f32, f32::max)
        };
        let same = |p: &[f32], q: &[f32]| p.iter().zip(q).all(|(p, q)| p.to_bits() == q.to_bits());
        let (ta, tc) = (a.transform(), c.transform());
        let (oa, oc) = ([a.at.x, a.at.y], [c.at.x, c.at.y]);
        let (da, dc) = (device(&a.turned, a.at), device(&c.turned, c.at));
        let ((wa, fa), (wc, fc)) = (split(da), split(dc));
        self.glyphs += 1;
        self.linear += usize::from(!same(&ta[..4], &tc[..4]));
        self.translation += usize::from(!same(&ta[4..], &tc[4..]));
        self.origin += usize::from(!same(&oa, &oc));
        self.place += usize::from(wa != wc);
        self.fraction += usize::from(fa != fc);
        self.material += usize::from(a.material() != c.material());
        self.translation_most = self.translation_most.max(far(&ta[4..], &tc[4..]));
        self.origin_most = self.origin_most.max(far(&oa, &oc));
        self.device_most = self.device_most.max(far(&[da.x, da.y], &[dc.x, dc.y]));
        if same(&ta, &tc) && same(&oa, &oc) && a.material() == c.material() {
            self.all_bits += 1;
            return;
        }
        let shot = |f: &Found| {
            b.frame(mode, size, world, |p| {
                let brush: ID2D1Brush = p.brush.clone().into();
                assert!(color_unit(p, &f.unit, f.at, &brush, &f.turned));
            })
        };
        let (n, _) = by_position((&shot(a), &shot(c)), mode, size, Axis::X, &[0])[0];
        self.pictures += usize::from(n > 0);
        self.pixels += n;
    }
}

/// 落ち着いた行・フェードの途中・フェードの後で、同じ字形の鍵の材料がビットまで同じかを数える。
#[test]
#[ignore = "real GPU, long"]
fn keys_of_settled_and_fading_rows_are_compared_bit_by_bit() {
    let mut rig = Rig::new();
    let b = Bench::on(rig.core());
    let started = std::time::Instant::now();
    let samples = SAMPLES.map(|(_, text)| text).join("");
    let texts: Vec<&str> = TALKS.iter().copied().chain([samples.as_str()]).collect();
    let mode = ComposeMode::U8;
    for writing in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        for font in FONTS {
            b.require_font(font);
            for k in SCALES {
                let page = Page::new(&b, font, writing, (false, false));
                let mut gaps: BTreeMap<String, Gap> = BTreeMap::new();
                for (n, text) in texts.iter().enumerate() {
                    let kind = if n < TALKS.len() { "talks" } else { "samples" };
                    let mut plain = ViewboxExecutor::new(rig.core()).expect("描き手");
                    let mut faded = ViewboxExecutor::new(rig.core()).expect("描き手");
                    let count = clusters(text).filter(|c| *c != "\n").count();
                    for visible in 1..=count {
                        for moves in [false, true] {
                            compare_step(
                                &b,
                                &page,
                                (&mut plain, &mut faded),
                                (kind, text, visible, moves),
                                (mode, k),
                                &mut gaps,
                            );
                        }
                    }
                    rig.keep(plain);
                    rig.keep(faded);
                }
                for (stage, g) in &gaps {
                    eprintln!(
                        "{} {writing:?} {font} k={k} {stage}: n={} same={} differ: linear={} translation={} origin={} whole={} fraction={} other={} | max translation={} origin={} device={:e} | pictures={} px={}",
                        mode_name(mode),
                        g.glyphs,
                        g.all_bits,
                        g.linear,
                        g.translation,
                        g.origin,
                        g.place,
                        g.fraction,
                        g.material,
                        g.translation_most,
                        g.origin_most,
                        g.device_most,
                        g.pictures,
                        g.pixels
                    );
                    assert!(g.glyphs > 0, "色つきの字形を比べる");
                }
            }
        }
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 見えている字の終わり 3 つが途中の行を、一度も途中の字を持たない描き手の行と比べる。
fn compare_step(
    b: &Bench,
    page: &Page,
    (plain, faded): (&mut ViewboxExecutor, &mut ViewboxExecutor),
    (kind, text, visible, moves): (&str, &str, usize, bool),
    (mode, k): (ComposeMode, f32),
    gaps: &mut BTreeMap<String, Gap>,
) {
    let (lines, canvas, window) = page.lay(text, visible);
    let contract = ScaleContract::new(k, None);
    let size = (
        (IMAGE.0 as f32 * k).ceil() as u32,
        (IMAGE.1 as f32 * k).ceil() as u32,
    );
    let format = faded.ensure_format(&page.font, page.writing).expect("書式");
    let overhangs: Vec<_> = canvas
        .residents
        .iter()
        .enumerate()
        .map(|(i, r)| {
            faded
                .line_overhang(i, r, &format, &page.font, page.writing, &page.styles, k)
                .expect("はみ出し")
        })
        .collect();
    let input = LineInput {
        canvas: &canvas,
        window: &window,
        font: &page.font,
        mode: page.writing,
        contract: &contract,
        size,
        margined: false,
        format: &format,
        overhangs: &overhangs,
        styles: &page.styles,
    };
    let mut start = 0;
    for (index, line) in lines.iter().enumerate() {
        let first = start;
        start += line.glyphs.len();
        let fading: Vec<(usize, f32)> = (first..start)
            .filter(|ordinal| ordinal + 3 >= visible)
            .map(|ordinal| (ordinal - first, 0.25 * (visible - ordinal) as f32))
            .collect();
        let specs = collect_lines(&canvas, k, &overhangs, 0, page.writing, size);
        let Some(mut spec) = specs.into_iter().find(|s| s.index == index) else {
            continue;
        };
        if fading.is_empty() {
            continue;
        }
        let r = spec.range;
        let world = scaled(k, (-r.left as f32, -r.top as f32));
        let row = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
        let settled = found(b, &page.draw(plain, &canvas, index, k), world);
        let pose = GlyphPose {
            offset: (0.0, 0.0),
            tilt: 0.0,
            center: (0.0, 0.0),
        };
        let moving: Vec<PosedGlyph> = fading
            .iter()
            .map(|&(glyph, opacity)| PosedGlyph {
                glyph: glyph as u32,
                opacity,
                pose,
            })
            .collect();
        let (glyphs, moving) = if moves {
            (Vec::new(), moving)
        } else {
            (fading, Vec::new())
        };
        spec.key.set_fade(LineFade::new(&glyphs, &moving));
        faded.set_line_fades(vec![LineGlyphFade {
            line: index,
            glyphs,
            moving,
        }]);
        let draw = page.draw(faded, &canvas, index, k);
        assert!(!draw.marks.is_empty(), "見分けの筆を差した行");
        let during = found(b, &draw, world);
        faded
            .record_fade_line(&spec, &input, None)
            .expect("焼き分けの記録");
        faded.set_line_fades(Vec::new());
        let after = found(b, &page.draw(faded, &canvas, index, k), world);
        for (stage, others) in [("during", &during), ("after", &after)] {
            assert_eq!(settled.len(), others.len(), "同じ数の色つきの字形");
            for pair in settled.iter().zip(others) {
                let gap = gaps.entry(format!("{kind} {stage}")).or_default();
                gap.note(b, (mode, row, world), pair);
            }
        }
    }
}
