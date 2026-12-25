//! 字の絵の覚えを上限で手放しても、描き直しと表示中の行の画素が変わらない検査（実 GPU）。

use std::rc::Rc;

use super::*;

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
const VERTICAL: WritingMode = WritingMode::VerticalRl;

/// 向き・互いに違う絵文字の台詞 3 つ・台詞 1 つの絵文字の数（どれも前の手順へ倒れない並び）。
const TALKS: [(WritingMode, [&str; 3], usize); 2] = [
    (
        HORIZONTAL,
        [
            "\u{1f600}\u{1f34e}\u{1f308}",
            "\u{1f34a}\u{1f34b}\u{1f347}",
            "\u{1f436}\u{1f431}\u{1f42d}",
        ],
        3,
    ),
    (
        VERTICAL,
        [
            "1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}",
            "3\u{fe0f}\u{20e3}4\u{fe0f}\u{20e3}",
            "5\u{fe0f}\u{20e3}6\u{fe0f}\u{20e3}",
        ],
        2,
    ),
];

fn held(talk: &Talk) -> (u64, usize) {
    let mut held = (0, 0);
    let pictures = talk.exec.pictures();
    pictures.tally(|store| held = store.glyphs_held());
    held
}

fn limit(talk: &Talk, (bytes, count): (u64, usize)) {
    let pictures = talk.exec.pictures();
    pictures.tally(|store| store.limit_glyphs(bytes, count));
}

fn assert_within(what: &str, talk: &Talk, most: (u64, usize)) {
    let (bytes, count) = held(talk);
    assert!(
        bytes <= most.0 && count <= most.1,
        "{what}: 上限 {most:?} を越える ({bytes}, {count})"
    );
}

/// 使い回さない描きと一致することを確かめ、行は覚えを使った描きのまま残して、その画素と数を答える。
fn as_without_reuse(what: &str, talk: &mut Talk, show: &Show) -> (Vec<u8>, (u64, u64)) {
    let window = talk.whole();
    REUSE_OFF.set(true);
    talk.show_again(show);
    REUSE_OFF.set(false);
    let want = talk.raw(window);
    let count = talk.show_again(show);
    let got = talk.raw(window);
    same_pixels(what, talk.surface.size(), talk.compose, &want, &got);
    (got, drawn_and_placed(count))
}

/// 表示中の行（記録した命令の列を再生した画素）が `kept` のまま。
fn assert_kept(what: &str, talk: &mut Talk, kept: &[u8]) {
    let window = talk.whole();
    let got = talk.raw(window);
    same_pixels(what, talk.surface.size(), talk.compose, kept, &got);
}

/// 絵文字の書体の台詞ごとの行（組んだ足場の装置は、そのまま返す）。
fn said<const N: usize>(
    rig: Rig,
    b: &Bench,
    texts: [&str; N],
    writing: WritingMode,
    k: f32,
    compose: ComposeMode,
) -> (Rig, [(ContentCanvas, VisibleWindow); N]) {
    // 装置のディスパッチャはスレッドに 1 つなので、足場は作り直さずに回す。
    let mut rig = Some(rig);
    let said = texts.map(|text| {
        let before = rig.take().expect("足場");
        let talk = Talk::on(before, b, IMAGE, EMOJI_FONT, text, writing, k, compose);
        let said = (talk.canvas.clone(), talk.window);
        rig = Some(talk.end());
        said
    });
    (rig.expect("足場"), said)
}

/// 上限を越える種類の絵文字を順に描くと、手放した字形は描き直され、画素は使い回さない描きと同じ。
#[test]
fn glyphs_released_over_the_limit_are_drawn_again_with_the_same_pixels() {
    let b = Bench::new();
    let mut rig = Rig::new();
    for (writing, texts, n) in TALKS {
        for (k, compose) in scales_and_composes() {
            let (back, said) = said(rig, &b, texts, writing, k, compose);
            // 台詞 1 つ分の量を、上限なしで 1 回描いて測る。
            let mut talk = Talk::on(back, &b, IMAGE, EMOJI_FONT, texts[0], writing, k, compose);
            talk.show(&Settled);
            let one = held(&talk).0;
            let unlimited = (8 * 1024 * 1024, 256);
            for most in [
                unlimited,
                (unlimited.0, n + 1),
                (one * 3 / 2, unlimited.1),
                (unlimited.0, 1),
            ] {
                talk.exec.pictures().fail();
                limit(&talk, most);
                for round in 0..2 {
                    for (i, (canvas, window)) in said.iter().enumerate() {
                        (talk.canvas, talk.window) = (canvas.clone(), *window);
                        for (j, show) in [Settled, Fading(0..n), Moving(0..n)].iter().enumerate() {
                            let what = format!(
                                "{writing:?} {k} {compose:?} {most:?} {round} 周目 台詞 {i} {show:?}"
                            );
                            let (_, count) = as_without_reuse(&what, &mut talk, show);
                            assert_within(&what, &talk, most);
                            if (round, j) == (1, 0) {
                                // 上限が無ければ描かずに置くので、描いた数は手放した字形の描き直し。
                                let drawn = if most == unlimited { 0 } else { n as u64 };
                                assert_eq!(count, (drawn, n as u64), "{what}");
                            }
                        }
                    }
                }
            }
            rig = talk.end();
        }
    }
}

