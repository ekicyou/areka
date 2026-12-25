//! 焼いて置いた字形の絵の画素を、直の描きと比べる検査（実 GPU）。

use super::*;

const FACE: &str = "\u{1f600}";
const EMOJI: &str = "\u{1f600}\u{1f34e}\u{1f308}";
const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
const KEYCAPS: &str = "1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}";
const MODES: [ComposeMode; 2] = [ComposeMode::U8, ComposeMode::F16];
/// 区切りの左上の平行移動（区画の角の近くの行と、角から離れた行）。
const TILES: [(f32, f32); 2] = [(-1.0, 1.0), (-701.0, -303.0)];
/// 的の物理ピクセルで、走りの原点を置く所。
const HOME: f32 = 80.0;

/// 行から写し取った色つきの走り 1 本。
struct Emoji {
    angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
    unit: Unit,
}

/// 走りを描く的の寸・行の変換・合成の色空間。
#[derive(Clone, Copy)]
struct Page {
    size: (u32, u32),
    world: Matrix3x2,
    mode: ComposeMode,
}

impl Page {
    fn new(size: (u32, u32), k: f32, (x, y): (f32, f32), mode: ComposeMode) -> Page {
        let world = Matrix3x2 {
            m11: k,
            m22: k,
            m31: x,
            m32: y,
            ..Matrix3x2::identity()
        };
        Page { size, world, mode }
    }

    /// 的の物理ピクセルの `(x, y)` に来る原点。
    fn at(&self, (x, y): (f32, f32)) -> Vector2 {
        Vector2 {
            x: (x - self.world.m31) / self.world.m11,
            y: (y - self.world.m32) / self.world.m11,
        }
    }
}

impl Bench {
    fn emoji(&self, text: &str, vertical: bool) -> Emoji {
        let mode = match vertical {
            true => WritingMode::VerticalRl,
            false => WritingMode::HorizontalTb,
        };
        let layout = self.layout_in(EMOJI_FONT, text, mode);
        RUNS.set(Some(Vec::new()));
        let page = Page::new((8, 8), 1.0, (0.0, 0.0), ComposeMode::U8);
        self.paint(page, |painter| {
            let (dc, row, origin) = (&painter.dc, &painter.row, Vector2::zero());
            let (brush, world) = (&painter.brush, painter.world);
            let color = ColorPath::Direct;
            draw_layout_as(
                dc,
                &self.factory,
                row,
                page.size,
                &layout,
                origin,
                brush,
                world,
                color,
                None,
            )
            .expect("行");
        });
        let mut runs = RUNS.take().expect("集めた走り");
        assert_eq!(runs.len(), 1, "{text}: 1 本の走り");
        let (angle, unit) = runs.remove(0);
        Emoji { angle, unit }
    }

    /// 透明な的へ `draw` で描いた生の画素と、`draw` の答え。
    ///
    /// 描いている最中に panic すると装置の片付けで実行体ごと落ちることがあるので、答えは描き終えてから確かめる。
    fn paint<T>(&self, page: Page, draw: impl FnOnce(&Painter) -> T) -> (Vec<u8>, T) {
        self.paint_with(page, None, draw)
    }

    /// 使い回しの入力を渡した [`Self::paint`]。
    fn paint_with<T>(
        &self,
        page: Page,
        reuse: Option<Reuse>,
        draw: impl FnOnce(&Painter) -> T,
    ) -> (Vec<u8>, T) {
        let dc: &ID2D1DeviceContext = self.context.as_interface();
        prepare_dc(dc, page.mode);
        let mut out = None;
        let raw = draw_offscreen_raw(dc, page.size, page.mode, || {
            let mut row = None;
            // SAFETY: 描いている最中の DC の的を読み、変換を替えるだけ。書き込み先は局所の値。
            unsafe {
                dc.GetTarget(&mut row);
                dc.SetTransform(&page.world);
            }
            let row = row.expect("的").cast().expect("的の絵");
            let (r, g, b, a) = (140.0 / 255.0, 128.0 / 255.0, 116.0 / 255.0, 1.0);
            let c = brush_color(ColorF { r, g, b, a }, page.mode);
            let brush = self.brush([c.r, c.g, c.b, c.a]);
            let painter = Painter::new(dc, &self.factory, &row, &brush, page.world);
            let mut painter = painter.expect("描き手");
            painter.reuse = reuse;
            assert!(painter.paint.is_some(), "塗りの木を頼めない機械");
            painter.canvas().expect("錠").color = match page.mode {
                ComposeMode::U8 => ColorPath::Direct,
                ComposeMode::F16 => ColorPath::Art,
            };
            out = Some(draw(&painter));
            painter.home().expect("続きを閉じる");
        });
        (raw, out.expect("描いた"))
    }
}

