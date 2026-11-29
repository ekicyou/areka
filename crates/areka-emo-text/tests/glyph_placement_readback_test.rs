//! 字の置き場所を区画の入れ物の読み戻しで確かめる（横書きと縦書き × 拡大率 1.0・1.25・1.5・2.0）。
//!
//! 本番の 1 フレーム（`present_frame` → wintf の描画の係）で描いた区画の入れ物を読み、次を確かめる。
//!
//! 1. 墨（α ≠ 0）は、送りの節の下に在る行の節の範囲の和の外に 1 画素も無い。
//! 2. 行の節の数は並べ方の答え（`LayoutEngine::layout`）の行の数と同じで、各行の範囲は答えの行矩形を
//!    物理ピクセルへ写した矩形を含む。
//! 3. 答えの字の枠（字の送り × 行の範囲の丈）のどれにも墨が在る＝字の数が答えと合う。
//! 4. 各行の最後の字の後ろの枠（同じ送り）には墨が無い＝答えより字が多く描かれていない。
//!
//! 描画範囲の原点は 4 つの拡大率のどれでも整数の物理ピクセルになる値（8）に置く。字の枠は答えの
//! 浮動小数点の位置を外向きに丸めて取る。行は 2 行ぶん送って並べ、隣の行の範囲が重ならない形にする
//! （重なると、ある行の後ろの枠に隣の行の墨が入る）。

#[path = "support/mod.rs"]
mod support;

use dola::time::testing::ms;
use support::fixture::{REAL_FONT, assert_real_font_present, lay_out};
use support::{make_world_with_gpu, present_at, read_back, spawn_reserved_slot, surface_size};

use areka_emo_text::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use areka_emo_text::layout::PositionedLine;
use areka_emo_text::state::{TextItem, TextLayerConfig};
use areka_parsers::balloon::{BalloonModel, parse_str};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::World;
use wintf::ecs::{Arrangement, VisualDrawContent};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const MODES: [Option<&str>; 2] = [None, Some("vertical_rl")];
const IMAGE: (u32, u32) = (240, 200);
const VR_INSET: f32 = 8.0;
const LINES: [&str; 3] = ["昼間から", "あいう", "漢字かな"];
const BREAK: f32 = 2.0;

fn model(writing_mode: Option<&str>) -> BalloonModel {
    let extra = writing_mode.map_or(String::new(), |m| format!("writing_mode,{m}\n"));
    parse_str(
        &format!(
            "charset,UTF-8\n\
             font.name,{REAL_FONT}\n\
             font.height,28\n\
             font.color.r,0\n\
             font.color.g,0\n\
             font.color.b,0\n\
             validrect.top,8\n\
             validrect.left,8\n\
             validrect.right,-8\n\
             validrect.bottom,-8\n\
             {extra}"
        ),
        None,
    )
}

/// 矩形 `(左, 上, 右, 下)`（右と下は含まない・物理ピクセル）。
type Rect = (i64, i64, i64, i64);

fn outward(l: f32, t: f32, r: f32, b: f32) -> Rect {
    (
        l.floor() as i64,
        t.floor() as i64,
        r.ceil() as i64,
        b.ceil() as i64,
    )
}

/// 区画の持ち主の下の行の節の範囲（区画の座標・送りの節の offset を足したもの・節の並びの順）。
fn line_ranges(world: &World, owner: Entity) -> Vec<Rect> {
    let children = world.get::<Children>(owner).expect("区画の持ち主の子");
    assert_eq!(children.len(), 1, "区画の持ち主の子は送りの節 1 つ");
    let scroll = children[0];
    let off = world
        .get::<Arrangement>(scroll)
        .map_or((0.0, 0.0), |a| (a.offset.x, a.offset.y));
    world
        .get::<Children>(scroll)
        .map(|c| c.iter().copied().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|line| {
            let b = world
                .get::<VisualDrawContent>(line)
                .expect("行の節の中身")
                .local_aabb
                .0;
            outward(
                b.left + off.0,
                b.top + off.1,
                b.right + off.0,
                b.bottom + off.1,
            )
        })
        .collect()
}

fn inside(rect: &Rect, x: i64, y: i64) -> bool {
    x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3
}

fn ink_in(bytes: &[u8], (w, h): (u32, u32), rect: Rect) -> usize {
    let (x0, y0) = (rect.0.max(0), rect.1.max(0));
    let (x1, y1) = (rect.2.min(w as i64), rect.3.min(h as i64));
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| bytes[((y * w as i64 + x) * 4 + 3) as usize] != 0)
        .count()
}

/// 答えの行矩形を区画の物理ピクセルへ写す。
fn line_rect_px(line: &PositionedLine, k: f32) -> Rect {
    let r = &line.rect;
    outward(
        (r.left - VR_INSET) * k,
        (r.top - VR_INSET) * k,
        (r.right - VR_INSET) * k,
        (r.bottom - VR_INSET) * k,
    )
}

