//! 的に先に在るインクの覚えと、重なるなら絵を置かない判定の検査（実 GPU）。

use std::rc::Rc;

use windows_core::IUnknown;

use super::super::super::measured;
use super::*;
use crate::viewbox_draw::pictures::PictureUse;

const MIXED: &str = "12\u{1f600}";
const ENCLOSED: &str = "12\u{1f600}34";
const APPLE: &str = "\u{1f34e}";
/// 色つきの字形の間に、見えない字形（空白）が在る走り。
const SPACED: &str = "\u{1f600} \u{1f34e}";
const DIGITS: &str = "12";
const SIZE: (u32, u32) = (480, 200);

/// 置き場 1 つと、その中の文字の場所 1 つ。
struct Place {
    store: SharedPictures,
    pictures: Rc<LayerPictures>,
}

impl Place {
    fn new() -> Place {
        let store = SharedPictures::default();
        let pictures = Rc::new(LayerPictures::new(&store));
        Place { store, pictures }
    }

    fn reuse(&self, under: &[PxRect]) -> Option<Reuse> {
        Some(Reuse {
            pictures: Rc::clone(&self.pictures),
            under: under.to_vec(),
            edged: false,
        })
    }

    fn measured(&self) -> u64 {
        self.store.borrow().inks_measured
    }

    fn held(&self) -> usize {
        self.store.borrow().glyphs_held().1
    }
}

fn page(k: f32, mode: ComposeMode) -> Page {
    Page::new(SIZE, k, TILES[0], mode)
}

fn long(e: &Emoji) -> f32 {
    e.unit.advances.iter().sum()
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PxRect {
    PxRect {
        left,
        top,
        right,
        bottom,
    }
}

fn encloses(outer: PxRect, inner: PxRect) -> bool {
    outer.intersect(inner) == Some(inner)
}

/// 透明でない画素を囲む矩形。
fn drawn_box(raw: &[u8], size: (u32, u32)) -> PxRect {
    let bytes = raw.len() / (size.0 * size.1) as usize;
    let spots = <[u8]>::chunks_exact(raw, bytes).enumerate();
    let spots = spots.filter(|(_, px)| px.iter().any(|v| *v != 0));
    let spots = spots.map(|(i, _)| ((i as u32 % size.0) as i32, (i as u32 / size.0) as i32));
    spots
        .map(|(x, y)| rect(x, y, x + 1, y + 1))
        .reduce(|a, b| {
            let (left, top) = (a.left.min(b.left), a.top.min(b.top));
            rect(left, top, a.right.max(b.right), a.bottom.max(b.bottom))
        })
        .expect("何か描く")
}

/// 覚えているインクの矩形（測っていない走りか、的の全部が在れば `None`）。
fn rects(painter: &Painter) -> Option<Vec<PxRect>> {
    let canvas = painter.canvas().expect("錠");
    let rects = canvas.inks.iter().map(|(_, ink)| match ink {
        Ink::Rect(rect) | Ink::Plain(rect) => Some(*rect),
        _ => None,
    });
    rects.collect()
}

impl Bench {
    /// 走り 1 本の全部の、焼いて測ったインク。
    fn cut(&self, e: &Emoji, page: Page, at: Vector2) -> PxRect {
        let picture = |p: &Painter| e.picture(p, &place(), at, 0..e.count(), page.size);
        match self.paint(page, picture).1.expect("焼く") {
            Some(GlyphKind::Color { cut, .. }) => cut,
            other => panic!("インクが在る: {other:?}"),
        }
    }

    /// `draw` で描いた後に、`asks` の所へ絵を置けるか。
    fn clear_after(
        &self,
        page: Page,
        reuse: Option<Reuse>,
        draw: impl FnOnce(&Painter),
        asks: &[PxRect],
    ) -> Vec<bool> {
        let asked = self.paint_with(page, reuse, |p| {
            draw(p);
            asks.iter()
                .map(|r| p.clear_of(*r, false))
                .collect::<Vec<_>>()
        });
        let asked = asked.1.into_iter();
        asked.map(|clear| clear.expect("判定")).collect()
    }
}

/// 帯の上と帯の縁では置かず、帯に接するだけか離れていれば置く。`F16` の字は帯の無い続きの絵へ描く。
#[test]
fn a_picture_is_not_placed_on_a_band_or_across_its_edge() {
    let b = Bench::new();
    for vertical in [false, true] {
        let e = b.emoji(FACE, vertical);
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = page(k, mode);
            let cut = b.cut(&e, page, page.at((HOME, HOME)));
            let row = PxRect {
                left: 0,
                right: SIZE.0 as i32,
                ..cut
            };
            let middle = (cut.left + cut.right) / 2;
            for (what, band, clear) in [
                ("帯の上", row, false),
                (
                    "帯の始まりをまたぐ",
                    rect(middle, row.top, row.right, row.bottom),
                    false,
                ),
                (
                    "帯の終わりをまたぐ",
                    rect(0, row.top, middle, row.bottom),
                    false,
                ),
                (
                    "1 画素だけ重なる",
                    rect(0, 0, cut.left + 1, cut.top + 1),
                    false,
                ),
                ("左に接する", rect(0, row.top, cut.left, row.bottom), true),
                ("上に接する", rect(0, 0, row.right, cut.top), true),
                (
                    "離れる",
                    rect(cut.right + 20, row.top, row.right, row.bottom),
                    true,
                ),
            ] {
                let place = Place::new();
                let got = b.clear_after(page, place.reuse(&[band]), |_| (), &[cut]);
                let want = clear || mode == ComposeMode::F16;
                assert_eq!(got, [want], "{what} 縦書き={vertical} k={k} {mode:?}");
            }
        }
    }
}

