//! 字形の絵の使い回しの有り無しと、`U8` の今の描き方と受け手で、画素が一致する検査（実 GPU）。

use windows_core::{HSTRING, Interface, w};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{ComposeMode, brush_color};
use wintf::ecs::types::ColorF;

use super::glyphs::{ColorPath, draw_layout_as};
use super::test_support::{
    colored, differs, draw_offscreen, require_hardware, same_pixels, switches,
};
use crate::bindings::*;
use crate::draw::FontCatalog;

const U8: ComposeMode = ComposeMode::U8;
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const EMOJI_FONT: &str = "Segoe UI Emoji";

const fn opaque(r: f32, g: f32, b: f32) -> ColorF {
    ColorF { r, g, b, a: 1.0 }
}
const TEXT: ColorF = opaque(140.0 / 255.0, 128.0 / 255.0, 116.0 / 255.0);
const EFFECTS: [ColorF; 2] = [opaque(0.7, 0.3, 0.1), opaque(0.1, 0.4, 0.8)];

/// 行の文字と書体。
struct Sample {
    font: &'static str,
    bold: bool,
    italic: bool,
    right_to_left: bool,
    text: &'static str,
}

const fn sample(font: &'static str, text: &'static str) -> Sample {
    Sample {
        font,
        bold: false,
        italic: false,
        right_to_left: false,
        text,
    }
}

/// どれも、位置 1 から 2 単位が絵文字 😀。
const SAMPLES: [Sample; 9] = [
    sample("MS Gothic", "あ\u{1f600}漢"),
    sample("Yu Gothic UI", "あ\u{1f600}\u{1f34e}漢"),
    Sample {
        italic: true,
        ..sample("Segoe UI", "g\u{1f600}f")
    },
    Sample {
        bold: true,
        ..sample("Yu Gothic UI", "あ\u{1f600}漢")
    },
    sample(EMOJI_FONT, "1\u{1f600}23"),
    sample(EMOJI_FONT, "■\u{1f600}\u{1f34e}\u{1f308}"),
    sample(
        EMOJI_FONT,
        "5\u{1f600}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}1\u{fe0f}\u{20e3}\u{2764}\u{fe0f}\u{1f1ef}\u{1f1f5}",
    ),
    Sample {
        right_to_left: true,
        ..sample("Segoe UI", "\u{633}\u{1f600}\u{645}")
    },
    sample("MS Gothic", "あ\u{1f600}\u{1f34e}\u{1f308}"),
];

/// 位置（UTF-16 の単位）と長さ。行の終わりを越える分は切る。
type Span = (u32, u32);
const ALL: Span = (0, 99);
const EMOJI: Span = (1, 2);
const UP_TO_EMOJI: Span = (0, 3);
const AFTER_EMOJI: Span = (3, 99);

/// 行に付ける飾り。
#[derive(Clone, Copy, Debug)]
struct Decor {
    struck: Option<Span>,
    /// `EFFECTS` の順の、効果の色の区間。
    effects: &'static [Span],
}

const fn decor(struck: Option<Span>, effects: &'static [Span]) -> Decor {
    Decor { struck, effects }
}

const DECORS: [Decor; 9] = [
    decor(None, &[]),
    decor(Some(ALL), &[]),
    decor(Some(EMOJI), &[]),
    decor(Some(UP_TO_EMOJI), &[]),
    decor(None, &[ALL]),
    decor(None, &[EMOJI]),
    decor(None, &[UP_TO_EMOJI, AFTER_EMOJI]),
    decor(Some(ALL), &[EMOJI]),
    decor(Some(ALL), &[UP_TO_EMOJI, AFTER_EMOJI]),
];

/// 絵の切り替わる位置でも比べる組（見本と飾りの番号）。拡大率は順に 1.0・1.25・1.5・2.0 になる。
const SEARCHED: [(usize, usize); 4] = [(0, 4), (1, 8), (2, 8), (5, 6)];

struct Bench {
    context: D2D1DeviceContext,
    factory: IDWriteFactory2,
    fonts: FontCatalog,
}

impl Bench {
    fn real_gpu() -> Self {
        let core = GraphicsCore::new().expect("実 GPU の装置");
        require_hardware(&core);
        let factory = core.dwrite_factory().expect("dwrite");
        let factory = factory.as_interface::<IDWriteFactory2>().clone();
        Bench {
            context: core
                .d2d_device()
                .expect("d2d")
                .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .expect("dc"),
            fonts: FontCatalog::new(&factory).expect("書体の一覧"),
            factory,
        }
    }

