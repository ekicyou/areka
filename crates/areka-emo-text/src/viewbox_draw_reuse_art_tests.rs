//! 続きの絵と焼く下敷きを控えから借り、同じ描きの中と次の行で使い直す描きの検査（実 GPU）。

use super::super::super::super::super::FAIL_RUN;
use super::*;
use crate::viewbox_draw::pictures::PictureUse::{Art, Bake};

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
/// 間の単色の字のたびに続きの絵が閉じる。
const APART: &str = "あ\u{1f600}い\u{1f34e}う\u{1f308}え\u{1f600}お\u{1f34e}";

impl LayerPictures {
    /// 前に聞いてから受け手が頼んだ、続きの絵と焼く下敷きの数（使い回しを切っても数える）。
    pub(crate) fn take_asked(&self) -> u32 {
        ASKED_SIZES.take().len() as u32
    }
}

impl Talk {
    /// 控えを、区画より縦横 `room` 画素だけ大きい、8 ビットの汚れた絵 `N` 枚だけにする。
    fn dirty_art_pool<const N: usize>(&self, room: u32) {
        let (w, h) = self.surface.size();
        self.exec.pictures().fail();
        let size = (w + room, h + room);
        self.dirty_as::<N>(intermediate_format(ComposeMode::U8), size, false);
    }

    /// `draw` の間に、続きの絵と焼く下敷きを（作った数, 貸した数）。
    fn work_pictures(&mut self, draw: impl FnOnce(&mut Talk)) -> [(u32, u32); 2] {
        let before = [Art, Bake].map(|of| self.pictures_of(of));
        draw(self);
        let after = [Art, Bake].map(|of| self.pictures_of(of));
        std::array::from_fn(|i| (after[i].0 - before[i].0, after[i].1 - before[i].1))
    }

    /// 使い回さずに描いた画素と、そのとき作った続きの絵の寸。
    fn before_reuse(&mut self, show: &Show, window: PxRect) -> (Vec<u8>, Vec<(u32, u32)>) {
        ASKED_SIZES.take();
        let want = self.in_new_pictures(show, window);
        (want, ASKED_SIZES.take())
    }

    /// 字の絵を覚えない（どの記録でも焼き直す）。
    fn bake_always(&self) {
        let pictures = self.exec.pictures();
        pictures.tally(|store| store.limit_glyphs(u64::MAX, 0));
    }

    /// `glyphs`（番号と不透明度）が薄れている行を記録し直し、描けたかを答える。
    fn try_render(&mut self, glyphs: Vec<(usize, f32)>) -> bool {
        let (line, moving) = (0, Vec::new());
        let fades = LineGlyphFade {
            line,
            glyphs,
            moving,
        };
        self.exec.set_line_fades(vec![fades]);
        self.exec.request_clear();
        self.exec.forget_lines = true;
        let world = self.rig.tree_world();
        let shown = self.exec.render_styled(
            &self.canvas,
            &self.window,
            &self.font,
            self.writing,
            &self.contract,
            &mut self.surface,
            world,
            &self.styles,
        );
        shown.is_ok()
    }
}

/// 書体・台詞・飾り。
type Sample = (&'static str, &'static str, fn(&mut Talk));

