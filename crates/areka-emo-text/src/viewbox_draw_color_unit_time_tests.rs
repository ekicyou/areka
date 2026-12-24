//! 覚えた字の絵が当たった行を描く手間の内訳を、描き直しと並べて測る使い捨ての測り（実 GPU）。

use super::ink::{glyph_bounds, list_bounds, origin_at, outward, turned_of};
use super::pool::{Cut, cut_out, whole_of};
use super::*;

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::bindings::D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
use crate::viewbox::PxRect;

const TEXTS: [(&str, &str); 2] = [
    (
        "6 emoji",
        "\u{1f600}\u{1f34e}\u{1f308}\u{1f600}\u{1f34e}\u{1f308}",
    ),
    ("1 emoji in 11", "あいうえお\u{1f600}かきくけこ"),
];

/// 時間を採る 1 つの描き方。どれも同じ的を消してから始める。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// 何も描かない。
    Empty,
    /// `DrawTextLayout`（`U8` の今の道）。
    TextLayout,
    /// 受け手で描き直す（使い回さない描き）。
    Receiver,
    /// 覚えた絵が全部当たった行。
    Hit,
    /// 覚えが空の行（インクを測り、焼き、切り出し、置く）。
    Miss,
    /// `Draw` で走りを受け取るだけ。
    Walk,
    /// `Walk` に、走りごとの色の分けの問い合わせを足す。
    Ask,
    /// `Walk` に、鍵を作って引く手間と矩形の比べを足す。
    Lookup,
    /// 続きの絵を 1 回開いて閉じるだけ（`U8` は的を 1 往復替えるだけ）。
    Target,
    /// 覚えた絵を置くだけ（`F16` は続きの絵の 1 往復を含む）。
    Place,
}

const PARTS: [Part; 10] = [
    Part::Empty,
    Part::TextLayout,
    Part::Receiver,
    Part::Hit,
    Part::Miss,
    Part::Walk,
    Part::Ask,
    Part::Lookup,
    Part::Target,
    Part::Place,
];

struct Held {
    picture: Baked,
    ink: PxRect,
}

struct Row<'a> {
    b: &'a Bench,
    mode: ComposeMode,
    size: (u32, u32),
    world: Matrix3x2,
    at: Vector2,
    layout: IDWriteTextLayout,
    target: ID2D1Bitmap1,
    brush: ID2D1SolidColorBrush,
    store: HashMap<Vec<u32>, Held>,
    /// 置く絵と所（`Place` のため）。
    places: Vec<(Baked, (i32, i32))>,
}

fn key(unit: &Unit, at: Vector2, t: &Matrix3x2, color: &D2D1_COLOR_F, art: bool) -> Vec<u32> {
    let face = unit.face.as_ref().expect("顔").as_raw() as usize as u64;
    let bits = [
        unit.em, t.m11, t.m12, t.m21, t.m22, t.m31, t.m32, at.x, at.y, color.r, color.g, color.b,
        color.a,
    ];
    let mut key = vec![
        face as u32,
        (face >> 32) as u32,
        u32::from(unit.sideways.as_bool()),
        unit.bidi,
        unit.mode as u32,
        u32::from(art),
    ];
    key.extend(bits.map(f32::to_bits));
    key.extend(unit.glyphs.iter().map(|g| u32::from(*g)));
    let offsets = unit.offsets.iter();
    key.extend(offsets.flat_map(|o| [o.advanceOffset, o.ascenderOffset].map(f32::to_bits)));
    key
}

