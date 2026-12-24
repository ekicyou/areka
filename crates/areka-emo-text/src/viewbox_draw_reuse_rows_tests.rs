//! 描き手の本番の道の行が、覚えた字の絵の有り無しで 1 バイトも違わない検査（実 GPU）。

use bevy_ecs::hierarchy::Children;
use wintf::ecs::VisualDrawContent;

use super::*;

const IMAGE: (u32, u32) = (300, 200);
const WRITINGS: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

impl Talk {
    /// 行の節の命令の列を、区画の物理ピクセルの `window` だけ透明な的へ再生した画素（8 ビットへ直さない）。
    fn raw(&mut self, window: PxRect) -> Vec<u8> {
        let scroll = self.surface.lines().scroll();
        let world = self.rig.tree_world();
        let rows = world.get::<Children>(scroll).expect("行の節");
        let lists: Vec<_> = rows
            .iter()
            .filter_map(|row| world.get::<VisualDrawContent>(*row))
            .map(|content| content.command_list.clone())
            .collect();
        let size = (
            (window.right - window.left) as u32,
            (window.bottom - window.top) as u32,
        );
        let dc: &ID2D1DeviceContext = self.exec.dc.as_interface();
        let raw = draw_offscreen_raw(dc, size, self.compose, || {
            let at = Matrix3x2::translation(-window.left as f32, -window.top as f32);
            for list in &lists {
                // SAFETY: 同じ DC で記録して閉じた命令の列を、描いている最中に再生する。
                unsafe {
                    dc.SetTransform(&at);
                    dc.DrawImage(
                        list.as_interface::<ID2D1CommandList>(),
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                }
            }
        });
        assert!(raw.iter().any(|v| *v != 0), "何か描く");
        raw
    }

    fn whole(&self) -> PxRect {
        let (w, h) = self.surface.size();
        PxRect {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        }
    }

    /// 空の覚えから 2 回描き、どちらも前の手順と一致することを確かめ、2 回目の数を答える。
    fn counted(&mut self, what: &str, show: &Show, window: PxRect) -> (u64, u64) {
        self.exec.pictures().fail();
        let first = (self.show_again(show), self.raw(window));
        let again = (self.show_again(show), self.raw(window));
        REUSE_OFF.set(true);
        let off = self.show_again(show);
        REUSE_OFF.set(false);
        assert_eq!(drawn_and_placed(off), (0, 0), "{what}: 切った描き");
        let want = self.raw(window);
        let size = (
            (window.right - window.left) as u32,
            (window.bottom - window.top) as u32,
        );
        for (how, (_, got)) in [("初めて", &first), ("覚えた後", &again)] {
            same_pixels(&format!("{what} {how}"), size, self.compose, &want, got);
        }
        assert_eq!(first.0.placed, again.0.placed, "{what}: 置いた数");
        drawn_and_placed(again.0)
    }
}

/// 覚えた後の（前の手順で描いた色つきの字形, 置いた絵）。落ち着いた行・途中の行・動く行の順。
type Shows = [(u64, u64); 3];

/// 行 1 つの見本。
struct Row {
    font: &'static str,
    text: &'static str,
    dress: fn(&mut Talk),
    /// 途中か動いている字。
    part: Range<usize>,
    /// 横書き・縦書きの順の、`U8` と `F16` の数。
    counts: [[Shows; 2]; 2],
}

fn plain(_: &mut Talk) {}

fn compare_rows(rows: &[Row]) {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for row in rows {
        for (w, writing) in WRITINGS.into_iter().enumerate() {
            for (k, compose) in scales_and_composes() {
                let mut talk = Talk::on(rig, &b, IMAGE, row.font, row.text, writing, k, compose);
                (row.dress)(&mut talk);
                let (part, window) = (row.part.clone(), talk.whole());
                let what = format!("{} {} {writing:?} {k} {compose:?}", row.font, row.text);
                let got = [Settled, Fading(part.clone()), Moving(part)]
                    .map(|show| talk.counted(&format!("{what} {show:?}"), &show, window));
                let want = row.counts[w][usize::from(compose == ComposeMode::F16)];
                assert_eq!(got, want, "{what}");
                rig = talk.end();
            }
        }
    }
}

/// 途中の行では、字ごとに別の絵へ描くので、隣の字に重なる絵文字も置く。
const PLACED: Shows = [(0, 1); 3];
const PLACED_WHILE_FADING: Shows = [(1, 0), (0, 1), (0, 1)];

/// 単色の字の間・並び・混ざった走り・つないだ絵文字の行。
#[test]
fn rows_of_emoji_keep_their_pixels_settled_fading_and_moving() {
    let row = |font, text, part, counts| Row {
        font,
        text,
        dress: plain,
        part,
        counts,
    };
    compare_rows(&[
        row(
            "MS Gothic",
            "あ\u{1f600}漢",
            1..2,
            [[PLACED; 2], [PLACED_WHILE_FADING, PLACED]],
        ),
        row(
            "Yu Gothic UI",
            "\u{1f600}\u{1f34e}\u{1f308}",
            1..2,
            [[[(0, 3); 3]; 2], [[(2, 1), (0, 3), (0, 3)]; 2]],
        ),
        row(
            EMOJI_FONT,
            "12\u{1f600}34ああ\u{1f34e}",
            2..4,
            [
                [[(1, 1), (0, 2), (0, 2)]; 2],
                [[(2, 0), (1, 1), (1, 1)], [(0, 2); 3]],
            ],
        ),
        row(
            EMOJI_FONT,
            "\u{1f1ef}\u{1f1f5}\u{1f600}",
            1..2,
            [[PLACED_WHILE_FADING; 2]; 2],
        ),
        row(
            EMOJI_FONT,
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{2764}\u{fe0f}",
            0..1,
            [[[(0, 1), (0, 2), (0, 2)]; 2]; 2],
        ),
        row(
            EMOJI_FONT,
            "\u{1f44d}\u{1f3fd}\u{1f44d}",
            1..2,
            [[[(0, 2); 3]; 2], [[(0, 1), (0, 2), (0, 2)]; 2]],
        ),
    ]);
}

/// 太字と斜体の字の隣・色の違う走りの後ろの、空白をはさむ走り・ホバーの帯の上の行。
#[test]
fn dressed_rows_of_emoji_keep_their_pixels() {
    let emphasis: fn(&mut Talk) = |t| {
        t.dress(0..3, |look| {
            look.bold = true;
            look.italic = true;
        })
    };
    let first_colored: fn(&mut Talk) = |t| t.dress(0..1, |look| look.color = (180, 70, 20));
    compare_rows(&[
        Row {
            font: "MS Gothic",
            text: "漢\u{1f600}f",
            dress: emphasis,
            part: 1..3,
            counts: [[PLACED_WHILE_FADING, PLACED]; 2],
        },
        Row {
            font: "Yu Gothic UI",
            text: "漢\u{1f600}f",
            dress: emphasis,
            part: 1..3,
            counts: [[PLACED_WHILE_FADING, PLACED]; 2],
        },
        Row {
            font: EMOJI_FONT,
            text: "\u{1f308}\u{1f600}  \u{1f34e}",
            dress: first_colored,
            part: 1..2,
            counts: [[[(0, 3); 3]; 2], [[(1, 2), (0, 3), (0, 3)]; 2]],
        },
        Row {
            font: EMOJI_FONT,
            text: "\u{1f600}\u{3000}\u{1f34e}",
            dress: |t| t.hover(0),
            part: 2..3,
            counts: [[[(1, 1); 3], [(0, 2); 3]]; 2],
        },
    ]);
}

/// 色つきかを聞けない台詞は、絵を 1 つも置かずに前の手順と同じ画素になる。
#[test]
fn a_talk_that_cannot_ask_about_its_glyphs_is_drawn_directly() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for writing in WRITINGS {
        for compose in COMPOSES {
            let text = "あ\u{1f600}\u{1f34e}漢";
            let mut talk = Talk::on(rig, &b, IMAGE, "MS Gothic", text, writing, 1.25, compose);
            for show in [Settled, Fading(1..2), Moving(1..2)] {
                let (what, window) = (format!("{writing:?} {compose:?} {show:?}"), talk.whole());
                FAIL_ASKING.set(true);
                let got = talk.counted(&what, &show, window);
                FAIL_ASKING.set(false);
                assert_eq!(got, (2, 0), "{what}");
            }
            rig = talk.end();
        }
    }
}