/// 色つきの続きが何度も現れる行は、前の中身の残る大きい絵を使い直しても、続きごとに新しい絵へ描いた画素と一致する。
#[test]
fn a_row_of_many_color_stretches_keeps_its_pixels_in_one_reused_picture() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    let rows: [Sample; 5] = [
        ("MS Gothic", APART, plain),
        ("Yu Gothic UI", APART, plain),
        // 混ざった走りは、覚えた絵を使わずに続きの絵へ直に描く。
        (EMOJI_FONT, "12\u{1f600}34ああ\u{1f34e}い5\u{1f308}", plain),
        ("MS Gothic", APART, |t| t.hover(3)),
        ("MS Gothic", APART, |t| {
            t.dress(0..10, |look| look.strike = true)
        }),
    ];
    for (n, (font, text, dress)) in rows.into_iter().enumerate() {
        for writing in WRITINGS {
            for k in SCALES {
                let compose = ComposeMode::F16;
                let mut talk = Talk::on(rig, &b, (400, 300), font, text, writing, k, compose);
                dress(&mut talk);
                let (window, size) = (talk.whole(), talk.surface.size());
                for show in [Settled, Fading(1..4), Moving(3..4)] {
                    let what = format!("{n} {writing:?} {k} {show:?}");
                    let (want, sizes) = talk.before_reuse(&show, window);
                    assert!(sizes.len() > 1, "{what}: 続きが何度も現れる");
                    for room in [64, 333] {
                        talk.dirty_art_pool::<2>(room);
                        for (i, known) in [false, true].into_iter().enumerate() {
                            let what = format!("{what} {room} {i}");
                            ASKED_SIZES.take();
                            let [art, bake] = talk.work_pictures(|t| _ = t.show_again(&show));
                            // 寸で縁の画素が変わる物の在る行だけは、大きい絵を借りない。
                            let made = u32::from(n == 4 && !known);
                            assert_eq!(art, (made, sizes.len() as u32), "{what}: 続きの絵");
                            assert_eq!((bake.0, bake.1 == 0), (0, known), "{what}: 下敷き");
                            if known {
                                assert_eq!(ASKED_SIZES.take(), sizes, "{what}: 頼む寸");
                            }
                            let got = talk.raw(window);
                            same_pixels(&what, size, compose, &want, &got);
                        }
                    }
                }
                rig = talk.end();
            }
        }
    }
}

/// D2D が輪郭で塗る大きな色つきの字は、続きの絵の寸でも縁の画素が変わるので、寸ちょうどの絵だけを借りる。
#[test]
fn large_color_glyphs_borrow_only_an_art_picture_of_the_tile_size() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    let compose = ComposeMode::F16;
    for writing in WRITINGS {
        for show in [Settled, Fading(0..1), Moving(0..1)] {
            let (font, text) = ("Yu Gothic UI", "\u{1f600}\u{1f34e}");
            let mut talk = Talk::on(rig, &b, (90, 70), font, text, writing, 7.0, compose);
            let (window, size) = (talk.whole(), talk.surface.size());
            let (want, sizes) = talk.before_reuse(&show, window);
            for room in [64, 200] {
                talk.dirty_art_pool::<2>(room);
                for made in [1, 0] {
                    let what = format!("{writing:?} {show:?} {room} {made}");
                    let [art, bake] = talk.work_pictures(|t| _ = t.show_again(&show));
                    assert_eq!((art, bake), ((made, sizes.len() as u32), (0, 0)), "{what}");
                    same_pixels(&what, size, compose, &want, &talk.raw(window));
                }
            }
            rig = talk.end();
        }
    }
}

/// 字形を毎回焼き直しても、温めの後は、続きの絵も焼く下敷きも行の絵も作らない。
#[test]
fn rows_that_bake_every_time_make_no_work_pictures_after_a_warm_up() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let mut talk = Talk::on(
            rig,
            &b,
            IMAGE,
            "MS Gothic",
            APART,
            HORIZONTAL,
            1.25,
            compose,
        );
        let steps = growing(&b, &talk, "MS Gothic", APART);
        talk.bake_always();
        for show in [Settled, Fading(1..2), Moving(1..2)] {
            let mut lap = || {
                let mut rows = 0;
                let work = talk.work_pictures(|t| {
                    for (canvas, window) in &steps[1..] {
                        (t.canvas, t.window) = (canvas.clone(), *window);
                        let before = t.row_pictures().0;
                        t.show_again(&show);
                        rows += t.row_pictures().0 - before;
                    }
                });
                (work, rows)
            };
            let laps = [lap(), lap(), lap()];
            let what = format!("{compose:?} {show:?} {laps:?}");
            for ([art, bake], rows) in &laps[1..] {
                assert_eq!((art.0, bake.0, *rows), (0, 0, 0), "{what}");
                assert!(bake.1 >= 9, "{what}: 焼き直す");
                assert_eq!(art.1 > 0, compose == ComposeMode::F16, "{what}");
            }
        }
        rig = talk.end();
    }
}

