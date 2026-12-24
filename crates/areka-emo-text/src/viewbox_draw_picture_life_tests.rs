//! 控えから借りた絵で描いた行の画素と、借りた絵の寿命の検査（実 GPU）。

use std::sync::Weak;

use areka_emo_present::balloon_marker::MarkerImage;
use wintf::ecs::color::intermediate_format;

use super::super::super::ASKED_SIZES;
use super::*;
use crate::inline_marker::InlineMarkerLook;
use crate::viewbox_draw::pictures::PictureUse::{
    self, Group, Moving as Moved, Rest, Row as RowUse,
};

/// 途中の行の絵の種類（残りの絵・字の絵・動いている字の絵）。
const SPLIT: [PictureUse; 3] = [Rest, Group, Moved];

impl Talk {
    /// `of` の絵を（作った数, 貸した数）。
    fn pictures_of(&self, of: PictureUse) -> (u32, u32) {
        let mut counts = (0, 0);
        self.exec.pictures().tally(|store| {
            counts = (store.made[of as usize], store.lent[of as usize]);
        });
        counts
    }

    fn row_pictures(&self) -> (u32, u32) {
        self.pictures_of(RowUse)
    }

    /// `draw` の間に、途中の行の 3 種類の絵を（作った数, 貸した数）。
    fn split_pictures(&mut self, draw: impl FnOnce(&mut Talk)) -> [(u32, u32); 3] {
        let before = SPLIT.map(|of| self.pictures_of(of));
        draw(self);
        let after = SPLIT.map(|of| self.pictures_of(of));
        std::array::from_fn(|i| (after[i].0 - before[i].0, after[i].1 - before[i].1))
    }

    /// 控えから寸 `size`（`exact` なら寸ちょうど）の行の絵を `N` 枚借り、全面を不透明の赤で汚して返す。
    fn dirty<const N: usize>(&self, size: (u32, u32), exact: bool) {
        self.dirty_as::<N>(intermediate_format(self.compose), size, exact);
    }

