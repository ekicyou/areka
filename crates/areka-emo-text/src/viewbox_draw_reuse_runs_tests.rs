//! 受け手へ直に渡した行が、覚えた字の絵の有り無しで 1 バイトも違わない検査（重なり・帯・切り替わりの両側・実 GPU）。

use super::*;
use crate::viewbox_draw::test_support::same_colr_pixels;

const HEART_AND_FACE: &str = "\u{2764}\u{fe0f}\u{1f600}";
/// 帯の色（暗い・明るい・灰）。
const BANDS: [[f32; 4]; 3] = [
    [0.1, 0.15, 0.45, 1.0],
    [1.0, 0.95, 0.7, 1.0],
    [0.5, 0.5, 0.5, 1.0],
];
/// 行の始まりを置く、的の物理ピクセルの所。
const START: (f32, f32) = (20.3, 20.6);

/// 見本の行が収まる的の寸。
fn size_of(vertical: bool) -> (u32, u32) {
    if vertical { (120, 300) } else { (300, 120) }
}

/// 帯の敷き方（行の向きの範囲は、行の始まりからの em の数）。
#[derive(Clone, Copy, Debug)]
enum Under {
    Bare,
    Band { color: usize, from: f32, to: f32 },
}
use Under::{Band, Bare};

const fn all_over(color: usize) -> Under {
    Band {
        color,
        from: -1.0,
        to: 99.0,
    }
}

/// 描く行と、その下の帯。
struct Line {
    layout: IDWriteTextLayout,
    at: Vector2,
    under: Under,
    vertical: bool,
    /// 塗りの木を頼む（偽なら COLR の層で描く）。
    paint_tree: bool,
}

impl Bench {
    /// 字間を `spacing` 広げた行。
    fn spaced(&self, font: &str, text: &str, vertical: bool, spacing: f32) -> IDWriteTextLayout {
        self.layout(EMOJI_FONT, text);
        let mode = match vertical {
            true => WritingMode::VerticalRl,
            false => WritingMode::HorizontalTb,
        };
        let layout = self.layout_in(font, text, mode);
        let wide: IDWriteTextLayout1 = layout.cast().expect("字間を持てる行");
        // SAFETY: 生きている行の字間を替えるだけ。
        let set = unsafe { wide.SetCharacterSpacing(0.0, spacing, 0.0, whole_text()) };
        set.ok().expect("字間");
        layout
    }

    /// 行を描いた生の画素と、受け手に届いた走りの数。
    fn line(&self, page: Page, line: &Line, place: Option<&Place>) -> (Vec<u8>, usize) {
        let band = match line.under {
            Bare => None,
            Band { color, from, to } => {
                let long = |em: f32| em * 24.0 * page.world.m11;
                let (from, to) = (long(from).round() as i32 + 20, long(to).round() as i32 + 20);
                let (w, h) = (page.size.0 as i32, page.size.1 as i32);
                Some((
                    BANDS[color],
                    match line.vertical {
                        true => rect(0, from.max(0), w, to.min(h)),
                        false => rect(from.max(0), 0, to.min(w), h),
                    },
                ))
            }
        };
        let under: Vec<_> = band.iter().map(|(_, r)| *r).collect();
        self.paint_with(page, place.and_then(|p| p.reuse(&under)), |p| {
            if let Some((color, r)) = band {
                let own = Painter::new(&p.dc, &self.factory, &p.row, &self.brush(color), p.world);
                fill(&own.expect("描き手"), r);
            }
            let own = Painter::new(&p.dc, &self.factory, &p.row, &p.brush, p.world);
            let mut own = own.expect("描き手");
            own.reuse = place.and_then(|p| p.reuse(&under));
            own.canvas().expect("錠").color = p.canvas().expect("錠").color;
            if !line.paint_tree {
                own.paint = None;
            }
            RUNS.set(Some(Vec::new()));
            draw_with(&line.layout, Arc::new(own), line.at).expect("行");
            RUNS.take().map_or(0, |runs| runs.len())
        })
    }