fn check(writing_mode: Option<&str>, k: f32) {
    let tag = format!("{} k={k}", writing_mode.unwrap_or("horizontal_tb"));
    let model = model(writing_mode);
    let resolved = ResolvedBalloonText::resolve(&model, IMAGE);
    assert_eq!(
        (resolved.region.left(), resolved.region.top()),
        (VR_INSET, VR_INSET),
        "[{tag}] 描画範囲の原点"
    );
    let items: Vec<TextItem> = LINES
        .iter()
        .enumerate()
        .flat_map(|(i, text)| {
            let brk = (i > 0).then_some(TextItem::LineBreak { ratio: BREAK });
            brk.into_iter()
                .chain(areka_sakura::cluster::clusters(text).map(TextItem::glyph))
        })
        .collect();
    let answer = lay_out(&resolved, &items);
    assert_eq!(answer.len(), LINES.len(), "[{tag}] 答えは折り返さない");

    let mut world = make_world_with_gpu();
    let (window, slot) = spawn_reserved_slot(&mut world);
    let physical = (
        (IMAGE.0 as f32 * k).ceil() as u32,
        (IMAGE.1 as f32 * k).ceil() as u32,
    );
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, k, physical, IMAGE),
        resolved.clone(),
    );
    for (i, text) in LINES.iter().enumerate() {
        if i > 0 {
            rt.apply_cue(&support::cue(
                "0",
                ms(0),
                CueCommand::NewLine { ratio: BREAK },
                ms(0),
            ));
        }
        rt.apply_cue(&support::cue(
            "0",
            ms(0),
            CueCommand::Text((*text).into()),
            ms(0),
        ));
    }
    present_at(&mut rt, &mut world, ms(10_000)).expect("提示");
    let bytes = read_back(&rt, &mut world, &actor);
    let size = surface_size(&rt, &actor);
    let owner = rt.surface(&actor).expect("区画").owner();
    let ranges = line_ranges(&world, owner);

    assert_eq!(
        ranges.len(),
        answer.len(),
        "[{tag}] 行の節の数は答えの行の数: {ranges:?}"
    );
    for (i, (range, line)) in ranges.iter().zip(&answer).enumerate() {
        let want = line_rect_px(line, k);
        assert!(
            range.0 <= want.0 && range.1 <= want.1 && range.2 >= want.2 && range.3 >= want.3,
            "[{tag}] 行 {i} の範囲 {range:?} は答えの行矩形 {want:?} を含む"
        );
    }

    let (w, h) = size;
    let covered: i64 = ranges.iter().map(|r| (r.2 - r.0) * (r.3 - r.1)).sum();
    assert!(
        covered < (w * h) as i64 / 2,
        "[{tag}] 行の範囲が区画の大半を覆うと範囲の外の墨の確かめが空になる: {ranges:?} / {size:?}"
    );
    let stray = (0..h as i64)
        .flat_map(|y| (0..w as i64).map(move |x| (x, y)))
        .filter(|&(x, y)| bytes[((y * w as i64 + x) * 4 + 3) as usize] != 0)
        .filter(|&(x, y)| !ranges.iter().any(|r| inside(r, x, y)))
        .count();
    assert_eq!(stray, 0, "[{tag}] 行の範囲の外の墨");

    let vertical = writing_mode.is_some();
    let frame_of = |range: &Rect, lo: f32, hi: f32| {
        if vertical {
            (range.0, lo.floor() as i64, range.2, hi.ceil() as i64)
        } else {
            (lo.floor() as i64, range.1, hi.ceil() as i64, range.3)
        }
    };
    let mut frames = 0;
    for (i, (range, line)) in ranges.iter().zip(&answer).enumerate() {
        for g in &line.glyphs {
            let frame = frame_of(
                range,
                (g.inline_pos - VR_INSET) * k,
                (g.inline_pos + g.advance - VR_INSET) * k,
            );
            assert!(
                ink_in(&bytes, size, frame) > 0,
                "[{tag}] 行 {i} の字「{}」の枠 {frame:?} に墨が無い",
                g.text
            );
            frames += 1;
        }
        let last = line.glyphs.last().expect("空の行は出ない");
        let end = (last.inline_pos + last.advance - VR_INSET) * k;
        let past = frame_of(range, end.ceil(), end + last.advance * k);
        assert_eq!(
            ink_in(&bytes, size, past),
            0,
            "[{tag}] 行 {i} の最後の字の後ろの枠 {past:?} に墨がある（答えより字が多い）"
        );
    }
    let glyphs: usize = LINES.iter().map(|l| l.chars().count()).sum();
    assert_eq!(frames, glyphs, "[{tag}] 字の数は台本の字の数");
}

#[test]
fn glyph_ink_sits_in_the_line_ranges_in_both_writing_modes_at_four_scales() {
    assert_real_font_present();
    for mode in MODES {
        for k in SCALES {
            check(mode, k);
        }
    }
}