impl<'a> Row<'a> {
    fn new(b: &'a Bench, mode: ComposeMode, text: &str, k: f32) -> Row<'a> {
        b.require_font("MS Gothic");
        let world = scaled(k, (-1.0, 1.0));
        let size = ((320.0 * k) as u32, (50.0 * k) as u32);
        let mut row = Row {
            b,
            mode,
            size,
            world,
            at: origin_at((10.3 * k, 8.6 * k), &world),
            layout: b.layout(text, ("MS Gothic", false, false), false),
            target: b.target(intermediate_format(mode), size),
            brush: b.brush(mode),
            store: HashMap::new(),
            places: Vec::new(),
        };
        row.draw(Part::Miss);
        row.places = row.found();
        row
    }

    /// 覚えた絵の全部と、置く所。
    fn found(&self) -> Vec<(Baked, (i32, i32))> {
        let mut out = Vec::new();
        self.b.paint_on(self.mode, &self.target, self.world, |p| {
            self.glyphs(p, &RefCell::default(), |key, unit, at, turned| {
                let held = &self.store[&key];
                assert_eq!(unit.glyphs.len(), 1);
                out.push((held.picture.clone(), split(device(turned, at)).0));
            });
        });
        out
    }

    /// 色つきの走りの字形ごとに `each` を呼び、単色の走りは今の手順で描く。
    fn glyphs(
        &self,
        p: &Painter,
        inks: &RefCell<Vec<PxRect>>,
        mut each: impl FnMut(Vec<u32>, &Unit, Vector2, &Matrix3x2),
    ) {
        // SAFETY: 生きている筆の色を読むだけ。
        let color = unsafe { self.brush.GetColor() };
        for (at, run) in runs_of(&self.layout, self.at, self.world) {
            if !self.colored(&run) {
                draw_now(p, &run, at);
                self.note_mono(p, &run, at, inks);
                continue;
            }
            let turned = turned_of(p, &run, at);
            for i in 0..run.glyphs.len() {
                let (unit, pen) = run.glyph(i);
                let here = Vector2 {
                    x: at.x + pen,
                    y: at.y,
                };
                let key = key(&unit, here, &turned, &color, self.mode == ComposeMode::F16);
                each(key, &unit, here, &turned);
            }
        }
    }

    /// 見本の絵文字は代わりの書体で届き、かなは指定の書体で届く。
    fn colored(&self, run: &Unit) -> bool {
        [2317, 794, 724].contains(&run.glyphs[0])
    }

    fn draw(&mut self, part: Part) {
        let b = self.b;
        let dc = &b.dc;
        prepare_dc(dc, self.mode);
        // SAFETY: 1 回の BeginDraw/EndDraw の間だけ描き、的を外す。
        unsafe {
            dc.SetTarget(&self.target);
            dc.BeginDraw();
            dc.Clear(None);
            dc.SetTransform(&self.world);
        }
        let color = match self.mode {
            ComposeMode::U8 => ColorPath::Direct,
            ComposeMode::F16 => ColorPath::Art,
        };
        let painter = || b.painter(&self.target, &self.brush, self.world, color);
        match part {
            Part::Empty => {}
            // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
            Part::TextLayout => unsafe {
                let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                dc.DrawTextLayout(self.at, &self.layout, &self.brush, options);
            },
            Part::Receiver => draw_layout_as(
                dc,
                &b.factory,
                &self.target,
                &self.layout,
                self.at,
                &self.brush,
                self.world,
                color,
            )
            .expect("描く"),
            Part::Hit => {
                let p = painter();
                let inks = RefCell::default();
                self.glyphs(&p, &inks, |key, _, at, turned| {
                    let held = &self.store[&key];
                    let mut inks = inks.borrow_mut();
                    assert!(inks.iter().all(|had| had.intersect(held.ink).is_none()));
                    inks.push(held.ink);
                    b.place(&p, &held.picture, split(device(turned, at)).0);
                });
                p.home().expect("続きを閉じる");
            }
            Part::Miss => {
                let p = painter();
                let mut store = HashMap::new();
                let whole = whole_of(self.size);
                self.glyphs(&p, &RefCell::default(), |key, unit, at, turned| {
                    let ink = outward(&list_bounds(b, &p, unit, at, turned));
                    let ink = ink.intersect(whole).expect("行の中の字");
                    let big = b.bake(&p, (unit, at), turned, (0, 0), self.size);
                    let picture = cut_out(b, &p, &big, ink, Cut::Drawn);
                    b.place(&p, &picture, split(device(turned, at)).0);
                    store.insert(key, Held { picture, ink });
                });
                p.home().expect("続きを閉じる");
                self.store = store;
            }
            Part::Walk => drop(runs_of(&self.layout, self.at, self.world)),
            Part::Ask => {
                let p = painter();
                for (at, run) in runs_of(&self.layout, self.at, self.world) {
                    let parts = run.with_run(|r| p.translate(at, r, None, run.mode));
                    assert_eq!(parts.is_ok(), self.colored(&run), "色つきの見分け");
                }
            }
            Part::Lookup => {
                let p = painter();
                // SAFETY: 生きている筆の色を読むだけ。
                let color = unsafe { self.brush.GetColor() };
                let mut inks: Vec<PxRect> = Vec::new();
                for (at, run) in runs_of(&self.layout, self.at, self.world) {
                    if !self.colored(&run) {
                        continue;
                    }
                    let turned = turned_of(&p, &run, at);
                    for i in 0..run.glyphs.len() {
                        let (unit, pen) = run.glyph(i);
                        let here = Vector2 {
                            x: at.x + pen,
                            y: at.y,
                        };
                        let art = self.mode == ComposeMode::F16;
                        let held = &self.store[&key(&unit, here, &turned, &color, art)];
                        assert!(inks.iter().all(|had| had.intersect(held.ink).is_none()));
                        inks.push(held.ink);
                    }
                }
            }
            Part::Target => {
                let p = painter();
                match self.mode {
                    ComposeMode::F16 => p.to_art().expect("続きの絵"),
                    // SAFETY: 描いている最中の DC の的を、生きている絵へ替えて戻す。
                    ComposeMode::U8 => unsafe {
                        dc.SetTarget(&self.places[0].0.picture);
                        dc.SetTarget(&self.target);
                    },
                }
                p.home().expect("続きを閉じる");
            }
            Part::Place => {
                let p = painter();
                for (picture, whole) in &self.places {
                    b.place(&p, picture, *whole);
                }
                p.home().expect("続きを閉じる");
            }
        }
        // SAFETY: BeginDraw と対の EndDraw。的を外す。
        unsafe {
            dc.EndDraw(None, None).ok().expect("EndDraw");
            dc.SetTarget(None::<&ID2D1Image>);
        }
    }

    /// 判定に入る単色の走りのインクを足す（`F16` は続きの絵へ置くので入らない）。
    fn note_mono(&self, p: &Painter, run: &Unit, at: Vector2, inks: &RefCell<Vec<PxRect>>) {
        if self.mode == ComposeMode::F16 {
            return;
        }
        let r = outward(&glyph_bounds(self.b, run, at, &turned_of(p, run, at)));
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.b.dc.SetTransform(&self.world) };
        inks.borrow_mut().push(PxRect {
            left: r.left - 1,
            top: r.top - 1,
            right: r.right + 1,
            bottom: r.bottom + 1,
        });
    }