    /// 使い回しなし・初めて・覚えた後の画素が一致することを確かめ、覚えた後の
    /// （前の手順で描いた色つきの字形, 置いた絵）を答える。
    fn counted(&self, what: &str, page: Page, line: &Line) -> (u64, u64) {
        let shot = |place: Option<&Place>| self.line(page, line, place).0;
        let place = Place::new();
        for how in ["初めて", "覚えた後"] {
            let what = format!("{what} {how}");
            if line.paint_tree {
                same_pixels(
                    &what,
                    page.size,
                    page.mode,
                    &shot(None),
                    &shot(Some(&place)),
                );
                continue;
            }
            same_colr_pixels(&what, page.size, page.mode, || {
                let place = Place::new();
                if how == "覚えた後" {
                    shot(Some(&place));
                }
                [shot(None), shot(Some(&place))]
            });
            shot(Some(&place));
        }
        let (drawn, placed) = place.counts();
        // 覚えた後の回だけを数える。
        shot(Some(&place));
        let again = place.counts();
        assert_eq!(
            placed,
            2 * (again.1 - placed),
            "{what}: 初めても同じ数を置く"
        );
        (again.0 - drawn, again.1 - placed)
    }
}

fn whole_text() -> DWRITE_TEXT_RANGE {
    DWRITE_TEXT_RANGE {
        startPosition: 0,
        length: 99,
    }
}

/// 覚えた後の（前の手順で描いた色つきの字形, 置いた絵）。`U8` と `F16` の順。
type Fell = [(u64, u64); 2];

/// 並び 1 つの見本: 書体・文字・字間・帯・横書きと縦書きの数。
type Laid = (&'static str, &'static str, f32, Under, [Fell; 2]);

fn compare_laid(samples: &[Laid], paint_tree: bool) {
    let b = Bench::new();
    for (font, text, spacing, under, counts) in samples {
        for (vertical, want) in [(HORIZONTAL, counts[0]), (VERTICAL, counts[1])] {
            let layout = b.spaced(font, text, vertical, *spacing);
            for (i, (k, mode)) in SCALES
                .into_iter()
                .flat_map(|k| MODES.map(|m| (k, m)))
                .enumerate()
            {
                let page = Page::new(size_of(vertical), k, TILES[i / 2 % 2], mode);
                let line = Line {
                    layout: layout.clone(),
                    at: page.at(START),
                    under: *under,
                    vertical,
                    paint_tree,
                };
                let what =
                    format!("{font} {text} {spacing} {under:?} 縦書き={vertical} k={k} {mode:?}");
                let got = b.counted(&what, page, &line);
                assert_eq!(got, want[usize::from(mode == ComposeMode::F16)], "{what}");
            }
        }
    }
}

/// 横書きも縦書きも、`U8` では前の手順、`F16` では置く絵文字 1 つ。
const ONLY_F16: [Fell; 2] = [[(1, 0), (0, 1)]; 2];
/// 初めの字形だけを置き、重なる後ろの 2 つは前の手順で描く。
const ONLY_FIRST: [Fell; 2] = [[(2, 1); 2]; 2];
/// `U8` の帯の上では走り全体が前の手順、`F16` では走り 1 本の絵。
const WHOLE_IN_F16: [Fell; 2] = [[(3, 0), (0, 1)]; 2];