/// 詰めて重ねた並びでは置かず、離れた並びでは置く。`F16` の単色の字は、続きの絵を閉じて行の絵へ描く。
#[test]
fn a_picture_is_placed_only_apart_from_the_text_already_drawn() {
    let b = Bench::new();
    for vertical in [false, true] {
        let (digits, face, apple) = (
            b.emoji(DIGITS, vertical),
            b.emoji(FACE, vertical),
            b.emoji(APPLE, vertical),
        );
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            let page = page(k, mode);
            let home = page.at((HOME, HOME));
            for (what, before) in [("単色", &digits), ("色つき", &face)] {
                let after = |gap: f32| {
                    let along = long(before) + gap;
                    let at = match vertical {
                        true => Vector2 {
                            y: home.y + along,
                            ..home
                        },
                        false => Vector2 {
                            x: home.x + along,
                            ..home
                        },
                    };
                    b.cut(&apple, page, at)
                };
                let asks = [after(-10.0), after(10.0)];
                let place = Place::new();
                let draw = |p: &Painter| before.draw(p, home);
                let got = b.clear_after(page, place.reuse(&[]), draw, &asks);
                let kept = before.count() == 1 || mode == ComposeMode::U8;
                let what = format!("{what} 縦書き={vertical} k={k} {mode:?}");
                assert_eq!(got, [!kept, true], "{what}");
            }
        }
    }
}

