//! 選択肢とアンカーの印の画素の書き出しと比べ（変更の前と後で見た目が変わらないことを手で確かめる道具）。
//!
//! - `choice_marker_pixels_write`: 環境変数 `CHOICE_MARKER_PIXEL_OUT`（`before` か `after`）で選んだ
//!   `target\choice-marker-pixels\<値>` へ、場面ごとに `<場面>.bgra`（幅と高さの u32 LE の後に
//!   premultiplied BGRA の行を詰めた生のバイト）を書く。
//! - `choice_marker_pixels_compare`: `before` と `after` を場面ごとに比べて違う画素の数を出し、1 つでも違えば
//!   （ファイルが無くても）赤。許容の幅は持たない。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

use std::path::{Path, PathBuf};

use dola::cue::CueCommand;
use wintf::ecs::color::ComposeMode;

use pixels::{Axes, Bench, FADE, FRAME_MS, MIDWAY_MS, Place, Script, differing};

const ENV: &str = "CHOICE_MARKER_PIXEL_OUT";
const HEADER_BYTES: usize = 8;

const MARKER_COLORS: &str = "\
cursor.brush.color.r,105
cursor.brush.color.g,25
cursor.brush.color.b,25
cursor.pen.color.r,105
cursor.pen.color.g,25
cursor.pen.color.b,25
cursor.font.color.r,255
cursor.font.color.g,255
cursor.font.color.b,255";

/// 台の文字の大きさと行送りと、文字の面の行送りの軸の寸（横書き・縦書き）。
const EM: f32 = 24.0;
const PITCH: f32 = 26.0;
const BLOCK_EXTENT: (f32, f32) = (184.0, 224.0);
/// 端の行の字の箱と面の端のすき間。線は外へ出るが、あふれの送りは起きない。
const EDGE_GAP: f32 = 0.25;

/// バルーンの定義の `cursor.*`（`anchor.*` は書かない）。
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// `cursor.*` を 1 つも書かない（線の色だけでも書くと反転の印でなくなる）。
    Invert,
    Square,
    Underline,
    NoMarker,
}

const LOOKS: [Look; 4] = [Look::Invert, Look::Square, Look::Underline, Look::NoMarker];

impl Look {
    fn descript(self) -> String {
        match self {
            Look::Invert => "font.color.r,30\nfont.color.g,60\nfont.color.b,120".to_owned(),
            Look::Square => format!("cursor.style,square\n{MARKER_COLORS}"),
            Look::Underline => format!("cursor.style,underline\n{MARKER_COLORS}"),
            Look::NoMarker => "cursor.style,none".to_owned(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Look::Invert => "invert",
            Look::Square => "square",
            Look::Underline => "underline",
            Look::NoMarker => "none",
        }
    }
}

/// 台本の形。どれも範囲を 2 つ（番号 0 と 1）持つ。
#[derive(Clone, Copy, PartialEq)]
enum Words {
    /// 選択肢: 色と下線を付けた範囲と、2 行に折り返す素の範囲。
    Choice,
    /// [`Words::Choice`] と同じ文のアンカー。
    Anchor,
    /// 範囲の中で色と大きさが変わり、`\f[underline,0]` の字が在る（下線は消えない）。
    Mixed,
    /// 作者の下線の字のすぐ後ろに続く。
    Joined,
    /// 選択肢（番号 1）を包む。
    Wrapping,
    /// 面の行送りの端の行（飾りの無い字だけ）。
    Edge,
    /// 面の行送りの端の行で、作者の下線の字のすぐ後ろに続く。
    EdgeJoined,
}

const ANCHOR_WORDS: [Words; 6] = [
    Words::Anchor,
    Words::Mixed,
    Words::Joined,
    Words::Wrapping,
    Words::Edge,
    Words::EdgeJoined,
];

fn anchor(s: &mut Script, body: impl FnOnce(&mut Script)) {
    s.push(CueCommand::AnchorBegin {
        id: "anchor".to_owned(),
        references: Vec::new(),
    });
    body(s);
    s.push(CueCommand::AnchorEnd);
}

fn underlined(s: &mut Script, text: &str) {
    s.tag(&["underline", "1"]);
    s.text(text);
    s.tag(&["default"]);
}

impl Words {
    fn name(self) -> &'static str {
        match self {
            Words::Choice => "choice",
            Words::Anchor => "anchor",
            Words::Mixed => "mixed",
            Words::Joined => "joined",
            Words::Wrapping => "wrapping",
            Words::Edge => "edge",
            Words::EdgeJoined => "edgejoined",
        }
    }

    fn at_edge(self) -> bool {
        matches!(self, Words::Edge | Words::EdgeJoined)
    }

