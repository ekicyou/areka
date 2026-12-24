//! 帯の上と、重なった字の上へ、焼いた絵を置いた画素と直に描いた画素を比べる使い捨ての測り（実 GPU）。

use super::ink::{
    HOME, Piece, glyph_bounds, list_bounds, nudged, origin_at, outward, pieces, switches, turned_of,
};
use super::probes::{Axis, by_position, mode_name};
use super::*;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::viewbox::PxRect;

const FACES: &str = "\u{1f600}\u{1f34e}\u{1f308}";
/// ホバーの帯の色（帯の塗りはいつも不透明）。
const BANDS: [ColorF; 3] = [
    ColorF {
        r: 0.1,
        g: 0.15,
        b: 0.45,
        a: 1.0,
    },
    ColorF {
        r: 1.0,
        g: 0.95,
        b: 0.7,
        a: 1.0,
    },
    ColorF {
        r: 0.5,
        g: 0.5,
        b: 0.5,
        a: 1.0,
    },
];

/// 帯の塗る所。
#[derive(Clone, Copy, PartialEq)]
enum Band {
    None,
    /// 行の全部。
    Row(usize),
    /// 最初の色つきの字形の真ん中から後ろ。
    Half,
    /// 行の先頭から、色つきの字形の手前の字の真ん中まで。
    Away,
}

struct Scene {
    name: &'static str,
    font: &'static str,
    text: &'static str,
    /// 字の後ろに足す間（負なら詰める）。
    spacing: f32,
    band: Band,
}

const fn scene(
    name: &'static str,
    font: &'static str,
    text: &'static str,
    spacing: f32,
    band: Band,
) -> Scene {
    Scene {
        name,
        font,
        text,
        spacing,
        band,
    }
}

const GOTHIC: &str = "MS Gothic";
const YU: &str = "Yu Gothic UI";
const SCENES: [Scene; 21] = [
    scene("band dark", GOTHIC, "あ\u{1f600}い", 0.0, Band::Row(0)),
    scene("band light", GOTHIC, "あ\u{1f600}い", 0.0, Band::Row(1)),
    scene("band gray", GOTHIC, "あ\u{1f600}い", 0.0, Band::Row(2)),
    scene("band half", GOTHIC, "あ\u{1f600}い", 0.0, Band::Half),
    scene("band away", GOTHIC, "ああ\u{1f600}い", 0.0, Band::Away),
    scene("band run", EMOJI_FONT, FACES, 0.0, Band::Row(0)),
    scene("mono beside", GOTHIC, "■\u{1f600}■", 0.0, Band::None),
    scene("mono under", GOTHIC, "■\u{1f600}■", -10.0, Band::None),
    scene(
        "mono between",
        GOTHIC,
        "\u{1f600}■\u{1f600}",
        -10.0,
        Band::None,
    ),
    scene("runs", GOTHIC, FACES, 0.0, Band::None),
    scene(
        "runs 2+1",
        GOTHIC,
        "\u{1f308}\u{1f308}\u{1f600}",
        0.0,
        Band::None,
    ),
    scene("runs yu", YU, FACES, 0.0, Band::None),
    scene("runs tight", GOTHIC, FACES, -10.0, Band::None),
    scene("one run", EMOJI_FONT, FACES, 0.0, Band::None),
    scene("one run tight", EMOJI_FONT, FACES, -10.0, Band::None),
    scene(
        "family",
        EMOJI_FONT,
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        0.0,
        Band::None,
    ),
    scene(
        "heart face",
        YU,
        "\u{2764}\u{fe0f}\u{1f600}",
        0.0,
        Band::None,
    ),
    scene("band run tight", EMOJI_FONT, FACES, -10.0, Band::Row(1)),
    scene(
        "band family",
        EMOJI_FONT,
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        0.0,
        Band::Row(0),
    ),
    scene(
        "run over run",
        GOTHIC,
        "\u{1f600}\u{1f308}\u{1f308}",
        -10.0,
        Band::None,
    ),
    scene(
        "run over mono",
        GOTHIC,
        "■\u{1f308}\u{1f308}",
        -10.0,
        Band::None,
    ),
];