/// 重なってよいと頼んでも、重なってよいのは単色の字だけの走りだけ。
#[test]
fn only_plain_text_may_lie_under_a_picture() {
    let b = Bench::new();
    let page = page(1.0, ComposeMode::U8);
    let home = page.at((HOME, HOME));
    let [digits, face, mixed] = [DIGITS, FACE, MIXED].map(|text| b.emoji(text, false));
    let line = DWRITE_STRIKETHROUGH {
        width: 60.0,
        thickness: 2.0,
        offset: -6.0,
        ..DWRITE_STRIKETHROUGH::default()
    };
    let ask = rect(84, 60, 100, 80);
    type Draw<'a> = &'a dyn Fn(&Painter);
    let samples: [(&str, Draw, &[PxRect], bool); 7] = [
        ("単色の字", &|p| digits.draw(p, home), &[], true),
        ("帯", &|_| (), &[ask], false),
        ("帯の上の単色の字", &|p| digits.draw(p, home), &[ask], false),
        (
            "打ち消し線",
            &|p| p.strike(None, home, 0, &line).expect("塗る"),
            &[],
            false,
        ),
        ("混ざった走り", &|p| mixed.draw(p, home), &[], false),
        (
            "測れない走り",
            &|p| p.note_ink(Ink::All).expect("足す"),
            &[],
            false,
        ),
        (
            "単色の字と色つきの字",
            &|p| [&digits, &face].iter().for_each(|e| e.draw(p, home)),
            &[],
            false,
        ),
    ];
    for (what, draw, under, clear) in samples {
        let (_, got) = b.paint_with(page, Place::new().reuse(under), |p| {
            draw(p);
            [false, true].map(|over_text| p.clear_of(ask, over_text).ok())
        });
        assert_eq!(got, [Some(false), Some(clear)], "{what}");
    }
}

/// 混ざった走りの後ろの色つきの走りは、離れていれば置き、重なれば置かない。写しは後ろの走りが来たときだけ測り、
/// 同じ場所の 2 回目は測らない。
#[test]
fn a_mixed_run_is_measured_once_and_only_for_a_later_color_run() {
    let b = Bench::new();
    let (mixed, apple) = (b.emoji(MIXED, false), b.emoji(APPLE, false));
    for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
        let (page, what) = (page(k, mode), format!("k={k} {mode:?}"));
        let home = page.at((HOME, HOME));
        let after = |gap: f32| {
            let x = home.x + long(&mixed) + gap;
            b.cut(&apple, page, Vector2 { x, ..home })
        };
        let on_digits = b.cut(
            &apple,
            page,
            Vector2 {
                x: home.x - 10.0,
                ..home
            },
        );
        let asks = [after(10.0), after(-10.0), on_digits];
        let want = [true, false, mode == ComposeMode::F16];
        let place = Place::new();
        let ask = |asks| {
            let draw = |p: &Painter| mixed.draw(p, home);
            b.clear_after(page, place.reuse(&[]), draw, asks)
        };
        assert!(ask(&[]).is_empty(), "{what}");
        assert_eq!(
            (place.measured(), place.held()),
            (0, 0),
            "{what}: 後ろが無い"
        );
        assert_eq!(ask(&asks), want, "{what}");
        assert_eq!((place.measured(), place.held()), (1, 1), "{what}: 初めて");
        assert_eq!(ask(&asks), want, "{what}");
        assert_eq!(place.measured(), 1, "{what}: 同じ場所の 2 回目");
        // インクだけの件からは絵を置かない。
        let all = 0..mixed.count();
        let kind = b.paint(page, |p| mixed.picture(p, &place.pictures, home, all, SIZE));
        let kind = kind.1.expect("引く");
        assert!(
            matches!(kind, Some(GlyphKind::Color { bitmap: None, .. })),
            "{what}"
        );
    }
}

/// 続きの絵は、開くたびに空から始まる。DirectWrite は混ざった走りの単色の字を先に渡すので、前の絵は閉じ、
/// 走りの色つきの字形だけが新しい絵に残る。
#[test]
fn the_art_picture_starts_without_ink_each_time_it_opens() {
    let b = Bench::new();
    let face = b.emoji(FACE, false);
    let page = page(1.25, ComposeMode::F16);
    let (home, below) = (page.at((HOME, HOME)), page.at((HOME, HOME + 70.0)));
    let cut = b.cut(&face, page, home);
    for (text, measured) in [(DIGITS, 0), (MIXED, 1), (ENCLOSED, 1)] {
        let (next, place) = (b.emoji(text, false), Place::new());
        let draw = |p: &Painter| {
            face.draw(p, home);
            next.draw(p, below);
        };
        let got = b.clear_after(page, place.reuse(&[]), draw, &[cut]);
        assert_eq!(got, [true], "{text}");
        assert_eq!(place.measured(), measured, "{text}");
    }
}