impl Emoji {
    fn count(&self) -> usize {
        self.unit.glyphs.len()
    }

    /// 覚えた絵を使わずに走りを描く。
    fn draw(&self, painter: &Painter, at: Vector2) {
        let brush = painter.brush.clone().into();
        let turned = painter.turned(at, self.angle, self.unit.sideways.as_bool());
        let turned = turned.expect("向き");
        self.unit
            .with_run(|run| painter.draw_run(at, &turned, self.unit.mode, run, None, &brush))
            .expect("描く");
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { painter.dc.SetTransform(&painter.world) };
    }

    /// `part` の単位の絵（区切りの寸は `tile`）。
    fn picture(
        &self,
        painter: &Painter,
        pictures: &LayerPictures,
        at: Vector2,
        part: std::ops::Range<usize>,
        tile: (u32, u32),
    ) -> windows_core::Result<Option<GlyphKind>> {
        let (unit, layer) = (&self.unit, pictures.layer());
        let turned = painter.turned(at, self.angle, unit.sideways.as_bool())?;
        let brush = painter.brush.clone().into();
        unit.with_run(|run| {
            let key = painter.unit_key(layer, at, &turned, unit.mode, run, part.clone(), &brush)?;
            painter.unit_picture(pictures, key.expect("鍵"), run, part, &brush, tile)
        })
    }

    /// 走りを `each` 個ずつの字形の単位の絵で描く。絵を置けない単位が在れば偽。
    fn reuse(
        &self,
        painter: &Painter,
        pictures: &LayerPictures,
        at: Vector2,
        each: usize,
        tile: (u32, u32),
    ) -> bool {
        (0..self.count()).step_by(each).all(|start| {
            let kind = self.picture(painter, pictures, at, start..start + each, tile);
            let Ok(Some(GlyphKind::Color { cut, bitmap })) = kind else {
                return false;
            };
            bitmap.is_some_and(|bitmap| painter.place(cut, &bitmap).is_ok())
        })
    }
}

/// 焼いて置いた画素・覚えた絵を置いた画素・大きい下敷きへ焼いて置いた画素が、どれも直の描きと一致する。
///
/// 切り替わりを探す描きが多く、全部の組は数分かかる。`every` が偽なら、見本と倍率の組ごとに平行移動と探す向きを
/// 1 つずつ選ぶ（どの見本も、4 つの倍率で 4 通りを 1 回ずつ通る）。
fn compare_baked(vertical: bool, every: bool) {
    let b = Bench::new();
    let long = |e: &Emoji| e.unit.advances.iter().sum::<f32>();
    // 走りと、1 つの単位の字形の数。字形ごとに分けるのは、インクの重ならない並びだけ。
    let samples: Vec<_> = [FACE, EMOJI, FAMILY]
        .map(|text| (text, b.emoji(text, vertical)))
        .into_iter()
        .map(|(text, e)| (text, e.count(), e))
        .chain([if vertical { KEYCAPS } else { EMOJI }].map(|t| (t, 1, b.emoji(t, vertical))))
        .collect();
    for (s, (text, each, e)) in samples.iter().enumerate() {
        for (i, k) in SCALES.into_iter().enumerate() {
            let along = (HOME * 2.0 + long(e) * k).ceil() as u32;
            let size = if vertical { (160, along) } else { (along, 160) };
            for (t, tile) in TILES.into_iter().enumerate() {
                if !every && t != (s + i) % 2 {
                    continue;
                }
                let page = |mode| Page::new(size, k, tile, mode);
                let u8 = page(ComposeMode::U8);
                let what = format!("{text} {each} 縦書き={vertical} k={k} {tile:?}");
                let direct = |page, at| b.paint(page, |p| e.draw(p, at)).0;
                let home = u8.at((HOME, HOME));
                assert!(colored(&direct(u8, home)) > 50, "{what}: 色つきで出る");
                let near = 1.0 / 1024.0;
                let steps = (0..16).map(|i| i as f32 / 16.0);
                let steps = steps.chain([0.5 - near, 0.5 + near]);
                let mut spots: Vec<_> = steps.map(|f| u8.at((HOME + f, HOME + f))).collect();
                for across in [false, true] {
                    if !every && across != ((s + i / 2) % 2 == 1) {
                        continue;
                    }
                    let spot = |v| match across {
                        true => Vector2 { y: v, ..home },
                        false => Vector2 { x: v, ..home },
                    };
                    let from = if across { home.y } else { home.x };
                    let at = switches(from, 1.0 / k, |v| direct(u8, spot(v)));
                    spots.extend(at.iter().flat_map(|v| [spot(v.next_down()), spot(*v)]));
                }
                for at in spots {
                    for mode in MODES {
                        let (page, what) = (page(mode), format!("{what} {mode:?} {at:?}"));
                        let want = direct(page, at);
                        let (first, larger) = (place(), place());
                        let shot = |pictures, tile| {
                            b.paint(page, |p| e.reuse(p, pictures, at, *each, tile))
                        };
                        let same = |how: &str, (got, placed): (Vec<u8>, bool)| {
                            assert!(placed, "{what} {how}: 絵を置く");
                            same_pixels(&format!("{what} {how}"), size, mode, &want, &got);
                        };
                        same("初めて", shot(&first, size));
                        same("覚えた後", shot(&first, size));
                        same("大きい下敷き", shot(&larger, (size.0 + 200, size.1 + 50)));
                    }
                }
            }
        }
    }
}

