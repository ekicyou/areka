//! 書体の持つ色つきの形式と、飾りのある行を受け手で描いた画素の使い捨ての測り（実 GPU）。

use super::ink::{Look, SAMPLES, color_parts, nudged, origin_at, switches};
use super::probes::{Axis, by_position};
use super::*;

use std::collections::BTreeMap;

use crate::bindings::D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
use crate::bindings_font_face4::IDWriteFontFace4;

/// 入っている書体の全部の、書体全体の形式を数え、色つきの形式を持つ書体の名前を出す。
#[test]
#[ignore = "real machine"]
fn installed_fonts_list_their_color_formats() {
    let b = Bench::real_gpu();
    let mut fonts = None;
    // SAFETY: 書体の集まりを引くだけ。書き込み先は生きている局所の値。
    unsafe { b.factory.GetSystemFontCollection(&mut fonts, false) }
        .ok()
        .expect("書体の集まり");
    let fonts = fonts.expect("書体の集まり");
    let mut seen: BTreeMap<i32, (usize, Vec<String>)> = BTreeMap::new();
    let (mut families, mut faces, mut refused) = (0, 0, 0);
    // SAFETY: 番号を 1 つずつ増やし、範囲の外の失敗で止める。書き込み先は生きている局所の値。
    unsafe {
        while let Ok(family) = fonts.GetFontFamily(families) {
            families += 1;
            let names = family.GetFamilyNames().expect("名前");
            let mut length = 0;
            names.GetStringLength(0, &mut length).ok().expect("長さ");
            let mut name = vec![0u16; length as usize + 1];
            names
                .GetString(0, name.as_mut_ptr(), length + 1)
                .ok()
                .expect("名前");
            let name = String::from_utf16_lossy(&name[..length as usize]);
            let mut index = 0;
            while let Ok(font) = family.GetFont(index) {
                index += 1;
                let Ok(face) = font
                    .CreateFontFace()
                    .and_then(|f| f.cast::<IDWriteFontFace4>())
                else {
                    refused += 1;
                    continue;
                };
                faces += 1;
                let (n, held) = seen.entry(face.GetGlyphImageFormats2()).or_default();
                *n += 1;
                if held.last() != Some(&name) {
                    held.push(name.clone());
                }
            }
        }
    }
    eprintln!("families={families} faces={faces} refused={refused}");
    assert!(faces > 100, "書体を数えた");
    for (formats, (n, names)) in &seen {
        let color = formats & COLOR_FORMATS != 0;
        let names = if color {
            names.join(", ")
        } else {
            format!("{} families", names.len())
        };
        eprintln!("formats={formats:#x} color={color} faces={n}: {names}");
    }
}

/// 塗りの木を頼まないとき、見本の字形は COLR の層に分かれ、画素も塗りの木と違う。
#[test]
#[ignore = "real GPU"]
fn samples_split_into_color_layers_without_the_paint_tree() {
    let (tree, layers) = (Bench::real_gpu(), Bench::real_gpu_with_layers());
    let (size, world) = ((300, 160), scaled(1.25, (0.0, 0.0)));
    for (name, text) in SAMPLES {
        for (_, run) in layers.runs(text, (EMOJI_FONT, false, false), false) {
            let parts = color_parts(&layers, &run);
            let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
            for part in parts.split(']').filter(|p| !p.is_empty()) {
                *formats
                    .entry(part.split('[').next().unwrap_or(""))
                    .or_default() += 1;
            }
            let shot = |b: &Bench, mode| {
                b.frame(mode, size, world, |p| {
                    draw_now(p, &run, origin_at((60.0, 80.0), &world))
                })
            };
            for mode in MODES {
                let pair = (&shot(&tree, mode)[..], &shot(&layers, mode)[..]);
                let found = by_position(pair, mode, size, Axis::X, &[0])[0];
                eprintln!(
                    "{name} {:?}: {formats:?} paint tree against layers {found:?}",
                    run.glyphs
                );
            }
        }
    }
}

/// 行に付ける飾り（位置は UTF-16 の単位）。
struct Decor {
    name: &'static str,
    struck: &'static [(u32, u32)],
    /// 効果の色（色の番号と区間）。
    effects: &'static [(usize, (u32, u32))],
}

const EFFECTS: [ColorF; 2] = [
    ColorF {
        r: 0.7,
        g: 0.3,
        b: 0.1,
        a: 1.0,
    },
    ColorF {
        r: 0.1,
        g: 0.4,
        b: 0.8,
        a: 1.0,
    },
];