/// 帯の上・帯の縁・帯の外と、詰めて重ねた並びは、覚えを使っても画素が変わらない。
#[test]
fn lines_on_bands_and_with_overlapping_ink_keep_their_pixels() {
    const GOTHIC: &str = "MS Gothic";
    let band = |from, to| Band { color: 0, from, to };
    let (dark, bright) = (all_over(0), all_over(1));
    let (one, two) = ("あ\u{1f600}い", "ああ\u{1f600}い");
    compare_laid(
        &[
            (GOTHIC, one, 0.0, dark, ONLY_F16),
            (GOTHIC, one, 0.0, bright, ONLY_F16),
            (GOTHIC, one, 0.0, all_over(2), ONLY_F16),
            (GOTHIC, one, 0.0, band(1.6, 99.0), ONLY_F16),
            // 縦書きの `U8` の絵文字は、前の字にも重なる。
            (
                GOTHIC,
                two,
                0.0,
                band(-1.0, 1.5),
                [[(0, 1); 2], ONLY_F16[1]],
            ),
            (
                EMOJI_FONT,
                EMOJI,
                0.0,
                dark,
                [[(3, 0), (0, 3)], WHOLE_IN_F16[1]],
            ),
            (EMOJI_FONT, FAMILY, 0.0, dark, WHOLE_IN_F16),
            (EMOJI_FONT, EMOJI, -10.0, bright, WHOLE_IN_F16),
            (GOTHIC, "■\u{1f600}■", -10.0, Bare, ONLY_F16),
            (
                GOTHIC,
                "\u{1f600}■\u{1f600}",
                -10.0,
                Bare,
                [[(1, 1), (0, 2)]; 2],
            ),
            (GOTHIC, EMOJI, -10.0, Bare, ONLY_FIRST),
            (
                "Yu Gothic UI",
                HEART_AND_FACE,
                0.0,
                Bare,
                [[(0, 2); 2], [(1, 1); 2]],
            ),
            (EMOJI_FONT, EMOJI, -10.0, Bare, [[(0, 1); 2]; 2]),
            (
                GOTHIC,
                "\u{1f600}\u{1f308}\u{1f308}",
                -10.0,
                Bare,
                ONLY_FIRST,
            ),
            (
                GOTHIC,
                "■\u{1f308}\u{1f308}",
                -10.0,
                Bare,
                [[(2, 0), (0, 1)]; 2],
            ),
        ],
        true,
    );
}

/// 塗りの木を頼まない COLR の層でも、並び・重なり・帯の画素が変わらない。
#[test]
fn lines_of_color_layers_keep_their_pixels() {
    compare_laid(
        &[
            (EMOJI_FONT, EMOJI, 0.0, Bare, [[(0, 3); 2], [(0, 1); 2]]),
            (EMOJI_FONT, FAMILY, 0.0, Bare, [[(0, 1); 2]; 2]),
            ("MS Gothic", EMOJI, -10.0, Bare, ONLY_FIRST),
            ("MS Gothic", "あ\u{1f600}い", 0.0, all_over(0), ONLY_F16),
            (EMOJI_FONT, EMOJI, -10.0, all_over(1), WHOLE_IN_F16),
        ],
        false,
    );
}

/// 較正: `U8` の帯の上で、中で字形が重なる走りの絵を置くと画素が違う（ほかの重なりでは違わない）。
#[test]
fn a_run_with_overlapping_glyphs_placed_on_a_band_changes_pixels() {
    let b = Bench::new();
    for (text, spacing, vertical, color) in [
        (EMOJI, 0.0, VERTICAL, 0),
        (EMOJI, -10.0, HORIZONTAL, 1),
        (EMOJI, -10.0, VERTICAL, 1),
        (FAMILY, 0.0, HORIZONTAL, 0),
        (FAMILY, 0.0, VERTICAL, 0),
    ] {
        let layout = b.spaced(EMOJI_FONT, text, vertical, spacing);
        for k in SCALES {
            let page = Page::new(size_of(vertical), k, TILES[0], ComposeMode::U8);
            // 重ねる計算の丸めの違いなので、位置によっては違わない。端数の違う 4 か所をつなげて比べる。
            let lines = [0.0, 0.25, 0.5, 0.75].map(|f| Line {
                layout: layout.clone(),
                at: page.at((START.0 + f, START.1 + f)),
                under: all_over(color),
                vertical,
                paint_tree: true,
            });
            let what = format!("{text} {spacing} 縦書き={vertical} k={k}");
            let size = (page.size.0, page.size.1 * lines.len() as u32);
            differs(&what, size, page.mode, || {
                let place = Place::new();
                place.store.borrow_mut().fault = Fault::IgnoreInk;
                let got = lines.each_ref().map(|l| b.line(page, l, Some(&place)).0);
                assert_eq!(place.counts().1, 4, "{what}: 走り 1 本の絵を置く");
                let want = lines.each_ref().map(|l| b.line(page, l, None).0);
                [want.concat(), got.concat()]
            });
        }
    }
}

