//! 走りの見分け・字形ごとの絵と走り 1 本の絵の選び・走り全体を直に描く戻りの検査（実 GPU）。

use std::cell::Cell;
use std::sync::Arc;

use super::super::super::super::super::draw_with;
use super::*;

const HEART: &str = "\u{2764}\u{fe0f}";
const FLAG_AND_FACE: &str = "\u{1f1ef}\u{1f1f5}\u{1f600}";
const ENCLOSED_APART: &str = "12 \u{1f600} 34";
const RAINBOWS: &str = "\u{1f308}\u{1f308}\u{1f600}";
const HORIZONTAL: bool = false;
const VERTICAL: bool = true;

impl Place {
    /// 描いた色つきの字形と、置いた絵の数。
    fn counts(&self) -> (u64, u64) {
        let store = self.store.borrow();
        (store.glyphs_drawn, store.glyphs_placed)
    }
}

impl Emoji {
    /// 走りを受け手の手順で描く（覚えを渡した描き手なら、置けるときは絵を置く）。
    fn run_with(&self, painter: &Painter, at: Vector2, brush: &ID2D1Brush) {
        let none = std::ptr::null();
        self.unit
            .with_run(|run| painter.glyph_run(at, self.angle, self.unit.mode, run, none, brush))
            .expect("描く");
    }

    fn run(&self, painter: &Painter, at: Vector2) {
        self.run_with(painter, at, &painter.brush.clone().into());
    }

    fn right_to_left(mut self) -> Emoji {
        self.unit.bidi = 1;
        self
    }
}

/// 的の物理ピクセルの `rect` を塗る。
fn fill(painter: &Painter, rect: PxRect) {
    let rect = D2D_RECT_F {
        left: rect.left as f32,
        top: rect.top as f32,
        right: rect.right as f32,
        bottom: rect.bottom as f32,
    };
    // SAFETY: 描いている最中の DC へ生きている筆で塗り、変換を戻す。
    unsafe {
        painter.dc.SetTransform(&Matrix3x2::identity());
        painter.dc.FillRectangle(&rect, &painter.brush);
        painter.dc.SetTransform(&painter.world);
    }
}

impl Bench {
    /// 帯 `under` の上の `draw` の画素が、覚えを渡さない描きと一致することを確かめ、
    /// 増えた数（描いた色つきの字形, 置いた絵）を答える。
    fn compared(
        &self,
        what: &str,
        page: Page,
        place: &Place,
        under: &[PxRect],
        draw: impl Fn(&Painter),
    ) -> (u64, u64) {
        let on_bands = |p: &Painter| {
            under.iter().for_each(|band| fill(p, *band));
            draw(p);
        };
        let before = place.counts();
        let want = self.paint(page, on_bands).0;
        let got = self.paint_with(page, place.reuse(under), on_bands).0;
        assert!(want.iter().any(|v| *v != 0), "{what}: 何か描く");
        same_pixels(what, page.size, page.mode, &want, &got);
        let after = place.counts();
        (after.0 - before.0, after.1 - before.1)
    }
}

/// 初めての回と 2 回目の（描いた色つきの字形, 置いた絵）。
type Counts = [(u64, u64); 2];
/// 行 1 つの見本: 書体・文字・向き・届く走りの数・`U8` と `F16` の数。
type Row = (&'static str, &'static str, bool, usize, [Counts; 2]);

