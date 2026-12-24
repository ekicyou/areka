//! 受け手へ直に渡した行が、覚えた字の絵の有り無しで 1 バイトも違わない検査（重なり・帯・切り替わりの両側・実 GPU）。

use super::*;
use crate::viewbox_draw::glyphs::{GlyphTarget, draw_layout_split_at};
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

/// 行の全部を太字か斜体にする。
fn dress(layout: &IDWriteTextLayout, (bold, italic): (bool, bool)) {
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
}

/// 行の `from` から `length` の字を `brush` で描く。
fn tint(layout: &IDWriteTextLayout, from: u32, length: u32, brush: &ID2D1SolidColorBrush) {
    let at = DWRITE_TEXT_RANGE {
        startPosition: from,
        length,
    };
    // SAFETY: 生きている行の区間へ、生きている筆を付けるだけ。
    let set = unsafe { layout.SetDrawingEffect(brush, at) };
    set.ok().expect("効果");
}

/// 覚えた後の（前の手順で描いた色つきの字形, 置いた絵）。`U8` と `F16` の順。
type Fell = [(u64, u64); 2];

/// 並び 1 つの見本: 書体・文字・字間・帯・横書きと縦書きの数。
type Laid = (&'static str, &'static str, f32, Under, [Fell; 2]);

impl Bench {
    /// 並び 1 つの、拡大率ごとの数。
    fn laid(
        &self,
        (font, text, spacing, under): (&str, &str, f32, Under),
        vertical: bool,
        paint_tree: bool,
    ) -> [Fell; 4] {
        let layout = self.spaced(font, text, vertical, spacing);
        let mut nth = 0;
        SCALES.map(|k| {
            nth += 1;
            MODES.map(|mode| {
                let page = Page::new(size_of(vertical), k, TILES[(nth - 1) % 2], mode);
                let line = Line {
                    layout: layout.clone(),
                    at: page.at(START),
                    under,
                    vertical,
                    paint_tree,
                };
                let what =
                    format!("{font} {text} {spacing} {under:?} 縦書き={vertical} k={k} {mode:?}");
                self.counted(&what, page, &line)
            })
        })
    }
}