/// 色つきの字形の描き方。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Way {
    /// 今の手順。
    Direct,
    /// 字形 1 つずつの絵を置く。
    Glyphs,
    /// 走り 1 本の絵を置く。
    Run,
    /// `Run` の絵を 1 画素ずらして置く（較正）。
    Off,
}

/// 組んだ見本（走りの原点は行の中の座標）。
struct Laid {
    band: Option<(RectF, ColorF)>,
    runs: Vec<(Vector2, Unit, Vec<Piece>)>,
    size: (u32, u32),
    world: Matrix3x2,
}

fn colored_run(parts: &[Piece]) -> bool {
    parts.first().is_some_and(|p| p.color)
}

fn lay(b: &Bench, s: &Scene, vertical: bool, k: f32) -> Laid {
    b.require_font(s.font);
    let layout = b.layout(s.text, (s.font, false, false), vertical);
    let spaced: IDWriteTextLayout1 = layout.cast().expect("字間の口");
    let all = DWRITE_TEXT_RANGE {
        startPosition: 0,
        length: s.text.encode_utf16().count() as u32,
    };
    // SAFETY: 生きている行の字間を替えるだけ。
    unsafe { spaced.SetCharacterSpacing(0.0, s.spacing, 0.0, all) }
        .ok()
        .expect("字間");
    let runs: Vec<_> = runs_of(&layout, Vector2::zero(), scaled(1.0, (0.0, 0.0)))
        .into_iter()
        .map(|(at, unit)| {
            let parts = pieces(b, &unit);
            assert!(
                parts.iter().all(|p| p.color == parts[0].color),
                "混ざらない走り"
            );
            (at, unit, parts)
        })
        .collect();
    let along = |v: &Vector2| if vertical { v.y } else { v.x };
    let end = runs
        .iter()
        .map(|(at, unit, _)| along(at) + unit.length())
        .fold(0.0, f32::max);
    let (first, unit, parts) = runs
        .iter()
        .find(|(_, _, parts)| colored_run(parts))
        .expect("色つきの走り");
    let first = along(first);
    let middle = first + (unit.length() / parts.len() as f32) / 2.0;
    let span = match s.band {
        Band::None => None,
        Band::Row(color) => Some((0.0, end, color)),
        Band::Half => Some((middle, end, 0)),
        Band::Away => Some((0.0, first - EM / 2.0, 0)),
    };
    let across = match vertical {
        true => runs[0].0.x,
        false => runs[0].0.y,
    };
    let band = span.map(|(from, to, color)| {
        // 帯の縁は画素の境に合わない所にも来る。
        let (low, high) = (across - EM * 1.1, across + EM * 0.6);
        let (left, top, right, bottom) = match vertical {
            true => (low, from, high, to),
            false => (from, low, to, high),
        };
        let rect = RectF {
            left,
            top,
            right,
            bottom,
        };
        (rect, BANDS[color])
    });
    let long = (HOME * 2.0 + end * k).ceil() as u32;
    let wide = (HOME * 2.0 + 40.0 * k) as u32;
    Laid {
        band,
        runs,
        size: if vertical { (wide, long) } else { (long, wide) },
        world: scaled(k, (-1.0, 1.0)),
    }
}

fn band_at(laid: &Laid, home: Vector2) -> Option<(D2D_RECT_F, ColorF)> {
    laid.band.map(|(r, color)| {
        let rect = D2D_RECT_F {
            left: r.left + home.x,
            top: r.top + home.y,
            right: r.right + home.x,
            bottom: r.bottom + home.y,
        };
        (rect, color)
    })
}

fn paint_band(b: &Bench, p: &Painter, mode: ComposeMode, (rect, color): (D2D_RECT_F, ColorF)) {
    let brush = b
        .context
        .create_solid_color_brush(&brush_color(color, mode))
        .expect("帯の筆");
    // SAFETY: 描いている最中の DC へ、生きている筆で矩形を塗る。
    unsafe {
        p.dc.SetTransform(&p.world);
        p.dc.FillRectangle(&rect, brush.as_interface::<ID2D1SolidColorBrush>());
    }
}