/// 色つきの字形だけの走りは覚えた絵で描き、混ざった走りは分けずに直に描く。どちらも画素は直の描きと同じ。
#[test]
fn a_row_places_its_emoji_runs_and_draws_its_mixed_runs_directly() {
    const ONE: [Counts; 2] = [[(1, 1), (0, 1)]; 2];
    // 縦書きの絵文字は字の枠からはみ出し、すぐ前の単色の字の画素に掛かる（`F16` の単色の字は別の的に在る）。
    const OVER_TEXT: [Counts; 2] = [[(2, 0), (1, 0)], [(1, 1), (0, 1)]];
    const THREE: [Counts; 2] = [[(3, 3), (0, 3)]; 2];
    // 隣と重なる 2 つ目で字形ごとの試しをやめ、3 つの字形を 1 枚に焼く。
    const AS_ONE_PICTURE: [Counts; 2] = [[(5, 1), (0, 1)]; 2];
    const DIRECT: [Counts; 2] = [[(1, 0); 2]; 2];
    let rows: &[Row] = &[
        ("MS Gothic", ENCLOSED, HORIZONTAL, 3, ONE),
        ("MS Gothic", ENCLOSED, VERTICAL, 3, OVER_TEXT),
        ("MS Gothic", ENCLOSED_APART, VERTICAL, 3, ONE),
        ("Yu Gothic UI", ENCLOSED, HORIZONTAL, 3, ONE),
        ("Yu Gothic UI", ENCLOSED, VERTICAL, 3, OVER_TEXT),
        (EMOJI_FONT, HEART, HORIZONTAL, 1, ONE),
        (EMOJI_FONT, HEART, VERTICAL, 1, ONE),
        (EMOJI_FONT, ENCLOSED, HORIZONTAL, 1, DIRECT),
        (EMOJI_FONT, ENCLOSED, VERTICAL, 3, OVER_TEXT),
        (EMOJI_FONT, FLAG_AND_FACE, HORIZONTAL, 1, DIRECT),
        (EMOJI_FONT, FLAG_AND_FACE, VERTICAL, 1, DIRECT),
        (EMOJI_FONT, EMOJI, HORIZONTAL, 1, THREE),
        (EMOJI_FONT, EMOJI, VERTICAL, 1, AS_ONE_PICTURE),
        (EMOJI_FONT, FAMILY, HORIZONTAL, 1, AS_ONE_PICTURE),
        (EMOJI_FONT, SPACED, HORIZONTAL, 1, [[(2, 2), (0, 2)]; 2]),
        ("MS Gothic", EMOJI, HORIZONTAL, 3, THREE),
        ("Yu Gothic UI", EMOJI, HORIZONTAL, 3, THREE),
        ("MS Gothic", RAINBOWS, HORIZONTAL, 2, THREE),
    ];
    let b = Bench::new();
    for (font, text, vertical, runs, counts) in rows {
        let writing = match *vertical {
            true => WritingMode::VerticalRl,
            false => WritingMode::HorizontalTb,
        };
        let layout = b.layout_in(font, text, writing);
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = Page::new((320, 320), k, TILES[0], mode);
            let (at, place) = (page.at((20.3, 20.6)), Place::new());
            let arrived = Cell::new(None);
            let row = |p: &Painter| {
                let dc: &ID2D1DeviceContext = &p.dc;
                let own = Painter::new(dc, &b.factory, &p.row, &p.brush, p.world);
                let mut own = own.expect("描き手");
                own.reuse = p.reuse.as_ref().and_then(|r| place.reuse(&r.under));
                own.canvas().expect("錠").color = p.canvas().expect("錠").color;
                RUNS.set(Some(Vec::new()));
                draw_with(&layout, Arc::new(own), at).expect("行");
                arrived.set(RUNS.take().map(|r| r.len()));
            };
            let counts = counts[usize::from(mode == ComposeMode::F16)];
            for (nth, want) in counts.into_iter().enumerate() {
                let what = format!("{font} {text} 縦書き={vertical} k={k} {mode:?} {nth}");
                assert_eq!(b.compared(&what, page, &place, &[], row), want, "{what}");
                assert_eq!(arrived.get(), Some(*runs), "{what}: 走りの数");
            }
        }
    }
}

/// 終わりの字形だけが帯に重なる走りは、前の字形の絵も置かずに、走り全体を直に描く。`F16` の字は帯の無い絵へ描く。
#[test]
fn a_run_partly_on_a_band_leaves_no_picture_behind() {
    let b = Bench::new();
    let e = b.emoji(EMOJI, false);
    let back = b.emoji(EMOJI, false).right_to_left();
    for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
        let page = page(k, mode);
        let ends = page.at((HOME + long(&e) * k, HOME));
        // 右から左の走りは字形ごとに試さないので、焼くのは走り 1 本だけ。
        for (what, e, at, u8, f16) in [
            (
                "左から右",
                &e,
                page.at((HOME, HOME)),
                [(9, 0), (3, 0)],
                [(3, 3), (0, 3)],
            ),
            ("右から左", &back, ends, [(6, 0), (3, 0)], [(3, 1), (0, 1)]),
        ] {
            let whole = b.cut(e, page, at);
            let band = PxRect {
                left: whole.right - 8,
                right: whole.right + 40,
                ..whole
            };
            let place = Place::new();
            for (nth, want) in (if mode == ComposeMode::U8 { u8 } else { f16 })
                .into_iter()
                .enumerate()
            {
                let what = format!("{what} k={k} {mode:?} {nth}");
                let got = b.compared(&what, page, &place, &[band], |p| e.run(p, at));
                assert_eq!(got, want, "{what}");
            }
        }
    }
}