/// 見本はどれも、字 1 つ・絵文字 1 つ・字か絵文字の並びで、絵文字は位置 1 から 2 単位。
const DECORS: [Decor; 9] = [
    Decor {
        name: "plain",
        struck: &[],
        effects: &[],
    },
    Decor {
        name: "strike all",
        struck: &[(0, 99)],
        effects: &[],
    },
    Decor {
        name: "strike emoji",
        struck: &[(1, 2)],
        effects: &[],
    },
    Decor {
        name: "strike up to emoji",
        struck: &[(0, 3)],
        effects: &[],
    },
    Decor {
        name: "effect all",
        struck: &[],
        effects: &[(0, (0, 99))],
    },
    Decor {
        name: "effect emoji",
        struck: &[],
        effects: &[(0, (1, 2))],
    },
    Decor {
        name: "two effects",
        struck: &[],
        effects: &[(0, (0, 3)), (1, (3, 99))],
    },
    Decor {
        name: "strike all, effect emoji",
        struck: &[(0, 99)],
        effects: &[(0, (1, 2))],
    },
    Decor {
        name: "strike all, two effects",
        struck: &[(0, 99)],
        effects: &[(0, (0, 3)), (1, (3, 99))],
    },
];

fn decorate(b: &Bench, layout: &IDWriteTextLayout, decor: &Decor, length: u32) {
    let range = |(start, count): (u32, u32)| DWRITE_TEXT_RANGE {
        startPosition: start,
        length: count.min(length - start),
    };
    for at in decor.struck {
        // SAFETY: 生きている行の区間へ線を付けるだけ。
        unsafe { layout.SetStrikethrough(true, range(*at)) }
            .ok()
            .expect("線");
    }
    for (color, at) in decor.effects {
        let brush = b
            .context
            .create_solid_color_brush(&brush_color(EFFECTS[*color], ComposeMode::U8))
            .expect("効果の筆");
        let brush = brush.as_interface::<ID2D1SolidColorBrush>();
        // SAFETY: 生きている行の区間へ生きている筆を差すだけ。
        unsafe { layout.SetDrawingEffect(brush, range(*at)) }
            .ok()
            .expect("効果");
    }
}

/// `color` が無ければ `DrawTextLayout`、在れば受け手で行を描く。
fn draw_line(
    b: &Bench,
    (size, world): ((u32, u32), Matrix3x2),
    layout: &IDWriteTextLayout,
    at: Vector2,
    color: Option<ColorPath>,
) -> Vec<u8> {
    b.frame(ComposeMode::U8, size, world, |p| match color {
        // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
        None => unsafe {
            let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
            b.dc.DrawTextLayout(at, layout, &p.brush, options)
        },
        Some(color) => draw_layout_as(
            &b.dc, &b.factory, &p.row, layout, at, &p.brush, world, color,
        )
        .expect("描く"),
    })
}

#[test]
#[ignore = "real GPU, long"]
fn decorated_u8_rows_by_the_receiver_match_draw_text_layout() {
    compare_decorated(false);
}

#[test]
#[ignore = "real GPU, long"]
fn decorated_vertical_u8_rows_by_the_receiver_match_draw_text_layout() {
    compare_decorated(true);
}

