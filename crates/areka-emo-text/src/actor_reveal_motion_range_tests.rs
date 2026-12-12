//! 動いている字が行の範囲の外と前後の行の上でも切れずに描かれる画素のテスト。

use areka_parsers::balloon::{Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::{ActorKey, CueCommand, FONT_TAG_CARRIER};
use bevy_ecs::prelude::World;
use dola::time::testing::{at_ms, ms};

use super::super::super::test_support::{
    balloon, balloon_model_of, com_world, cue, damage_row, physical, read_container, render_frame,
    set_frame_time,
};
use super::super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::super::present_frame;
use crate::layout::{FixedMetrics, PositionedLine};
use crate::reveal_fade::RevealMode;
use crate::reveal_motion::{Motion, MotionKind, pose};
use crate::state::TextLayerConfig;
use crate::viewbox::GlyphPose;
use crate::viewbox_draw::test_support::{apart, floats, lay_posed};

const PX: f32 = 32.0;
/// 文字の領域の左上（30, 50）と、その内側の書き始め。どちらも (0, 0) でなく、動いた字は領域に収まる。
const IMAGE: (u32, u32) = (230, 250);
const CORNER: (f32, f32) = (30.0, 50.0);
const START: (i32, i32) = (90, 110);
/// 行が左へ進む縦書きの書き始めの左右の位置。
const START_RIGHT: i32 = 190;
const MOTION: Motion = Motion {
    kind: MotionKind::Probe,
    length: ms(400),
};
const STEP_MS: u32 = 50;
/// 行ごとの（色, 最初の字の現れる時刻, 字）。字は [`STEP_MS`] おきに現れる。
const LINES: [([&str; 3], u32, &str); 3] = [
    (["200", "30", "30"], 0, "国国国"),
    (["20", "160", "60"], 150, "国国"),
    (["30", "60", "210"], 250, "国"),
];
/// 重なるごとの 8 ビットの丸めと、装置の補間の重みの丸めの余し（階調）。
const SLACK: f32 = 6.0;

/// 3 行の台詞の届いた 1 つのバルーン。
struct Stage {
    world: World,
    rt: TextLayerRuntime,
}

impl Stage {
    fn new(mode: Option<&str>, k: f32, motion: Option<Motion>) -> Stage {
        let x = match mode {
            Some("vertical_rl") => START_RIGHT,
            _ => START.0,
        };
        let model = balloon_model_of(
            Origin::new(Some(x), Some(START.1)),
            ValidRect::new(Some(CORNER.1 as i32), None, Some(CORNER.0 as i32), None),
            Font::new(None, Some(PX as u32), FontColor::new(None, None, None)),
            mode,
            None,
        );
        let mut resolved = ResolvedBalloonText::resolve(&model, IMAGE);
        resolved.reveal = RevealMode { fade: None, motion };
        let region = &resolved.region;
        assert_eq!((region.left(), region.top()), CORNER, "前提: 文字の領域");
        let (world, window, slot) = com_world();
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.register_actor(
            ActorKey::from("0"),
            TextSlotBinding::new(slot, window, k, physical(IMAGE, k), IMAGE),
            resolved,
        );
        for (i, (color, at, text)) in LINES.into_iter().enumerate() {
            let mut send = |command| rt.apply_cue(&cue("0", ms(at), command));
            if i > 0 {
                send(CueCommand::NewLine { ratio: 1.0 });
            }
            let tokens = std::iter::once("color").chain(color);
            let tokens = tokens.map(str::to_owned).collect();
            send(CueCommand::command_carrier(FONT_TAG_CARRIER, tokens));
            send(CueCommand::Text(text.into()));
        }
        Stage { world, rt }
    }

    /// 時刻 `t` のフレームを描いた文字の領域の画素と、面を描き直した範囲の種類。領域の外には何も無いこと。
    fn frame(&mut self, t: u32) -> (Vec<[f32; 4]>, String) {
        let now = at_ms(i64::from(t));
        set_frame_time(&mut self.world, now);
        present_frame(&mut self.rt, &mut self.world, now).expect("提示");
        let events = render_frame(&mut self.world);
        let surface = self.rt.surface(&ActorKey::from("0")).expect("文字の面");
        let (owner, margin, width) = (surface.owner(), surface.margin(), surface.size().0);
        let row = damage_row(&self.world, &events, owner);
        let mode = row.and_then(|row| row.field_str("mode"));
        let mode = mode.unwrap_or_default().to_owned();
        let (w, h) = self.size();
        let columns = margin.left..margin.left + w;
        let rows = margin.top..margin.top + h;
        let (mut region, mut outside) = (Vec::new(), 0);
        let pixels = floats(&read_container(&self.world, owner));
        for (i, px) in (0..).zip(pixels) {
            if columns.contains(&(i % width)) && rows.contains(&(i / width)) {
                region.push(px);
            } else {
                outside += usize::from(px != [0.0; 4]);
            }
        }
        assert_eq!(outside, 0, "{t}ms: 文字の領域の外の画素");
        (region, mode)
    }

    /// 文字の領域の物理寸。
    fn size(&self) -> (u32, u32) {
        let actor = ActorKey::from("0");
        self.rt.surface(&actor).expect("文字の面").region_size()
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
fn glyphs(mode: Option<&str>, k: f32) -> (Vec<Vec<Glyph>>, Vec<[f32; 4]>) {
    let mut still = Stage::new(mode, k, None);
    let settled = still.frame(5_000).0;
    let width = still.size().0 as usize;
    let mut left = settled.clone();
    let lines = still.lines();
    assert_eq!(lines.len(), LINES.len(), "前提: 行の数");
    let rows = lines.iter().zip(LINES).map(|(line, (_, at, text))| {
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
            let (x0, x1) = (px(xs.0, CORNER.0), px(xs.1, CORNER.0));
            let (y0, y1) = (px(ys.0, CORNER.1), px(ys.1, CORNER.1));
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
                center: ((middle.0 - CORNER.0) * k, (y - CORNER.1) * k),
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
fn expected(
    rows: &[Vec<Glyph>],
    order: &[usize],
    t: u32,
    k: f32,
    size: (u32, u32),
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
                lay_posed(&mut canvas, &glyph.home, size, &pose.unwrap_or(home), 1.0);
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
    for mode in [None, Some("vertical_rl"), Some("vertical_lr")] {
        for k in [1.0, 1.25] {
            let (rows, settled) = glyphs(mode, k);
            let mut stage = Stage::new(mode, k, Some(MOTION));
            let (mut far, mut crossed, mut partial) = (0, 0, 0);
            for t in (0..=700).step_by(35) {
                let (got, damage) = stage.frame(t);
                let size = stage.size();
                let want = expected(&rows, &[0, 1, 2], t, k, size);
                if [210, 315, 420].contains(&t) {
                    let swapped = expected(&rows, &[2, 1, 0], t, k, size);
                    crossed += apart(&want, &swapped, 8.0).0;
                }
                partial += usize::from(damage == "partial");
                let inked = |(x, y): (u32, u32)| want[(y * size.0 + x) as usize][3] > 0.0;
                let edge = (0..size.0).flat_map(|x| [(x, 0), (x, size.1 - 1)]);
                let edge = edge.chain((0..size.1).flat_map(|y| [(0, y), (size.0 - 1, y)]));
                assert!(!edge.into_iter().any(inked), "前提: 文字の領域に収まる");
                let hop = ((START.1 as f32 - CORNER.1 - 0.3 * PX) * k) as u32 - 2;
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
