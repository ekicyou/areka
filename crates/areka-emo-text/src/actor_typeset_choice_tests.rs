//! 禁則・ぶら下げで折り返した後の、選択肢の押せる範囲・強調の帯・下線・スクロール・フェードの検査。
//!
//! 台本を本番と同じ経路で流し、本番の提示（実 GPU）が描いた画素と、同じ提示が作った当たりの写しを比べる。
//! 字は既定の ＭＳ ゴシックの 20 画素（全角 20・半角 10）で、折り返し基準は 150、絶対上限は 190。
//! 横書きと 2 つの縦書きで行内軸の寸法を同じにし、行内の位置は 3 方向で同じ期待値を使う。

use areka_parsers::balloon::parse_str;
use dola::TimePoint;
use dola::cue::ActorKey;
use dola::time::testing::ms;

use super::super::TextSlotBinding;
use super::super::lookahead_tests::{ANCHOR, Delivery, Rig};
use super::super::test_support::{balloon, com_world, read_back, row_px};
use super::super::typeset_tests::{CHAR, definition};
use super::fade::line_fades;
use super::present_frame;
use crate::layout::PositionedLine;
use crate::place::PlaceKey;
use crate::writing::WritingMode;

const KERO: &str = "1";
const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];
/// 画像の大きさ（行内軸・行送り軸）。
const INLINE: u32 = 190;
const BLOCK: u32 = 200;
const WRAP_BASIS: f32 = 150.0;

/// 画像の（幅, 高さ）。
fn image(mode: WritingMode, block: u32) -> (u32, u32) {
    match mode {
        WritingMode::HorizontalTb => (INLINE, block),
        WritingMode::VerticalRl | WritingMode::VerticalLr => (block, INLINE),
    }
}

/// 書字方向のキー。最初の行を、行送りの始まりの側の端に置く。
fn direction(mode: WritingMode, block: u32) -> String {
    let (name, x) = match mode {
        WritingMode::HorizontalTb => return String::new(),
        WritingMode::VerticalRl => ("vertical_rl", block),
        WritingMode::VerticalLr => ("vertical_lr", 0),
    };
    format!("writing_mode,{name}\nwordwrappoint.y,150\norigin.x,{x}\n")
}

/// 矩形（左, 上, 右, 下）の、行内軸と行送り軸の範囲。
fn axes(mode: WritingMode, (l, t, r, b): (f32, f32, f32, f32)) -> [(f32, f32); 2] {
    match mode {
        WritingMode::HorizontalTb => [(l, r), (t, b)],
        WritingMode::VerticalRl | WritingMode::VerticalLr => [(t, b), (l, r)],
    }
}

/// 行の行送り軸の範囲。
fn block_of(mode: WritingMode, line: &PositionedLine) -> (f32, f32) {
    let r = line.rect;
    axes(mode, (r.left, r.top, r.right, r.bottom))[1]
}

/// 押せる範囲 1 つの（選択肢の ID, 行, 行内の始まり, 行内の終わり, その範囲に見えている字）。
type Hit<'a> = (&'a str, usize, f32, f32, &'a str);

/// 台本を出し終えるまで 1 段階ずつ提示した普通のバルーン。
struct Stand {
    rig: Rig,
    place: PlaceKey,
    now: TimePoint,
    mode: WritingMode,
    image: (u32, u32),
}

impl Stand {
    fn new(script: &str, definition: &str, mode: WritingMode) -> Stand {
        Stand::with_block(script, definition, mode, BLOCK)
    }

    /// 行送り軸の大きさが `block` の画像に出す。
    fn with_block(script: &str, definition: &str, mode: WritingMode, block: u32) -> Stand {
        let image = image(mode, block);
        let mut stand = Stand {
            rig: Rig::new(),
            place: balloon(KERO),
            now: ANCHOR,
            mode,
            image,
        };
        let (world, window, slot) = com_world();
        stand.rig.world = world;
        stand.rig.runtime.borrow_mut().register_actor_binding(
            ActorKey::from(KERO),
            TextSlotBinding::new(slot, window, 1.0, image, image),
            &parse_str(&(definition.to_owned() + &direction(mode, block)), None),
        );
        let mut talk = stand
            .rig
            .play(&format!("\\1{script}"), ANCHOR, Delivery::Staged);
        for t in talk.times.clone() {
            talk.tick(t);
            stand.now = talk.at(t);
            stand.present();
        }
        stand
    }