/// 前の走りのインクと離れた走りは置き、重なる走りは直に描く。前の走りは、置いた絵でも、混ざった走りでもよい。
#[test]
fn a_run_is_placed_only_apart_from_the_runs_before_it() {
    let b = Bench::new();
    let (face, mixed, apple) = (
        b.emoji(FACE, false),
        b.emoji(MIXED, false),
        b.emoji(APPLE, false),
    );
    for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
        let page = page(k, mode);
        let home = page.at((HOME, HOME));
        for (what, before, gap, want) in [
            ("置いた絵の隣", &face, 10.0, (2, 2)),
            ("置いた絵の上", &face, -10.0, (3, 1)),
            ("混ざった走りの隣", &mixed, 10.0, (2, 1)),
            ("混ざった走りの上", &mixed, -10.0, (3, 0)),
        ] {
            let next = Vector2 {
                x: home.x + long(before) + gap,
                ..home
            };
            let (what, place) = (format!("{what} k={k} {mode:?}"), Place::new());
            let got = b.compared(&what, page, &place, &[], |p| {
                before.run(p, home);
                apple.run(p, next);
            });
            assert_eq!(got, want, "{what}");
        }
    }
}

/// 右から左の走りは、重ならない並びでも字形ごとに分けず、走り 1 本を 1 枚で覚える。
#[test]
fn a_right_to_left_run_is_one_picture() {
    let b = Bench::new();
    for (text, glyphs) in [(FACE, 1), (EMOJI, 3), (SPACED, 2)] {
        let e = b.emoji(text, false).right_to_left();
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = page(k, mode);
            let at = page.at((HOME + long(&e) * k + 0.4, HOME));
            let place = Place::new();
            for want in [(glyphs, 1), (0, 1)] {
                let what = format!("{text} k={k} {mode:?} {want:?}");
                let got = b.compared(&what, page, &place, &[], |p| e.run(p, at));
                assert_eq!(got, want, "{what}");
                assert_eq!(place.held(), 1, "{what}");
            }
        }
    }
}

/// 確かめていない形式の字形が 1 つでも在る走りは、どの字形も焼かずに直に描く。
#[test]
fn one_unproven_glyph_sends_the_whole_run_to_the_direct_draw() {
    let b = Bench::new();
    let e = b.emoji(EMOJI, false);
    for (nth, mode) in (0..e.count()).flat_map(|i| MODES.map(|m| (i, m))) {
        let (page, place) = (page(1.25, mode), Place::new());
        let (face, glyph) = (&e.unit.face, e.unit.glyphs[nth]);
        let ask = || GlyphClass::Unproven;
        place.pictures.class(face, glyph, true, ask);
        let what = format!("{nth} 番 {mode:?}");
        let got = b.compared(&what, page, &place, &[], |p| {
            e.run(p, page.at((HOME, HOME)));
        });
        assert_eq!((got, place.held()), ((3, 0), 0), "{what}");
    }
}

/// 単色でない筆の走りは直に描く。
#[test]
fn a_run_with_a_brush_that_is_not_solid_is_drawn_directly() {
    let b = Bench::new();
    for text in [FACE, EMOJI] {
        let (e, page) = (b.emoji(text, false), page(1.25, ComposeMode::U8));
        let place = Place::new();
        let got = b.compared(text, page, &place, &[], |p| {
            let size = D2D_SIZE_U {
                width: 4,
                height: 4,
            };
            let picture = p.away(|| p.clean_picture(size)).expect("絵");
            // SAFETY: 生きている絵から筆を作るだけ。
            let brush = unsafe { p.dc.CreateBitmapBrush(&picture, None, None) };
            let brush: ID2D1Brush = brush.expect("筆").into();
            e.run_with(p, page.at((HOME, HOME)), &brush);
        });
        let drawn = e.count() as u64;
        assert_eq!((got, place.held()), ((drawn, 0), 0), "{text}");
    }
}

/// 絵を覚えられない字形か、焼く下敷きからはみ出す字形が 1 つでも在れば、走り全体を直に描く。
#[test]
fn a_run_with_a_glyph_that_has_no_picture_is_drawn_directly() {
    let b = Bench::new();
    let e = b.emoji(EMOJI, false);
    for mode in MODES {
        let large = Place::new();
        large.store.borrow_mut().limit_glyphs(100, 10);
        // 下敷きの余りは 60 画素。2 つ目までは収まり、3 つ目がはみ出す。
        let narrow = Page::new((100, 160), 1.25, TILES[0], mode);
        for (what, page, x, place, counts, held) in [
            ("大きすぎる", page(1.25, mode), HOME, large, [4, 3], 1),
            ("はみ出す", narrow, 70.0, Place::new(), [6, 4], 2),
        ] {
            for drawn in counts {
                let what = format!("{what} {mode:?} {drawn}");
                let at = page.at((x, HOME));
                let got = b.compared(&what, page, &place, &[], |p| e.run(p, at));
                assert_eq!((got, place.held()), ((drawn, 0), held), "{what}");
            }
        }
    }
}

