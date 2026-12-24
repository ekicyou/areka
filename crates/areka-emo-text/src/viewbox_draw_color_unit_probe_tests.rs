//! 色つきの字形を小さな絵へ焼いて置く形と、直に描く形の画素を比べる使い捨ての測り（実 GPU）。

use super::*;

use std::collections::{HashMap, HashSet};

use crate::bindings::D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::layout::WrapPlan;
use crate::look::StyleTable;
use crate::region::{ScaleContract, TextRegion};
use crate::state::{TextItem, TextLayerConfig};
use crate::viewbox::{ScrollPlanner, collect_lines};
use crate::viewbox_draw::ViewboxExecutor;
use crate::viewbox_draw::test_support::{Rig, layout_frame, live_diff_model_font};
use crate::writing::WritingMode;
use areka_sakura::cluster::clusters;

/// 端数を振る向き（`Both` は x の整数の位置を振り、端数は両方に付ける）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Axis {
    X,
    Y,
    Both,
}

/// 焼いて置く形。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum How {
    /// その位置の絵を、整数だけずらした小さな絵に焼いて置く。
    Own,
    /// 端数のビットが同じ、ほかの位置で焼いた絵を置く。
    Shared,
    /// 行の絵と同じ寸・同じ変形・同じ位置で焼いて置く。
    Same,
    /// `Same` と同じ焼き方で、区切りの平行移動をこの量だけ変え、原点で埋め合わせた行の絵を置く。
    /// 装置の上の整数の位置と端数のビットが同じになった所だけで、ならない所は `Same` と同じにする。
    Elsewhere(i32, i32),
    /// 端数を指定の量だけずらして焼いた絵を置く（較正）。
    Off(u32),
}

/// 違った画素（どの位置でどれだけ違ったか）。
#[derive(Default)]
struct Tally {
    compared: usize,
    borrowed: usize,
    failed: usize,
    pixels: usize,
    most: u8,
    worst: HashMap<String, usize>,
}

impl Tally {
    fn note(&mut self, tag: impl FnOnce() -> String, pixels: usize, most: u8) {
        self.compared += 1;
        self.pixels += pixels;
        self.most = self.most.max(most);
        if pixels > 0 {
            self.failed += 1;
            *self.worst.entry(tag()).or_default() += pixels;
        }
    }

    fn line(&self) -> String {
        format!(
            "n={} borrowed={} failed={} px={} max={}",
            self.compared, self.borrowed, self.failed, self.pixels, self.most
        )
    }
}

/// 区切りの左上の平行移動（区画の角の近くの行と、角から離れた行）。
const NEAR_TILE: (f32, f32) = (-1.0, 1.0);
const FAR_TILE: (f32, f32) = (-701.0, -303.0);

fn positions() -> Vec<i32> {
    (0..20).map(|i| i * 105 + (i * i) % 7).collect()
}

fn fractions() -> Vec<f32> {
    let near = 1.0 / 1024.0;
    (0..16)
        .map(|j| j as f32 / 16.0)
        .chain([0.5 - near, 0.5 + near])
        .collect()
}

/// 位置の列ごとの、違った画素の数と 8 ビットに直した差の最大。
pub(super) fn by_position(
    (a, b): (&[u8], &[u8]),
    mode: ComposeMode,
    size: (u32, u32),
    axis: Axis,
    slots: &[i32],
) -> Vec<(usize, u8)> {
    let mut out = vec![(0, 0); slots.len()];
    if a == b {
        return out;
    }
    let (bytes, pitch) = (
        pixel_bytes(mode) as usize,
        size.0 * pixel_bytes(mode) as u32,
    );
    let seen = |raw: &[u8]| rows_to_bgra8(raw, pitch, size, mode);
    let (seen_a, seen_b) = (seen(a), seen(b));
    for (i, (p, q)) in a.chunks(bytes).zip(b.chunks(bytes)).enumerate() {
        if p != q {
            let (x, y) = (i as i32 % size.0 as i32, i as i32 / size.0 as i32);
            let along = if axis == Axis::Y { y } else { x };
            // 字形は原点の両側へはみ出すので、いちばん近い位置の物とみなす。
            let slot = slots.iter().rposition(|s| s - 30 <= along).unwrap_or(0);
            let (u, v) = (&seen_a[i * 4..i * 4 + 4], &seen_b[i * 4..i * 4 + 4]);
            let far = u.iter().zip(v).map(|(u, v)| u.abs_diff(*v)).max();
            out[slot].0 += 1;
            out[slot].1 = out[slot].1.max(far.unwrap_or(0));
        }
    }
    out
}