/// 描き手・描画面・台詞の行の組。
struct Place {
    exec: ViewboxExecutor,
    surface: TextSurface,
    canvas: ContentCanvas,
    window: VisibleWindow,
}

/// 同じ置き場を分け合う 2 つの場所。`talk` は使っている側の場所で、`idle` が残り。
struct Two {
    talk: Talk,
    idle: Place,
    used: usize,
}

impl Two {
    fn new(
        rig: Rig,
        b: &Bench,
        texts: [&str; 2],
        writing: WritingMode,
        k: f32,
        compose: ComposeMode,
    ) -> Two {
        let (rig, [second]) = said(rig, b, [texts[1]], writing, k, compose);
        let mut talk = Talk::on(rig, b, IMAGE, EMOJI_FONT, texts[0], writing, k, compose);
        let store = SharedPictures::default();
        let mut exec = || {
            let pictures = Rc::new(LayerPictures::new(&store));
            let fonts = Rc::clone(&talk.exec.fonts);
            let exec = ViewboxExecutor::new_shared(talk.rig.core(), fonts, pictures);
            let mut exec = exec.expect("描き手");
            exec.set_compose_mode(compose);
            exec
        };
        let (first, other) = (exec(), exec());
        talk.exec = first;
        let idle = Place {
            exec: other,
            surface: talk.rig.attach(IMAGE, k),
            canvas: second.0,
            window: second.1,
        };
        Two {
            talk,
            idle,
            used: 0,
        }
    }

    /// `place` 番の場所を使う。
    fn at(&mut self, place: usize) -> &mut Talk {
        if place != self.used {
            let (talk, idle) = (&mut self.talk, &mut self.idle);
            std::mem::swap(&mut talk.exec, &mut idle.exec);
            std::mem::swap(&mut talk.surface, &mut idle.surface);
            std::mem::swap(&mut talk.canvas, &mut idle.canvas);
            std::mem::swap(&mut talk.window, &mut idle.window);
            self.used = place;
        }
        &mut self.talk
    }

    fn end(self) -> Rig {
        let mut rig = self.talk.end();
        rig.keep(self.idle.exec);
        rig
    }
}

/// 上限を 0 にして手放し、ほかの場所で別の絵文字を描いても、表示中の行の画素は変わらない。
#[test]
fn a_row_on_display_keeps_its_pixels_after_its_pictures_are_released() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for (writing, [shown, other, _], n) in TALKS {
        for (k, compose) in scales_and_composes() {
            for show in [Settled, Fading(0..n), Moving(0..n)] {
                let what = format!("{writing:?} {k} {compose:?} {show:?}");
                let mut two = Two::new(rig, &b, [shown, other], writing, k, compose);
                let (kept, count) = as_without_reuse(&what, two.at(0), &show);
                assert_eq!(count.1, n as u64, "{what}: 覚えた絵を置いた行");
                assert!(held(&two.talk).1 >= n, "{what}");
                limit(&two.talk, (0, 0));
                assert_eq!(held(&two.talk), (0, 0), "{what}");
                assert_kept(&format!("{what} 手放した後"), two.at(0), &kept);
                as_without_reuse(&what, two.at(1), &show);
                assert_kept(&format!("{what} ほかを描いた後"), two.at(0), &kept);
                assert_eq!(held(&two.talk), (0, 0), "{what}");
                rig = two.end();
            }
        }
    }
}

/// 2 つの場所の合計が上限に収まり、片方が描いて相手の絵を手放させても、両方の行の画素は変わらない。
#[test]
fn two_places_share_one_limit_and_keep_their_rows() {
    let (b, mut rig) = (Bench::new(), Rig::new());
    for (writing, [first, second, third], n) in TALKS {
        for (k, compose) in scales_and_composes() {
            let what = format!("{writing:?} {k} {compose:?}");
            let (back, [third]) = said(rig, &b, [third], writing, k, compose);
            let mut two = Two::new(back, &b, [first, second], writing, k, compose);
            // 台詞 1 つは収まり、2 つ分は収まらない。
            let most = (8 * 1024 * 1024, n + 1);
            limit(&two.talk, most);
            let draw = |two: &mut Two, place: usize| {
                let got = as_without_reuse(&what, two.at(place), &Settled);
                assert_within(&what, &two.talk, most);
                got
            };
            let (left, _) = draw(&mut two, 0);
            let (right, _) = draw(&mut two, 1);
            assert_kept(&format!("{what} 左"), two.at(0), &left);
            // 右の台詞が左の絵を手放させたので、左は描き直す。
            let (left, count) = draw(&mut two, 0);
            assert_eq!(count, (n as u64, n as u64), "{what}: 左の描き直し");
            assert_kept(&format!("{what} 右"), two.at(1), &right);
            let talk = two.at(1);
            (talk.canvas, talk.window) = third;
            let (right, count) = draw(&mut two, 1);
            assert_eq!(count, (n as u64, n as u64), "{what}: 右の別の台詞");
            assert_kept(&format!("{what} 左"), two.at(0), &left);
            assert_kept(&format!("{what} 右"), two.at(1), &right);
            rig = two.end();
        }
    }
}