    /// 形式 `format` の絵を借りる [`Self::dirty`]。
    fn dirty_as<const N: usize>(&self, format: DXGI_FORMAT, size: (u32, u32), exact: bool) {
        let dc: &ID2D1DeviceContext = self.exec.dc.as_interface();
        let red = D2D1_COLOR_F {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let taken = [(); N].map(|()| {
            let picture = self.exec.pictures().take(dc, size, format, RowUse, exact);
            let picture = picture.expect("絵");
            // SAFETY: 生きている絵を的にして 1 回の BeginDraw/EndDraw の間だけ塗り、的を外す。
            unsafe {
                dc.SetTarget(&picture.bitmap);
                dc.BeginDraw();
                dc.Clear(Some(&red));
                let end = dc.EndDraw(None, None);
                dc.SetTarget(None::<&ID2D1Image>);
                end.ok().expect("EndDraw");
            }
            picture
        });
        drop(taken);
    }

    /// 控えを、区画より縦横 `room` 画素だけ大きい汚れた絵 `N` 枚だけにする。
    fn dirty_pool<const N: usize>(&self, room: u32) {
        let (w, h) = self.surface.size();
        // SAFETY: 生きている DC の値を読むだけ。
        let most = unsafe {
            let dc: &ID2D1DeviceContext = self.exec.dc.as_interface();
            dc.GetMaximumBitmapSize()
        };
        self.exec.pictures().fail();
        self.dirty::<N>(((w + room).min(most), (h + room).min(most)), false);
    }

    /// 行を記録し直し、行の絵を（作った数, 貸した数）。使い終わった焼く下敷きも行の絵になりうるので、控えに残さない。
    fn redrawn(&mut self) -> (u32, u32) {
        let before = self.row_pictures();
        self.show_again(&Settled);
        self.exec.pictures().drop_work_pictures();
        let after = self.row_pictures();
        (after.0 - before.0, after.1 - before.1)
    }

    /// 寸のちょうど合う新しい絵へ、使い回さずに描いた画素。
    fn in_new_pictures(&mut self, show: &Show, window: PxRect) -> Vec<u8> {
        REUSE_OFF.set(true);
        self.show_again(show);
        REUSE_OFF.set(false);
        self.raw(window)
    }
}

/// 前の中身の残る絵を借りても、寸の合う新しい絵へ描いた行と同じ画素になり、絵が 2 枚そろった後は
/// 記録し直しても行の絵を作らない。`exact` の行は、大きい絵を借りず、寸ちょうどの絵だけを借りる。
fn keeps_its_pixels(talk: &mut Talk, what: &str, exact: bool, rooms: &[u32]) {
    let (window, size, compose) = (talk.whole(), talk.surface.size(), talk.compose);
    let want = talk.in_new_pictures(&Settled, window);
    for room in rooms {
        talk.dirty_pool::<1>(*room);
        if exact {
            assert_eq!(talk.redrawn(), (1, 1), "{what} {room}: 大きい絵は借りない");
            let got = talk.raw(window);
            same_pixels(&format!("{what} {room}"), size, compose, &want, &got);
            let tile = *talk.exec.pictures().pooled_sizes().last().expect("行の絵");
            talk.exec.pictures().fail();
            talk.dirty::<1>(tile, true);
        }
        // 2 回目は、1 回目の絵がまだ表示中なので作る。
        for (i, made) in [0, 1, 0, 0].into_iter().enumerate() {
            assert_eq!(talk.redrawn(), (made, 1), "{what} {room} {i}");
            let got = talk.raw(window);
            same_pixels(&format!("{what} {room} {i}"), size, compose, &want, &got);
        }
    }
}

/// 途中の行の 3 種類の絵も、前の中身の残る絵を借りて、寸の合う新しい絵と同じ画素になる。
/// 動いている字の絵と `exact` の行の絵は、大きい絵を借りず、寸ちょうどの絵だけを借りる。
fn keeps_its_pixels_in_progress(talk: &mut Talk, what: &str, exact: bool, room: u32) {
    let (window, size, compose) = (talk.whole(), talk.surface.size(), talk.compose);
    for show in [Fading(1..2), Moving(1..2)] {
        let what = format!("{what} {show:?} {room}");
        let want = talk.in_new_pictures(&show, window);
        let moves = matches!(show, Moving(_));
        let row = (u32::from(exact), 1);
        let counts = match moves {
            true => [row, (0, 0), (1, 1)],
            false => [row, row, (0, 0)],
        };
        talk.dirty_pool::<2>(room);
        let got = talk.split_pictures(|t| _ = t.show_again(&show));
        assert_eq!(got, counts, "{what}: 大きい絵");
        let got = talk.raw(window);
        same_pixels(&format!("{what}: 大きい絵"), size, compose, &want, &got);
        if !exact && !moves {
            continue;
        }
        talk.exec.pictures().drop_work_pictures();
        let tile = *talk.exec.pictures().pooled_sizes().last().expect("絵");
        talk.exec.pictures().fail();
        talk.dirty::<2>(tile, true);
        let got = talk.split_pictures(|t| _ = t.show_again(&show));
        assert_eq!(got, counts.map(|(_, lent)| (0, lent)), "{what}: 同じ寸");
        let got = talk.raw(window);
        same_pixels(&format!("{what}: 同じ寸"), size, compose, &want, &got);
    }
}

fn image_marker(talk: &mut Talk) {
    talk.font.inline_marker = InlineMarkerLook::Image(Arc::new(MarkerImage {
        asset: Default::default(),
        width: 7,
        height: 5,
        bgra: vec![255; 7 * 5 * 4],
    }));
}

/// 字体・台詞・寸ちょうどの絵が要るか・飾り。
type Row = (&'static str, &'static str, bool, fn(&mut Talk));

const ROWS: [Row; 11] = [
    ("MS Gothic", "あgj漢", false, plain),
    ("Yu Gothic UI", "あgj漢", false, plain),
    ("MS Gothic", "あ\u{1f600}漢", false, plain),
    (EMOJI_FONT, "12\u{1f600}34ああ\u{1f34e}", false, plain),
    ("MS Gothic", "あ\u{fffc}漢\u{fffc}", false, plain),
    ("MS Gothic", "あ\u{fffc}漢\u{fffc}", true, image_marker),
    ("Yu Gothic UI", "あ\u{fffc}漢\u{fffc}", true, image_marker),
    ("MS Gothic", "あ\u{1f600}漢", true, |t| {
        t.dress(0..2, |look| look.underline = true)
    }),
    ("MS Gothic", "あ\u{1f600}漢", true, |t| {
        t.dress(1..3, |look| look.strike = true)
    }),
    ("MS Gothic", "あ\u{1f600}漢", true, |t| t.hover(1)),
    ("Yu Gothic UI", "あ\u{1f600}\u{1f34e}漢", true, |t| {
        t.dress(0..3, |look| {
            look.underline = true;
            look.strike = true;
            look.color = (180, 70, 20);
        })
    }),
];

#[test]
fn a_row_in_a_borrowed_picture_keeps_its_pixels() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for (n, (font, text, exact, dress)) in ROWS.into_iter().enumerate() {
        for writing in WRITINGS {
            for (k, compose) in scales_and_composes() {
                let mut talk = Talk::on(rig, &b, IMAGE, font, text, writing, k, compose);
                dress(&mut talk);
                // 走る時間を抑えるため、借りる絵の寸を振るのは 1 つの拡大率だけ。
                let rooms: &[u32] = if k == 1.25 && !exact {
                    &[0, 64, 333, 1000]
                } else {
                    &[64]
                };
                let what = format!("{n} {text} {writing:?} {k} {compose:?}");
                keeps_its_pixels(&mut talk, &what, exact, rooms);
                for room in rooms {
                    keeps_its_pixels_in_progress(&mut talk, &what, exact, *room);
                }
                rig = talk.end();
            }
        }
    }
}