    fn pixels(&mut self, part: Part) -> Vec<u8> {
        self.draw(part);
        self.b.read(self.mode, &self.target, self.size)
    }
}

/// 時間を採る描き方が、当たりも外れも描き直しと同じ画素を出し、絵を置く数が字形の数と合う（時間は採らない）。
#[test]
#[ignore = "real GPU"]
fn timed_rows_show_the_same_pixels_with_and_without_held_pictures() {
    let b = Bench::real_gpu();
    for (name, text) in TEXTS {
        for mode in MODES {
            for k in [1.0, 2.0] {
                let mut row = Row::new(&b, mode, text, k);
                let glyphs = if name == "6 emoji" { 6 } else { 1 };
                assert_eq!((row.places.len(), row.store.len()), (glyphs, glyphs));
                let want = row.pixels(Part::Receiver);
                assert!(colored(&want, row.size, mode) > 50, "色つきで出る");
                assert!(want != row.pixels(Part::Empty));
                assert!(want == row.pixels(Part::Hit), "当たり {name} k={k}");
                assert!(want == row.pixels(Part::Miss), "外れ {name} k={k}");
                if mode == ComposeMode::U8 {
                    assert!(want == row.pixels(Part::TextLayout), "{name} k={k}");
                }
                for part in PARTS {
                    row.pixels(part);
                }
            }
        }
    }
}

fn middle(mut all: Vec<Duration>) -> (u128, u128) {
    all.sort_unstable();
    let at = |share: usize| all[(all.len() - 1) * share / 100].as_micros();
    (at(50), at(95))
}

/// 描き方ごとの、命令を出し終えるまでと、画素を読み終えるまでの時間（µs の中央値と 95 番目）。
#[test]
#[ignore = "load test, real GPU"]
fn time_of_a_hit_row_against_drawing_again() {
    const WARM: usize = 20;
    const ROUNDS: usize = 200;
    let b = Bench::real_gpu();
    let started = Instant::now();
    for (name, text) in TEXTS {
        for mode in MODES {
            for k in [1.0, 2.0] {
                let mut row = Row::new(&b, mode, text, k);
                let mut taken = vec![(Vec::new(), Vec::new()); PARTS.len()];
                for round in 0..WARM + ROUNDS {
                    for step in 0..PARTS.len() {
                        // 回ごとに始まりをずらし、1 つおきに逆の順で回す。
                        let turn = (step + round / 2) % PARTS.len();
                        let i = match round % 2 {
                            0 => turn,
                            _ => PARTS.len() - 1 - turn,
                        };
                        let from = Instant::now();
                        row.draw(PARTS[i]);
                        let issued = from.elapsed();
                        b.read(mode, &row.target, row.size);
                        let done = from.elapsed();
                        if round >= WARM {
                            taken[i].0.push(issued);
                            taken[i].1.push(done);
                        }
                    }
                }
                let line: Vec<String> = PARTS
                    .iter()
                    .zip(taken)
                    .map(|(part, (issued, done))| {
                        let (issued, done) = (middle(issued), middle(done));
                        format!("{part:?}={}/{}|{}/{}", issued.0, issued.1, done.0, done.1)
                    })
                    .collect();
                let mode = super::probes::mode_name(mode);
                eprintln!("{name} {mode} k={k}: {}", line.join(" "));
            }
        }
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}