    fn dc(&self) -> &ID2D1DeviceContext {
        self.context.as_interface()
    }

    /// 書体が機械に無ければ、名前を添えて失敗する（代わりの書体で黙って比べない）。
    fn require_font(&self, font: &str) {
        let found = self.fonts.family_for(&[font.to_owned()]);
        assert!(found.is_some(), "書体 {font} がこの機械に無い");
    }

    fn brush(&self, color: ColorF) -> ID2D1SolidColorBrush {
        let brush = self
            .context
            .create_solid_color_brush(&brush_color(color, U8));
        brush
            .expect("筆")
            .as_interface::<ID2D1SolidColorBrush>()
            .clone()
    }

    fn layout(&self, s: &Sample, decor: Decor, vertical: bool) -> IDWriteTextLayout {
        self.require_font(s.font);
        self.require_font(EMOJI_FONT);
        let wide: Vec<u16> = s.text.encode_utf16().collect();
        let length = wide.len() as u32;
        let range = |(start, count): Span| DWRITE_TEXT_RANGE {
            startPosition: start,
            length: count.min(length - start),
        };
        let weight = match s.bold {
            true => DWRITE_FONT_WEIGHT_BOLD,
            false => DWRITE_FONT_WEIGHT_NORMAL,
        };
        let style = match s.italic {
            true => DWRITE_FONT_STYLE_ITALIC,
            false => DWRITE_FONT_STYLE_NORMAL,
        };
        let (size, reading, flow) = if vertical {
            let reading = DWRITE_READING_DIRECTION_TOP_TO_BOTTOM;
            ((40.0, 400.0), reading, DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT)
        } else if s.right_to_left {
            let reading = DWRITE_READING_DIRECTION_RIGHT_TO_LEFT;
            ((140.0, 40.0), reading, DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM)
        } else {
            let reading = DWRITE_READING_DIRECTION_LEFT_TO_RIGHT;
            ((400.0, 40.0), reading, DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM)
        };
        // SAFETY: 呼び出しの間だけ借りる文字列から書式と行を作り、生きている行の区間へ線と筆を付けるだけ。
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    HSTRING::from(s.font).as_ptr(),
                    None,
                    weight,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    24.0,
                    w!("ja-jp").as_ptr(),
                )
                .expect("書式");
            format.SetReadingDirection(reading).ok().expect("字の向き");
            format.SetFlowDirection(flow).ok().expect("行送りの向き");
            let layout = self
                .factory
                .CreateTextLayout(wide.as_ptr(), length, &format, size.0, size.1)
                .expect("行");
            if let Some(at) = decor.struck {
                layout.SetStrikethrough(true, range(at)).ok().expect("線");
            }
            for (color, at) in EFFECTS.iter().zip(decor.effects) {
                let brush = self.brush(*color);
                layout
                    .SetDrawingEffect(&brush, range(*at))
                    .ok()
                    .expect("効果");
            }
            layout
        }
    }

    /// `U8` の透明な的へ、`color` が無ければ `DrawTextLayout`、在れば受け手で行を描いた画素。
    fn shot(
        &self,
        layout: &IDWriteTextLayout,
        (size, world): ((u32, u32), Matrix3x2),
        at: Vector2,
        color: Option<ColorPath>,
    ) -> Vec<u8> {
        let (dc, brush) = (self.dc(), self.brush(TEXT));
        draw_offscreen(dc, size, || {
            // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。的の書き込み先は局所の値。
            unsafe {
                dc.SetTransform(&world);
                let Some(color) = color else {
                    let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                    dc.DrawTextLayout(at, layout, &brush, options);
                    return;
                };
                let mut row = None;
                dc.GetTarget(&mut row);
                let row = row.expect("的").cast::<ID2D1Bitmap1>().expect("的の絵");
                draw_layout_as(
                    dc,
                    &self.factory,
                    &row,
                    size,
                    layout,
                    at,
                    &brush,
                    world,
                    color,
                    None,
                )
                .expect("描く");
            }
        })
    }
}