    fn present(&mut self) {
        let mut rt = self.rig.runtime.borrow_mut();
        rt.advance(self.now);
        present_frame(&mut rt, &mut self.rig.world, self.now).expect("提示");
    }

    /// 提示が使った行の列。
    fn lines(&self) -> Vec<PositionedLine> {
        let rt = self.rig.runtime.borrow();
        let memo = rt.surfaces[&self.place].frame_memo.as_ref();
        memo.expect("提示した").lines.clone()
    }

    fn rows(&self) -> Vec<String> {
        let text = |line: &PositionedLine| line.glyphs.iter().map(|g| &*g.text).collect();
        self.lines().iter().map(text).collect()
    }

    /// 描き手が面へ反映した送りの量。
    fn scrolled(&self) -> f32 {
        let rt = self.rig.runtime.borrow();
        rt.surfaces[&self.place].executor.scroll_state().committed as f32
    }

    fn pixels(&mut self) -> Vec<u8> {
        let rt = self.rig.runtime.borrow();
        read_back(&rt, &mut self.rig.world, &self.place.actor)
    }

    fn pixels_with_hover(&mut self, hover: Option<usize>) -> Vec<u8> {
        let actor = &self.place.actor;
        let mut rt = self.rig.runtime.borrow_mut();
        rt.inject_choice_hover(actor, hover);
        drop(rt);
        self.present();
        self.pixels()
    }

    /// 押せる範囲が `want` のとおりで、見えている字の端と一致し、帯がちょうどその画素を塗る。
    /// 送り出されて見えない行の範囲は幅か高さが無く、`want` に入らない。
    fn assert_hits(&mut self, case: &str, want: &[Hit]) {
        let (lines, scrolled, mode) = (self.lines(), self.scrolled(), self.mode);
        let case = &format!("{mode:?} {case}");
        let rt = self.rig.runtime.borrow();
        let hits = rt.choice_hit_rows(&self.place.actor).to_vec();
        drop(rt);
        let seen: Vec<_> = hits
            .iter()
            .filter(|h| h.rect.left < h.rect.right && h.rect.top < h.rect.bottom)
            .collect();
        let spots: Vec<_> = seen
            .iter()
            .map(|hit| {
                let r = hit.rect;
                let [inline, block] = axes(mode, (r.left, r.top, r.right, r.bottom));
                let under = |line: &&PositionedLine| {
                    let (near, far) = block_of(mode, line);
                    let middle = (near + far) / 2.0 + scrolled;
                    block.0 < middle && middle < block.1
                };
                let at = lines.iter().position(|line| under(&line));
                let at = at.unwrap_or_else(|| panic!("{case}: 行の上にある {hit:?}"));
                let glyphs = lines.iter().filter(under).flat_map(|line| &line.glyphs);
                let glyphs = glyphs.filter(|g| {
                    let middle = g.inline_pos + g.advance / 2.0;
                    g.advance > 0.0 && inline.0 < middle && middle < inline.1
                });
                (at, inline, glyphs.map(|g| &*g.text).collect::<String>())
            })
            .collect();
        let got: Vec<Hit> = seen
            .iter()
            .zip(&spots)
            .map(|(hit, (at, inline, text))| (&*hit.id, *at, inline.0, inline.1, &**text))
            .collect();
        assert_eq!(got, want, "{case}");

        let plain = self.pixels_with_hover(None);
        let ordinals: std::collections::BTreeSet<usize> = hits.iter().map(|h| h.ordinal).collect();
        for ordinal in ordinals {
            let hovered = self.pixels_with_hover(Some(ordinal));
            let bands: Vec<_> = seen
                .iter()
                .filter(|h| h.ordinal == ordinal)
                .map(|h| row_px(h))
                .collect();
            for (at, (before, after)) in plain
                .as_chunks::<4>()
                .0
                .iter()
                .zip(hovered.as_chunks::<4>().0.iter())
                .enumerate()
            {
                let (x, y) = (at as u32 % self.image.0, at as u32 / self.image.0);
                let in_band = bands
                    .iter()
                    .any(|&(l, t, r, b)| (l..r).contains(&x) && (t..b).contains(&y));
                if in_band {
                    assert_eq!(after[3], 255, "{case} {ordinal}: 帯の中 ({x},{y})");
                } else {
                    assert_eq!(after, before, "{case} {ordinal}: 帯の外 ({x},{y})");
                }
            }
        }
        self.pixels_with_hover(None);
    }