    /// 端の行の書体は、下線が字の箱の外へ出て面の内側へ寄せられるもの。
    fn font(self) -> &'static str {
        if self.at_edge() {
            "Yu Gothic UI"
        } else {
            "MS Gothic"
        }
    }

    /// 返り値は番号 1 の現れる時刻。
    fn script(self, vertical: bool) -> (Script, u32) {
        let mut s = Script::default();
        let at;
        match self {
            Words::Choice | Words::Anchor => {
                let span = |s: &mut Script, text: &str| {
                    if self == Words::Anchor {
                        anchor(s, |s| s.text(text));
                    } else {
                        s.choice(text);
                    }
                };
                s.text("選ぶ");
                s.tag(&["color", "200", "40", "40"]);
                s.tag(&["underline", "1"]);
                span(&mut s, "はい");
                s.tag(&["default"]);
                at = s.at;
                span(&mut s, "いいえ、ちがいます");
                s.text("後");
            }
            Words::Mixed => {
                s.text("前");
                anchor(&mut s, |s| {
                    s.text("素");
                    s.tag(&["color", "200", "40", "40"]);
                    s.text("色");
                    s.tag(&["height", "36"]);
                    s.text("大");
                    s.tag(&["default"]);
                    s.tag(&["underline", "0"]);
                    s.text("無");
                    s.tag(&["default"]);
                });
                s.text("間");
                at = s.at;
                anchor(&mut s, |s| s.text("次"));
            }
            Words::Joined => {
                underlined(&mut s, "下線");
                anchor(&mut s, |s| s.text("はい"));
                s.text("間");
                at = s.at;
                anchor(&mut s, |s| s.text("次"));
            }
            Words::Wrapping => {
                s.text("前");
                let mut inner = 0;
                anchor(&mut s, |s| {
                    s.text("包む");
                    inner = s.at;
                    s.choice("選択");
                    s.text("尾");
                });
                at = inner;
            }
            Words::Edge | Words::EdgeJoined => {
                s.text("頭");
                let extent = if vertical {
                    BLOCK_EXTENT.1
                } else {
                    BLOCK_EXTENT.0
                };
                s.push(CueCommand::NewLine {
                    ratio: (extent - EM - EDGE_GAP) / PITCH,
                });
                if self == Words::EdgeJoined {
                    underlined(&mut s, "下");
                }
                anchor(&mut s, |s| s.text("はい"));
                s.text("間");
                at = s.at;
                anchor(&mut s, |s| s.text("次"));
            }
        }
        (s, at)
    }
}

#[derive(Clone, Copy)]
struct Shot {
    words: Words,
    look: Look,
    hover: Option<usize>,
    axes: Axes,
    /// 番号 1 の字が薄れている途中の時刻で撮る。
    midway: bool,
}

impl Shot {
    fn name(&self) -> String {
        format!(
            "{}-{}-{}-{}-k{}{}{}",
            self.words.name(),
            self.look.name(),
            self.hover
                .map_or("nohover".to_owned(), |i| format!("hover{i}")),
            if self.axes.vertical { "v" } else { "h" },
            self.axes.scale,
            if self.axes.place == Place::Box {
                "-box"
            } else {
                ""
            },
            if self.midway { "-midway" } else { "" },
        )
    }

    fn render(&self) -> Vec<u8> {
        self.render_with(self.midway.then_some(FADE))
    }

    fn render_with(&self, reveal: Option<&str>) -> Vec<u8> {
        let (script, at) = self.words.script(self.axes.vertical);
        // 台は書体の名前を定義の 1 行としてそのまま書くので、印の行を続けて渡せる。
        let font = format!("{}\n{}", self.words.font(), self.look.descript());
        let mut bench = Bench::with_script(&self.axes, &font, &script, &[reveal]);
        let place = bench.scenes[0].place.clone();
        bench.scenes[0]
            .rt
            .inject_choice_hover_at(&place, self.hover);
        if self.midway {
            for t in (0..=at + MIDWAY_MS).step_by(FRAME_MS as usize) {
                bench.advance(t);
            }
        } else {
            bench.advance(script.settled_ms());
        }
        let (width, height) = bench.scenes[0].size();
        let mut out = Vec::new();
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&bench.scenes[0].read(&bench.world));
        out
    }

    /// 面の行送りの端の 2 画素（横書きは下端の行・縦書きの右から左は左端の列）のうち、色の付いた画素の
    /// 多いほうの数。拡大率 1.25 の横書きでは、寄せた線が端の 1 画素手前で終わる。
    fn edge_ink(&self, image: &[u8]) -> usize {
        let side = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().expect("4 バイト"));
        let (width, height) = (side(0) as usize, side(4) as usize);
        let mut ink = [0; 2];
        for (i, px) in image[HEADER_BYTES..].as_chunks::<4>().0.iter().enumerate() {
            let from_edge = if self.axes.vertical {
                i % width
            } else {
                height - 1 - i / width
            };
            if from_edge < ink.len() && px[3] != 0 {
                ink[from_edge] += 1;
            }
        }
        ink[0].max(ink[1])
    }
}