/// 前の区切りで使い終わった絵を、同じフレームの次の区切りが借り、表示中の区切りの画素は書き換わらない。
#[test]
fn the_next_tile_borrows_the_work_pictures_of_the_same_frame() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    // SAFETY: 生きている DC の値を読むだけ。
    let most = unsafe {
        let dc: &ID2D1DeviceContext = b.context.as_interface();
        dc.GetMaximumBitmapSize()
    };
    let text = format!(
        "{}\u{1f600}\u{1f34e}漢\u{1f308}",
        "あ".repeat(most as usize / 32 - 1)
    );
    for compose in COMPOSES {
        let image = (most / 2 + 200, 60);
        let mut talk = Talk::on(rig, &b, image, "MS Gothic", &text, HORIZONTAL, 2.0, compose);
        let window = PxRect {
            left: most as i32 - 200,
            right: most as i32 + 200,
            ..talk.whole()
        };
        let (want, sizes) = talk.before_reuse(&Settled, window);
        talk.exec.pictures().fail();
        // 絵の最大の寸の行は、絵 2 枚で控えの量の上限に届く。
        let pictures = talk.exec.pictures();
        pictures.tally(|store| store.limit_pool(u64::MAX, 32));
        let [art, bake] = talk.work_pictures(|t| _ = t.show_again(&Settled));
        let f16 = compose == ComposeMode::F16;
        assert_eq!(art, (u32::from(f16), sizes.len() as u32), "{compose:?}");
        if f16 {
            assert_eq!(bake.0, 1, "下敷きは 1 枚で足りる");
        } else {
            // 使い終わった下敷きは、次の区切りの行の絵になりうる。その絵は同じ回にもう貸さない。
            assert_eq!(bake.0, 2);
        }
        for round in 0..3 {
            let size = (400, (window.bottom - window.top) as u32);
            let what = format!("{compose:?} {round}");
            same_pixels(&what, size, compose, &want, &talk.raw(window));
            let work = talk.work_pictures(|t| _ = t.show_again(&Settled));
            assert!(
                round == 0 || work.iter().all(|w| w.0 == 0),
                "{what}: {work:?}"
            );
        }
        rig = talk.end();
    }
}

/// 描きの途中で失敗した行の絵は、直には戻さない。
#[test]
fn a_failed_drawing_gives_back_nothing() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let mut talk = Talk::on(rig, &b, IMAGE, "MS Gothic", APART, HORIZONTAL, 1.0, compose);
        let given_back = |talk: &Talk| {
            let mut count = 0;
            let pictures = talk.exec.pictures();
            pictures.tally(|store| count = store.given_back);
            count
        };
        for fading in [vec![], vec![(1, 0.5)]] {
            let (what, before) = (format!("{compose:?} {fading:?}"), given_back(&talk));
            FAIL_RUN.set(true);
            let shown = talk.try_render(fading.clone());
            FAIL_RUN.set(false);
            assert!(!shown, "{what}: 失敗する");
            assert_eq!(given_back(&talk), before, "{what}");
            let pooled = talk.exec.pictures().pooled_sizes();
            assert_eq!(pooled, [], "{what}: 控えを捨てる");
            assert!(talk.try_render(fading));
            let used = 1 + u32::from(compose == ComposeMode::F16);
            assert_eq!(given_back(&talk) - before, used, "{what}: 対照");
        }
        rig = talk.end();
    }
}