/// 混ざった走りは前の手順で描き、その後ろの別の走りの絵文字は、インクが離れていれば覚えた絵で描く。
#[test]
fn an_emoji_after_a_mixed_run_is_placed_only_when_apart() {
    let b = Bench::new();
    let effect: ID2D1Brush = b.brush([0.7, 0.3, 0.1, 1.0]).into();
    for (text, spacing, colored_from, runs, want) in [
        ("12\u{1f600}34ああ\u{1f34e}", 0.0, None, 3, (1, 1)),
        ("12\u{1f600}\u{1f34e}", 10.0, Some(4), 2, (1, 1)),
        ("12\u{1f600}\u{1f34e}", -10.0, Some(4), 2, (2, 0)),
    ] {
        let layout = b.spaced(EMOJI_FONT, text, HORIZONTAL, spacing);
        if let Some(from) = colored_from {
            let at = DWRITE_TEXT_RANGE {
                startPosition: from,
                length: 2,
            };
            // SAFETY: 生きている行の区間へ、生きている筆を付けるだけ。
            let set = unsafe { layout.SetDrawingEffect(&effect, at) };
            set.ok().expect("効果");
        }
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = Page::new((420, 120), k, TILES[0], mode);
            let line = Line {
                layout: layout.clone(),
                at: page.at(START),
                under: Bare,
                vertical: HORIZONTAL,
                paint_tree: true,
            };
            let what = format!("{text} {spacing} k={k} {mode:?}");
            assert_eq!(b.line(page, &line, None).1, runs, "{what}: 走りの数");
            assert_eq!(b.counted(&what, page, &line), want, "{what}");
        }
    }
}

/// 字の絵の切り替わる位置と、そのすぐ下でも、行の画素が変わらない。
#[test]
fn lines_on_both_sides_of_a_switch_keep_their_pixels() {
    let b = Bench::new();
    let clear: ID2D1Brush = b.brush([0.0; 4]).into();
    // 縦書きの `U8` の 😀 は、前の字に重なる。
    let samples = [
        ("MS Gothic", "あ\u{1f600}漢", HORIZONTAL, [(0, 1); 2]),
        ("MS Gothic", "あ\u{1f600}漢", VERTICAL, ONLY_F16[1]),
        (EMOJI_FONT, EMOJI, HORIZONTAL, [(0, 3); 2]),
        (EMOJI_FONT, KEYCAPS, VERTICAL, [(0, 2); 2]),
    ];
    for (i, (font, text, vertical, want)) in samples.into_iter().enumerate() {
        let layout = b.spaced(font, text, vertical, 0.0);
        // 単色の字の切り替わりを拾わないよう、絵文字の前後の字を透明にした行で探す。
        let searched = b.spaced(font, text, vertical, 0.0);
        if font != EMOJI_FONT {
            for (from, length) in [(0, 1), (3, 1)] {
                let at = DWRITE_TEXT_RANGE {
                    startPosition: from,
                    length,
                };
                // SAFETY: 生きている行の区間へ、生きている筆を付けるだけ。
                let set = unsafe { searched.SetDrawingEffect(&clear, at) };
                set.ok().expect("効果");
            }
        }
        for (j, k) in SCALES.into_iter().enumerate() {
            let page = |mode| Page::new(size_of(vertical), k, TILES[(i + j) % 2], mode);
            let home = page(ComposeMode::U8).at(START);
            let line = |layout: &IDWriteTextLayout, v| Line {
                layout: layout.clone(),
                at: match vertical {
                    true => Vector2 { y: v, ..home },
                    false => Vector2 { x: v, ..home },
                },
                under: Bare,
                vertical,
                paint_tree: true,
            };
            let from = if vertical { home.y } else { home.x };
            let u8 = page(ComposeMode::U8);
            let found = switches(from, 0.25 / k, |v| b.line(u8, &line(&searched, v), None).0);
            for v in found.iter().flat_map(|v| [v.next_down(), *v]) {
                for (mode, want) in MODES.into_iter().zip(want) {
                    let what = format!("{font} {text} 縦書き={vertical} k={k} {mode:?} {v:?}");
                    assert_eq!(
                        b.counted(&what, page(mode), &line(&layout, v)),
                        want,
                        "{what}"
                    );
                }
            }
        }
    }
}

