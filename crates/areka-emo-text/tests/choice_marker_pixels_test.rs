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

const SQUARE: &str = "\
cursor.style,square
cursor.brush.color.r,105
cursor.brush.color.g,25
cursor.brush.color.b,25
cursor.pen.color.r,105
cursor.pen.color.g,25
cursor.pen.color.b,25
cursor.font.color.r,255
cursor.font.color.g,255
cursor.font.color.b,255";

#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// `cursor.*` を 1 つも書かない（線の色だけでも書くと反転の印でなくなる）。
    Invert,
    Square,
    NoMarker,
    Anchor,
}

impl Look {
    fn descript(self) -> &'static str {
        match self {
            Look::Invert => "font.color.r,30\nfont.color.g,60\nfont.color.b,120",
            Look::Square | Look::Anchor => SQUARE,
            Look::NoMarker => "cursor.style,none",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Look::Invert => "invert",
            Look::Square => "square",
            Look::NoMarker => "none",
            Look::Anchor => "anchor",
        }
    }

    fn span(self, s: &mut Script, text: &str) {
        if self == Look::Anchor {
            s.push(CueCommand::AnchorBegin {
                id: "anchor".to_owned(),
                references: Vec::new(),
            });
            s.text(text);
            s.push(CueCommand::AnchorEnd);
        } else {
            s.choice(text);
        }
    }

    /// 色と下線を付けた範囲（番号 0）と、行をまたぐ素の範囲（番号 1）を普通の字で挟む。返り値は番号 1 の現れる時刻。
    fn script(self) -> (Script, u32) {
        let mut s = Script::default();
        s.text("選ぶ");
        s.tag(&["color", "200", "40", "40"]);
        s.tag(&["underline", "1"]);
        self.span(&mut s, "はい");
        s.tag(&["default"]);
        let at = s.at;
        self.span(&mut s, "いいえ、ちがいます");
        s.text("後");
        (s, at)
    }
}

#[derive(Clone, Copy)]
struct Shot {
    look: Look,
    hover: Option<usize>,
    axes: Axes,
    /// 番号 1 の字が薄れている途中の時刻で撮る。
    midway: bool,
}

impl Shot {
    fn name(&self) -> String {
        format!(
            "{}-{}-{}-k{}{}{}",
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
        let (script, at) = self.look.script();
        // 台は書体の名前を定義の 1 行としてそのまま書くので、印の行を続けて渡せる。
        let font = format!("MS Gothic\n{}", self.look.descript());
        let reveal = self.midway.then_some(FADE);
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
}

/// 同じ場面のマウスの 3 つの状態（無い・番号 0・番号 1）を 1 組にして並べる。
fn shots() -> Vec<[Shot; 3]> {
    let group = |look, vertical, scale, place, midway| {
        [None, Some(0), Some(1)].map(|hover| Shot {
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
    for look in [Look::Invert, Look::Square, Look::NoMarker, Look::Anchor] {
        for vertical in [false, true] {
            for scale in [1.0, 1.25] {
                out.push(group(look, vertical, scale, Place::Balloon, false));
            }
        }
    }
    out.push(group(Look::Square, false, 1.0, Place::Balloon, true));
    out.push(group(Look::Square, false, 1.0, Place::Box, false));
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