/// 単位 1 つを、向き・整数の位置・端数を振って直の描きと比べる。
fn sweep(
    b: &Bench,
    (mode, world): (ComposeMode, Matrix3x2),
    (name, unit): (&str, &Unit),
    (axis, fractions): (Axis, &[f32]),
    hows: &[How],
    tallies: &mut HashMap<How, Tally>,
) {
    let long = unit.glyphs.len() > 1;
    let (lanes, across) = if long { (3, 340) } else { (1, 150) };
    let size = match axis {
        Axis::Y => (across, 2160),
        _ => (2160, across),
    };
    let k = world.m11;
    let all = positions();
    for &f in fractions {
        for lane in 0..lanes {
            let slots: Vec<i32> = all.iter().copied().skip(lane).step_by(lanes).collect();
            let origins: Vec<Vector2> = slots
                .iter()
                .map(|&p| {
                    let (x, y) = match axis {
                        Axis::X => (p as f32 + f, 90.0),
                        Axis::Y => (70.0, p as f32 + f),
                        Axis::Both => (p as f32 + f, 90.0 + f),
                    };
                    Vector2 {
                        x: (x - world.m31) / k,
                        y: (y - world.m32) / k,
                    }
                })
                .collect();
            let want = b.frame(mode, size, world, |painter| {
                for at in &origins {
                    draw_now(painter, unit, *at);
                }
            });
            assert!(want.iter().any(|v| *v != 0), "墨が出る");
            for &how in hows {
                let mut borrowed = 0;
                let got = b.frame(mode, size, world, |painter| {
                    let mut held: HashMap<(u32, u32), Baked> = HashMap::new();
                    let baked: Vec<(Baked, (i32, i32))> = origins
                        .iter()
                        .map(|&at| {
                            let shift = match how {
                                How::Off(d) => 1.0 / d as f32 / k,
                                _ => 0.0,
                            };
                            let wrong = Vector2 {
                                x: at.x + shift,
                                y: at.y,
                            };
                            let turned = painter
                                .turned(wrong, unit.angle, unit.sideways.as_bool())
                                .expect("向き");
                            let (whole, bits) = split(device(&turned, wrong));
                            let (corner, reach) = Bench::reach(unit, wrong, &turned);
                            let bake = |corner, size| {
                                b.bake(painter, (unit, wrong), &turned, corner, size)
                            };
                            let picture = match how {
                                How::Same => bake((0, 0), size),
                                How::Own | How::Off(_) => bake(corner, reach),
                                How::Elsewhere(dx, dy) => {
                                    let moved = Matrix3x2 {
                                        m31: world.m31 + dx as f32,
                                        m32: world.m32 + dy as f32,
                                        ..world
                                    };
                                    let there = Vector2 {
                                        x: at.x - dx as f32 / k,
                                        y: at.y - dy as f32 / k,
                                    };
                                    let other = Painter::new(
                                        &b.dc,
                                        &b.factory,
                                        &painter.row,
                                        &painter.brush,
                                        moved,
                                    )
                                    .expect("描き手")
                                    .turned(there, unit.angle, unit.sideways.as_bool())
                                    .expect("向き");
                                    if split(device(&other, there)) == (whole, bits) {
                                        borrowed += 1;
                                        b.bake(painter, (unit, there), &other, (0, 0), size)
                                    } else {
                                        bake((0, 0), size)
                                    }
                                }
                                How::Shared => {
                                    borrowed += usize::from(held.contains_key(&bits));
                                    held.entry(bits)
                                        .or_insert_with(|| bake(corner, reach))
                                        .clone()
                                }
                            };
                            (picture, whole)
                        })
                        .collect();
                    for (picture, whole) in &baked {
                        b.place(painter, picture, *whole);
                    }
                });
                let tally = tallies.entry(how).or_default();
                tally.borrowed += borrowed;
                let diffs = by_position((&want, &got), mode, size, axis, &slots);
                for (slot, (pixels, most)) in slots.iter().zip(diffs) {
                    tally.note(|| format!("{name} {axis:?} f={f} p={slot}"), pixels, most);
                }
            }
        }
    }
}

