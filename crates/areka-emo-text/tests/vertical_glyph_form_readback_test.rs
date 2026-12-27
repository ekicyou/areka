//! 縦書きの字形の見張り: 句読点・括弧・長音符が縦書き用の字形で描かれていることを、画素の読み戻しで確かめる。
//!
//! 字を 1 つずつ本番の 1 フレーム（`present_frame` → wintf の描画の係）で描き、墨の外接の矩形を
//! 字の枠と比べて判定する。横書き用の字形を 90 度回した絵は、`ー` `（` `）` では見分けない。

#[path = "support/mod.rs"]
mod support;

use dola::time::testing::ms;
use support::fixture::{balloon_metrics, font_is_installed, lay_out};
use support::{make_world_with_gpu, present_at, read_back, spawn_reserved_slot, surface_size};

use areka_emo_text::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use areka_emo_text::layout::GlyphMetrics;
use areka_emo_text::state::{TextItem, TextLayerConfig};
use areka_parsers::balloon::parse_str;
use bevy_ecs::prelude::World;
use dola::cue::{ActorKey, CueCommand};

const FONT: &str = "游ゴシック";
const GLYPHS: [&str; 7] = ["、", "。", "「", "」", "（", "）", "ー"];
const VERTICAL_MODES: [&str; 2] = ["vertical_rl", "vertical_lr"];
const IMAGE: (u32, u32) = (240, 200);
const VR_INSET: f32 = 8.0;
const FONT_HEIGHT: f32 = 40.0;

/// 矩形 `(左, 上, 右, 下)`（供給面の物理ピクセル）。
type Rect = (f32, f32, f32, f32);

/// 書体が無ければ失敗にする（代わりの書体で描いた絵を判定しない）。
fn assert_font_present(name: &str) {
    assert!(
        font_is_installed(name),
        "書体 {name} がこの PC に無い。字形の判定はこの書体で描いた絵を前提にしている"
    );
}

/// 字 1 つを描き、墨の外接の矩形と字の枠を返す。
///
/// 横書きの字は行の矩形より下にはみ出すので、枠の上下には書体の字の箱を使う。
/// 左から右の縦書きでは、最初の列の墨が供給面の左端で切れるので、改行を 1 つ置いて 2 行目に描く。
fn shoot(world: &mut World, writing_mode: &str, glyph: &str) -> (Rect, Rect) {
    let tag = format!("{writing_mode} 「{glyph}」");
    let model = parse_str(
        &format!(
            "charset,UTF-8\n\
             font.name,{FONT}\n\
             font.height,{FONT_HEIGHT}\n\
             font.color.r,0\n\
             font.color.g,0\n\
             font.color.b,0\n\
             validrect.top,8\n\
             validrect.left,8\n\
             validrect.right,-8\n\
             validrect.bottom,-8\n\
             writing_mode,{writing_mode}\n"
        ),
        None,
    );
    let resolved = ResolvedBalloonText::resolve(&model, IMAGE);
    let lines = lay_out(
        &resolved,
        &[TextItem::LineBreak { ratio: 1.0 }, TextItem::glyph(glyph)],
    );
    assert_eq!(lines.len(), 1, "[{tag}] 字のある行は 1 つ");
    let (line, placed) = (&lines[0].rect, &lines[0].glyphs[0]);
    let (start, end) = (placed.inline_pos, placed.inline_pos + placed.advance);
    let (l, t, r, b) = if writing_mode == "horizontal_tb" {
        let metrics = balloon_metrics(&resolved);
        let top = line.top + metrics.horizontal_char_box_top(FONT_HEIGHT);
        (start, top, end, top + metrics.line_box_height(FONT_HEIGHT))
    } else {
        (line.left, start, line.right, end)
    };
    let frame = (l - VR_INSET, t - VR_INSET, r - VR_INSET, b - VR_INSET);

    let (window, slot) = spawn_reserved_slot(world);
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        resolved,
    );
    for command in [
        CueCommand::NewLine { ratio: 1.0 },
        CueCommand::Text(glyph.into()),
    ] {
        rt.apply_cue(&support::cue("0", ms(0), command, ms(0)));
    }
    present_at(&mut rt, world, ms(10_000)).expect("提示");
    let bytes = read_back(&rt, world, &actor);
    let ink = ink_rect(&bytes, surface_size(&rt, &actor).0)
        .unwrap_or_else(|| panic!("[{tag}] 墨が 1 画素も無い"));
    eprintln!("{writing_mode} U+{:04X} ink {ink:?} frame {frame:?}", {
        glyph.chars().next().expect("字は空でない") as u32
    });
    assert!(
        ink.0 > 0.0 && ink.1 > 0.0,
        "[{tag}] 墨 {ink:?} が供給面の端で切れている"
    );
    (ink, frame)
}

