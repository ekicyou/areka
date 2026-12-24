//! 色つきの字形のインクの測り方と、走りを字形ごとに分ける描き方の使い捨ての測り（実 GPU）。

use super::probes::{Axis, by_position, mode_name};
use super::*;

use std::collections::BTreeMap;
use std::ops::Range;

use crate::viewbox::PxRect;

/// 書体の名前・太字・斜体。
pub(super) type Look = (&'static str, bool, bool);
pub(super) const PLAIN: Look = (EMOJI_FONT, false, false);
pub(super) const BOLD: Look = (EMOJI_FONT, true, false);
const ITALIC: Look = (EMOJI_FONT, false, true);
const BOLD_ITALIC: Look = (EMOJI_FONT, true, true);

pub(super) const SAMPLES: [(&str, &str); 14] = [
    ("adjacent", EMOJI),
    ("heart", "\u{2764}\u{fe0f}"),
    ("heart+face", "\u{2764}\u{fe0f}\u{1f600}"),
    ("keycap", "1\u{fe0f}\u{20e3}"),
    ("keycap*2", "1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}"),
    ("family", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"),
    (
        "family+face",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{1f600}",
    ),
    ("flag", "\u{1f1ef}\u{1f1f5}"),
    ("flag+face", "\u{1f1ef}\u{1f1f5}\u{1f600}"),
    ("digits+face", "12\u{1f600}34"),
    ("digit+face", "5\u{1f600}"),
    ("face space apple", "\u{1f600} \u{1f34e}"),
    ("skin tone", "\u{1f44d}\u{1f3fd}\u{1f44d}"),
    ("heart as text", "\u{2764}\u{fe0e}\u{1f600}"),
];

/// 走りの切れ目だけを見る見本（ほかの測りの数に入れない）。
const LISTED_ONLY: [(&str, &str); 7] = [
    ("face*2", "\u{1f600}\u{1f600}"),
    ("apple*2", "\u{1f34e}\u{1f34e}"),
    ("rainbow*2+face", "\u{1f308}\u{1f308}\u{1f600}"),
    ("face+rainbow*2", "\u{1f600}\u{1f308}\u{1f308}"),
    ("face*3", "\u{1f600}\u{1f600}\u{1f600}"),
    ("two faces", "\u{1f600}\u{1f603}"),
    ("heart*2", "\u{2764}\u{fe0f}\u{2764}\u{fe0f}"),
];

/// 的の物理ピクセルで、走りの原点を置く所（`k`=2 の字形 1 つのはみ出しより内側）。
pub(super) const HOME: f32 = 80.0;

pub(super) fn slice(run: &Unit, range: Range<usize>) -> (Unit, f32) {
    let unit = Unit {
        glyphs: run.glyphs[range.clone()].to_vec(),
        advances: run.advances[range.clone()].to_vec(),
        offsets: match run.offsets.is_empty() {
            true => Vec::new(),
            false => run.offsets[range.clone()].to_vec(),
        },
        ..run.clone()
    };
    (unit, run.advances[..range.start].iter().sum())
}

pub(super) fn canvas_size(run: &Unit, k: f32, vertical: bool) -> (u32, u32) {
    let along = (HOME * 2.0 + run.length() * k).ceil() as u32;
    let across = (HOME * 2.0) as u32;
    if vertical {
        (across, along)
    } else {
        (along, across)
    }
}

/// 的の物理ピクセルの `(x, y)` に来る原点。
pub(super) fn origin_at((x, y): (f32, f32), world: &Matrix3x2) -> Vector2 {
    Vector2 {
        x: (x - world.m31) / world.m11,
        y: (y - world.m32) / world.m11,
    }
}

pub(super) fn turned_of(painter: &Painter, run: &Unit, at: Vector2) -> Matrix3x2 {
    painter
        .turned(at, run.angle, run.sideways.as_bool())
        .expect("向き")
}

/// 走りの一部を、走り全体の変換 `turned` のまま描く（色つきなら真）。
pub(super) fn draw_part(painter: &Painter, unit: &Unit, at: Vector2, turned: &Matrix3x2) -> bool {
    let brush: ID2D1Brush = painter.brush.clone().into();
    if color_unit(painter, unit, at, &brush, turned) {
        return true;
    }
    painter.to_row().expect("続きを閉じる");
    // SAFETY: 描いている最中の DC と、呼び出しの間生きている走りと筆。
    unit.with_run(|run| unsafe {
        painter.dc.SetTransform(turned);
        painter
            .dc
            .DrawGlyphRun(at, run, None, &painter.brush, unit.mode);
    });
    false
}

pub(super) fn glyph_bounds(b: &Bench, unit: &Unit, at: Vector2, turned: &Matrix3x2) -> D2D_RECT_F {
    let mut out = D2D_RECT_F::default();
    // SAFETY: 生きている DC と走り。書き込み先は生きている局所の値。
    unit.with_run(|run| unsafe {
        b.dc.SetTransform(turned);
        b.dc.GetGlyphRunWorldBounds(at, run, unit.mode, &mut out)
            .ok()
            .expect("GetGlyphRunWorldBounds");
    });
    out
}

/// 描いている最中に、的を命令の列へ替えて単位を記録し、その範囲を測って的を戻す。
pub(super) fn list_bounds(
    b: &Bench,
    painter: &Painter,
    unit: &Unit,
    at: Vector2,
    turned: &Matrix3x2,
) -> D2D_RECT_F {
    let direct = b.painter(
        &painter.row,
        &painter.brush,
        painter.world,
        ColorPath::Direct,
    );
    let mut out = D2D_RECT_F::default();
    // SAFETY: 描いている最中の DC の的を生きている命令の列へ替え、測った後に元の的へ戻す。
    unsafe {
        let list = b.dc.CreateCommandList().expect("命令の列");
        b.dc.SetTarget(&list);
        draw_part(&direct, unit, at, turned);
        b.dc.SetTarget(&painter.row);
        list.Close().ok().expect("Close");
        b.dc.SetTransform(&Matrix3x2::identity());
        b.dc.GetImageWorldBounds(&list, &mut out)
            .ok()
            .expect("GetImageWorldBounds");
        b.dc.SetTransform(&painter.world);
    }
    out
}

pub(super) fn outward(r: &D2D_RECT_F) -> PxRect {
    PxRect {
        left: r.left.floor() as i32,
        top: r.top.floor() as i32,
        right: r.right.ceil() as i32,
        bottom: r.bottom.ceil() as i32,
    }
}

/// 何か描かれた画素を囲む矩形。
pub(super) fn ink_box(raw: &[u8], size: (u32, u32), mode: ComposeMode) -> Option<PxRect> {
    let row = size.0 as usize * pixel_bytes(mode) as usize;
    let (mut out, blank): (Option<PxRect>, _) = (None, vec![0; row]);
    for (y, line) in (0..).zip(raw.chunks(row)) {
        if line == blank {
            continue;
        }
        let inked = |p: &&u8| **p != 0;
        let (Some(first), Some(last)) = (
            line.iter().position(|p| inked(&p)),
            line.iter().rposition(|p| inked(&p)),
        ) else {
            continue;
        };
        let x = |i: usize| (i / pixel_bytes(mode) as usize) as i32;
        let here = PxRect {
            left: x(first),
            top: y,
            right: x(last) + 1,
            bottom: y + 1,
        };
        out = Some(out.map_or(here, |had| PxRect {
            left: had.left.min(here.left),
            right: had.right.max(here.right),
            bottom: here.bottom,
            ..had
        }));
    }
    out
}

/// 測った矩形が、どこかの辺で足りない画素の数と広すぎる画素の数の最大。
fn misfit(rect: PxRect, ink: PxRect) -> (i32, i32) {
    let slack = [
        ink.left.saturating_sub(rect.left),
        ink.top.saturating_sub(rect.top),
        rect.right.saturating_sub(ink.right),
        rect.bottom.saturating_sub(ink.bottom),
    ];
    let small = slack.iter().map(|s| -s).max().unwrap_or(0).max(0);
    (small, slack.into_iter().max().unwrap_or(0).max(0))
}

/// 色つきか・インクが在るか。
pub(super) fn kind(b: &Bench, unit: &Unit) -> (bool, bool) {
    let (mode, size) = (ComposeMode::U8, (160, 160));
    let world = scaled(1.25, (0.0, 0.0));
    let mut color = false;
    let raw = b.frame(mode, size, world, |p| {
        let at = origin_at((HOME, HOME), &world);
        color = draw_part(p, unit, at, &turned_of(p, unit, at));
    });
    (color, ink_box(&raw, size, mode).is_some())
}

/// 走りの字形の並び（`番号:送り(ずれ):種類`。C=色つき・M=単色・B=見えない・c=色つきと答えるがインクが無い）。
fn glyph_list(b: &Bench, run: &Unit) -> String {
    let list: Vec<String> = (0..run.glyphs.len())
        .map(|i| {
            let mark = match kind(b, &run.glyph(i).0) {
                (true, true) => 'C',
                (false, true) => 'M',
                (false, false) => 'B',
                (true, false) => 'c',
            };
            let shift = match run.offsets.get(i) {
                Some(o) if o.advanceOffset != 0.0 || o.ascenderOffset != 0.0 => {
                    format!("({:.3},{:.3})", o.advanceOffset, o.ascenderOffset)
                }
                _ => String::new(),
            };
            format!("{}:{:.3}{shift}:{mark}", run.glyphs[i], run.advances[i])
        })
        .collect();
    list.join(" ")
}

/// 走り全体の色の分けの 1 回の答え（部分ごとの `形[字形の番号]`。色つきの字形が無ければ空）。
pub(super) fn color_parts(b: &Bench, run: &Unit) -> String {
    let mut out = Vec::new();
    b.frame(ComposeMode::U8, (8, 8), scaled(1.0, (0.0, 0.0)), |p| {
        run.with_run(|r| {
            let Ok(parts) = p.translate(Vector2::zero(), r, None, run.mode) else {
                return;
            };
            loop {
                let (mut more, mut part) = (BOOL(0), std::ptr::null());
                // SAFETY: 列挙を進めて今の部分を読むだけ。部分は次の `MoveNext` まで生きている。
                let (format, glyphs) = unsafe {
                    parts.MoveNext(&mut more).ok().expect("MoveNext");
                    if !more.as_bool() {
                        return;
                    }
                    parts.GetCurrentRun(&mut part).ok().expect("GetCurrentRun");
                    let run = &(*part).base.glyphRun;
                    let glyphs = run.glyphCount as usize;
                    (
                        (*part).glyphImageFormat,
                        std::slice::from_raw_parts(run.glyphIndices, glyphs),
                    )
                };
                out.push(format!("{format:#x}{glyphs:?}"));
            }
        });
    });
    out.join("")
}

/// 見本の台詞の、走りごとの字形の並びを出す。
#[test]
#[ignore = "real GPU"]
fn samples_list_the_glyphs_of_their_runs() {
    let b = Bench::real_gpu();
    for font in [EMOJI_FONT, "MS Gothic", "Yu Gothic UI"] {
        b.require_font(font);
        for (name, text) in SAMPLES.into_iter().chain(LISTED_ONLY) {
            let [flat, tall] = [false, true].map(|vertical| {
                let runs = b.runs(text, (font, false, false), vertical);
                let lists: Vec<String> = runs
                    .iter()
                    .map(|(_, run)| format!("{} => {}", glyph_list(&b, run), color_parts(&b, run)))
                    .collect();
                format!("[{}]", lists.join("] ["))
            });
            eprintln!("{font} | {name} | {flat}");
            if tall != flat {
                eprintln!("{font} | {name} | vertical {tall}");
            }
        }
    }
}

/// インクの測り方 1 つの外れ方。
#[derive(Default)]
struct Fit {
    placed: usize,
    small: usize,
    most_small: i32,
    most_large: i32,
    worst: String,
}

impl Fit {
    fn note(&mut self, tag: impl FnOnce() -> String, (small, large): (i32, i32)) {
        self.placed += 1;
        self.small += usize::from(small > 0);
        self.most_large = self.most_large.max(large);
        if small > self.most_small {
            self.most_small = small;
            self.worst = tag();
        }
    }

    fn line(&self) -> String {
        format!(
            "n={} short={} short_max={} wide_max={} {}",
            self.placed, self.small, self.most_small, self.most_large, self.worst
        )
    }
}

/// 3 つの測り方（走りの範囲・命令の列の範囲・読み戻した画素）を並べ、足りない画素と広すぎる画素を数える。
#[test]
#[ignore = "real GPU, long"]
fn ink_bounds_against_the_pixels_read_back() {
    compare_ink(&Bench::real_gpu(), &[PLAIN, BOLD, ITALIC, BOLD_ITALIC]);
}

/// 塗りの木を使わない COLR の層でも、同じ比べをする。
#[test]
#[ignore = "real GPU, long"]
fn ink_bounds_of_color_layers_against_the_pixels_read_back() {
    compare_ink(&Bench::real_gpu_with_layers(), &[PLAIN]);
}

fn compare_ink(b: &Bench, looks: &[Look]) {
    let started = std::time::Instant::now();
    let base = PxRect {
        left: 10,
        top: 10,
        right: 20,
        bottom: 20,
    };
    assert_eq!(misfit(base, base), (0, 0));
    assert_eq!(misfit(base.translate(1, 0), base), (1, 1), "較正");

    let near = 1.0 / 8192.0;
    let fractions: Vec<f32> = (0..32)
        .map(|i| i as f32 / 32.0)
        .chain((0..4).flat_map(|i| {
            let step = (2 * i + 1) as f32 / 8.0;
            [step - near, step + near]
        }))
        .collect();
    let mut fits: BTreeMap<String, Fit> = BTreeMap::new();
    for &look in looks {
        for vertical in [false, true] {
            let run = b.emoji_run(EMOJI, vertical);
            let styled = b.runs(EMOJI, look, vertical).swap_remove(0).1;
            assert_eq!(styled.glyphs, run.glyphs, "同じ字形の並び");
            let mut units: Vec<(String, Unit)> = vec![("run".into(), styled)];
            for (name, text) in SAMPLES {
                for (_, run) in b.runs(text, look, vertical) {
                    for i in 0..run.glyphs.len() {
                        let unit = run.glyph(i).0;
                        if units.iter().all(|(_, had)| had.glyphs != unit.glyphs) {
                            units.push((format!("{name}#{i}"), unit));
                        }
                    }
                }
            }
            for (name, unit) in &units {
                let (color, inked) = kind(b, unit);
                for k in SCALES {
                    let world = scaled(k, (-1.0, 1.0));
                    let size = canvas_size(unit, k, vertical);
                    let spots: Vec<Vector2> = fractions
                        .iter()
                        .flat_map(|f| [(*f, 0.0), (0.0, *f), (*f, *f)])
                        .map(|(x, y)| origin_at((HOME + x, HOME + y), &world))
                        .collect();
                    let modes = if k == 1.25 { &MODES[..] } else { &MODES[..1] };
                    for &mode in modes {
                        let mut rects = Vec::new();
                        let measured = b.frame(mode, size, world, |p| {
                            for at in &spots {
                                let turned = turned_of(p, unit, *at);
                                rects.push((
                                    glyph_bounds(b, unit, *at, &turned),
                                    list_bounds(b, p, unit, *at, &turned),
                                ));
                            }
                            draw_now(p, unit, spots[1]);
                        });
                        let plain = b.frame(mode, size, world, |p| draw_now(p, unit, spots[1]));
                        assert!(measured == plain, "測っても行の絵は変わらない");
                        if !inked {
                            if k == 1.0 {
                                eprintln!(
                                    "blank {name} v={vertical} {look:?}: {:?} {:?}",
                                    rects[0].0, rects[0].1
                                );
                            }
                            continue;
                        }
                        for (at, (run_rect, list_rect)) in spots.iter().zip(&rects) {
                            let raw = b.frame(mode, size, world, |p| draw_now(p, unit, *at));
                            let ink = ink_box(&raw, size, mode).expect("墨が出る");
                            let kind = if color { "color" } else { "mono" };
                            let style = match (look.1, look.2) {
                                (false, false) => "plain",
                                (true, false) => "bold",
                                (false, true) => "italic",
                                (true, true) => "bold-italic",
                            };
                            for (how, rect) in [("run ", run_rect), ("list", list_rect)] {
                                let row = format!("{how} {kind} {style} v={vertical} k={k}");
                                let tag = || format!("{name} at={at:?} rect={rect:?} ink={ink:?}");
                                let fit = misfit(outward(rect), ink);
                                fits.entry(row).or_default().note(tag, fit);
                            }
                        }
                    }
                }
            }
        }
    }
    for (row, fit) in &fits {
        eprintln!("{row}: {}", fit.line());
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 分けて描く 1 片（字形の並び・走りの原点からの送り・色つきか）。
pub(super) struct Piece {
    pub unit: Unit,
    pub pen: f32,
    pub color: bool,
}

/// 色つきの字形は 1 つずつ、続く単色の字形はまとめ、見えない字形は飛ばす。
pub(super) fn pieces(b: &Bench, run: &Unit) -> Vec<Piece> {
    let kinds: Vec<_> = (0..run.glyphs.len())
        .map(|i| kind(b, &run.glyph(i).0))
        .collect();
    let mut ranges: Vec<(Range<usize>, bool)> = Vec::new();
    for (i, &(color, inked)) in kinds.iter().enumerate() {
        match ranges.last_mut() {
            _ if !inked => {}
            Some((range, false)) if !color && range.end == i => range.end = i + 1,
            _ => ranges.push((i..i + 1, color)),
        }
    }
    ranges
        .into_iter()
        .map(|(range, color)| {
            let (unit, pen) = slice(run, range);
            Piece { unit, pen, color }
        })
        .collect()
}

/// 並んだ絵文字の隣どうしの、行の中の向きの隙間（負は重なり）を、測った矩形と読み戻した画素で出す。
#[test]
#[ignore = "real GPU"]
fn neighbouring_emoji_gaps_by_bounds_and_by_pixels() {
    let b = Bench::real_gpu();
    let mode = ComposeMode::U8;
    for vertical in [false, true] {
        let run = b.emoji_run(
            "\u{1f600}\u{1f34e}\u{1f308}\u{2764}\u{fe0f}\u{1f600}",
            vertical,
        );
        for k in SCALES {
            let world = scaled(k, (-1.0, 1.0));
            let size = canvas_size(&run, k, vertical);
            let (mut by_rect, mut by_ink) = ([i32::MAX, i32::MIN], [i32::MAX, i32::MIN]);
            for step in 0..16 {
                let f = step as f32 / 16.0;
                let at = origin_at((HOME + f, HOME + f), &world);
                let (mut rects, mut inks) = (Vec::new(), Vec::new());
                for i in 0..run.glyphs.len() {
                    let (unit, pen) = run.glyph(i);
                    let here = Vector2 {
                        x: at.x + pen,
                        y: at.y,
                    };
                    b.frame(mode, size, world, |p| {
                        let turned = turned_of(p, &run, at);
                        rects.push(outward(&list_bounds(&b, p, &unit, here, &turned)));
                    });
                    let raw = b.frame(mode, size, world, |p| {
                        draw_part(p, &unit, here, &turned_of(p, &run, at));
                    });
                    inks.push(ink_box(&raw, size, mode).expect("墨が出る"));
                }
                for (rects, range) in [(&rects, &mut by_rect), (&inks, &mut by_ink)] {
                    for pair in rects.windows(2) {
                        let gap = match vertical {
                            true => pair[1].top - pair[0].bottom,
                            false => pair[1].left - pair[0].right,
                        };
                        *range = [range[0].min(gap), range[1].max(gap)];
                    }
                }
            }
            eprintln!("v={vertical} k={k}: gap by bounds={by_rect:?} by pixels={by_ink:?}");
        }
    }
}

/// 分けた片の描き方。
#[derive(Clone, Copy)]
enum Way {
    /// 走り全体の変換と、送りの和を足した原点で直に描く。
    Row,
    /// `Row` と同じ変換と原点で、この寸の絵へ焼いて置く。
    Baked((u32, u32)),
    /// 色つきの字形を、その字形から始まる走りとして（変換も原点もその字形から求めて）直に描く。
    Alone,
}

/// 走りを片ごとに描く。
fn split_frame(
    b: &Bench,
    (mode, size, world): (ComposeMode, (u32, u32), Matrix3x2),
    (run, pieces, at): (&Unit, &[Piece], Vector2),
    way: Way,
) -> Vec<u8> {
    b.frame(mode, size, world, |p| {
        let turned = turned_of(p, run, at);
        for piece in pieces {
            let inline = Vector2 {
                x: at.x + piece.pen,
                y: at.y,
            };
            match way {
                Way::Baked(size) if piece.color => {
                    let baked = b.bake(p, (&piece.unit, inline), &turned, (0, 0), size);
                    b.place(p, &baked, split(device(&turned, inline)).0);
                }
                Way::Alone if piece.color => {
                    let head = match turned.m12 == 0.0 {
                        true => inline,
                        false => Vector2 {
                            x: at.x,
                            y: at.y + piece.pen,
                        },
                    };
                    assert!(draw_part(
                        p,
                        &piece.unit,
                        head,
                        &turned_of(p, &piece.unit, head)
                    ));
                }
                _ => assert_eq!(draw_part(p, &piece.unit, inline, &turned), piece.color),
            }
        }
    })
}

/// 命令の列で測った片のインクの、色つきどうし・色つきと単色の重なり。
fn overlap(
    b: &Bench,
    (size, world): ((u32, u32), Matrix3x2),
    (run, pieces, at): (&Unit, &[Piece], Vector2),
) -> &'static str {
    let mut rects = Vec::new();
    b.frame(ComposeMode::U8, size, world, |p| {
        let turned = turned_of(p, run, at);
        for piece in pieces {
            let at = Vector2 {
                x: at.x + piece.pen,
                y: at.y,
            };
            rects.push(outward(&list_bounds(b, p, &piece.unit, at, &turned)));
        }
    });
    let mut found = "clear";
    for (i, a) in rects.iter().enumerate() {
        for (j, c) in rects.iter().enumerate().skip(i + 1) {
            if a.intersect(*c).is_some() {
                if pieces[i].color && pieces[j].color {
                    return "color-over-color";
                }
                found = "color-over-mono";
            }
        }
    }
    found
}

#[derive(Default)]
struct Apart {
    compared: usize,
    failed: usize,
    pixels: usize,
    most: u8,
    worst: String,
}

impl Apart {
    fn note(&mut self, tag: impl FnOnce() -> String, (pixels, most): (usize, u8)) {
        self.compared += 1;
        self.failed += usize::from(pixels > 0);
        self.pixels += pixels;
        if pixels > 0 && (self.worst.is_empty() || most > self.most) {
            self.most = most;
            self.worst = tag();
        }
    }
}

/// 走り全体の絵が切り替わる原点（向き `axis` に 1 画素の間。切り替わった後の最初の `f32`）。
pub(super) fn flips(
    b: &Bench,
    (size, world): ((u32, u32), Matrix3x2),
    run: &Unit,
    axis: Axis,
) -> Vec<Vector2> {
    let home = origin_at((HOME, HOME), &world);
    let spot = |v: f32| match axis {
        Axis::Y => Vector2 { x: home.x, y: v },
        _ => Vector2 { x: v, y: home.y },
    };
    let shot = |v: f32| b.frame(ComposeMode::U8, size, world, |p| draw_now(p, run, spot(v)));
    let from = if axis == Axis::Y { home.y } else { home.x };
    switches(from, 1.0 / world.m11, shot)
        .into_iter()
        .map(spot)
        .collect()
}

/// `from` から `long` の間を 64 に刻み、`shot` の絵が切り替わる値（切り替わった後の最初の `f32`）を集める。
pub(super) fn switches(from: f32, long: f32, shot: impl Fn(f32) -> Vec<u8>) -> Vec<f32> {
    let step = long / 64.0;
    let (mut low_shot, mut out) = (shot(from), Vec::new());
    for i in 0..64 {
        let mut start = from + i as f32 * step;
        let end = from + (i + 1) as f32 * step;
        let last = shot(end);
        // 1 つの刻みの中で、違う字形が続けて切り替わることがある。
        while low_shot != last {
            let (mut low, mut high) = (start, end);
            loop {
                let middle = low + (high - low) / 2.0;
                if middle <= low || middle >= high {
                    break;
                }
                if shot(middle) == low_shot {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            out.push(high);
            (start, low_shot) = (high, shot(high));
        }
    }
    out
}

pub(super) fn nudged(at: Vector2, axis: Axis, ulps: i32) -> Vector2 {
    let nudge = |v: f32| f32::from_bits(v.to_bits().wrapping_add_signed(ulps));
    match axis {
        Axis::Y => Vector2 {
            y: nudge(at.y),
            ..at
        },
        _ => Vector2 {
            x: nudge(at.x),
            ..at
        },
    }
}

/// 送りを半画素外した分け方と、送りを詰めて重ねた走りを、比べと重なりの判定が見つける。
#[test]
#[ignore = "real GPU"]
fn a_wrong_split_and_an_overlapping_run_are_detected() {
    let b = Bench::real_gpu();
    for vertical in [false, true] {
        let run = b.emoji_run(EMOJI, vertical);
        let world = scaled(1.25, (-1.0, 1.0));
        let size = canvas_size(&run, 1.25, vertical);
        let at = origin_at((HOME, HOME), &world);
        for mode in MODES {
            let input = (mode, size, world);
            let whole = b.frame(mode, size, world, |p| draw_now(p, &run, at));
            assert!(colored(&whole, size, mode) > 500, "色つきで出る");
            let mut parts = pieces(&b, &run);
            assert_eq!(parts.len(), 3);
            let apart = overlap(&b, (size, world), (&run, &parts, at));
            parts[1].pen += 0.5 / 1.25;
            let wrong = split_frame(&b, input, (&run, &parts, at), Way::Row);
            let found = by_position((&whole, &wrong), mode, size, Axis::X, &[0])[0];
            let tight = Unit {
                advances: run.advances.iter().map(|a| a * 0.4).collect(),
                ..run.clone()
            };
            let parts = pieces(&b, &tight);
            let covered = overlap(&b, (size, world), (&tight, &parts, at));
            eprintln!(
                "{} v={vertical} as laid out: {apart} shifted: {found:?} tight: {covered}",
                mode_name(mode)
            );
            assert!(found.0 > 0, "半画素の外れが見つかる");
            assert!(vertical || apart == "clear", "横に並ぶ絵文字は離れている");
            assert_eq!(covered, "color-over-color");
        }
    }
}

/// 走りを分けて描いた画素・分けて焼いて置いた画素を、絵の切り替わる原点のごく近くで走り全体の描きと比べる。
#[test]
#[ignore = "real GPU, long"]
fn runs_split_by_glyph_against_the_whole_run() {
    compare_splits(&Bench::real_gpu(), &[("plain", PLAIN)]);
}

/// 塗りの木を使わない COLR の層でも、同じ比べをする。
#[test]
#[ignore = "real GPU, long"]
fn runs_of_color_layers_split_by_glyph_against_the_whole_run() {
    compare_splits(&Bench::real_gpu_with_layers(), &[("plain", PLAIN)]);
}

/// 太字・斜体の走りでも同じ比べをする。
#[test]
#[ignore = "real GPU, long"]
fn styled_runs_split_by_glyph_against_the_whole_run() {
    compare_splits(
        &Bench::real_gpu(),
        &[
            ("bold", BOLD),
            ("italic", ITALIC),
            ("bold-italic", BOLD_ITALIC),
        ],
    );
}

fn compare_splits(b: &Bench, looks: &[(&str, Look)]) {
    let started = std::time::Instant::now();
    let mut tallies: BTreeMap<String, Apart> = BTreeMap::new();
    for &(style, look) in looks {
        for (name, text) in SAMPLES {
            // 割る所が無い見本と、ほかの見本に似た走りが在る見本は省く。飾りつきは 2 つの見本だけで見る。
            let left_out = [
                "heart",
                "keycap",
                "family",
                "flag",
                "digit+face",
                "heart as text",
            ];
            let styled = ["adjacent", "digits+face"].contains(&name);
            if left_out.contains(&name) || (style != "plain" && !styled) {
                continue;
            }
            for vertical in [false, true] {
                for (n, (_, run)) in b.runs(text, look, vertical).into_iter().enumerate() {
                    let parts = pieces(b, &run);
                    if !parts.iter().any(|p| p.color) {
                        continue;
                    }
                    let class = match parts.iter().all(|p| p.color) {
                        true => "color-only".to_string(),
                        false => format!("mixed({name})"),
                    };
                    let (near, far) = ((-1.0, 1.0), (-701.0, -303.0));
                    let (inline, across) = match vertical {
                        true => (Axis::Y, Axis::X),
                        false => (Axis::X, Axis::Y),
                    };
                    let mut places = SCALES.map(|k| (k, near, inline)).to_vec();
                    // 行に交わる向きと離れた区切りは、字形 3 つの見本だけで見る（交わる向きはどの字形も同じ所で切り替わる）。
                    if name == "adjacent" && style == "plain" {
                        places.extend(SCALES.map(|k| (k, near, across)));
                        places.extend([1.25, 1.5].map(|k| (k, far, inline)));
                        places.extend([1.25, 1.5].map(|k| (k, far, across)));
                    }
                    let mut steps = 0;
                    for (k, tile, axis) in places {
                        let world = scaled(k, tile);
                        let size = canvas_size(&run, k, vertical);
                        let small = (size.0 - 40, size.1 - 40);
                        let fits = PxRect {
                            left: 0,
                            top: 0,
                            right: small.0 as i32,
                            bottom: small.1 as i32,
                        };
                        let hows = [
                            ("drawn", Way::Row),
                            ("drawn alone", Way::Alone),
                            ("baked same size", Way::Baked(size)),
                            ("baked smaller", Way::Baked(small)),
                            ("baked larger", Way::Baked((size.0 + 200, size.1 + 50))),
                        ];
                        for flip in flips(b, (size, world), &run, axis) {
                            steps += 1;
                            let bucket = overlap(b, (size, world), (&run, &parts, flip));
                            for (ulps, mode) in [-1, 0].iter().flat_map(|u| MODES.map(|m| (*u, m)))
                            {
                                let at = nudged(flip, axis, ulps);
                                let input = (mode, size, world);
                                let whole = b.frame(mode, size, world, |p| draw_now(p, &run, at));
                                let ink = ink_box(&whole, size, mode).expect("墨が出る");
                                let fits = ink.intersect(fits) == Some(ink);
                                for (how, way) in hows {
                                    // 小さい絵に入りきらない走りは、欠けるので比べない。
                                    if how == "baked smaller" && !fits {
                                        continue;
                                    }
                                    let got = split_frame(b, input, (&run, &parts, at), way);
                                    let pair = (&whole[..], &got[..]);
                                    let (px, most) =
                                        by_position(pair, mode, size, Axis::X, &[0])[0];
                                    let row = format!(
                                        "{} v={vertical} {class} {bucket} {how}",
                                        mode_name(mode)
                                    );
                                    tallies.entry(row).or_default().note(
                                        || {
                                            let apart: Vec<u8> =
                                                whole.iter().zip(&got).map(|(a, b)| a ^ b).collect();
                                            let pens: Vec<_> = parts
                                                .iter()
                                                .map(|p| (HOME + p.pen * k, p.color))
                                                .collect();
                                            format!(
                                                "{name}#{n} {style} k={k} {tile:?} {axis:?} ulps={ulps} at={:?} pieces={pens:?}",
                                                ink_box(&apart, size, mode)
                                            )
                                        },
                                        (px, most),
                                    );
                                }
                            }
                        }
                    }
                    eprintln!(
                        "{style} {name}#{n} v={vertical} {class} pieces={} flips={steps}",
                        parts.len()
                    );
                    assert!(steps > 0, "絵が切り替わる原点が在る");
                }
            }
        }
    }
    for (row, t) in &tallies {
        eprintln!(
            "{row}: n={} failed={} px={} max={} {}",
            t.compared, t.failed, t.pixels, t.most, t.worst
        );
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}