/// D2D が輪郭で塗る大きな字は、矩形と同じく、縁の画素が的の絵の寸で変わる。
#[test]
fn a_row_of_large_glyphs_borrows_only_pictures_of_its_own_size() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for text in ["あg漢", "\u{1f600}\u{1f34e}"] {
        for writing in WRITINGS {
            for (k, exact) in [(6.0, false), (7.0, true)] {
                for compose in COMPOSES {
                    let what = format!("{text} {writing:?} {k} {compose:?}");
                    let font = "Yu Gothic UI";
                    let mut talk = Talk::on(rig, &b, (90, 70), font, text, writing, k, compose);
                    keeps_its_pixels(&mut talk, &what, exact, &[64, 200]);
                    keeps_its_pixels_in_progress(&mut talk, &what, exact, 64);
                    rig = talk.end();
                }
            }
        }
    }
}

/// D2D が輪郭で塗る大きな色つきの字は、焼く下敷きの寸でも画素が変わるので、覚えた絵を使わずに描く。
#[test]
fn large_color_glyphs_are_drawn_directly_and_smaller_ones_still_reuse() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    // 16 画素の字が、物理ピクセルで 96・112・140 になる拡大率。
    for (k, reused) in [(6.0, true), (7.0, false), (8.75, false)] {
        for writing in WRITINGS {
            for compose in COMPOSES {
                for show in [Settled, Fading(0..1), Moving(0..1)] {
                    let (font, text) = ("Yu Gothic UI", "\u{1f600}\u{1f34e}");
                    let mut talk = Talk::on(rig, &b, (90, 70), font, text, writing, k, compose);
                    let what = format!("{writing:?} {k} {compose:?} {show:?}");
                    let window = talk.whole();
                    let (_, placed) = talk.counted(&what, &show, window);
                    assert_eq!(placed > 0, reused, "{what}: 置いた数 {placed}");
                    if !reused {
                        // 続きの絵の数と寸も、使い回さない描きと同じ。
                        let made = [true, false].map(|off| {
                            ASKED_SIZES.take();
                            REUSE_OFF.set(off);
                            talk.show_again(&show);
                            REUSE_OFF.set(false);
                            ASKED_SIZES.take()
                        });
                        assert_eq!(made[0], made[1], "{what}");
                        assert_eq!(made[0].is_empty(), compose == ComposeMode::U8, "{what}");
                    }
                    rig = talk.end();
                }
            }
        }
    }
}