/// 絵文字と打ち消し線・効果の色のある行を、`DrawTextLayout` と受け手で描いて比べる。
fn compare_decorated(vertical: bool) {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let (mut compared, mut searched) = (0, 0);
    for (i, s) in SAMPLES.iter().enumerate() {
        if vertical && s.right_to_left {
            continue;
        }
        for (j, decor) in DECORS.into_iter().enumerate() {
            // 拡大率は見本と飾りの組ごとに順に替える（どの見本もどの飾りも、4 つをすべて通る）。
            let k = SCALES[(i + j) % SCALES.len()];
            let what = format!("{} {} 縦書き={vertical} k={k} {decor:?}", s.font, s.text);
            let layout = b.layout(s, decor, vertical);
            let world = Matrix3x2 {
                m11: k,
                m22: k,
                m31: -1.0,
                m32: 1.0,
                ..Matrix3x2::identity()
            };
            let room = if s.text.chars().count() > 5 {
                230.0
            } else {
                150.0
            };
            let (long, wide) = ((room * k) as u32 + 40, (50.0 * k) as u32 + 40);
            let input = (if vertical { (wide, long) } else { (long, wide) }, world);
            let home = Vector2 {
                x: 21.0 / k,
                y: 19.0 / k,
            };
            // 1/16 画素刻みの 16 か所を、組ごとに 2 つずつ通る。
            let mut spots: Vec<_> = (0..2)
                .map(|n| ((n * 8 + (i + 3 * j) % 8) as f32) / 16.0 / k)
                .map(|f| Vector2 {
                    x: home.x + f,
                    y: home.y + f,
                })
                .collect();
            // 絵が切り替わる値と、そのすぐ下。探すのは重いので、選んだ組の 1/4 画素の間だけ。
            // 測った字形は 1 画素に 4 回切り替わるので、短い間でも見つかる。
            // 線の端は位置とともに滑らかに変わり、切り替わりとして数えられないので、線の無い行で探す。
            if SEARCHED.contains(&(i, j)) {
                let struck = None;
                let lineless = b.layout(s, Decor { struck, ..decor }, vertical);
                let spot = |v: f32| match vertical {
                    true => Vector2 { y: v, ..home },
                    false => Vector2 { x: v, ..home },
                };
                let from = if vertical { home.y } else { home.x };
                let found = switches(from, 0.25 / k, |v| b.shot(&lineless, input, spot(v), None));
                searched += found.len();
                spots.extend(found.iter().flat_map(|v| [spot(v.next_down()), spot(*v)]));
            }
            for at in &spots {
                let want = b.shot(&layout, input, *at, None);
                if decor.effects.is_empty() {
                    assert!(colored(&want) > 50, "{what}: 色つきで出る");
                }
                let got = b.shot(&layout, input, *at, Some(ColorPath::Direct));
                same_pixels(&format!("{what} {at:?}"), input.0, U8, &want, &got);
                compared += 1;
            }

            // 較正: 色つきの字形・線・効果を落とした描きは食い違う（どの見本もどの飾りも 1 回は通る 1/3 の組）。
            if (i + j) % 3 != 0 {
                continue;
            }
            let differ = |fault: &str, broken: &IDWriteTextLayout, color| {
                differs(&format!("{what} {fault}"), input.0, U8, || {
                    [
                        b.shot(&layout, input, spots[0], None),
                        b.shot(broken, input, spots[0], Some(color)),
                    ]
                });
            };
            differ("単色で描く", &layout, ColorPath::Mono);
            if decor.struck.is_some() {
                let struck = None;
                let bare = b.layout(s, Decor { struck, ..decor }, vertical);
                differ("線を抜く", &bare, ColorPath::Direct);
            }
            // 絵文字だけの効果は、抜いても色つきの画素を変えない。
            if decor.effects.iter().any(|at| *at != EMOJI) {
                let bare = b.layout(
                    s,
                    Decor {
                        effects: &[],
                        ..decor
                    },
                    vertical,
                );
                differ("効果を抜く", &bare, ColorPath::Direct);
            }
        }
    }
    eprintln!(
        "compared={compared} switches={searched} {:?}",
        started.elapsed()
    );
}

#[test]
fn decorated_emoji_rows_by_the_receiver_match_draw_text_layout() {
    compare_decorated(false);
}

#[test]
fn decorated_vertical_emoji_rows_by_the_receiver_match_draw_text_layout() {
    compare_decorated(true);
}

#[test]
#[should_panic(expected = "書体 No Such Family がこの機械に無い")]
fn a_missing_font_fails_with_its_name() {
    let s = sample("No Such Family", SAMPLES[0].text);
    Bench::real_gpu().layout(&s, DECORS[0], false);
}