/// 覚えたインクの矩形は、切り替わりの両側でも、読み戻した画素を囲む。
#[test]
fn the_noted_ink_encloses_the_pixels_read_back() {
    let b = Bench::new();
    let samples = [DIGITS, MIXED, ENCLOSED].map(|text| (text, b.emoji(text, false)));
    let face = b.emoji(FACE, false);
    let clear = b.brush([0.0; 4]).into();
    for k in SCALES {
        let u8 = page(k, ComposeMode::U8);
        let home = u8.at((HOME, HOME));
        let spot = |x| Vector2 { x, ..home };
        let found = switches(home.x, 1.0 / k, |x| {
            b.paint(u8, |p| face.draw(p, spot(x))).0
        });
        let steps = (0..16).map(|i| u8.at((HOME + i as f32 / 16.0, HOME + i as f32 / 16.0)));
        // 絵文字の前には数字 2 つが在るので、その分だけ手前で切り替わる。
        let ahead: f32 = samples[1].1.unit.advances[..2].iter().sum();
        let sides = found.iter().flat_map(|x| {
            let x = x - ahead;
            [x.next_down().next_down(), x.next_down(), x, x.next_up()].map(spot)
        });
        let spots: Vec<_> = steps.chain(sides).collect();
        for ((text, e), at) in samples
            .iter()
            .flat_map(|s| spots.iter().map(move |at| (s, *at)))
        {
            for mode in MODES {
                let (page, what) = (page(k, mode), format!("{text} k={k} {mode:?} {at:?}"));
                let place = Place::new();
                let far = rect(470, 190, 480, 200);
                let noted = b.paint_with(page, place.reuse(&[]), |p| {
                    e.draw(p, at);
                    (p.clear_of(far, false).is_ok(), rects(p))
                });
                let (raw, (true, Some(noted))) = noted else {
                    panic!("{what}: 測れる");
                };
                if mode == ComposeMode::F16 && *text == DIGITS {
                    assert_eq!(noted, [], "{what}: 続きの絵が閉じている");
                    continue;
                }
                assert_eq!(noted.len(), 1, "{what}");
                let whole = drawn_box(&raw, SIZE);
                if mode == ComposeMode::U8 {
                    assert!(encloses(noted[0], whole), "{what}: {noted:?} {whole:?}");
                    continue;
                }
                // 透明な筆で描くと、数字は消え、色つきの部分だけが残る。
                let (raw, drawn) = b.paint(page, |p| {
                    let none = std::ptr::null();
                    e.unit
                        .with_run(|run| p.glyph_run(at, e.angle, e.unit.mode, run, none, &clear))
                });
                drawn.expect("描く");
                let color = drawn_box(&raw, SIZE);
                assert!(color.left > whole.left + 10, "{what}: 数字が消える");
                assert!(encloses(noted[0], color), "{what}: {noted:?} {color:?}");
                assert!(noted[0].left > whole.left + 10, "{what}: 数字を含まない");
            }
        }
    }
}

/// 前の手順で描いた色つきだけの走りは、焼いたときに測ったインクを使い、測り直さない。
#[test]
fn a_color_run_drawn_as_before_uses_the_ink_measured_when_baking() {
    let b = Bench::new();
    let e = b.emoji(EMOJI, false);
    for (mode, each) in MODES.into_iter().flat_map(|m| [(m, 3), (m, 1)]) {
        let page = page(1.25, mode);
        let home = page.at((HOME, HOME));
        let place = Place::new();
        let far = rect(470, 190, 480, 200);
        let (_, (clear, noted)) = b.paint_with(page, place.reuse(&[]), |p| {
            for start in (0..3).step_by(each) {
                let part = start..start + each;
                drop(e.picture(p, &place.pictures, home, part, SIZE));
            }
            e.draw(p, home);
            (p.clear_of(far, false), rects(p))
        });
        assert!(clear.expect("判定"), "{mode:?} {each}");
        assert_eq!(noted.map(|r| r.len()), Some(3 / each), "{mode:?} {each}");
        assert_eq!(place.measured(), 0, "{mode:?} {each}");
        assert_eq!(place.held(), 3 / each, "{mode:?} {each}");
    }
}