/// 大きい字と小さい字の混ざる行では、大きい字の走りだけを直に描く。
#[test]
fn only_the_large_run_of_a_mixed_row_is_drawn_directly() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let (font, text) = ("Yu Gothic UI", "\u{1f600}ああああ\u{1f34e}");
        let writing = WritingMode::HorizontalTb;
        let mut talk = Talk::on(rig, &b, IMAGE, font, text, writing, 3.0, compose);
        talk.dress(0..1, |look| look.height = 40.0);
        let window = talk.whole();
        let counts = talk.counted(&format!("{compose:?}"), &Settled, window);
        assert_eq!(counts, (1, 1), "{compose:?}: (描いた字形, 置いた絵)");
        rig = talk.end();
    }
}

/// 飾りのある行と無い行を取り換えて何度記録し直しても、温めの後は行の絵を作らない。
#[test]
fn decorated_and_plain_rows_stop_making_pictures_after_a_warm_up() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let writing = WritingMode::HorizontalTb;
        let mut talk = Talk::on(
            rig,
            &b,
            IMAGE,
            "MS Gothic",
            "あい漢",
            writing,
            1.25,
            compose,
        );
        let undressed = talk.canvas.clone();
        talk.hover(1);
        let dressed = talk.canvas.clone();
        let mut lap = || {
            let mut made = 0;
            for canvas in [&undressed, &undressed, &dressed, &dressed] {
                talk.canvas = canvas.clone();
                made += talk.redrawn().0;
            }
            made
        };
        assert_eq!([lap(), lap(), lap()], [4, 0, 0], "{compose:?}");
        rig = talk.end();
    }
}

/// `text` の字が 1 字ずつ増える行の配置。
fn growing(b: &Bench, talk: &Talk, font: &str, text: &str) -> Vec<(ContentCanvas, VisibleWindow)> {
    let (writing, model) = (talk.writing, live_diff_model_font(Some(font), Some(16)));
    let region = TextRegion::resolve(&model, IMAGE, writing);
    let config = TextLayerConfig::default();
    let metrics = DWriteMetrics::new(&b.factory, &talk.font, writing, &config).expect("送り幅");
    let (items, wrap) = (glyph_items(text), WrapPlan::CharByChar);
    let steps = (1..=items.len()).map(|count| {
        let (_, canvas, window) =
            layout_frame(&items, count, &region, writing, 16.0, &metrics, wrap);
        (canvas, window)
    });
    steps.collect()
}

/// 1 字ずつ伸びる行は、線が在れば 1 巡目に字ごとの寸の絵を作り、2 巡目からは作らない。
#[test]
fn a_growing_row_makes_no_pictures_in_its_second_round() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for (underline, first) in [(false, 8), (true, 16)] {
        let (text, writing) = ("あ".repeat(16), WritingMode::HorizontalTb);
        let font = "MS Gothic";
        let mut talk = Talk::on(rig, &b, IMAGE, font, &text, writing, 0.5, ComposeMode::U8);
        talk.font.looks.default.underline = underline;
        let steps = growing(&b, &talk, font, &text);
        let made = [(); 2].map(|()| {
            let mut made = 0;
            for step in &steps {
                (talk.canvas, talk.window) = step.clone();
                made += talk.redrawn().0;
            }
            made
        });
        assert_eq!(made, [first, 0], "下線 {underline}");
        rig = talk.end();
    }
}