fn draw(b: &Bench, laid: &Laid, mode: ComposeMode, home: Vector2, way: Way) -> Vec<u8> {
    let size = laid.size;
    b.frame(mode, size, laid.world, |p| {
        if let Some(band) = band_at(laid, home) {
            paint_band(b, p, mode, band);
        }
        for (at, unit, parts) in &laid.runs {
            let at = *at + home;
            if way == Way::Direct || !colored_run(parts) {
                draw_now(p, unit, at);
                continue;
            }
            let turned = turned_of(p, unit, at);
            if way == Way::Glyphs {
                for piece in parts {
                    let here = Vector2 {
                        x: at.x + piece.pen,
                        y: at.y,
                    };
                    let baked = b.bake(p, (&piece.unit, here), &turned, (0, 0), size);
                    b.place(p, &baked, split(device(&turned, here)).0);
                }
                continue;
            }
            let baked = b.bake(p, (unit, at), &turned, (0, 0), size);
            let (x, y) = split(device(&turned, at)).0;
            b.place(p, &baked, (x + i32::from(way == Way::Off), y));
        }
    })
}

/// 描いた物 1 つの、測った矩形と本当に描かれた画素。
struct Ink {
    rect: PxRect,
    mask: Vec<bool>,
}

fn mask(raw: &[u8]) -> Vec<bool> {
    raw.as_chunks::<4>().0.iter().map(|p| p[3] != 0).collect()
}

/// 走りの中の字形どうしが、測った矩形で重なる走りが在るか。
fn folded(runs: &[(Ink, Vec<Ink>)]) -> bool {
    runs.iter().any(|(_, each)| {
        each.iter()
            .enumerate()
            .any(|(i, a)| each[..i].iter().any(|c| c.rect.intersect(a.rect).is_some()))
    })
}

/// 帯と走りごとの（走りの全部のインク, 片ごとのインク）。
fn inks(b: &Bench, laid: &Laid, home: Vector2) -> (Option<Ink>, Vec<(Ink, Vec<Ink>)>) {
    let mode = ComposeMode::U8;
    let (size, world) = (laid.size, laid.world);
    let band = band_at(laid, home).map(|band| {
        let raw = b.frame(mode, size, world, |p| paint_band(b, p, mode, band));
        let r = band.0;
        let (low, high) = (
            device(
                &world,
                Vector2 {
                    x: r.left,
                    y: r.top,
                },
            ),
            device(
                &world,
                Vector2 {
                    x: r.right,
                    y: r.bottom,
                },
            ),
        );
        let rect = outward(&D2D_RECT_F {
            left: low.x,
            top: low.y,
            right: high.x,
            bottom: high.y,
        });
        Ink {
            rect,
            mask: mask(&raw),
        }
    });
    let runs = laid
        .runs
        .iter()
        .map(|(at, unit, parts)| {
            let at = *at + home;
            let ink = |part: &Unit, pen: f32, color: bool| {
                let here = Vector2 {
                    x: at.x + pen,
                    y: at.y,
                };
                let mut rect = outward(&D2D_RECT_F::default());
                b.frame(mode, size, world, |p| {
                    let turned = turned_of(p, unit, at);
                    rect = if color {
                        outward(&list_bounds(b, p, part, here, &turned))
                    } else {
                        let r = outward(&glyph_bounds(b, part, here, &turned));
                        PxRect {
                            left: r.left - 1,
                            top: r.top - 1,
                            right: r.right + 1,
                            bottom: r.bottom + 1,
                        }
                    };
                });
                let raw = b.frame(mode, size, world, |p| {
                    super::ink::draw_part(p, part, here, &turned_of(p, unit, at));
                });
                Ink {
                    rect,
                    mask: mask(&raw),
                }
            };
            let color = colored_run(parts);
            let whole = ink(unit, 0.0, color);
            let parts = match color {
                true => parts.iter().map(|p| ink(&p.unit, p.pen, true)).collect(),
                false => Vec::new(),
            };
            (whole, parts)
        })
        .collect();
    (band, runs)
}