fn units(b: &Bench, vertical: bool) -> Vec<(&'static str, Unit)> {
    let run = b.emoji_run(EMOJI, vertical);
    assert_eq!(run.glyphs.len(), 3, "字形 3 つの走り");
    vec![
        ("face", run.glyph(0).0),
        ("apple", run.glyph(1).0),
        ("rainbow", run.glyph(2).0),
        ("run3", run),
    ]
}

pub(super) fn mode_name(mode: ComposeMode) -> &'static str {
    match mode {
        ComposeMode::U8 => "U8 ",
        ComposeMode::F16 => "F16",
    }
}

/// わざと端数を外した絵は直の描きと食い違い、直の描きには色つきの画素がある。
#[test]
#[ignore = "real GPU"]
fn a_picture_baked_at_a_wrong_fraction_differs_from_the_direct_draw() {
    let b = Bench::real_gpu();
    for mode in MODES {
        for vertical in [false, true] {
            let units = units(&b, vertical);
            let (_, unit) = &units[0];
            let size = (150, 150);
            let world = scaled(1.25, NEAR_TILE);
            let at = Vector2 { x: 40.0, y: 60.0 };
            let direct = b.frame(mode, size, world, |p| draw_now(p, unit, at));
            let n = colored(&direct, size, mode);
            assert!(n > 50, "色つきで出る");
            let mut tallies = HashMap::new();
            let hows = [2, 4, 16, 64, 256, 1024, 8192].map(How::Off);
            let named = (units[0].0, unit);
            sweep(
                &b,
                (mode, scaled(1.25, NEAR_TILE)),
                named,
                (Axis::X, &fractions()),
                &hows,
                &mut tallies,
            );
            for how in hows {
                let line = tallies[&how].line();
                eprintln!(
                    "{} v={vertical} colored={n} {how:?}: {line}",
                    mode_name(mode)
                );
            }
            assert_eq!(
                tallies[&How::Off(2)].failed,
                tallies[&How::Off(2)].compared,
                "半画素ずらして焼いた絵は、どの位置でも食い違う"
            );
        }
    }
}

/// 小さな絵に焼いて置く 3 つの形を、直の描きと比べて数を出す。
#[test]
#[ignore = "real GPU, long"]
fn pictures_placed_at_whole_pixels_against_the_direct_draw() {
    place_at_whole_pixels(&Bench::real_gpu(), &[How::Own, How::Shared, How::Same]);
}

/// 塗りの木を使わない COLR の層でも、同じ場所で焼いた絵を直の描きと比べる。
#[test]
#[ignore = "real GPU, long"]
fn color_layers_placed_at_whole_pixels_against_the_direct_draw() {
    place_at_whole_pixels(&Bench::real_gpu_with_layers(), &[How::Same]);
}