/// 焼く下敷きからはみ出した色つきと空白だけの走りは、測るが覚えない（行が伸びれば焼けるようになる）。
#[test]
fn a_run_past_the_work_picture_is_measured_but_not_remembered() {
    let b = Bench::new();
    for (text, mode) in [FACE, SPACED]
        .into_iter()
        .flat_map(|t| MODES.map(|m| (t, m)))
    {
        let (e, page) = (b.emoji(text, false), page(1.25, mode));
        let (at, place) = (page.at((150.0, 50.0)), Place::new());
        let near = b.cut(&e, page, at);
        let all = 0..e.count();
        let past = b.paint(page, |p| e.picture(p, &place.pictures, at, all, (100, 100)));
        assert_eq!(past.1.expect("焼く"), None, "{text} {mode:?}: はみ出す");
        let asks = [near, near.translate(near.right - near.left, 0)];
        let got = b.clear_after(page, place.reuse(&[]), |p| e.draw(p, at), &asks);
        assert_eq!(got, [false, true], "{text} {mode:?}");
        assert_eq!((place.measured(), place.held()), (1, 0), "{text} {mode:?}");
    }
}

/// インクが分からない走りと線は、的の全部を塗ったと見る。
#[test]
fn unmeasurable_ink_covers_the_whole_target() {
    let b = Bench::new();
    let (face, digits) = (b.emoji(FACE, false), b.emoji(DIGITS, false));
    let far = rect(470, 190, 480, 200);
    let note = |p: &Painter, e: &Emoji, class| {
        let (at, brush) = (e.unit.origin, p.brush.clone().into());
        let noted = e
            .unit
            .with_run(|run| p.note_drawn(class, at, &p.world, e.unit.mode, run, &brush));
        noted.is_ok()
    };
    type Note<'a> = &'a dyn Fn(&Painter) -> bool;
    let unproven: Note = &|p| note(p, &face, GlyphClass::Unproven);
    // 色つきの部分の無い走りは、色へ分けられずに測りが失敗する。
    let failing: Note = &|p| note(p, &digits, GlyphClass::Color);
    let nan: Note = &|p| {
        let bounds = D2D_RECT_F {
            left: f32::NAN,
            ..D2D_RECT_F::default()
        };
        p.note_measured(measured(&bounds), Ink::Rect).is_ok()
    };
    for mode in MODES {
        let page = page(1.0, mode);
        let home = page.at((HOME, HOME));
        for (what, noted) in [
            ("確かめていない形式", unproven),
            ("測れない走り", failing),
            ("数でない範囲", nan),
        ] {
            let place = Place::new();
            let (_, got) = b.paint_with(page, place.reuse(&[]), |p| {
                face.draw(p, home);
                let before = p.clear_of(far, false).ok();
                (before, noted(p), p.clear_of(far, false).ok())
            });
            assert_eq!(got, (Some(true), true, Some(false)), "{what} {mode:?}");
        }
    }
}

