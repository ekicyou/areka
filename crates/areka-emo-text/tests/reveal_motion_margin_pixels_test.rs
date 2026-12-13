//! 文字の領域の縁の実 GPU の画素の檻: 領域の外へ跳ねた字と、領域の縁で切れる字・線・印・ホバーの帯。

#[path = "support/mod.rs"]
mod support;

#[path = "reveal_fade_pixels/mod.rs"]
mod pixels;

#[path = "reveal_motion_pixels/mod.rs"]
mod motion;

use areka_emo_text::actor::Margin;
use areka_sakura::contract::CueCommand;

use motion::{FONT_PX, HIDDEN, HOP, NONE, Reveal, Sheet, Stage, bench, sheets};
use pixels::{Axes, axes};

const FONT: &str = "MS Gothic";
const EMOJI_FONT: &str = "Segoe UI Emoji";
/// 跳ねの長さ（`HOP` の値）の半分。
const HALF_MS: u32 = 150;
/// `HALF_MS` の時刻に半ばまで現れるフェード。
const HALF_FADED: Reveal = &["fade", "300"];
/// 画像の大きさと、文字の領域の四方の余り（image px）。
const IMAGE: (f32, f32) = (240.0, 200.0);
const INSET: f32 = 8.0;

/// 定位置の字 `home` を `d` 物理ピクセル上へ運び、画像の上の端で切った絵と、`seen` の全部の画素を比べる。
/// 答えは、比べた食い違いの数・文字の領域の外に見える画素の数・画像の外へ出て消える画素の数。
fn raised(home: &Sheet, seen: &Sheet, d: usize) -> (usize, usize, usize) {
    let mut want = vec![[0; 4]; seen.pixels.len()];
    let (left, top) = (seen.margin.left as usize, seen.margin.top as usize);
    let mut lost = 0;
    for (p, px) in home
        .pixels
        .iter()
        .enumerate()
        .filter(|(_, p)| **p != [0; 4])
    {
        let (x, y) = (p % home.size.0 + left, p / home.size.0 + top);
        match y.checked_sub(d) {
            Some(y) => want[y * seen.size.0 + x] = *px,
            None => lost += 1,
        }
    }
    let wrong = motion::differing(&want, &seen.pixels).len();
    let inked = |p: &usize| want[*p] != [0; 4] && !seen.in_region(*p);
    (wrong, (0..want.len()).filter(inked).count(), lost)
}