/// 台詞の切れ目を挟まずにホバーを付けて外しても、どの時点も前の手順と同じ画素で、帯の上の字だけを直に描く。
#[test]
fn hovering_and_leaving_without_a_talk_boundary_keeps_the_pixels() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for writing in WRITINGS {
        for (k, compose) in scales_and_composes() {
            let text = "\u{1f600}\u{3000}\u{1f34e}";
            let mut talk = Talk::on(rig, &b, IMAGE, EMOJI_FONT, text, writing, k, compose);
            let (bare, window) = (talk.canvas.clone(), talk.whole());
            let mut pass = |off| {
                talk.exec.request_clear();
                talk.exec.forget_lines = true;
                REUSE_OFF.set(off);
                let steps = [None, Some(2), None, Some(0), None].map(|hovered| {
                    talk.canvas = bare.clone();
                    talk.hover(hovered.unwrap_or(0));
                    if let (None, ResidentContent::Choice(choice)) =
                        (hovered, &mut talk.canvas.residents[0].content)
                    {
                        (choice.hovered, choice.highlight) = (None, None);
                    }
                    let count = talk.show(&Settled);
                    (drawn_and_placed(count), talk.raw(window))
                });
                REUSE_OFF.set(false);
                steps
            };
            let (got, want) = (pass(false), pass(true));
            let what = format!("{writing:?} {k} {compose:?}");
            let on_band = if compose == ComposeMode::U8 {
                (2, 1)
            } else {
                (1, 2)
            };
            let counts = [(2, 2), on_band, (0, 2), on_band, (0, 2)];
            assert_eq!(got.each_ref().map(|(count, _)| *count), counts, "{what}");
            let size = talk.surface.size();
            for (i, ((_, got), (_, want))) in got.iter().zip(&want).enumerate() {
                same_pixels(&format!("{what} {i}"), size, compose, want, got);
            }
            rig = talk.end();
        }
    }
}