/// インクは的ごとに分けて覚え、帯は行の絵（か残りの絵）だけに在る。
#[test]
fn each_target_keeps_its_own_ink_and_only_the_row_has_bands() {
    let b = Bench::new();
    let e = b.emoji(FACE, false);
    let page = page(1.0, ComposeMode::U8);
    let (home, right) = (page.at((HOME, HOME)), page.at((HOME + 200.0, HOME)));
    let (band, other) = (b.cut(&e, page, home), b.cut(&e, page, right));
    let mark: IUnknown = b.brush([1.0; 4]).cast().expect("見分けの筆");
    let place = Place::new();
    let (_, got) = b.paint_with(page, place.reuse(&[band]), |p| {
        let size = D2D_SIZE_U {
            width: SIZE.0,
            height: SIZE.1,
        };
        let picture = p.away(|| p.clean_picture(size))?;
        p.canvas()?.marked = vec![(mark.clone(), Some(picture))];
        let ask =
            || windows_core::Result::Ok([p.clear_of(band, false)?, p.clear_of(other, false)?]);
        let row = ask()?;
        p.aim(Some(&mark))?;
        let picture = ask()?;
        e.draw(p, right);
        let drawn = ask()?;
        p.aim(None)?;
        let row_again = ask()?;
        p.aim(Some(&mark))?;
        windows_core::Result::Ok([row, picture, drawn, row_again, ask()?])
    });
    let want = [
        [false, true],
        [true, true],
        [true, false],
        [false, true],
        [true, false],
    ];
    assert_eq!(got.expect("描く"), want);
}

/// その場で塗る打ち消し線のインクは、塗った画素を囲む。集める線と、`F16` の行の絵へ塗る線は覚えない。
#[test]
fn a_strikethrough_painted_on_the_spot_is_ink() {
    let b = Bench::new();
    let line = DWRITE_STRIKETHROUGH {
        width: 40.3,
        thickness: 1.7,
        offset: -6.2,
        ..DWRITE_STRIKETHROUGH::default()
    };
    for angle in [
        DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES,
        DWRITE_GLYPH_ORIENTATION_ANGLE_90_DEGREES,
    ] {
        for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
            for collected in [false, true] {
                let (page, place) = (page(k, mode), Place::new());
                let at = page.at((HOME + 0.3, HOME + 0.6));
                let (raw, noted) = b.paint_with(page, place.reuse(&[]), |p| {
                    p.canvas()?.struck = collected.then(Vec::new);
                    p.strike(None, at, angle, &line)?;
                    windows_core::Result::Ok(rects(p))
                });
                let noted = noted.expect("塗る").expect("矩形");
                let what = format!("{angle} k={k} {mode:?} 集める={collected}");
                if collected || mode == ComposeMode::F16 {
                    assert_eq!(noted, [], "{what}");
                    continue;
                }
                let drawn = drawn_box(&raw, SIZE);
                assert_eq!(noted.len(), 1, "{what}");
                assert!(encloses(noted[0], drawn), "{what}: {noted:?} {drawn:?}");
                let slack = (noted[0].right - noted[0].left) - (drawn.right - drawn.left);
                assert!(slack <= 2, "{what}: 広すぎる {noted:?} {drawn:?}");
            }
        }
    }
}

/// 置いた絵のインクも、後ろの字形の判定に入る。
#[test]
fn a_placed_picture_is_ink_too() {
    let b = Bench::new();
    let e = b.emoji(FACE, false);
    for mode in MODES {
        let page = page(1.5, mode);
        let (home, place) = (page.at((HOME, HOME)), Place::new());
        let cut = b.cut(&e, page, home);
        let placed = |p: &Painter| assert!(e.reuse(p, &place.pictures, home, 1, SIZE));
        let asks = [cut, cut.translate(cut.right - cut.left, 0)];
        let got = b.clear_after(page, place.reuse(&[]), placed, &asks);
        assert_eq!(got, [false, true], "{mode:?}");
    }
}