fn compare_laid(samples: &[Laid], paint_tree: bool) {
    let b = Bench::new();
    for (font, text, spacing, under, counts) in samples {
        for (vertical, want) in [(HORIZONTAL, counts[0]), (VERTICAL, counts[1])] {
            let got = b.laid((font, text, *spacing, *under), vertical, paint_tree);
            let what = format!("{font} {text} {spacing} {under:?} 縦書き={vertical}");
            assert_eq!(got, [want; 4], "{what}: 拡大率ごと");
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
            (GOTHIC, two, 0.0, band(-1.0, 1.5), [[(0, 1); 2]; 2]),
            (
                EMOJI_FONT,
                EMOJI,
                0.0,
                dark,
                [[(3, 0), (0, 3)], WHOLE_IN_F16[1]],
            ),
            (EMOJI_FONT, FAMILY, 0.0, dark, WHOLE_IN_F16),
            (EMOJI_FONT, EMOJI, -10.0, bright, WHOLE_IN_F16),
            (GOTHIC, "■\u{1f600}■", -10.0, Bare, [[(0, 1); 2]; 2]),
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
    // 縦書きの `U8` の 2 つ目の絵文字は、等倍・125%・150% で 1 つ目の絵文字にも重なる。
    let (b, both) = (Bench::new(), [(0, 2); 2]);
    let first = [(1, 1), (0, 2)];
    for (vertical, want) in [
        (HORIZONTAL, [both; 4]),
        (VERTICAL, [first, first, first, both]),
    ] {
        let got = b.laid((GOTHIC, "\u{1f600}■\u{1f600}", -10.0, Bare), vertical, true);
        assert_eq!(got, want, "縦書き={vertical}: 拡大率ごと");
    }
}

/// 塗りの木を頼まない COLR の層でも、並び・重なり・帯の画素が変わらない。単色の字に重なる絵文字は直に描く。
#[test]
fn lines_of_color_layers_keep_their_pixels() {
    compare_laid(
        &[
            (EMOJI_FONT, EMOJI, 0.0, Bare, [[(0, 3); 2], [(0, 1); 2]]),
            (EMOJI_FONT, FAMILY, 0.0, Bare, [[(0, 1); 2]; 2]),
            ("MS Gothic", EMOJI, -10.0, Bare, ONLY_FIRST),
            ("MS Gothic", "あ\u{1f600}い", 0.0, all_over(0), ONLY_F16),
            // 縦書きの `U8` の絵文字は、前の字に重なる。
            (
                "MS Gothic",
                "あ\u{1f600}い",
                0.0,
                Bare,
                [[(0, 1); 2], ONLY_F16[1]],
            ),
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

/// 互いに離れた絵文字の走りは、始めの 1 つが単色の字に重なっても、字形 1 つずつの絵で置く。COLR の層なら直に描く。
#[test]
fn a_run_of_emoji_apart_from_each_other_is_placed_over_text() {
    let b = Bench::new();
    let layout = b.spaced("MS Gothic", "█\u{1f308}\u{1f308}", HORIZONTAL, 0.0);
    let wide: IDWriteTextLayout1 = layout.cast().expect("字間を持てる行");
    let first = DWRITE_TEXT_RANGE {
        startPosition: 0,
        length: 1,
    };
    // SAFETY: 生きている行の字間を替えるだけ。
    let set = unsafe { wide.SetCharacterSpacing(0.0, -10.0, 0.0, first) };
    set.ok().expect("字間");
    for (k, (paint_tree, want)) in SCALES
        .into_iter()
        .flat_map(|k| [(true, (0, 2)), (false, (2, 0))].map(|how| (k, how)))
    {
        let page = Page::new(size_of(HORIZONTAL), k, TILES[0], ComposeMode::U8);
        let line = Line {
            layout: layout.clone(),
            at: page.at(START),
            under: Bare,
            vertical: HORIZONTAL,
            paint_tree,
        };
        let what = format!("k={k} 塗りの木={paint_tree}");
        assert_eq!(b.line(page, &line, None).1, 2, "{what}: 走りの数");
        assert_eq!(b.counted(&what, page, &line), want, "{what}");
    }
}

/// 較正: COLR の層の字形 1 つと、中で字形が重なる走りの絵は、単色の字の上に置くと画素が違う。
#[test]
fn color_layers_and_overlapping_glyphs_placed_on_text_change_pixels() {
    let b = Bench::new();
    for (font, text, paint_tree) in [
        ("MS Gothic", "█\u{1fae7}", false),
        (
            EMOJI_FONT,
            "█\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            true,
        ),
    ] {
        let layout = b.spaced(font, text, VERTICAL, -10.0);
        // 重ねる計算の丸めの違いなので、位置によっては違わない。全部をつなげて比べる。
        let lines: Vec<_> = SCALES
            .into_iter()
            .flat_map(|k| [0.0, 0.25].map(|f| (k, f)))
            .map(|(k, f)| {
                let page = Page::new(size_of(VERTICAL), k, TILES[0], ComposeMode::U8);
                let line = Line {
                    layout: layout.clone(),
                    at: page.at((START.0 + f, START.1 + f)),
                    under: Bare,
                    vertical: VERTICAL,
                    paint_tree,
                };
                (page, line)
            })
            .collect();
        let (w, h) = size_of(VERTICAL);
        differs(text, (w, h * lines.len() as u32), ComposeMode::U8, || {
            let want = lines.iter().map(|(page, l)| b.line(*page, l, None).0);
            let got = lines.iter().map(|(page, l)| {
                let place = Place::new();
                place.store.borrow_mut().fault = Fault::IgnoreInk;
                let got = b.line(*page, l, Some(&place)).0;
                assert_eq!(place.counts().1, 1, "{text}: 絵を 1 枚置く");
                got
            });
            [
                want.collect::<Vec<_>>().concat(),
                got.collect::<Vec<_>>().concat(),
            ]
        });
    }
}

/// 単色の字と同じ画素に重なる絵文字 1 つも、覚えた絵で描いて画素が変わらない。
///
/// 落ち着いた行と、後ろの字が途中の行の残りの絵で見る。較正: 覚えた絵の、重なる 1 画素の 1 色を 1 段だけ変えると違う。
#[test]
fn an_emoji_sharing_pixels_with_text_is_placed_and_keeps_its_pixels() {
    let b = Bench::new();
    let (clear, mark) = (b.brush([0.0; 4]), b.brush([0.3, 0.6, 0.9, 1.0]));
    let colors = [
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0, 1.0],
        [0.9, 0.3, 0.1, 1.0],
        [0.2, 0.7, 0.4, 0.5],
    ]
    .map(|c| b.brush(c));
    let looks = [(false, false), (true, false), (false, true), (true, true)];
    let texts = ["█\u{1f600}い", "龍\u{1f34e}い", "愛\u{1f308}い"];
    let sides = [HORIZONTAL, VERTICAL].map(|v| SCALES.map(|k| (v, k)));
    for (i, (vertical, k)) in sides.into_iter().flatten().enumerate() {
        for (j, look) in looks.into_iter().enumerate() {
            let (font, text) = (
                ["MS Gothic", "Yu Gothic UI"][(i + j) % 2],
                texts[(i + j) % 3],
            );
            let page = Page::new(size_of(vertical), k, TILES[j % 2], ComposeMode::U8);
            let row = |before| {
                let spacing = if vertical { 0.0 } else { -10.0 };
                let layout = b.spaced(font, text, vertical, spacing);
                dress(&layout, look);
                tint(&layout, 0, 1, before);
                tint(&layout, 3, 1, &mark);
                layout
            };
            let home = page.at(START);
            let shot = |layout: &IDWriteTextLayout, v, fading: bool, place: Option<&Place>| {
                let at = match vertical {
                    true => Vector2 { y: v, ..home },
                    false => Vector2 { x: v, ..home },
                };
                let (reuse, color) = (place.and_then(|p| p.reuse(&[])), ColorPath::Direct);
                let drawn = b.paint(page, |p| {
                    let (dc, row, size) = (&p.dc, &p.row, page.size);
                    let (brush, world, dwrite) = (&p.brush, p.world, &b.factory);
                    if !fading {
                        return draw_layout_as(
                            dc, dwrite, row, size, layout, at, brush, world, color, reuse,
                        );
                    }
                    let (marks, shift) = ([(&mark, GlyphTarget::Skip)], MarkShift::default());
                    draw_layout_split_at(
                        dc, dwrite, row, size, layout, at, brush, world, color, &marks, &shift,
                        reuse,
                    )
                    .map(drop)
                });
                drawn.1.expect("行");
                drawn.0
            };
            let (alone, rows) = (row(&clear), colors.each_ref().map(row));
            let from = if vertical { home.y } else { home.x };
            let found = switches(from, 0.25 / k, |v| shot(&alone, v, true, None));
            for v in found.iter().flat_map(|v| [v.next_down(), *v]) {
                let emoji = shot(&alone, v, true, None);
                for ((c, layout), fading) in rows
                    .iter()
                    .enumerate()
                    .flat_map(|row| [false, true].map(|fading| (row, fading)))
                {
                    let what = format!(
                        "{font} {text} {look:?} 縦書き={vertical} k={k} {v:?} 色 {c} 途中={fading}"
                    );
                    let (want, place) = (shot(layout, v, fading, None), Place::new());
                    KEYS.set(Some((place.pictures.layer(), Vec::new())));
                    let first = shot(layout, v, fading, Some(&place));
                    let keys = KEYS.take().expect("鍵").1;
                    assert_eq!(place.counts(), (1, 1), "{what}: 焼いて置く");
                    let again = shot(layout, v, fading, Some(&place));
                    assert_eq!(place.counts(), (1, 2), "{what}: 覚えた絵を置く");
                    for got in [&first, &again] {
                        same_pixels(&what, page.size, page.mode, &want, got);
                    }
                    if !fading {
                        continue;
                    }
                    // 半透明の所で前の字の有り無しが見えれば、同じ画素に両方のインクが在る。
                    let px = |raw: &[u8], i: usize| {
                        <[u8; 4]>::try_from(&raw[4 * i..][..4]).expect("4 バイト")
                    };
                    let shared = (0..want.len() / 4).find(|i| {
                        let e = px(&emoji, *i);
                        (1..255).contains(&e[3]) && e[1] > 0 && e != px(&want, *i)
                    });
                    let shared = shared.unwrap_or_else(|| panic!("{what}: 画素が重ならない"));
                    if v != found[0] {
                        continue;
                    }
                    let mut changed = px(&emoji, shared);
                    changed[1] -= 1;
                    b.repaint(&place, &keys, shared as u32, page.size.0, changed);
                    let got = shot(layout, v, fading, Some(&place));
                    let apart = want.iter().zip(&got).filter(|(a, b)| a != b).count();
                    assert_eq!(apart, 1, "{what}: 較正");
                }
            }
        }
    }
}

impl Bench {
    /// 覚えた絵の、幅 `wide` の的の `nth` 番目の画素に当たる所を `px` に替える。
    fn repaint(&self, place: &Place, keys: &[GlyphKey], nth: u32, wide: u32, px: [u8; 4]) {
        let kept = keys.iter().find_map(|key| match place.pictures.glyph(key) {
            Some(GlyphKind::Color { cut, bitmap }) => bitmap.map(|bitmap| (cut, bitmap)),
            _ => None,
        });
        let (cut, bitmap) = kept.expect("覚えた絵");
        let to = D2D_POINT_2U {
            x: nth % wide - cut.left as u32,
            y: nth / wide - cut.top as u32,
        };
        let size = D2D_SIZE_U {
            width: 1,
            height: 1,
        };
        let dc: &ID2D1DeviceContext = self.context.as_interface();
        // SAFETY: 呼び出しの間生きている 4 バイトから 1 画素の絵を作り、的でない絵へ写す。
        unsafe {
            let one = dc.CreateBitmap(
                size,
                Some(px.as_ptr().cast()),
                4,
                &target_props(ComposeMode::U8),
            );
            let copied = bitmap.CopyFromBitmap(Some(&to), &one.expect("1 画素の絵"), None);
            copied.ok().expect("写す");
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
        ("MS Gothic", "あ\u{1f600}漢", VERTICAL, [(0, 1); 2]),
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
            dress(&layout, (bold, italic));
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
                    (own.clear_of(far(page.size), false).ok(), rects(&own))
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
            (p.clear_of(far(page.size), false).ok(), rects(p))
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