fn place_at_whole_pixels(b: &Bench, hows: &[How]) {
    let started = std::time::Instant::now();
    let fractions = fractions();
    let mut wrong: HashMap<String, usize> = HashMap::new();
    for mode in MODES {
        for vertical in [false, true] {
            let units = units(b, vertical);
            for k in SCALES {
                let mut tallies = HashMap::new();
                for (name, unit) in &units {
                    for axis in [Axis::X, Axis::Y, Axis::Both] {
                        sweep(
                            b,
                            (mode, scaled(k, NEAR_TILE)),
                            (name, unit),
                            (axis, &fractions),
                            hows,
                            &mut tallies,
                        );
                    }
                }
                assert_eq!(tallies[&How::Same].failed, 0, "同じ場所の絵は一致する");
                for &how in hows {
                    let tally = &tallies[&how];
                    eprintln!(
                        "{} v={vertical} k={k} {how:?}: {}",
                        mode_name(mode),
                        tally.line()
                    );
                    for (tag, n) in &tally.worst {
                        let tag = format!("{how:?} {} v={vertical} k={k} {tag}", mode_name(mode));
                        *wrong.entry(tag).or_default() += n;
                    }
                }
            }
        }
    }
    let mut wrong: Vec<_> = wrong.into_iter().collect();
    wrong.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    eprintln!("wrong positions: {}", wrong.len());
    for (tag, n) in wrong.iter().take(40) {
        eprintln!("  {tag}: {n}");
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 絵が切り替わる端数（1/256 刻みで見つけ、2 分して 1/16384 画素まで詰める）。
fn steps(b: &Bench, unit: &Unit, axis: Axis, world: Matrix3x2) -> Vec<f32> {
    let k = world.m11;
    let shot = |f: f32| {
        let (x, y) = match axis {
            Axis::Y => (70.0, 90.0 + f),
            _ => (70.0 + f, 90.0),
        };
        let at = Vector2 {
            x: (x - world.m31) / k,
            y: (y - world.m32) / k,
        };
        b.frame(ComposeMode::U8, (150, 150), world, |p| {
            draw_now(p, unit, at)
        })
    };
    let mut before = shot(0.0);
    let mut out = Vec::new();
    for i in 1..=256 {
        let mut high = i as f32 / 256.0;
        let after = shot(high);
        if after != before {
            let mut low = high - 1.0 / 256.0;
            while high - low > 1.0 / 16384.0 {
                let middle = (low + high) / 2.0;
                if shot(middle) == before {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            out.push(high);
        }
        before = after;
    }
    out
}

/// 絵の切り替わる端数の前後 ±4/8192 画素で、焼いて置く形が直の描きと食い違うかの数を出す。
#[test]
#[ignore = "real GPU, long"]
fn pictures_placed_near_the_fraction_steps_against_the_direct_draw() {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let all = [
        How::Own,
        How::Shared,
        How::Same,
        How::Elsewhere(-600, -250),
        How::Elsewhere(-3, -5),
        How::Elsewhere(0, -40),
    ];
    for vertical in [false, true] {
        let units = units(&b, vertical);
        let sample = (units[0].0, &units[0].1);
        for k in SCALES {
            for (axis, tile) in [Axis::X, Axis::Y]
                .into_iter()
                .flat_map(|axis| [(axis, NEAR_TILE), (axis, FAR_TILE)])
            {
                let hows = if tile == NEAR_TILE {
                    &all[..]
                } else {
                    &all[..3]
                };
                let world = scaled(k, tile);
                let steps = steps(&b, sample.1, axis, world);
                assert!(!steps.is_empty(), "絵が切り替わる端数が在る");
                eprintln!("v={vertical} k={k} {axis:?} tile={tile:?} steps: {steps:?}");
                let near: Vec<f32> = steps
                    .iter()
                    .flat_map(|s| (-4..=4).map(move |j| s + j as f32 / 8192.0))
                    .collect();
                for mode in MODES {
                    if mode == ComposeMode::F16 && tile == FAR_TILE {
                        continue;
                    }
                    let mut tallies = HashMap::new();
                    let input = (mode, world);
                    sweep(&b, input, sample, (axis, &near), hows, &mut tallies);
                    assert_eq!(tallies[&How::Same].failed, 0, "同じ場所の絵は一致する");
                    for &how in hows {
                        let tally = &tallies[&how];
                        let mut worst: Vec<_> = tally.worst.iter().collect();
                        worst.sort();
                        worst.truncate(3);
                        eprintln!(
                            "{} v={vertical} {axis:?} k={k} {how:?}: {} {worst:?}",
                            mode_name(mode),
                            tally.line()
                        );
                    }
                }
            }
        }
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

pub(super) const TALKS: [&str; 3] = [
    "おはよう\u{1f600}今日もいい天気だね\u{1f600}\nおやつは\u{1f34e}と\u{1f34e}だよ\u{1f600}\nにじが出た\u{1f308}\u{1f308}\u{1f600}",
    "ねえねえ\u{1f600}\u{1f600}\nりんご\u{1f34e}たべる？\u{1f34e}\nあっ、\u{1f308}がきれい\u{1f600}わーい\u{1f600}",
    "Hi\u{1f600} How are you\u{1f600}?\nOne \u{1f34e}, two \u{1f34e}\u{1f34e}!\nあめのち\u{1f308}だって\u{1f600}",
];
/// 台詞の順（同じ台詞のくり返しと、別の台詞の間の両方を含む）。
const ORDER: [usize; 6] = [0, 1, 2, 0, 1, 2];

#[derive(Default, Clone, Copy)]
struct Hits {
    rows: usize,
    drawn: usize,
    by_fraction: usize,
    by_place: usize,
    /// 変形と原点の全部のビットまで同じ鍵で当たった数。
    by_bits: usize,
    /// `by_bits` で外れたうち、その字形を初めて描いた数。
    first_drawn: usize,
    wrong_rows: usize,
    wrong_pixels: usize,
}

/// 台詞を 1 字ずつ現し、鍵の変わった行だけ描き直したときの、覚えに当たる回数を数える。
///
/// 端数だけの鍵で当たった絵を実際に置いた行の画素も、今の道の描きと比べる。
fn replay(
    rig: &mut Rig,
    b: &Bench,
    compose: ComposeMode,
    writing: WritingMode,
    font_name: Option<&str>,
    k: f32,
) -> [Hits; 2] {
    let model = live_diff_model_font(font_name, Some(16));
    let font = ResolvedFont::resolve(&model);
    let image = (300, 200);
    let region = TextRegion::resolve(&model, image, writing);
    let contract = ScaleContract::new(k, None);
    let size = (
        (image.0 as f32 * k).ceil() as u32,
        (image.1 as f32 * k).ceil() as u32,
    );
    let metrics = DWriteMetrics::new(&b.factory, &font, writing, &TextLayerConfig::default())
        .expect("実測の送り幅");
    let styles = StyleTable::default();
    let mut pictures: HashMap<(u16, u32, i32, (u32, u32)), Baked> = HashMap::new();
    let mut places = HashSet::new();
    let mut exact = HashSet::new();
    let mut seen = HashSet::new();
    let mut out = [Hits::default(); 2];
    for (turn, &talk) in ORDER.iter().enumerate() {
        let hits = &mut out[usize::from(turn >= TALKS.len())];
        let mut exec = ViewboxExecutor::new(rig.core()).expect("描き手");
        let format = exec.ensure_format(&font, writing).expect("書式");
        let items: Vec<TextItem> = clusters(TALKS[talk])
            .map(|c| match c {
                "\n" => TextItem::LineBreak { ratio: 1.0 },
                c => TextItem::glyph(c),
            })
            .collect();
        let glyphs = clusters(TALKS[talk]).filter(|c| *c != "\n").count();
        let mut keys = HashMap::new();
        for visible in 1..=glyphs {
            let (_, canvas, window) = layout_frame(
                &items,
                visible,
                &region,
                writing,
                16.0,
                &metrics,
                WrapPlan::CharByChar,
            );
            let overhangs: Vec<_> = canvas
                .residents
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    exec.line_overhang(i, r, &format, &font, writing, &styles, k)
                        .expect("はみ出し")
                })
                .collect();
            let at = ScrollPlanner::new().resolve_position(window.block_offset, &contract);
            for spec in collect_lines(&canvas, k, &overhangs, at.committed, writing, size) {
                if keys.get(&spec.index) == Some(&spec.key) {
                    continue;
                }
                let resident = spec.key.resident();
                let draw = exec
                    .line_draw(
                        spec.index, &resident, &format, &font, writing, &styles, k, 0.0, None,
                    )
                    .expect("描きの部品")
                    .expect("字のある行");
                keys.insert(spec.index, spec.key.clone());
                let r = spec.range;
                let size = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
                let world = scaled(k, (-r.left as f32, -r.top as f32));
                let runs = runs_of(&draw.layout, draw.origin, world);
                let mut emoji = 0;
                let got = b.frame(compose, size, world, |painter| {
                    for (at, unit) in &runs {
                        let color = unit.with_run(|run| {
                            match painter.translate(*at, run, None, unit.mode) {
                                Err(e) if e.code() == DWRITE_E_NOCOLOR => false,
                                parts => parts.map(|_| true).expect("色の分け"),
                            }
                        });
                        if !color {
                            draw_now(painter, unit, *at);
                            continue;
                        }
                        let turned = painter
                            .turned(*at, unit.angle, unit.sideways.as_bool())
                            .expect("向き");
                        for i in 0..unit.glyphs.len() {
                            let (one, pen) = unit.glyph(i);
                            let at = Vector2 {
                                x: at.x + pen,
                                y: at.y,
                            };
                            let (whole, bits) = split(device(&turned, at));
                            let sideways = i32::from(one.sideways.as_bool());
                            let key = (one.glyphs[0], one.em.to_bits(), sideways, bits);
                            emoji += 1;
                            hits.by_place += usize::from(!places.insert((key, whole)));
                            let t = &turned;
                            let bits = [t.m11, t.m12, t.m21, t.m22, t.m31, t.m32, at.x, at.y]
                                .map(f32::to_bits);
                            hits.by_bits += usize::from(!exact.insert((key, whole, bits)));
                            let glyph = (key.0, key.1, key.2);
                            hits.first_drawn += usize::from(seen.insert(glyph));
                            hits.by_fraction += usize::from(pictures.contains_key(&key));
                            let picture = pictures.entry(key).or_insert_with(|| {
                                let (corner, reach) = Bench::reach(&one, at, &turned);
                                b.bake(painter, (&one, at), &turned, corner, reach)
                            });
                            b.place(painter, picture, whole);
                        }
                    }
                });
                if emoji == 0 {
                    continue;
                }
                hits.rows += 1;
                hits.drawn += emoji;
                let want = b.frame(compose, size, world, |painter| match compose {
                    ComposeMode::U8 => {
                        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                        // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
                        unsafe {
                            b.dc.DrawTextLayout(draw.origin, &draw.layout, &painter.brush, options)
                        }
                    }
                    ComposeMode::F16 => draw_layout(
                        &b.dc,
                        &b.factory,
                        &painter.row,
                        &draw.layout,
                        draw.origin,
                        &painter.brush,
                        world,
                    )
                    .expect("描く"),
                });
                let (n, _) = by_position((&want, &got), compose, size, Axis::X, &[0])[0];
                hits.wrong_rows += usize::from(n > 0);
                hits.wrong_pixels += n;
            }
        }
    }
    out
}

/// 位置の扱いの 2 案（端数だけ・同じ場所）で、見本の台詞の当たる回数を数える。
#[test]
#[ignore = "real GPU"]
fn repeated_talks_count_picture_hits_by_fraction_and_by_place() {
    let mut rig = Rig::new();
    let b = Bench::on(rig.core());
    let mut sum = [Hits::default(); 2];
    for compose in MODES {
        for writing in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            for font in ["MS Gothic", "Yu Gothic UI"] {
                b.require_font(font);
                for k in SCALES {
                    let hits = replay(&mut rig, &b, compose, writing, Some(font), k);
                    for (turn, h) in hits.iter().enumerate() {
                        eprintln!(
                            "{} {writing:?} {font} k={k} round={turn}: rows={} drawn={} fraction={} place={} bits={} first={} wrong_rows={} wrong_px={}",
                            mode_name(compose),
                            h.rows,
                            h.drawn,
                            h.by_fraction,
                            h.by_place,
                            h.by_bits,
                            h.first_drawn,
                            h.wrong_rows,
                            h.wrong_pixels
                        );
                        assert!(h.drawn > 0, "色つきの字形を描く");
                        let s = &mut sum[turn];
                        s.drawn += h.drawn;
                        s.by_fraction += h.by_fraction;
                        s.by_place += h.by_place;
                        s.by_bits += h.by_bits;
                        s.first_drawn += h.first_drawn;
                    }
                }
            }
        }
    }
    for (turn, s) in sum.iter().enumerate() {
        eprintln!(
            "total round={turn}: drawn={} fraction={} place={} bits={} first={} place/fraction={:.4} bits/fraction={:.4}",
            s.drawn,
            s.by_fraction,
            s.by_place,
            s.by_bits,
            s.first_drawn,
            s.by_place as f64 / s.by_fraction as f64,
            s.by_bits as f64 / s.by_fraction as f64
        );
    }
}