/// インクを覚えても測っても描く画素は変わらず、使い回さない描きは何も覚えない。
#[test]
fn noting_and_measuring_ink_changes_no_pixel() {
    let b = Bench::new();
    let runs = [DIGITS, FACE, MIXED, ENCLOSED, APPLE].map(|text| b.emoji(text, false));
    let line = DWRITE_STRIKETHROUGH {
        width: 60.0,
        thickness: 2.0,
        offset: -6.0,
        ..DWRITE_STRIKETHROUGH::default()
    };
    for (k, mode) in SCALES.into_iter().flat_map(|k| MODES.map(|m| (k, m))) {
        let page = page(k, mode);
        let far = rect(470, 190, 480, 200);
        let shot = |reuse: Option<Reuse>| {
            b.paint_with(page, reuse, |p| {
                for (i, e) in runs.iter().enumerate() {
                    let at = page.at((20.0 + 70.0 * i as f32, HOME));
                    e.draw(p, at);
                    p.clear_of(far, false)?;
                }
                p.strike(None, page.at((20.0, HOME)), 0, &line)?;
                windows_core::Result::Ok(p.canvas()?.inks.len())
            })
        };
        let (place, what) = (Place::new(), format!("k={k} {mode:?}"));
        let (want, none) = shot(None);
        assert_eq!(none.expect("描く"), 0, "{what}: 使い回さない描き");
        let (got, noted) = shot(place.reuse(&[]));
        assert!(noted.expect("描く") > 0, "{what}: 覚える");
        assert!(place.measured() > 0, "{what}: 測る");
        same_pixels(&what, SIZE, mode, &want, &got);
    }
}

/// 区切りより大きい続きの絵を借りても、区切りの外へはみ出した字は的へ重ねない。
#[test]
fn a_closed_art_picture_covers_only_the_tile() {
    let b = Bench::new();
    let e = b.emoji(FACE, false);
    let page = page(1.0, ComposeMode::F16);
    let home = page.at((HOME, HOME));
    let cut = b.cut(&e, page, home);
    let tile = (
        ((cut.left + cut.right) / 2 + 3) as u32,
        ((cut.top + cut.bottom) / 2) as u32,
    );
    let layout = b.layout_in(EMOJI_FONT, FACE, WritingMode::HorizontalTb);
    let place = Place::new();
    let (raw, ()) = b.paint(page, |p| {
        let color = ColorPath::Art;
        let at = Vector2 {
            y: home.y - 20.0,
            ..home
        };
        draw_layout_as(
            &p.dc,
            &b.factory,
            &p.row,
            tile,
            &layout,
            at,
            &p.brush,
            p.world,
            color,
            place.reuse(&[]),
        )
        .expect("描く");
    });
    let roomy = place.pictures.pooled_sizes();
    let larger = |(w, h): &(u32, u32)| *w > tile.0 && *h > tile.1;
    assert!(roomy.iter().all(larger), "前提: {roomy:?} {tile:?}");
    let drawn = drawn_box(&raw, SIZE);
    assert_eq!((drawn.right, drawn.bottom), (tile.0 as i32, tile.1 as i32));
}

/// 同じ描きの中では、寸が収まり、使い道の同じ絵だけを使い直す。
#[test]
fn a_work_picture_is_reused_only_where_it_fits() {
    let (b, place) = (Bench::new(), Place::new());
    let page = page(1.0, ComposeMode::F16);
    let (_, taken) = b.paint_with(page, place.reuse(&[]), |p| {
        let take = |width, height, of| {
            let size = D2D_SIZE_U { width, height };
            p.away(|| p.work_picture(size, of)).expect("絵")
        };
        [
            take(20, 20, PictureUse::Bake),
            take(100, 20, PictureUse::Bake),
            take(20, 100, PictureUse::Bake),
            take(60, 20, PictureUse::Bake),
            take(20, 20, PictureUse::Art),
        ]
    });
    let [small, wide, tall, again, art] = taken;
    assert!(small != wide && small != tall && wide != tall);
    assert!(again == wide);
    assert!([small, wide, tall].iter().all(|bake| *bake != art));
}

#[path = "viewbox_draw_glyph_place_tests.rs"]
mod runs;