#[test]
fn baked_and_placed_emoji_match_the_direct_draw() {
    compare_baked(false, false);
}

#[test]
fn baked_and_placed_vertical_emoji_match_the_direct_draw() {
    compare_baked(true, false);
}

#[test]
#[ignore = "real GPU・全部の組で約 4 分"]
fn baked_and_placed_emoji_match_the_direct_draw_in_every_combination() {
    compare_baked(false, true);
    compare_baked(true, true);
}

/// 行の中の離れた整数の位置でも、行の縁で切れる所でも、焼いて置いた画素が直の描きと一致する。
#[test]
fn emoji_along_a_long_row_and_across_its_edges_match_the_direct_draw() {
    let b = Bench::new();
    for vertical in [false, true] {
        let e = b.emoji(FACE, vertical);
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let size = if vertical { (80, 2030) } else { (2030, 80) };
            let page = Page::new(size, k, TILES[0], mode);
            // 0 と 1,999 に近い位置は、行の左（上）と右（下）の縁をまたぐ。
            let ats = (0..20).map(|i| {
                let along = (i * 105 + (i * i) % 7) as f32 + i as f32 / 16.0;
                let across = [3.0, 40.0, 78.0][i % 3];
                page.at(if vertical {
                    (across, along)
                } else {
                    (along, across)
                })
            });
            let ats: Vec<_> = ats.collect();
            let (want, ()) = b.paint(page, |p| ats.iter().for_each(|at| e.draw(p, *at)));
            let pictures = place();
            let what = format!("縦書き={vertical} k={k} {mode:?}");
            for how in ["初めて", "覚えた後"] {
                let (got, placed) = b.paint(page, |p| {
                    ats.iter().all(|at| e.reuse(p, &pictures, *at, 1, size))
                });
                assert!(placed, "{what} {how}: 絵を置く");
                same_pixels(&format!("{what} {how}"), size, mode, &want, &got);
            }
        }
    }
}

/// 描く場所を鍵に入れないと、半画素ずれた所で前の絵が当たって画素が違う（入れれば一致する）。
#[test]
fn a_picture_is_not_reused_half_a_pixel_away() {
    let b = Bench::new();
    for (vertical, mode) in [false, true]
        .into_iter()
        .flat_map(|v| MODES.map(|mode| (v, mode)))
    {
        for (text, k) in [(FACE, 1.0), (FACE, 1.25), (EMOJI, 1.5), (EMOJI, 2.0)] {
            let e = b.emoji(text, vertical);
            let size = if vertical { (160, 360) } else { (360, 160) };
            let page = Page::new(size, k, TILES[0], mode);
            let shots = |fault| {
                let store = SharedPictures::default();
                store.borrow_mut().fault = fault;
                let pictures = LayerPictures::new(&store);
                let [first, second] = [0.0, 0.5].map(|f| page.at((HOME + f, HOME)));
                let reuse = |at| b.paint(page, |p| e.reuse(p, &pictures, at, e.count(), size));
                assert!(reuse(first).1, "{text}: 絵を置く");
                let (got, placed) = reuse(second);
                assert!(placed, "{text}: 絵を置く");
                let held = store.borrow().glyphs_held().1;
                assert_eq!(held, if fault == Fault::None { 2 } else { 1 });
                [b.paint(page, |p| e.draw(p, second)).0, got]
            };
            let what = format!("{text} 縦書き={vertical} k={k} {mode:?}");
            let [want, got] = shots(Fault::None);
            same_pixels(&what, size, mode, &want, &got);
            differs(&what, size, mode, || shots(Fault::DropPlace));
        }
    }
}