/// 絵の最大の寸を越える行も、区切りごとに借りた絵で、境の両側の画素が変わらない。
#[test]
fn a_row_of_two_tiles_in_borrowed_pictures_keeps_its_pixels() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    // SAFETY: 生きている DC の値を読むだけ。
    let most = unsafe {
        let dc: &ID2D1DeviceContext = b.context.as_interface();
        dc.GetMaximumBitmapSize()
    };
    // 16 画素の全角の字は、拡大率 2 で 32 画素進む。
    let text = format!(
        "{}\u{1f600}\u{1f34e}漢",
        "あ".repeat(most as usize / 32 - 1)
    );
    for compose in COMPOSES {
        let (image, writing) = ((most / 2 + 200, 60), WritingMode::HorizontalTb);
        let mut talk = Talk::on(rig, &b, image, "MS Gothic", &text, writing, 2.0, compose);
        let window = PxRect {
            left: most as i32 - 200,
            right: most as i32 + 200,
            ..talk.whole()
        };
        let want = talk.in_new_pictures(&Settled, window);
        talk.dirty_pool::<2>(64);
        assert_eq!(talk.redrawn(), (0, 2), "{compose:?}");
        let size = (400, (window.bottom - window.top) as u32);
        same_pixels(
            &format!("{compose:?}"),
            size,
            compose,
            &want,
            &talk.raw(window),
        );
        // 境をまたぐ絵文字が途中の行。
        let emoji = most as usize / 32 - 1;
        for (show, counts) in [
            (Fading(emoji..emoji + 1), [(0, 2), (0, 2), (0, 0)]),
            (Moving(emoji..emoji + 1), [(0, 2), (0, 0), (2, 2)]),
        ] {
            let what = format!("{compose:?} {show:?}");
            let want = talk.in_new_pictures(&show, window);
            talk.dirty_pool::<4>(64);
            let got = talk.split_pictures(|t| _ = t.show_again(&show));
            assert_eq!(got, counts, "{what}");
            same_pixels(&what, size, compose, &want, &talk.raw(window));
        }
        rig = talk.end();
    }
}

/// 続きの絵と焼く下敷きの寸は、借りた絵の寸に依らない。
#[test]
fn pictures_made_while_drawing_do_not_grow_with_the_borrowed_one() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for writing in WRITINGS {
        for compose in COMPOSES {
            let text = "あ\u{1f600}\u{3000}\u{1f34e}漢";
            let mut talk = Talk::on(rig, &b, IMAGE, "MS Gothic", text, writing, 1.25, compose);
            // 場所の最初のフレームは控えを捨てる。
            talk.redrawn();
            for show in [Settled, Fading(1..2), Moving(1..2)] {
                let what = format!("{writing:?} {compose:?} {show:?}");
                let made = [32, 128].map(|room| {
                    talk.dirty_pool::<2>(room);
                    ASKED_SIZES.take();
                    talk.show_again(&show);
                    ASKED_SIZES.take()
                });
                assert!(!made[0].is_empty(), "{what}: 前提");
                assert_eq!(made[0], made[1], "{what}");
            }
            rig = talk.end();
        }
    }
}

/// 表示中の行の絵は貸さず、次のフレームに借りた絵を塗っても行の画素は変わらない。
#[test]
fn the_picture_of_a_row_on_display_is_not_lent() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let (text, writing) = ("あ\u{1f600}漢", WritingMode::HorizontalTb);
        let mut talk = Talk::on(rig, &b, IMAGE, "MS Gothic", text, writing, 1.0, compose);
        let window = talk.whole();
        assert_eq!(talk.redrawn(), (1, 1));
        let want = talk.raw(window);
        talk.exec.pictures().begin_frame(1.0, compose);
        talk.dirty::<1>((1, 1), false);
        assert_eq!(talk.row_pictures(), (2, 2), "{compose:?}: 新しく作る");
        let size = talk.surface.size();
        same_pixels("表示中の行", size, compose, &want, &talk.raw(window));
        rig = talk.end();
    }
}