/// 墨（α ≠ 0）の外接の矩形。
fn ink_rect(bytes: &[u8], width: u32) -> Option<Rect> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, px)| px[3] != 0)
        .map(|(i, _)| ((i as u32 % width) as f32, (i as u32 / width) as f32))
        .fold(None, |acc, (x, y)| {
            let (l, t, r, b) = acc.unwrap_or((x, y, x, y));
            Some((l.min(x), t.min(y), r.max(x + 1.0), b.max(y + 1.0)))
        })
}

/// 墨の形と位置が縦書き用の字形か。違えば、外れた条件を返す。
fn is_vertical_form(glyph: &str, ink: Rect, frame: Rect) -> Result<(), String> {
    let (width, height) = (ink.2 - ink.0, ink.3 - ink.1);
    let (mid_x, mid_y) = ((frame.0 + frame.2) / 2.0, (frame.1 + frame.3) / 2.0);
    let (ok, want) = match glyph {
        "、" | "。" => (
            (ink.0 + ink.2) / 2.0 > mid_x && (ink.1 + ink.3) / 2.0 < mid_y,
            "墨の中心が字の枠の右上の 4 分の 1",
        ),
        "ー" => (height >= width * 2.0, "墨の高さが幅の 2 倍以上"),
        "（" | "）" => (width >= height * 2.0, "墨の幅が高さの 2 倍以上"),
        "「" => (
            ink.1 >= mid_y && width >= height * 1.2,
            "墨が字の枠の下半分にあり、幅が高さの 1.2 倍以上",
        ),
        "」" => (
            ink.3 <= mid_y && width >= height * 1.2,
            "墨が字の枠の上半分にあり、幅が高さの 1.2 倍以上",
        ),
        _ => panic!("判定の条件が無い字: {glyph}"),
    };
    ok.then_some(())
        .ok_or_else(|| format!("条件「{want}」を満たさない（墨 {ink:?}・枠 {frame:?}）"))
}

#[test]
fn punctuation_brackets_and_long_vowel_use_vertical_forms_in_both_vertical_modes() {
    assert_font_present(FONT);
    let mut world = make_world_with_gpu();
    let mut wrong = Vec::new();
    for mode in VERTICAL_MODES {
        for glyph in GLYPHS {
            let (ink, frame) = shoot(&mut world, mode, glyph);
            if let Err(why) = is_vertical_form(glyph, ink, frame) {
                wrong.push(format!("{mode} 「{glyph}」: {why}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "縦書き用の字形でない字がある:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn horizontal_drawings_are_judged_not_vertical() {
    assert_font_present(FONT);
    let mut world = make_world_with_gpu();
    let passed: Vec<&str> = GLYPHS
        .into_iter()
        .filter(|glyph| {
            let (ink, frame) = shoot(&mut world, "horizontal_tb", glyph);
            is_vertical_form(glyph, ink, frame).is_ok()
        })
        .collect();
    assert!(
        passed.is_empty(),
        "横書きの絵を縦書き用の字形と判定した: {passed:?}"
    );
}

#[test]
#[should_panic(expected = "書体 areka-no-such-font-xyz がこの PC に無い")]
fn a_missing_font_fails_with_its_name() {
    assert_font_present("areka-no-such-font-xyz");
}