/// 的にインクの無い単位は「見えない」と覚え、焼く下敷きからはみ出す単位は覚えない。
#[test]
fn a_unit_off_the_page_is_blank_before_it_and_unknown_beyond_the_margin() {
    let b = Bench::new();
    let (e, k, size) = (b.emoji(FACE, false), 1.25, (100, 100));
    for mode in MODES {
        let page = Page::new(size, k, TILES[0], mode);
        // 下敷きの余りは 2 × 24 × 1.25 = 60 画素。
        for (at, known) in [
            ((-60.0, 50.0), true),
            ((50.0, -20.0), true),
            ((150.0, 50.0), false),
            ((50.0, 170.0), false),
        ] {
            let store = SharedPictures::default();
            let pictures = LayerPictures::new(&store);
            let (blank, kind) = b.paint(page, |p| e.picture(p, &pictures, page.at(at), 0..1, size));
            let want = known.then_some(GlyphKind::Blank);
            assert_eq!(kind.expect("焼く"), want, "{at:?}");
            assert_eq!(store.borrow().glyphs_held(), (0, usize::from(known)));
            assert!(blank.iter().all(|v| *v == 0), "{at:?}: 何も描かない");
        }
    }
}

#[test]
fn ink_is_rounded_outward_and_an_inverted_rect_has_none() {
    let rect = |left, top, right, bottom| D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    };
    let want = PxRect {
        left: -2,
        top: 3,
        right: 5,
        bottom: 8,
    };
    assert_eq!(ink_rect(&rect(-1.1, 3.9, 4.1, 8.0)), Some(want));
    let (inf, max) = (f32::INFINITY, f32::MAX);
    for none in [
        rect(inf, inf, max, max),
        rect(3.0, 0.0, 2.0, 9.0),
        rect(0.0, 9.0, 2.0, 3.0),
        rect(1.0, 1.0, 1.0, 2.0),
    ] {
        assert_eq!(ink_rect(&none), None, "{none:?}");
    }
}

/// 上限より大きい絵は返さず、インクだけを覚える（初めての回も、次の回も同じ答え）。
#[test]
fn a_picture_over_the_limit_leaves_only_its_ink() {
    let b = Bench::new();
    let e = b.emoji(FACE, false);
    let page = Page::new((160, 160), 1.0, TILES[0], ComposeMode::U8);
    let store = SharedPictures::default();
    store.borrow_mut().limit_glyphs(100, 10);
    let pictures = LayerPictures::new(&store);
    let (_, asked) = b.paint(page, |p| {
        [(); 2].map(|()| e.picture(p, &pictures, page.at((HOME, HOME)), 0..1, page.size))
    });
    let [first, again] = asked.map(|kind| kind.expect("焼く"));
    assert!(matches!(first, Some(GlyphKind::Color { bitmap: None, .. })));
    assert_eq!(first, again);
    assert_eq!(store.borrow().glyphs_held(), (0, 1));
}

/// 焼くのに成功しても失敗しても、的・変換・開いている続きの絵は呼ぶ前のままで、後の描きが変わらない。
#[test]
fn baking_leaves_the_painter_as_it_was() {
    let b = Bench::new();
    let (e, digit) = (b.emoji(FACE, false), b.emoji("1", false));
    for mode in MODES {
        let page = Page::new((240, 160), 1.25, TILES[1], mode);
        let [left, right] = [HOME, HOME * 2.0].map(|x| page.at((x, HOME)));
        // `other` は、2 つの字の間に焼く走り。焼けたか・覚えの件数・的が前と同じかを答える。
        let shot = |other: Option<&Emoji>| {
            b.paint(page, |p| {
                e.draw(p, left);
                let target = || {
                    let mut target = None;
                    // SAFETY: 描いている最中の DC の的を読むだけ。書き込み先は局所の値。
                    unsafe { p.dc.GetTarget(&mut target) };
                    target
                };
                let before = target();
                let baked = other.map(|other| {
                    let store = SharedPictures::default();
                    let (pictures, at) = (LayerPictures::new(&store), page.at((40.5, 100.25)));
                    let kind = other.picture(p, &pictures, at, 0..1, page.size);
                    let held = store.borrow().glyphs_held().1;
                    (kind.is_ok(), held, target() == before)
                });
                let at = page.at((HOME, 30.0));
                let rect = D2D_RECT_F {
                    left: at.x,
                    top: at.y,
                    right: at.x + 20.0,
                    bottom: at.y + 9.0,
                };
                // SAFETY: 描いている最中の DC へ、生きている筆で塗る（変換が戻っていなければ所が変わる）。
                unsafe { p.dc.FillRectangle(&rect, &p.brush) };
                e.draw(p, right);
                baked
            })
        };
        let (want, _) = shot(None);
        // 色つきの部分の無い字形は、的を替えた後で、色へ分けられずに失敗する。
        for (what, other, baked) in [
            ("焼けた", &e, (true, 1, true)),
            ("焼けない", &digit, (false, 0, true)),
        ] {
            let (got, said) = shot(Some(other));
            assert_eq!(said, Some(baked), "{what} {mode:?}");
            same_pixels(what, page.size, mode, &want, &got);
        }
    }
}

#[path = "viewbox_draw_glyph_ink_tests.rs"]
mod ink;