/// `U8` の、絵文字と打ち消し線・効果の色のある行を受け手で描いた画素を、`DrawTextLayout` と比べる。
fn compare_decorated(vertical: bool) {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let plain = |font| -> Look { (font, false, false) };
    let texts: [(&str, Look, bool); 9] = [
        ("あ\u{1f600}漢", plain("MS Gothic"), false),
        ("あ\u{1f600}\u{1f34e}漢", plain("Yu Gothic UI"), false),
        ("g\u{1f600}f", ("Segoe UI", false, true), false),
        ("あ\u{1f600}漢", ("Yu Gothic UI", true, false), false),
        ("1\u{1f600}23", plain(EMOJI_FONT), false),
        ("■\u{1f600}\u{1f34e}\u{1f308}", plain(EMOJI_FONT), false),
        (
            "5\u{1f600}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}1\u{fe0f}\u{20e3}\u{2764}\u{fe0f}\u{1f1ef}\u{1f1f5}",
            plain(EMOJI_FONT),
            false,
        ),
        ("\u{633}\u{1f600}\u{645}", plain("Segoe UI"), true),
        ("あ\u{1f600}\u{1f34e}\u{1f308}", plain("MS Gothic"), false),
    ];
    let mode = ComposeMode::U8;
    let mut counts: BTreeMap<String, (usize, usize, usize, u8)> = BTreeMap::new();
    let mut wrong = [usize::MAX; 3];
    for (text, look, right_to_left) in texts {
        b.require_font(look.0);
        let length = text.encode_utf16().count() as u32;
        if right_to_left && vertical {
            continue;
        }
        // 効果は走りを切るので、切り替わりは効果の並びごとに求める。
        let mut found: BTreeMap<(String, u32), Vec<f32>> = BTreeMap::new();
        for decor in &DECORS {
            let layout = b.layout(text, look, vertical);
            if right_to_left {
                // SAFETY: 生きている行の向きと幅を替えるだけ。
                unsafe {
                    layout
                        .SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)
                        .ok()
                        .expect("向き");
                    layout.SetMaxWidth(140.0).ok().expect("幅");
                }
            }
            decorate(&b, &layout, decor, length);
            for k in SCALES {
                let world = scaled(k, (-1.0, 1.0));
                let (long, wide) = ((230.0 * k) as u32 + 40, (50.0 * k) as u32 + 40);
                let size = if vertical { (wide, long) } else { (long, wide) };
                let start = origin_at((20.0, 20.0), &world);
                let (axis, from) = match vertical {
                    true => (Axis::Y, start.y),
                    false => (Axis::X, start.x),
                };
                let spot = |v: f32| match axis {
                    Axis::Y => Vector2 { x: start.x, y: v },
                    _ => Vector2 { x: v, y: start.y },
                };
                let input = (size, world);
                let shot = |v| draw_line(&b, input, &layout, spot(v), None);
                let key = (format!("{:?}", decor.effects), k.to_bits());
                let mut spots: Vec<Vector2> = found
                    .entry(key)
                    .or_insert_with(|| switches(from, 1.0 / k, shot))
                    .iter()
                    .flat_map(|&v| [-1, 0].map(|ulps| nudged(spot(v), axis, ulps)))
                    .collect();
                let near = spots.len();
                assert!(near > 0, "絵が切り替わる原点が在る");
                spots.extend((0..16).map(|i| {
                    let f = i as f32 / 16.0 / k;
                    Vector2 {
                        x: start.x + f,
                        y: start.y + f,
                    }
                }));
                let differ = |a: &[u8], c: &[u8]| by_position((a, c), mode, size, Axis::X, &[0])[0];
                for at in &spots {
                    let want = draw_line(&b, input, &layout, *at, None);
                    let direct = Some(ColorPath::Direct);
                    let got = draw_line(&b, input, &layout, *at, direct);
                    assert!(colored(&want, size, mode) > 50, "色つきで出る");
                    let (px, most) = differ(&want, &got);
                    let rtl = if right_to_left { " rtl" } else { "" };
                    let key = format!("{} v={vertical}{rtl}", decor.name);
                    let c = counts.entry(key).or_default();
                    c.0 += 1;
                    c.1 += usize::from(px > 0);
                    c.2 += px;
                    c.3 = c.3.max(most);
                }
                // 較正: 色つきの字形・線・効果を落とした描きは食い違う。
                let at = spots[near];
                let want = draw_line(&b, input, &layout, at, None);
                let mono = draw_line(&b, input, &layout, at, Some(ColorPath::Mono));
                wrong[0] = wrong[0].min(differ(&want, &mono).0);
                let bare = |keep_lines: bool| {
                    let bare = b.layout(text, look, vertical);
                    if right_to_left {
                        // SAFETY: 生きている行の向きと幅を替えるだけ。
                        unsafe {
                            bare.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)
                                .ok()
                                .expect("向き");
                            bare.SetMaxWidth(140.0).ok().expect("幅");
                        }
                    }
                    let left = Decor {
                        name: "",
                        struck: if keep_lines { decor.struck } else { &[] },
                        effects: if keep_lines { &[] } else { decor.effects },
                    };
                    decorate(&b, &bare, &left, length);
                    draw_line(&b, input, &bare, at, Some(ColorPath::Direct))
                };
                if !decor.struck.is_empty() {
                    wrong[1] = wrong[1].min(differ(&want, &bare(false)).0);
                }
                // 絵文字だけの効果は、線が無ければ色つきの画素を変えない。
                if decor.effects.iter().any(|(_, at)| *at != (1, 2)) {
                    wrong[2] = wrong[2].min(differ(&want, &bare(true)).0);
                }
            }
        }
    }
    for (key, (n, differ, px, most)) in &counts {
        eprintln!("{key}: n={n} differ={differ} px={px} max={most}");
    }
    eprintln!(
        "fewest pixels found: mono={} no strike={} no effect={}",
        wrong[0], wrong[1], wrong[2]
    );
    assert!(wrong.iter().all(|n| *n > 0), "落とした飾りが見つかる");
    eprintln!("elapsed: {:?}", started.elapsed());
}