    /// 強調の帯を割り当てた（行, 選択肢の番号）。
    fn banded(&self) -> Vec<(usize, usize)> {
        let rt = self.rig.runtime.borrow();
        let memo = rt.surfaces[&self.place].frame_memo.as_ref();
        let segments = &memo.expect("提示した").segments;
        segments.iter().map(|s| (s.line_index, s.ordinal)).collect()
    }

    /// 画素の行送り軸の位置 `at` の行。下線は字の箱の外へ出ることがある（横書きは下、縦書きは左）
    /// ので、下線の側の隣の行までの間もその行とみなす。
    fn row_of(&self, at: u32) -> usize {
        let (lines, at) = (self.lines(), at as f32);
        let blocks: Vec<_> = lines.iter().map(|l| block_of(self.mode, l)).collect();
        match self.mode {
            WritingMode::HorizontalTb => blocks.iter().rposition(|b| b.0 <= at),
            WritingMode::VerticalRl => blocks.iter().rposition(|b| at < b.1),
            WritingMode::VerticalLr => blocks.iter().position(|b| at < b.1),
        }
        .expect("行の中")
    }
}

fn normal(hanging: &str) -> String {
    definition(CHAR, "normal", hanging)
}

/// 追い出しで 2 行に分かれた選択肢は、どちらの行の字も同じ選択肢として押せる。
#[test]
fn a_choice_split_by_kinsoku_is_pressable_on_both_rows() {
    const TALK: &str = "あいう\\q[えおかき。,yes]\\q[いや,no]";
    for mode in MODES {
        let anywhere = Stand::new(TALK, &definition(CHAR, "anywhere", "none"), mode);
        assert_eq!(anywhere.rows(), ["あいうえおかき", "。いや"], "{mode:?}");
        let mut stand = Stand::new(TALK, &normal("none"), mode);
        assert_eq!(
            stand.rows(),
            ["あいうえおか", "き。いや"],
            "前提: 追い出し {mode:?}"
        );
        stand.assert_hits(
            "追い出し",
            &[
                ("yes", 0, 60.0, 120.0, "えおか"),
                ("yes", 1, 0.0, 40.0, "き。"),
                ("no", 1, 40.0, 80.0, "いや"),
            ],
        );
    }
}

/// 折り返し基準の外へぶら下げた句読点も、選択肢・アンカーの押せる範囲と帯に入る。
#[test]
fn a_hung_mark_is_inside_the_hit_and_the_band() {
    let cases = [
        ("あいうえお\\q[かき。,yes]\\q[いや,no]", "yes"),
        ("あいうえお\\_a[link]かき。\\_a\\q[いや,no]", "link"),
    ];
    for (mode, (talk, id)) in MODES.into_iter().flat_map(|m| cases.map(|c| (m, c))) {
        let mut stand = Stand::new(talk, &normal("allow-end"), mode);
        assert_eq!(
            stand.rows(),
            ["あいうえおかき。", "いや"],
            "{mode:?} {talk}"
        );
        let lines = stand.lines();
        let mark = lines[0].glyphs.last().expect("句読点");
        assert!(
            mark.inline_pos + mark.advance > WRAP_BASIS,
            "前提: 基準の外にある: {mode:?} {mark:?}"
        );
        stand.assert_hits(
            talk,
            &[
                (id, 0, 100.0, 160.0, "かき。"),
                ("no", 1, 0.0, 40.0, "いや"),
            ],
        );
    }
}