/// 絵の最大の寸を越える行では、区切りの境をまたぐ絵文字も、その隣も、前の手順と同じ画素になる。
#[test]
fn an_emoji_across_two_tiles_keeps_its_pixels() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    let k = 2.0;
    // SAFETY: 生きている DC の値を読むだけ。
    let most = unsafe {
        b.context
            .as_interface::<ID2D1DeviceContext>()
            .GetMaximumBitmapSize()
    };
    // 16 画素の全角の字は、拡大率 2 で 32 画素進む。
    let before = most as usize / 32 - 1;
    let text = format!("{}\u{1f600}\u{1f34e}漢", "あ".repeat(before));
    for compose in COMPOSES {
        let image = (most / 2 + 200, 60);
        let writing = WritingMode::HorizontalTb;
        let mut talk = Talk::on(rig, &b, image, "MS Gothic", &text, writing, k, compose);
        let window = PxRect {
            left: most as i32 - 200,
            right: most as i32 + 200,
            ..talk.whole()
        };
        for (show, want) in [
            (Settled, (4, 2)),
            (Fading(before..before + 1), (4, 2)),
            (Moving(before..before + 1), (4, 2)),
        ] {
            let what = format!("{compose:?} {show:?}");
            let got = talk.counted(&what, &show, window);
            assert_eq!(got, want, "{what}");
        }
        rig = talk.end();
    }
}

#[path = "viewbox_draw_reuse_limit_tests.rs"]
mod limit;

#[path = "viewbox_draw_picture_life_tests.rs"]
mod life;