/// 置く単位が、同じ的に先に在る物のどれと重なるか（測った矩形で・本当の画素で）。
fn under(
    laid: &Laid,
    (band, runs): &(Option<Ink>, Vec<(Ink, Vec<Ink>)>),
    mode: ComposeMode,
    way: Way,
) -> [BTreeSet<&'static str>; 2] {
    let mut found = [BTreeSet::new(), BTreeSet::new()];
    let mut before: Vec<(&'static str, &Ink)> = Vec::new();
    if mode == ComposeMode::U8 {
        before.extend(band.as_ref().map(|ink| ("band", ink)));
    }
    for ((_, _, parts), (whole, each)) in laid.runs.iter().zip(runs) {
        if !colored_run(parts) {
            match mode {
                ComposeMode::U8 => before.push(("mono", whole)),
                // 単色の字は続きの絵を閉じるので、次の色つきの字形は空の絵から始まる。
                ComposeMode::F16 => before.clear(),
            }
            continue;
        }
        let units: Vec<&Ink> = match way {
            Way::Glyphs => each.iter().collect(),
            _ => vec![whole],
        };
        for (i, unit) in units.iter().enumerate() {
            let same = units[..i].iter().map(|ink| ("same run", *ink));
            for (what, had) in before.iter().copied().chain(same) {
                if had.rect.intersect(unit.rect).is_some() {
                    found[0].insert(what);
                }
                if had.mask.iter().zip(&unit.mask).any(|(a, b)| *a && *b) {
                    found[1].insert(what);
                }
            }
        }
        before.push(("other run", whole));
    }
    found
}

#[derive(Default)]
struct Count {
    n: usize,
    touching: usize,
    differ: usize,
    pixels: usize,
    most: u8,
}

/// 1 画素の間の切り替わりの両側と、1/8 刻みの位置。
fn homes(b: &Bench, laid: &Laid, vertical: bool) -> Vec<Vector2> {
    let start = origin_at((HOME, HOME), &laid.world);
    let start = match vertical {
        // 縦書きの行の走りの原点は、行の箱の中ほどに在る。
        true => Vector2 {
            x: start.x - laid.runs[0].0.x,
            ..start
        },
        false => start,
    };
    let (axis, from) = match vertical {
        true => (Axis::Y, start.y),
        false => (Axis::X, start.x),
    };
    let spot = |v: f32| match axis {
        Axis::Y => Vector2 { x: start.x, y: v },
        _ => Vector2 { x: v, y: start.y },
    };
    let pixel = 1.0 / laid.world.m11;
    let mut out: Vec<Vector2> = switches(from, pixel, |v| {
        b.frame(ComposeMode::U8, laid.size, laid.world, |p| {
            for (at, unit, parts) in &laid.runs {
                if colored_run(parts) {
                    draw_now(p, unit, *at + spot(v));
                }
            }
        })
    })
    .into_iter()
    .flat_map(|v| [-1, 0].map(|ulps| nudged(spot(v), axis, ulps)))
    .collect();
    assert!(!out.is_empty(), "絵が切り替わる原点が在る");
    out.extend((0..8).map(|i| {
        let f = i as f32 / 8.0 * pixel;
        Vector2 {
            x: start.x + f,
            y: start.y + f,
        }
    }));
    out
}

fn compare_scenes(b: &Bench) {
    let started = std::time::Instant::now();
    let mut rows: BTreeMap<String, Count> = BTreeMap::new();
    let mut sums: BTreeMap<String, Count> = BTreeMap::new();
    let mut unsound = 0;
    for s in &SCENES {
        for vertical in [false, true] {
            for k in SCALES {
                let laid = lay(b, s, vertical, k);
                if k == 1.0 {
                    let runs: Vec<String> = laid
                        .runs
                        .iter()
                        .map(|(_, u, parts)| format!("{:?}x{}", u.glyphs, parts.len()))
                        .collect();
                    eprintln!("{} v={vertical} runs: {}", s.name, runs.join(" "));
                }
                for home in homes(b, &laid, vertical) {
                    let geometry = inks(b, &laid, home);
                    for mode in MODES {
                        let want = draw(b, &laid, mode, home, Way::Direct);
                        for way in [Way::Glyphs, Way::Run] {
                            let got = draw(b, &laid, mode, home, way);
                            let pair = (&want[..], &got[..]);
                            let (px, most) = by_position(pair, mode, laid.size, Axis::X, &[0])[0];
                            let [rects, pixels] = under(&laid, &geometry, mode, way);
                            unsound += usize::from(rects.is_empty() && px > 0);
                            let head = format!("{} {way:?}", mode_name(mode));
                            let folded = way == Way::Run && folded(&geometry.1);
                            let tail = format!("rects={rects:?} folded={folded} v={vertical}");
                            for (map, key) in [
                                (&mut rows, format!("{head} {} {tail}", s.name)),
                                (&mut sums, format!("{head} {tail}")),
                            ] {
                                let c = map.entry(key).or_default();
                                c.n += 1;
                                c.touching += usize::from(!pixels.is_empty());
                                c.differ += usize::from(px > 0);
                                c.pixels += px;
                                c.most = c.most.max(most);
                            }
                        }
                    }
                }
            }
        }
    }
    for (title, map) in [("scene", &rows), ("sum", &sums)] {
        for (key, c) in map {
            eprintln!(
                "{title} {key}: n={} touching={} differ={} px={} max={}",
                c.n, c.touching, c.differ, c.pixels, c.most
            );
        }
    }
    eprintln!("differ with clear rects: {unsound}");
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 帯・単色の字・前の色つきの字形の上へ、焼いた絵を置いた画素を直の描きと比べる。
#[test]
#[ignore = "real GPU, long"]
fn pictures_over_other_ink_against_the_direct_draw() {
    compare_scenes(&Bench::real_gpu());
}

/// 塗りの木を使わない COLR の層でも、同じ比べをする。
#[test]
#[ignore = "real GPU, long"]
fn pictures_of_color_layers_over_other_ink_against_the_direct_draw() {
    compare_scenes(&Bench::real_gpu_with_layers());
}

/// 同じ描きをくり返し、いちばん多く出た画素と違う回を数える。
#[test]
#[ignore = "real GPU, long"]
fn repeated_draws_show_the_same_pixels() {
    const REPEATS: usize = 64;
    let started = std::time::Instant::now();
    let s = SCENES.iter().find(|s| s.name == "runs").expect("見本");
    for b in [Bench::real_gpu_with_layers(), Bench::real_gpu()] {
        let mut counts: BTreeMap<String, Count> = BTreeMap::new();
        for k in SCALES {
            let laid = lay(&b, s, true, k);
            for home in homes(&b, &laid, true) {
                for mode in MODES {
                    let ways = [Way::Direct, Way::Run];
                    let mut seen = ways.map(|_| HashMap::<Vec<u8>, usize>::new());
                    for _ in 0..REPEATS {
                        for (way, seen) in ways.iter().zip(&mut seen) {
                            *seen.entry(draw(&b, &laid, mode, home, *way)).or_default() += 1;
                        }
                    }
                    for (way, seen) in ways.iter().zip(seen) {
                        let key = format!("{} {way:?}", mode_name(mode));
                        let c = counts.entry(key).or_default();
                        c.n += REPEATS;
                        c.touching += 1;
                        let (usual, _) = seen.iter().max_by_key(|(_, n)| **n).expect("描いた");
                        for (raw, n) in seen.iter().filter(|(raw, _)| *raw != usual) {
                            let pair = (&usual[..], &raw[..]);
                            let (px, most) = by_position(pair, mode, laid.size, Axis::X, &[0])[0];
                            c.differ += n;
                            c.pixels += px * n;
                            c.most = c.most.max(most);
                        }
                    }
                }
            }
        }
        for (key, c) in &counts {
            eprintln!(
                "paint tree={} {key}: draws={} places={} odd={} px={} max={}",
                b.paint, c.n, c.touching, c.differ, c.pixels, c.most
            );
        }
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 1 画素ずらして置いた絵を、どの見本の比べも見つける。
#[test]
#[ignore = "real GPU"]
fn a_picture_one_pixel_off_is_detected_in_every_scene() {
    for b in [Bench::real_gpu(), Bench::real_gpu_with_layers()] {
        let mut least = usize::MAX;
        for s in &SCENES {
            for vertical in [false, true] {
                for k in SCALES {
                    let laid = lay(&b, s, vertical, k);
                    let home = homes(&b, &laid, vertical)[0];
                    for mode in MODES {
                        let shot = |way| draw(&b, &laid, mode, home, way);
                        let (want, got) = (shot(Way::Direct), shot(Way::Off));
                        let pair = (&want[..], &got[..]);
                        let px = by_position(pair, mode, laid.size, Axis::X, &[0])[0].0;
                        assert!(px > 0, "{} v={vertical} k={k}", s.name);
                        least = least.min(px);
                    }
                }
            }
        }
        eprintln!("paint tree={}: fewest differing pixels={least}", b.paint);
    }
}