/// 表示しない空白には、押せる範囲も帯も割り当てない。前後の字の範囲はずれない。
#[test]
fn an_undisplayed_space_has_neither_hit_nor_band() {
    type Case<'a> = (&'a str, [&'a str; 2], &'a [Hit<'a>], &'a [(usize, usize)]);
    let cases: [Case; 2] = [
        (
            "あいう\\q[えおかき  くけ,yes]\\q[いや,no]",
            ["あいうえおかき ", "くけいや"],
            &[
                ("yes", 0, 60.0, 150.0, "えおかき "),
                ("yes", 1, 0.0, 40.0, "くけ"),
                ("no", 1, 40.0, 80.0, "いや"),
            ],
            &[(0, 0), (1, 0), (1, 1)],
        ),
        // 選択肢の頭の空白だけが前の行の末尾に残る。
        (
            "あいうえおかき \\q[ くけ,yes]\\q[いや,no]",
            ["あいうえおかき ", "くけいや"],
            &[("yes", 1, 0.0, 40.0, "くけ"), ("no", 1, 40.0, 80.0, "いや")],
            &[(1, 0), (1, 1)],
        ),
    ];
    for (mode, (talk, rows, hits, banded)) in MODES.into_iter().flat_map(|m| cases.map(|c| (m, c)))
    {
        let mut stand = Stand::new(talk, &normal("none"), mode);
        assert_eq!(stand.rows(), rows, "{mode:?} {talk}");
        assert_undisplayed_space_at_the_end(&stand.lines()[0]);
        stand.assert_hits(talk, hits);
        assert_eq!(stand.banded(), banded, "{mode:?} {talk}");
    }
}

/// 前提: 行の末尾に、見えている空白の後ろの表示しない空白が 1 つある。
fn assert_undisplayed_space_at_the_end(line: &PositionedLine) {
    let glyphs = line.glyphs.iter().rev().take(2);
    let glyphs: Vec<_> = glyphs.map(|g| (&*g.text, g.advance)).collect();
    assert_eq!(glyphs, [("", 0.0), (" ", 10.0)]);
}

/// 禁則・ぶら下げで増えた行の分だけ送り、押せる範囲と帯も見えている字と一緒に動く。
#[test]
fn rows_added_by_kinsoku_scroll_the_hits_with_the_glyphs() {
    const TALK: &str = "\\q[あい,old]うえお「『きくけ\\q[こさ。す,yes]";
    let cases: [(&str, &str, &[&str], &[Hit]); 3] = [
        (
            "anywhere",
            "none",
            &["あいうえお「『", "きくけこさ。す"],
            &[
                ("old", 0, 0.0, 40.0, "あい"),
                ("yes", 1, 60.0, 140.0, "こさ。す"),
            ],
        ),
        (
            "normal",
            "none",
            &["あいうえお", "「『きくけこ", "さ。す"],
            &[
                ("yes", 1, 100.0, 120.0, "こ"),
                ("yes", 2, 0.0, 60.0, "さ。す"),
            ],
        ),
        (
            "normal",
            "allow-end",
            &["あいうえお", "「『きくけこさ。", "す"],
            &[
                ("yes", 1, 100.0, 160.0, "こさ。"),
                ("yes", 2, 0.0, 20.0, "す"),
            ],
        ),
    ];
    for (mode, (line_break, hanging, rows, hits)) in
        MODES.into_iter().flat_map(|m| cases.map(|c| (m, c)))
    {
        let lines = Stand::new(TALK, &normal("none"), mode).lines();
        let pitch = block_of(mode, &lines[1]).0 - block_of(mode, &lines[0]).0;
        // ちょうど 2 行が入る大きさ。
        let block = pitch.abs().ceil() as u32 + 20;
        let case = format!("{line_break} {hanging}");
        let setting = definition(CHAR, line_break, hanging);
        let mut stand = Stand::with_block(TALK, &setting, mode, block);
        assert_eq!(stand.rows(), rows, "{mode:?} {case}");
        let pushed_out = rows.len() - 2;
        assert_eq!(
            stand.scrolled(),
            -(pitch * pushed_out as f32).round(),
            "{mode:?} {case}: 増えた行の分だけ送る"
        );
        stand.assert_hits(&case, hits);
    }
}

/// 表示しない空白の後ろでも、下線は指定した字に沿う所にだけ引かれる。ぶら下げた句読点にも引かれる。
#[test]
fn underlines_stay_under_their_glyphs() {
    const ON: &str = "\\f[underline,1]";
    const OFF: &str = "\\f[underline,0]";
    // （台詞, ぶら下げ, 行, 行ごとの下線の行内の範囲）。`<` と `>` の間に下線を引く。
    let cases = [
        (
            "あいうえおかき  く<けこ>さ",
            "none",
            ["あいうえおかき ", "くけこさ"],
            [0..0, 20..60],
        ),
        // 表示しない空白から下線が始まる。
        (
            "あいうえおかき < くけ>こ",
            "none",
            ["あいうえおかき ", "くけこ"],
            [0..0, 0..40],
        ),
        (
            "あいうえお<かき。く>け",
            "allow-end",
            ["あいうえおかき。", "くけ"],
            [100..160, 0..20],
        ),
    ];
    for (mode, (talk, hanging, rows, want)) in MODES
        .into_iter()
        .flat_map(|m| cases.clone().map(|c| (m, c)))
    {
        let shot = |on: &str, off: &str| {
            let script = talk.replace('<', on).replace('>', off);
            let mut stand = Stand::new(&script, &normal(hanging), mode);
            assert_eq!(stand.rows(), rows, "{mode:?} {talk}");
            let pixels = stand.pixels();
            (stand, pixels)
        };
        let ((stand, plain), (_, lined)) = (shot("", ""), shot(ON, OFF));
        if hanging == "none" {
            assert_undisplayed_space_at_the_end(&stand.lines()[0]);
        }
        let mut inlines = [const { std::collections::BTreeSet::new() }; 2];
        let pixels = plain
            .as_chunks::<4>()
            .0
            .iter()
            .zip(lined.as_chunks::<4>().0.iter());
        for (at, _) in pixels.enumerate().filter(|(_, (a, b))| a != b) {
            let (x, y) = (at as u32 % stand.image.0, at as u32 / stand.image.0);
            let (inline, block) = match mode {
                WritingMode::HorizontalTb => (x, y),
                WritingMode::VerticalRl | WritingMode::VerticalLr => (y, x),
            };
            inlines[stand.row_of(block)].insert(inline);
        }
        for (row, (inlines, want)) in inlines.iter().zip(want).enumerate() {
            let inlines: Vec<u32> = inlines.iter().copied().collect();
            assert_eq!(inlines, Vec::from_iter(want), "{mode:?} {talk} {row}");
        }
    }
}

/// 表示しない空白の後ろの字も、空白を消さない設定と同じ時刻に同じ濃さで現れる。
#[test]
fn glyphs_after_an_undisplayed_space_fade_at_their_own_times() {
    const TALK: &str = "\\1あいうえおかき  くけこ";
    for mode in MODES {
        let fading = |line_break: &str| {
            let definition = definition(CHAR, line_break, "none")
                + "text_reveal,fade,200\n"
                + &direction(mode, BLOCK);
            let mut rig = Rig::new();
            rig.attach(KERO, &parse_str(&definition, None), image(mode, BLOCK));
            let mut talk = rig.play(TALK, ANCHOR, Delivery::Staged);
            let place = balloon(KERO);
            let frames: Vec<Vec<(usize, String, f32)>> = (0..=900)
                .step_by(25)
                .map(|t| {
                    talk.tick(ms(t));
                    let now = talk.at(ms(t));
                    let lines = rig.lines(&place, now);
                    let rt = rig.runtime.borrow();
                    let Some(state) = rt.state().place_state(&place) else {
                        return Vec::new();
                    };
                    let fades = line_fades(state, &rt.layout_input[&place], now, &lines);
                    let glyphs = fades.iter().flat_map(|fade| {
                        let glyphs = &lines[fade.line].glyphs;
                        let of = |&(at, opacity): &(usize, f32)| {
                            (fade.line, glyphs[at].text.to_string(), opacity)
                        };
                        fade.glyphs.iter().map(of).collect::<Vec<_>>()
                    });
                    glyphs.collect()
                })
                .collect();
            let end = talk.at(ms(900));
            (frames, rig.lines(&place, end))
        };
        let (normal, lines) = fading("normal");
        assert_undisplayed_space_at_the_end(&lines[0]);
        let (kept, lines) = fading("anywhere");
        assert_eq!(&*lines[1].glyphs[0].text, " ", "前提: 空白が行頭に残る");

        // 前後の字がどちらも薄れている途中なので、間の消した空白も、消さなければ薄れている途中である。
        let mid = &normal[525 / 25];
        let texts: Vec<_> = mid.iter().map(|(line, text, _)| (*line, &**text)).collect();
        assert_eq!(texts, [(0, " "), (1, "く"), (1, "け")]);
        assert_eq!(kept[525 / 25].len(), 4, "前提: 空白も薄れている途中");
        assert!(mid.iter().all(|&(_, _, o)| 0.0 < o && o < 1.0), "{mid:?}");
        assert!(
            mid.is_sorted_by(|a, b| a.2 > b.2),
            "先の字ほど濃い: {mid:?}"
        );

        for (at, (normal, kept)) in normal.iter().zip(&kept).enumerate() {
            let without_dropped = kept
                .iter()
                .filter(|(line, text, _)| (*line, &**text) != (1, " "));
            assert!(
                normal.iter().eq(without_dropped),
                "{mode:?} {at}: {normal:?} {kept:?}"
            );
        }
    }
}