/// 後の字形を焼いて前の絵が手放されても、引いた絵を全部置く。
#[test]
fn pictures_released_while_the_run_is_baked_are_still_placed() {
    let b = Bench::new();
    let e = b.emoji(EMOJI, false);
    for (count, mode) in [0, 1].into_iter().flat_map(|c| MODES.map(|m| (c, m))) {
        let (page, place) = (page(1.5, mode), Place::new());
        place.store.borrow_mut().limit_glyphs(u64::MAX, count);
        let what = format!("{count} 件まで {mode:?}");
        let at = page.at((HOME, HOME));
        let got = b.compared(&what, page, &place, &[], |p| e.run(p, at));
        assert_eq!((got, place.held()), ((3, 3), count), "{what}");
    }
}

/// 字形 1 つの走りは、置けなかった後に同じ絵をもう一度は試さない。
#[test]
fn a_lone_glyph_is_tried_once() {
    let b = Bench::new();
    let (e, page) = (b.emoji(FACE, false), page(1.0, ComposeMode::U8));
    let (at, place) = (page.at((HOME, HOME)), Place::new());
    // 1 件も覚えないので、もう一度試せば焼き直しが数に出る。
    place.store.borrow_mut().limit_glyphs(u64::MAX, 0);
    let band = b.cut(&e, page, at);
    let got = b.compared("帯の上", page, &place, &[band], |p| e.run(p, at));
    assert_eq!(got, (2, 0));
}

/// 端数の違うどの位置でも、置いた画素は直の描きと一致する。
#[test]
fn runs_at_every_fraction_match_the_direct_draw() {
    let b = Bench::new();
    for (text, vertical) in [(EMOJI, false), (KEYCAPS, true), (EMOJI, true)] {
        let e = b.emoji(text, vertical);
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = Page::new((320, 320), k, TILES[1], mode);
            for i in 0..16 {
                let along = HOME + i as f32 / 16.0;
                let at = page.at((along, along));
                let (what, place) = (format!("{text} k={k} {mode:?} {i}"), Place::new());
                let (_, placed) = b.compared(&what, page, &place, &[], |p| e.run(p, at));
                assert!(placed > 0, "{what}: 絵を置く");
            }
        }
    }
}

/// 絵を置かないと決めた走りは、的・変換・開いている続きの絵を変えない。
#[test]
fn a_run_that_is_not_placed_leaves_the_painter_as_it_was() {
    let b = Bench::new();
    // 縦書きの走りの変換は、行の変換と違う。
    let (face, digits, emoji) = (
        b.emoji(FACE, true),
        b.emoji(DIGITS, true),
        b.emoji(EMOJI, true),
    );
    for mode in MODES {
        let (page, place) = (page(1.25, mode), Place::new());
        let home = page.at((HOME, HOME));
        for (what, e) in [("単色の走り", &digits), ("前の字に重なる走り", &emoji)] {
            let (_, (before, placed, after)) = b.paint_with(page, place.reuse(&[]), |p| {
                face.run(p, home);
                let state = || {
                    let (mut target, mut now) = (None, Matrix3x2::default());
                    // SAFETY: 描いている最中の DC の的と変換を読むだけ。書き込み先は局所の値。
                    unsafe {
                        p.dc.GetTarget(&mut target);
                        p.dc.GetTransform(&mut now);
                    }
                    (target, now, p.canvas().map(|c| c.art.clone()).ok())
                };
                let before = state();
                let (unit, brush) = (&e.unit, p.brush.clone().into());
                let turned = p.turned(home, e.angle, unit.sideways.as_bool());
                let placed =
                    unit.with_run(|run| p.place_run(home, &turned?, unit.mode, run, &brush));
                (before, placed, state())
            });
            assert_eq!(placed, Ok(false), "{what} {mode:?}");
            assert_eq!(before, after, "{what} {mode:?}");
        }
    }
}

#[path = "viewbox_draw_reuse_runs_tests.rs"]
mod reuse_runs;