/// 続きの絵が閉じた所から始めて置けなかった走りの後ろでも、離れた走りだけを置く。
#[test]
fn a_run_after_one_that_could_not_be_placed_keeps_its_pixels() {
    let b = Bench::new();
    let apple = b.emoji(APPLE, false);
    let mut tight = b.emoji(EMOJI, false);
    tight.unit.advances.iter_mut().for_each(|a| *a -= 10.0);
    for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
        let page = page(k, mode);
        let home = page.at((HOME, HOME));
        for (what, gap, unproven, want) in [
            ("大きすぎる走りの隣", 20.0, false, 1),
            ("大きすぎる走りの上", -10.0, false, 0),
            ("確かめていない形式の隣", 20.0, true, 0),
        ] {
            let (place, what) = (Place::new(), format!("{what} k={k} {mode:?}"));
            if unproven {
                let (face, glyph) = (&tight.unit.face, tight.unit.glyphs[1]);
                let ask = || GlyphClass::Unproven;
                place.pictures.class(face, glyph, true, ask);
            } else {
                // 字形 1 つの絵は収まり、走り 1 本の絵は収まらない。
                let single = b.cut(&apple, page, home);
                let bytes = (single.right - single.left) * (single.bottom - single.top) * 4;
                place
                    .store
                    .borrow_mut()
                    .limit_glyphs(bytes as u64 * 3 / 2, 10);
            }
            let next = Vector2 {
                x: home.x + long(&tight) + gap,
                ..home
            };
            for nth in ["初めて", "2 回目"] {
                let what = format!("{what} {nth}");
                let (_, placed) = b.compared(&what, page, &place, &[], |p| {
                    tight.run(p, home);
                    apple.run(p, next);
                });
                assert_eq!(placed, want, "{what}");
            }
        }
    }
}

/// 区切りの左か上に外れた字形は飛ばし、同じ走りの残りの字形は覚えた絵で描く。
#[test]
fn a_run_with_a_glyph_off_the_tile_places_the_others() {
    let b = Bench::new();
    for (text, vertical, others) in [(EMOJI, HORIZONTAL, 2), (KEYCAPS, VERTICAL, 1)] {
        let e = b.emoji(text, vertical);
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = page(k, mode);
            let off = -e.unit.advances[0] * k - 6.0;
            let at = page.at(if vertical { (HOME, off) } else { (off, HOME) });
            let place = Place::new();
            for drawn in [others + 1, 0] {
                let what = format!("{text} k={k} {mode:?} {drawn}");
                let got = b.compared(&what, page, &place, &[], |p| e.run(p, at));
                assert_eq!(got, (drawn, others), "{what}");
            }
        }
    }
}

/// COLR の層でも、字形 1 つの走りの送りは、右から左でも描く所を変えない（鍵に入れなくてよい）。
#[test]
fn the_advance_of_a_lone_glyph_changes_no_pixel_of_color_layers() {
    let b = Bench::new();
    for (bidi, sideways) in [(0, false), (1, false), (0, true), (1, true)] {
        let near = b.call(EMOJI_FONT, FACE, (false, false)).with(|c| {
            (c.bidi, c.sideways, c.paint_tree) = (bidi, sideways, false);
        });
        let far = near.with(|c| c.advances[0] += 7.3);
        let what = format!("bidi={bidi} 寝かせた字={sideways}");
        same_colr_pixels(&what, SHOT, ComposeMode::U8, || {
            let shots = [&near, &far].map(|c| b.shot(c));
            assert!(shots[0].iter().any(|v| *v > 0), "{what}: 字が見える");
            shots
        });
    }
}