/// `origin` の無い 1 行目（縦書きでは列の先頭）の字は、跳ねの真ん中で文字の領域の上へ切れずに出る。
/// 画像の上の端を越える大きい字は、そこでちょうど切れる。
#[test]
#[ignore = "real GPU"]
fn a_first_line_glyph_hops_out_of_the_text_region_and_is_cut_only_by_the_image() {
    if !support::fixture::font_is_installed(FONT) {
        eprintln!("{FONT} がこの機械に無いので比べない");
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        // 横書きの絵文字は行の上の空きが跳ねより高く、領域の外へ届かない。
        for (sample, height, leaves, beyond) in [
            ("国国", "24", true, false),
            ("国", "180", true, true),
            ("😀", "128", axes.vertical, axes.vertical),
        ] {
            if sample == "😀" && !support::fixture::font_is_installed(EMOJI_FONT) {
                eprintln!("{EMOJI_FONT} がこの機械に無いので比べない");
                continue;
            }
            let mut stage = Stage::default();
            stage.add(true, 0.0, |s| {
                s.tag(&["height", height]);
                s.tag(&["underline", "1"]);
                s.tag(&["color", "200", "40", "40"]);
                s.text(sample);
            });
            let cues = [NONE, HOP].map(|reveal| stage.cues(|_, _| reveal));
            let mut rig = bench(&axes, FONT, &cues);
            rig.advance(HALF_MS);
            let sheets = sheets(&rig);
            let em: f32 = height.parse().expect("字の大きさ");
            let d = (0.15 * em * axes.scale).round() as usize;
            let (wrong, outside, lost) = raised(&sheets[0], &sheets[1], d);
            let what = format!("{} {sample} {height}px", axes.name());
            println!("{what}: 領域の外 {outside}・画像の外 {lost}");
            let image = [IMAGE.0, IMAGE.1].map(|v| (v * axes.scale).round() as usize);
            if [sheets[1].size.0, sheets[1].size.1] != image {
                red.push(format!("{what}: 面 {:?} が画像と違う", sheets[1].size));
            }
            if wrong != 0 {
                red.push(format!("{what}: {d} 上へ運んだ絵と違う画素 {wrong}"));
            }
            if (outside > 0, lost > 0) != (leaves, beyond) {
                red.push(format!("{what}: 前提の領域の外 {outside}・画像の外 {lost}"));
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

/// 縁をまたぐ枠の中身。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Settled,
    Faded,
    /// 動きが始まる時刻ちょうどの字。
    Zero,
    Choice,
    Marker,
    /// 跳ねの真ん中の字。
    Hopping,
}

/// 縁をまたぐ行を並べた台本。
struct Edges {
    stage: Stage,
    /// 字の番号ごとの中身と、枠の始まり（文字の領域の始まりからの、行の中の向きと行送りの向きの image px）。
    seats: Vec<(Kind, (f32, f32))>,
    vertical: bool,
}

impl Edges {
    /// `kinds` を 1 行に並べて `at` から置く。
    fn line(&mut self, at: (f32, f32), kinds: &[Kind]) {
        let (x, y) = if self.vertical { (-at.1, at.0) } else { at };
        self.stage.add(false, 0.0, |s| {
            s.push(CueCommand::Cursor {
                x: x.to_string(),
                y: y.to_string(),
            });
            for kind in kinds {
                match kind {
                    Kind::Choice => s.choice("国"),
                    Kind::Marker => s.marker(),
                    _ => s.text("国"),
                }
            }
        });
        for (i, kind) in (0..).zip(kinds) {
            self.seats.push((*kind, (at.0 + i as f32 * FONT_PX, at.1)));
        }
    }

    /// 文字の領域の 4 つの縁のそれぞれに、どの中身の枠も半分だけ掛かる台本。
    fn new(vertical: bool) -> Edges {
        use Kind::*;
        let (w, h) = (IMAGE.0 - 2.0 * INSET, IMAGE.1 - 2.0 * INSET);
        let (inline, block) = if vertical { (h, w) } else { (w, h) };
        let half = FONT_PX / 2.0;
        let mut edges = Edges {
            stage: Stage::default(),
            seats: Vec::new(),
            vertical,
        };
        edges.stage.add(false, 0.0, |s| s.tag(&["underline", "1"]));
        let (near, far) = (-half, [inline - half, block - half]);
        let kinds = [Settled, Faded, Choice, Marker, Hopping];
        for across in [near, far[1]] {
            edges.line((0.0, across), &kinds);
        }
        let row = |i: usize| 14.0 + FONT_PX * i as f32;
        for (i, kind) in kinds.into_iter().enumerate() {
            for along in [near, far[0]] {
                edges.line((along, row(i)), &[kind]);
            }
        }
        edges.stage.at = HALF_MS;
        for along in [near, far[0]] {
            edges.line((along, row(kinds.len())), &[Zero]);
        }
        // 最後の行が領域の終わりを越えると送られるので、始まりの縁の行を最後に置く。
        for across in [far[1], near] {
            edges.line((FONT_PX * kinds.len() as f32, across), &[Settled, Zero]);
        }
        edges
    }

    /// 動きのない面 `flat` で、枠の中身が領域の縁の画素まで描かれている縁の数。
    fn touched(&self, flat: &Sheet, (along, across): (f32, f32), k: f32) -> usize {
        let (w, h) = flat.size;
        let near = if self.vertical {
            (w as f32 / k - across - FONT_PX, along)
        } else {
            (along, across)
        };
        let span = |v: f32, len: usize| {
            let clamp = |v: f32| (v * k).round().clamp(0.0, len as f32) as usize;
            clamp(v)..clamp(v + FONT_PX)
        };
        let (xs, ys) = (span(near.0, w), span(near.1, h));
        let inked = |x: usize, y: usize| flat.pixels[y * w + x] != [0; 4];
        let column = |x: usize| xs.contains(&x) && ys.clone().any(|y| inked(x, y));
        let row = |y: usize| ys.contains(&y) && xs.clone().any(|x| inked(x, y));
        [column(0), column(w - 1), row(0), row(h - 1)]
            .into_iter()
            .filter(|touched| *touched)
            .count()
    }
}

fn edge_bench(axes: &Axes, edges: &Edges) -> pixels::Bench {
    let show = |pick: fn(Kind) -> Reveal| edges.stage.cues(|glyph, _| pick(edges.seats[glyph].0));
    let scenes = [
        show(|kind| match kind {
            Kind::Faded => HALF_FADED,
            Kind::Hopping => HIDDEN,
            _ => NONE,
        }),
        show(|kind| match kind {
            Kind::Faded => HALF_FADED,
            Kind::Hopping | Kind::Zero => HOP,
            _ => NONE,
        }),
        show(|kind| match kind {
            Kind::Hopping => HOP,
            _ => HIDDEN,
        }),
    ];
    bench(axes, FONT, &scenes)
}

/// 同じ行やほかの行で字が跳ねていても、文字の領域の縁をまたぐ落ち着いた字・薄れているだけの字・
/// 動きが始まる時刻ちょうどの字・線・印・ホバーの帯は、動きの無い台詞と同じ所で切れる。領域の外に在るのは跳ねた字だけ。
#[test]
#[ignore = "real GPU"]
fn everything_but_a_hopping_glyph_is_cut_at_the_region_edge_like_a_talk_without_motion() {
    if !support::fixture::font_is_installed(FONT) {
        eprintln!("{FONT} がこの機械に無いので比べない");
        return;
    }
    let mut red = Vec::new();
    for axes in axes() {
        let edges = Edges::new(axes.vertical);
        let mut rig = edge_bench(&axes, &edges);
        let choices = edges.seats.iter().filter(|s| s.0 == Kind::Choice).count();
        let mut bands = Vec::new();
        for hover in std::iter::once(None).chain((0..choices).map(Some)) {
            for scene in &mut rig.scenes[..2] {
                let place = scene.place.clone();
                scene.rt.inject_choice_hover_at(&place, hover);
            }
            rig.advance(HALF_MS);
            let mut read = sheets(&rig).into_iter();
            let mut next = || read.next().expect("面");
            let (flat, wide, hop) = (next(), next(), next());
            let what = format!("{} ホバー {hover:?}", axes.name());
            if flat.margin != Margin::default() || wide.margin == Margin::default() {
                red.push(format!(
                    "{what}: 前提の余白 {:?} {:?}",
                    flat.margin, wide.margin
                ));
                break;
            }
            if hover.is_none() {
                for (kind, at) in edges.seats.iter().filter(|s| s.0 != Kind::Hopping) {
                    if edges.touched(&flat, *at, axes.scale) == 0 {
                        red.push(format!("{what}: 前提の {kind:?} {at:?} が縁に掛からない"));
                    }
                }
            }
            bands.push(flat.pixels.clone());

            let hopped = hop.region();
            let inside = motion::differing(&wide.region(), &flat.pixels);
            let inside = inside.iter().filter(|&&p| hopped[p] == [0; 4]).count();
            if inside != 0 {
                red.push(format!("{what}: 領域の中で動きの無い面と違う画素 {inside}"));
            }
            let outside = |p: &usize| !wide.in_region(*p);
            let stray = motion::differing(&wide.pixels, &hop.pixels);
            let stray = stray.into_iter().filter(outside).count();
            if stray != 0 {
                red.push(format!(
                    "{what}: 領域の外で跳ねた字だけの面と違う画素 {stray}"
                ));
            }
            let out = (0..hop.pixels.len()).filter(outside);
            if out.filter(|&p| hop.pixels[p] != [0; 4]).count() == 0 {
                red.push(format!("{what}: 前提の跳ねた字が領域の外に無い"));
            }
        }
        for (i, band) in bands.iter().enumerate().skip(1) {
            let lit = motion::differing(band, &bands[0]);
            let w = region_columns(&axes);
            let edge = |p: &&usize| {
                let (x, y) = (*p % w, *p / w);
                x == 0 || y == 0 || x == w - 1 || y == band.len() / w - 1
            };
            if lit.iter().filter(edge).count() == 0 {
                red.push(format!("{}: 前提の帯 {i} が縁に掛からない", axes.name()));
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}

fn region_columns(axes: &Axes) -> usize {
    ((IMAGE.0 - 2.0 * INSET) * axes.scale).ceil() as usize
}