fn moving(glyph: u32, tilt: f32) -> PosedGlyph {
    let pose = GlyphPose {
        offset: (0.0, 0.0),
        tilt,
        center: (24.0, 24.0),
    };
    PosedGlyph {
        glyph,
        opacity: 0.8,
        pose,
    }
}

/// 傾いていない間に借りた絵のまま後で傾く字も、寸の合う新しい絵を傾けたときと同じ画素になる。
#[test]
fn a_glyph_that_tilts_later_has_borrowed_a_picture_of_its_own_size() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for writing in WRITINGS {
        for (k, compose) in scales_and_composes() {
            let (font, text) = ("Yu Gothic UI", "あg漢");
            let mut talk = Talk::on(rig, &b, IMAGE, font, text, writing, k, compose);
            let (window, what) = (talk.whole(), format!("{writing:?} {k} {compose:?}"));
            let mut tilted = |off: bool| {
                talk.exec.request_clear();
                talk.exec.forget_lines = true;
                REUSE_OFF.set(off);
                let first = talk.split_pictures(|t| t.render_with(vec![], vec![moving(1, 0.0)]));
                let then = talk.split_pictures(|t| t.render_with(vec![], vec![moving(1, 10.0)]));
                REUSE_OFF.set(false);
                assert_eq!((first[2], then), ((1, 1), [(0, 0); 3]), "{what}");
                let raw = talk.raw(window);
                talk.dirty_pool::<2>(64);
                raw
            };
            let (want, got) = (tilted(true), tilted(false));
            same_pixels(&what, talk.surface.size(), compose, &want, &got);
            rig = talk.end();
        }
    }
}

impl Talk {
    /// 行の覚えの 3 種類の絵の札（種類の並びは [`SPLIT`]）。
    fn watched(&self) -> [Vec<Weak<()>>; 3] {
        let row = &self.exec.fade_pictures.rows[&0];
        let (groups, moving) = (&row.glyphs.groups, &row.glyphs.shared);
        [
            row.rest.iter().map(|(_, p)| p.hold.watch()).collect(),
            groups
                .iter()
                .flat_map(|(_, p)| p)
                .map(|p| p.hold.watch())
                .collect(),
            moving.iter().flatten().map(|p| p.hold.watch()).collect(),
        ]
    }
}

/// 控え・行の覚え・節のうち、札を持つ所の数。
fn holders(watched: &[Vec<Weak<()>>; 3]) -> [Vec<usize>; 3] {
    let count = |of: &Vec<Weak<()>>| of.iter().map(Weak::strong_count).collect();
    watched.each_ref().map(count)
}