/// 同じ場面のマウスの 3 つの状態（無い・番号 0・番号 1）を 1 組にして並べる。
fn shots() -> Vec<[Shot; 3]> {
    let group = |words, look, vertical, scale, place, midway| {
        [None, Some(0), Some(1)].map(|hover| Shot {
            words,
            look,
            hover,
            axes: Axes {
                vertical,
                scale,
                compose: ComposeMode::U8,
                place,
                word_wrap: false,
            },
            midway,
        })
    };
    let mut out = Vec::new();
    for look in LOOKS {
        for vertical in [false, true] {
            for scale in [1.0, 1.25] {
                for words in [Words::Choice].into_iter().chain(ANCHOR_WORDS) {
                    out.push(group(words, look, vertical, scale, Place::Balloon, false));
                }
                out.push(group(
                    Words::Anchor,
                    look,
                    vertical,
                    scale,
                    Place::Balloon,
                    true,
                ));
            }
        }
    }
    let square = |words, place, midway| group(words, Look::Square, false, 1.0, place, midway);
    out.push(square(Words::Choice, Place::Balloon, true));
    for words in [Words::Choice].into_iter().chain(ANCHOR_WORDS) {
        out.push(square(words, Place::Box, false));
    }
    out
}

fn shot_file(which: &str, shot: &Shot) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/choice-marker-pixels")
        .join(which)
        .join(format!("{}.bgra", shot.name()))
}

#[test]
#[ignore = "real GPU; writes target/choice-marker-pixels/<CHOICE_MARKER_PIXEL_OUT>"]
fn choice_marker_pixels_write() {
    let which = std::env::var(ENV).unwrap_or_default();
    assert!(
        which == "before" || which == "after",
        "{ENV} は before か after（今: {which:?}）"
    );
    for group in shots() {
        let images = group.each_ref().map(Shot::render);
        let [plain, first, second] = &images;
        let changed =
            [(plain, first), (plain, second), (first, second)].map(|(a, b)| differing(a, b));
        println!("{}: hover changes {changed:?} pixels", group[0].name());
        assert!(
            support::opaque_count(&plain[HEADER_BYTES..]) > 0,
            "{}: 画素が全部透明",
            group[0].name()
        );
        assert!(
            changed
                .iter()
                .all(|n| (*n == 0) == (group[0].look == Look::NoMarker)),
            "{}: 印の有無がマウスで変わる画素の数 {changed:?} と合わない",
            group[0].name()
        );
        if group[0].words.at_edge() {
            let ink = group[0].edge_ink(plain);
            assert!(
                ink as f32 >= 2.0 * EM * group[0].axes.scale,
                "{}: 面の端に下線が無い（色の付いた画素 {ink}）",
                group[0].name()
            );
        }
        if group[0].midway {
            let whole = group[0].render_with(None);
            assert!(
                differing(plain, &whole) > 0,
                "{}: 薄れている途中の字が無い",
                group[0].name()
            );
        }
        for (shot, image) in group.iter().zip(&images) {
            let path = shot_file(&which, shot);
            std::fs::create_dir_all(path.parent().expect("書き出しの置き場"))
                .expect("書き出しの置き場");
            std::fs::write(&path, image).expect("書き出し");
        }
    }
}

#[test]
#[ignore = "compares target/choice-marker-pixels/before with after"]
fn choice_marker_pixels_compare() {
    let load = |which: &str, shot: &Shot| {
        std::fs::read(shot_file(which, shot))
            .ok()
            .filter(|raw| raw.len() > HEADER_BYTES)
    };
    let mut red = Vec::new();
    for shot in shots().iter().flatten() {
        let name = shot.name();
        match (load("before", shot), load("after", shot)) {
            (Some(before), Some(after)) => {
                let n = differing(&before, &after);
                println!("{name}: {n} differing pixels");
                if n > 0 {
                    red.push(format!("{name}: {n}"));
                }
            }
            (before, after) => red.push(format!(
                "{name}: missing (before: {}, after: {})",
                before.is_some(),
                after.is_some()
            )),
        }
    }
    assert!(red.is_empty(), "前と後の画素が違う: {red:#?}");
}
