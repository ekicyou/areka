//! 動いている字が行の範囲・前後の行・文字の領域の外でも切れずに描かれ、画像の外では切れる画素のテスト。

use std::borrow::Cow;

use areka_parsers::balloon::{Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::prelude::World;
use dola::cue::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};

use super::super::super::test_support::{
    balloon, balloon_model_of, com_world, cue_at, damage_row, physical, read_container,
    render_frame, set_frame_time,
};
use super::super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::super::present_frame;
use crate::layout::{FixedMetrics, PositionedLine};
use crate::reveal_fade::RevealMode;
use crate::reveal_motion::{Motion, MotionKind, pose};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::GlyphPose;
use crate::viewbox_draw::test_support::{apart, floats, lay_posed};

const PX: f32 = 32.0;
const MOTION: Motion = Motion {
    kind: MotionKind::Probe,
    length: ms(400),
};
const STEP_MS: u32 = 50;
const MODES: [Option<&str>; 3] = [None, Some("vertical_rl"), Some("vertical_lr")];

/// 行ごとの（`\_l` の値, 色, 最初の字の現れる時刻, 字）。字は [`STEP_MS`] おきに現れる。
type Line = (Option<(i32, i32)>, [&'static str; 3], u32, &'static str);

/// 画像・文字の領域の左上と右下の余り・書き始め・行（image px）。
#[derive(Clone, Copy)]
struct Sample {
    image: (u32, u32),
    corner: (i32, i32),
    far: i32,
    start: (i32, i32),
    lines: [Line; 3],
}

const RED: [&str; 3] = ["200", "30", "30"];
const GREEN: [&str; 3] = ["20", "160", "60"];
const BLUE: [&str; 3] = ["30", "60", "210"];

/// 文字の領域の左上も書き始めも (0, 0) でなく、動いた字は領域に収まる。
fn inside(mode: Option<&str>) -> Sample {
    let x = match mode {
        Some("vertical_rl") => 190,
        _ => 90,
    };
    Sample {
        image: (230, 250),
        corner: (30, 50),
        far: 0,
        start: (x, 110),
        lines: [
            (None, RED, 0, "国国国"),
            (None, GREEN, 150, "国国"),
            (None, BLUE, 250, "国"),
        ],
    }
}

/// 1 行目が文字の領域の書き始めの角を、2 行目がその対角をまたぎ、どちらも振れた字は画像の外へ出る。
/// 2 行目が最後の行だと送られるので、領域の中の行を同じ時刻に続ける。
/// 拡大率 1.25 でも、領域の左上は整数の物理ピクセルに乗る。
fn across(mode: Option<&str>) -> Sample {
    let (first, second, last) = match mode {
        None => ((-8, -8), (112, 112), (40, 48)),
        // 縦書き（右から左）の `\_l` の x は、書き始めから数えた列の右端。
        Some("vertical_rl") => ((8, -8), (-112, 112), (-56, 24)),
        Some(_) => ((-8, -8), (112, 112), (56, 24)),
    };
    let x = match mode {
        Some("vertical_rl") => 148,
        _ => 12,
    };
    Sample {
        image: (160, 160),
        corner: (12, 12),
        far: -12,
        start: (x, 12),
        lines: [
            (Some(first), RED, 0, "国国"),
            (Some(second), GREEN, 100, "国"),
            (Some(last), BLUE, 100, "国"),
        ],
    }
}

/// 重なるごとの 8 ビットの丸めと、装置の補間の重みの丸めの余し（階調）。
const SLACK: f32 = 6.0;

/// 3 行の台詞の届いた 1 つのバルーン。
struct Stage {
    world: World,
    rt: TextLayerRuntime,
}

impl Stage {
    fn new(sample: &Sample, mode: Option<&str>, k: f32, motion: Option<Motion>) -> Stage {
        let (corner, start, far) = (sample.corner, sample.start, Some(sample.far));
        let image = sample.image;
        let model = balloon_model_of(
            Origin::new(Some(start.0), Some(start.1)),
            ValidRect::new(Some(corner.1), far, Some(corner.0), far),
            Font::new(None, Some(PX as u32), FontColor::new(None, None, None)),
            mode,
            None,
        );
        let mut resolved = ResolvedBalloonText::resolve(&model, image);
        resolved.reveal = RevealMode { fade: None, motion };
        let region = &resolved.region;
        let corner = (corner.0 as f32, corner.1 as f32);
        assert_eq!((region.left(), region.top()), corner, "前提: 文字の領域");
        let (world, window, slot) = com_world();
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.register_actor(
            ActorKey::from("0"),
            TextSlotBinding::new(slot, window, k, physical(image, k), image),
            resolved,
        );
        for (i, (cursor, color, at, text)) in sample.lines.into_iter().enumerate() {
            let mut send = |at, command| rt.apply_cue(&cue_at("0", ms(at), command, ms(0)));
            if let Some((x, y)) = cursor {
                let (x, y) = (x.to_string(), y.to_string());
                send(at, CueCommand::Cursor { x, y });
            } else if i > 0 {
                send(at, CueCommand::NewLine { ratio: 1.0 });
            }
            let tokens = std::iter::once("color").chain(color);
            let tokens = tokens.map(str::to_owned).collect();
            send(at, CueCommand::command_carrier(FONT_TAG_CARRIER, tokens));
            // 字ごとに分けると、次の行の字を同じ時刻に現せる。
            for (at, glyph) in (at..).step_by(STEP_MS as usize).zip(text.chars()) {
                send(at, CueCommand::Text(glyph.into()));
            }
        }
        Stage { world, rt }
    }

    /// 時刻 `t` のフレームを描いた面の全部の画素と、面を描き直した範囲の種類。
    fn whole(&mut self, t: u32) -> (Vec<[f32; 4]>, String) {
        let now = at_ms(i64::from(t));
        set_frame_time(&mut self.world, now);
        present_frame(&mut self.rt, &mut self.world, now).expect("提示");
        let events = render_frame(&mut self.world);
        let owner = self.surface().owner();
        let row = damage_row(&self.world, &events, owner);
        let mode = row.and_then(|row| row.field_str("mode"));
        let mode = mode.unwrap_or_default().to_owned();
        (floats(&read_container(&self.world, owner)), mode)
    }

    /// [`Self::whole`] の文字の領域の画素。領域の外には何も無いこと。
    fn frame(&mut self, t: u32) -> (Vec<[f32; 4]>, String) {
        let (pixels, mode) = self.whole(t);
        let seen = self.seen();
        let outside = pixels.iter().zip(&seen);
        let outside = outside.filter(|(px, seen)| !**seen && **px != [0.0; 4]);
        assert_eq!(outside.count(), 0, "{t}ms: 文字の領域の外の画素");
        let region = pixels.iter().zip(&seen).filter(|(_, seen)| **seen);
        (region.map(|(px, _)| *px).collect(), mode)
    }

    /// 面の画素ごとの、文字の領域の中か。
    fn seen(&self) -> Vec<bool> {
        let (margin, (w, h)) = (self.surface().margin(), self.surface().size());
        let columns = margin.left..w - margin.right;
        let rows = margin.top..h - margin.bottom;
        let at = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        at.map(|(x, y)| columns.contains(&x) && rows.contains(&y))
            .collect()
    }

    fn surface(&self) -> &TextSurface {
        self.rt.surface(&ActorKey::from("0")).expect("文字の面")
    }

    /// 文字の領域の物理寸。
    fn size(&self) -> (u32, u32) {
        self.surface().region_size()
    }

    fn lines(&mut self) -> Vec<PositionedLine> {
        let lines = self
            .rt
            .arrange_for_test(&balloon("0"), &FixedMetrics, at_ms(5_000));
        lines.expect("届いた台詞")
    }
}

/// 字 1 つ（現れる時刻と、面の座標の定位置の絵と中心）。
struct Glyph {
    at: u32,
    home: Vec<[f32; 4]>,
    center: (f32, f32),
}

/// 全部の字の、行ごとの並び。定位置の絵は、動きの無い同じ台詞の画素を字の送りの枠で切り分けて取る。
fn glyphs(sample: &Sample, mode: Option<&str>, k: f32) -> (Vec<Vec<Glyph>>, Vec<[f32; 4]>) {
    let corner = (sample.corner.0 as f32, sample.corner.1 as f32);
    let mut still = Stage::new(sample, mode, k, None);
    let settled = still.frame(5_000).0;
    let width = still.size().0 as usize;
    let mut left = settled.clone();
    let lines = still.lines();
    assert_eq!(lines.len(), sample.lines.len(), "前提: 行の数");
    let rows = lines
        .iter()
        .zip(sample.lines)
        .map(|(line, (_, _, at, text))| {
            assert_eq!(
                line.glyphs.len(),
                text.chars().count(),
                "前提: 折り返さない"
            );
            let glyphs = line.glyphs.iter().enumerate().map(|(i, g)| {
                let (start, end) = (g.inline_pos, g.inline_pos + g.advance);
                let (xs, ys) = match mode {
                    None => ((start, end), (line.rect.top, line.rect.bottom)),
                    Some(_) => ((line.rect.left, line.rect.right), (start, end)),
                };
                let px = |v: f32, corner: f32| ((v - corner) * k).round() as usize;
                let (x0, x1) = (px(xs.0, corner.0), px(xs.1, corner.0));
                let (y0, y1) = (px(ys.0, corner.1), px(ys.1, corner.1));
                let mut home = vec![[0.0; 4]; settled.len()];
                for y in y0..y1 {
                    let row = y * width + x0..y * width + x1;
                    home[row.clone()].copy_from_slice(&settled[row.clone()]);
                    left[row].fill([0.0; 4]);
                }
                assert!(home.iter().any(|p| p[3] > 0.0), "前提: 字にインクがある");
                // 横書きの中心は行の下端から、縦書きの中心は行の真ん中で数える。
                let middle = ((xs.0 + xs.1) / 2.0, (ys.0 + ys.1) / 2.0);
                let y = match mode {
                    None => line.rect.bottom - PX / 2.0,
                    Some(_) => middle.1,
                };
                Glyph {
                    at: at + i as u32 * STEP_MS,
                    home,
                    center: ((middle.0 - corner.0) * k, (y - corner.1) * k),
                }
            });
            glyphs.collect()
        });
    let rows = rows.collect();
    assert!(
        left.iter().all(|p| p[3] == 0.0),
        "前提: 枠の外にインクが無い"
    );
    (rows, settled)
}

/// 時刻 `t` の字の、動いていれば姿（まだ現れていなければ `None`）。
fn posed(glyph: &Glyph, t: u32, k: f32) -> Option<Option<GlyphPose>> {
    let elapsed = ms(t.checked_sub(glyph.at)?);
    if elapsed >= MOTION.length {
        return Some(None);
    }
    let p = pose(MOTION, elapsed);
    Some(Some(GlyphPose {
        offset: (p.dx * PX * k, p.dy * PX * k),
        tilt: p.tilt,
        center: glyph.center,
    }))
}

/// 期待の画素: 行を `order` の順に、行の中では落ち着いた字 → 動いている字の順に重ねる。
///
/// `seen` があれば、姿の付いた字のほかは、その中の画素だけを置く。
fn expected(
    rows: &[Vec<Glyph>],
    order: &[usize],
    t: u32,
    k: f32,
    size: (u32, u32),
    seen: Option<&[bool]>,
) -> Vec<[f32; 4]> {
    let home = GlyphPose {
        offset: (0.0, 0.0),
        tilt: 0.0,
        center: (0.0, 0.0),
    };
    let mut canvas = vec![[0.0; 4]; (size.0 * size.1) as usize];
    for &line in order {
        for moving in [false, true] {
            for glyph in &rows[line] {
                let Some(pose) = posed(glyph, t, k).filter(|p| p.is_some() == moving) else {
                    continue;
                };
                let pose = pose.unwrap_or(home);
                let mut picture = Cow::Borrowed(&glyph.home);
                let still = pose.offset == (0.0, 0.0) && pose.tilt == 0.0;
                if let Some(seen) = seen.filter(|_| still) {
                    let cut = picture.to_mut().iter_mut().zip(seen);
                    cut.filter(|(_, seen)| !**seen)
                        .for_each(|(px, _)| *px = [0.0; 4]);
                }
                lay_posed(&mut canvas, &picture, size, &pose, 1.0);
            }
        }
    }
    canvas
}

/// 「跳ねる」より大きく振れて傾く字は、行の範囲の外でも欠けず、行の順に前後の行と重なる。
/// 描く範囲が縮むフレームでも、前のフレームの画素は残らず、最後は動きの無い画素と同じになる。
#[test]
#[ignore = "real GPU"]
fn glyphs_swinging_far_beyond_their_lines_are_whole_and_leave_nothing_behind() {
    let mut failed = Vec::new();
    for mode in MODES {
        let sample = inside(mode);
        for k in [1.0, 1.25] {
            let (rows, settled) = glyphs(&sample, mode, k);
            let mut stage = Stage::new(&sample, mode, k, Some(MOTION));
            let (mut far, mut crossed, mut partial) = (0, 0, 0);
            for t in (0..=700).step_by(35) {
                let (got, damage) = stage.frame(t);
                let size = stage.size();
                let want = expected(&rows, &[0, 1, 2], t, k, size, None);
                if [210, 315, 420].contains(&t) {
                    let swapped = expected(&rows, &[2, 1, 0], t, k, size, None);
                    crossed += apart(&want, &swapped, 8.0).0;
                }
                partial += usize::from(damage == "partial");
                let inked = |(x, y): (u32, u32)| want[(y * size.0 + x) as usize][3] > 0.0;
                let edge = (0..size.0).flat_map(|x| [(x, 0), (x, size.1 - 1)]);
                let edge = edge.chain((0..size.1).flat_map(|y| [(0, y), (size.0 - 1, y)]));
                assert!(!edge.into_iter().any(inked), "前提: 文字の領域に収まる");
                let hop = (((sample.start.1 - sample.corner.1) as f32 - 0.15 * PX) * k) as u32 - 2;
                far += (0..hop)
                    .flat_map(|y| (0..size.0).map(move |x| (x, y)))
                    .filter(|at| inked(*at))
                    .count();
                let (wrong, most) = apart(&want, &got, SLACK);
                if wrong != 0 {
                    failed.push(format!("{mode:?} k={k} {t}ms: {wrong} 画素（最大 {most}）"));
                }
                let rest = apart(&settled, &got, 0.0).0;
                if t == 700 && rest != 0 {
                    failed.push(format!("{mode:?} k={k} 落ち着いた後: {rest} 画素"));
                }
            }
            println!("{mode:?} k={k}: 遠く {far}・行の重なり {crossed}・部分の描き直し {partial}");
            assert!(far > 100, "前提: 「跳ねる」の高さの外にもインクがある");
            assert!(crossed > 20, "前提: 行の順で画素が変わる");
            assert!(partial > 0, "前提: 面の一部だけを描き直すフレームがある");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 「跳ねる」より大きく振れて傾く字は、文字の領域の外でも欠けず、画像の端でだけ切れる。
/// 落ち着いた字と、動きが始まる時刻ちょうどの字は、領域の中だけに在る。
#[test]
#[ignore = "real GPU"]
fn glyphs_swinging_beyond_the_text_region_are_cut_only_by_the_image() {
    let mut failed = Vec::new();
    for mode in MODES {
        let sample = across(mode);
        // 縁をまたぐ字の全部の絵を取るための、文字の領域が画像いっぱいの同じ台詞。
        let roomy = Sample {
            corner: (0, 0),
            far: 0,
            ..sample
        };
        for k in [1.0, 1.25] {
            let (rows, settled) = glyphs(&roomy, mode, k);
            let mut stage = Stage::new(&sample, mode, k, Some(MOTION));
            let (mut beyond, mut lost) = (0, [0; 4]);
            for t in (0..=700).step_by(25) {
                let got = stage.whole(t).0;
                let (size, seen) = (stage.surface().size(), stage.seen());
                assert_eq!(size, physical(sample.image, k), "前提: 面は画像の大きさ");
                let want = expected(&rows, &[0, 1, 2], t, k, size, Some(&seen));
                let (wrong, most) = apart(&want, &got, SLACK);
                if wrong != 0 {
                    failed.push(format!("{mode:?} k={k} {t}ms: {wrong} 画素（最大 {most}）"));
                }
                let mut stray = 0;
                for ((i, seen), want) in (0..).zip(&seen).zip(&want) {
                    let (x, y) = (i % size.0, i / size.0);
                    if want[3] > 0.0 && !seen {
                        beyond += 1;
                        let ends = [x == 0, y == 0, x == size.0 - 1, y == size.1 - 1];
                        for (lost, end) in lost.iter_mut().zip(ends) {
                            *lost += usize::from(end);
                        }
                    }
                    stray += usize::from(t == 700 && !seen && got[i as usize] != [0.0; 4]);
                }
                if stray != 0 {
                    failed.push(format!(
                        "{mode:?} k={k} 落ち着いた後: 領域の外に {stray} 画素"
                    ));
                }
            }
            println!("{mode:?} k={k}: 領域の外 {beyond}・画像の端（左・上・右・下）{lost:?}");
            let cut = settled.iter().zip(stage.seen());
            let cut = cut.filter(|(px, seen)| px[3] > 0.0 && !seen).count();
            assert!(
                cut > 100,
                "前提: 縁をまたぐ字が定位置で切れる（{cut} 画素）"
            );
            assert!(beyond > 100, "前提: 振れた字が領域の外に在る");
            assert!(lost[1] > 0 && lost[2] > 0, "前提: 画像の端で切れる");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