/// 途中の行の絵は、行の覚えと節の両方が使い終わった時に空き、それより前には空かない。空いた回には貸さない。
#[test]
fn pictures_of_a_row_in_progress_are_freed_when_the_row_and_its_node_let_go() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        let (text, writing) = ("あいうえお", WritingMode::HorizontalTb);
        let mut talk = Talk::on(rig, &b, IMAGE, "MS Gothic", text, writing, 1.25, compose);

        talk.render_with(vec![(1, 0.3), (2, 0.6)], vec![moving(3, 5.0)]);
        let first = talk.watched();
        assert_eq!(holders(&first), [vec![3], vec![3, 3], vec![3]]);

        let same = talk.split_pictures(|t| {
            t.render_with(vec![(1, 0.5), (2, 0.8)], vec![moving(3, 2.0)]);
        });
        assert_eq!(same, [(0, 0); 3], "濃さと姿だけの回");
        assert_eq!(holders(&first), [vec![3], vec![3, 3], vec![3]]);

        let settled = talk.split_pictures(|t| {
            t.render_with(vec![(2, 0.9)], vec![moving(3, 1.0)]);
        });
        assert_eq!(settled, [(1, 1), (0, 0), (0, 0)], "落ち着くだけの回");
        assert_eq!(holders(&first), [vec![1], vec![1, 3], vec![3]]);

        let second = talk.watched();
        let settled = talk.split_pictures(|t| t.render_with(vec![(2, 0.95)], vec![]));
        assert_eq!(
            settled,
            [(0, 1), (0, 0), (0, 0)],
            "前の回に空いた絵を借りる"
        );
        assert_eq!(holders(&second), [vec![1], vec![3], vec![3]]);

        let last = talk.watched();
        talk.render_with(vec![], vec![]);
        assert_eq!(
            holders(&last),
            [vec![1], vec![1], vec![1]],
            "全部が落ち着く"
        );

        talk.render_with(vec![(1, 0.3)], vec![moving(3, 5.0)]);
        let apart = talk.watched();
        assert_eq!(holders(&apart), [vec![3], vec![3], vec![3]]);
        talk.render_with(vec![(1, 0.4), (3, 0.5)], vec![]);
        assert_eq!(
            holders(&apart),
            [vec![1], vec![1], vec![1]],
            "分け方が替わる"
        );

        talk.render_with(vec![(1, 0.3)], vec![moving(3, 5.0)]);
        let shown = talk.watched();
        talk.exec.forget_fade_pictures();
        talk.exec.pictures().begin_frame(1.25, compose);
        talk.dirty::<8>((1, 1), false);
        assert_eq!(holders(&shown), [vec![2], vec![2], vec![2]], "節だけが使う");
        talk.render_with(vec![(1, 0.3)], vec![moving(3, 4.0)]);
        assert_eq!(
            holders(&shown),
            [vec![1], vec![1], vec![1]],
            "節の列が替わる"
        );
        rig = talk.end();
    }
}

/// 字が現れては落ち着く同じ台詞をくり返すと、2 巡目からは、どの種類の絵も作らない。
#[test]
fn a_repeated_talk_of_glyphs_in_progress_makes_no_pictures_after_a_warm_up() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for compose in COMPOSES {
        for moves in [false, true] {
            let (font, text) = ("MS Gothic", "あ\u{1f600}い漢うえお字");
            let writing = WritingMode::HorizontalTb;
            let mut talk = Talk::on(rig, &b, IMAGE, font, text, writing, 1.25, compose);
            let steps = growing(&b, &talk, font, text);
            let mut lap = || {
                talk.exec.request_clear();
                talk.exec.forget_lines = true;
                let rows = talk.row_pictures();
                let split = talk.split_pictures(|t| {
                    for (new, step) in steps.iter().enumerate() {
                        (t.canvas, t.window) = step.clone();
                        for age in [0.0, 0.2] {
                            let late = new.saturating_sub(1)..new + 1;
                            let opacity = |i: usize| 0.7 + age - 0.4 * (i + 1 - late.start) as f32;
                            if moves {
                                let posed = |i| moving(i as u32, 10.0 * opacity(i));
                                t.render_with(vec![], late.clone().map(posed).collect());
                            } else {
                                let faded = late.clone().map(|i| (i, opacity(i)));
                                t.render_with(faded.collect(), vec![]);
                            }
                        }
                    }
                    t.render_with(vec![], vec![]);
                });
                (split, talk.row_pictures().0 - rows.0)
            };
            let laps = [lap(), lap(), lap()];
            let what = format!("{compose:?} 動き={moves} {laps:?}");
            assert!(laps[0].0.iter().any(|(made, _)| *made > 0), "{what}");
            for (split, rows) in &laps[1..] {
                assert_eq!(split.map(|(made, _)| made), [0; 3], "{what}");
                assert_eq!(split.map(|(_, lent)| lent), laps[0].0.map(|(_, lent)| lent));
                assert_eq!(*rows, 0, "{what}");
            }
            rig = talk.end();
        }
    }
}

#[path = "viewbox_draw_reuse_art_tests.rs"]
mod art;