/// 覚えたインクは、太字と斜体の字でも、縦書きの混ざった走りでも、読み戻した画素を囲む。
#[test]
fn the_noted_ink_encloses_dressed_text_and_a_vertical_mixed_run() {
    let b = Bench::new();
    let outside = |raw: &[u8], size: (u32, u32), rects: &[PxRect]| {
        let bytes = raw.len() / (size.0 * size.1) as usize;
        let px = <[u8]>::chunks_exact(raw, bytes).enumerate();
        let px = px.filter(|(_, px)| px.iter().any(|v| *v != 0));
        px.filter(|(i, _)| {
            let (x, y) = ((*i as u32 % size.0) as i32, (*i as u32 / size.0) as i32);
            let px = rect(x, y, x + 1, y + 1);
            !rects.iter().any(|r| encloses(*r, px))
        })
        .count()
    };
    let far = |(w, h): (u32, u32)| {
        let (w, h) = (w as i32, h as i32);
        rect(w - 2, h - 2, w, h)
    };
    let looks = [(true, false), (false, true), (true, true)];
    let dressed = ["MS Gothic", "Yu Gothic UI"]
        .into_iter()
        .flat_map(|font| looks.map(|look| (font, "漢\u{1f600}f", look)));
    let plain = (EMOJI_FONT, FLAG_AND_FACE, (false, false));
    for (font, text, (bold, italic)) in dressed.chain([plain]) {
        for vertical in [HORIZONTAL, VERTICAL] {
            let layout = b.spaced(font, text, vertical, 0.0);
            // SAFETY: 生きている行の太さと傾きを替えるだけ。
            unsafe {
                if bold {
                    let set = layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, whole_text());
                    set.ok().expect("太字");
                }
                if italic {
                    let set = layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, whole_text());
                    set.ok().expect("斜体");
                }
            }
            for (k, i) in SCALES.into_iter().flat_map(|k| (0..8).map(move |i| (k, i))) {
                let page = Page::new(size_of(vertical), k, TILES[0], ComposeMode::U8);
                let step = i as f32 / 8.0;
                let at = page.at((START.0 + step, START.1 + step));
                let place = Place::new();
                let (raw, noted) = b.paint_with(page, place.reuse(&[]), |p| {
                    let own = Painter::new(&p.dc, &b.factory, &p.row, &p.brush, p.world);
                    let mut own = own.expect("描き手");
                    own.reuse = place.reuse(&[]);
                    own.canvas().expect("錠").color = ColorPath::Direct;
                    let own = Arc::new(own);
                    draw_with(&layout, Arc::clone(&own), at).expect("行");
                    (own.clear_of(far(page.size)).ok(), rects(&own))
                });
                let what = format!("{font} {text} {bold} {italic} 縦書き={vertical} k={k} {i}");
                let (Some(true), Some(noted)) = noted else {
                    panic!("{what}: 測れる {noted:?}");
                };
                assert_eq!(outside(&raw, page.size, &noted), 0, "{what}: {noted:?}");
            }
        }
    }

    // `F16` では、続きの絵に残る色つきの部分だけを囲む。透明な筆で描くと、その部分だけが見える。
    let (e, clear) = (b.emoji(FLAG_AND_FACE, true), b.brush([0.0; 4]).into());
    for (k, i) in SCALES.into_iter().flat_map(|k| (0..8).map(move |i| (k, i))) {
        let page = Page::new((340, 340), k, TILES[0], ComposeMode::F16);
        let at = page.at((HOME + i as f32 / 8.0, HOME + i as f32 / 8.0));
        let place = Place::new();
        let (_, noted) = b.paint_with(page, place.reuse(&[]), |p| {
            e.draw(p, at);
            (p.clear_of(far(page.size)).ok(), rects(p))
        });
        let (raw, ()) = b.paint(page, |p| e.run_with(p, at, &clear));
        let (Some(true), Some(noted)) = noted else {
            panic!("k={k} {i}: 測れる {noted:?}");
        };
        assert!(
            raw.iter().any(|v| *v != 0),
            "k={k} {i}: 色つきの部分が見える"
        );
        assert_eq!(noted.len(), 1, "k={k} {i}");
        assert_eq!(outside(&raw, page.size, &noted), 0, "k={k} {i}: {noted:?}");
    }
}
