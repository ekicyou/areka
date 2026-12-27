//! 表示しない空白とぶら下げの画素の見張り: 台本から通しで描いた絵を読み戻し、空白の無い台本・
//! 折り返し基準を絶対上限まで広げたバルーンの絵と、全部の画素で比べる。
//!
//! 字は ＭＳ ゴシックの 20 画素（全角 20・半角 10）。行内軸の絶対上限は 160 で、折り返し基準は 140（全角 7 字）。
//! 行頭からの距離が 140 以上の所には、ぶら下げた句読点か、表示した空白の帯しか描かれない。

#[path = "support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_text::actor::{
    ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, spawn_emo_text,
};
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::balloon::parse_str;
use bevy_ecs::prelude::World;
use dola::cue::CueSink;
use dola::time::testing::ms;
use support::fixture::{command_cues, font_is_installed};
use support::{
    make_world_with_gpu, present_at, pump_until_idle, read_back, spawn_reserved_slot, surface_size,
};

const FONT: &str = "ＭＳ ゴシック";
const MODES: [&str; 3] = ["horizontal_tb", "vertical_rl", "vertical_lr"];
/// 行内軸の画像の寸＝絶対上限。
const LIMIT: u32 = 160;
const BASIS: u32 = 140;
const BLOCK: u32 = 120;
const UNDERLINE: &str = "\\f[underline,1]";

/// 描いた文字の面。
#[derive(PartialEq)]
struct Shot {
    vertical: bool,
    width: u32,
    pixels: Vec<u8>,
}

impl Shot {
    /// 行内の位置が `BASIS` 以上の墨の画素数。
    fn ink_past_basis(&self) -> usize {
        self.ink()
            .filter(|(x, y)| (if self.vertical { *y } else { *x }) >= BASIS)
            .count()
    }

    /// 墨（α ≠ 0）の画素の位置。
    fn ink(&self) -> impl Iterator<Item = (u32, u32)> {
        let pixels = self.pixels.as_chunks::<4>().0.iter().enumerate();
        pixels
            .filter(|(_, px)| px[3] != 0)
            .map(|(at, _)| (at as u32 % self.width, at as u32 / self.width))
    }
}

/// 台本を本番と同じ受け口（先渡し → 合図）から流し、出し終えて選択肢 `hover` を指した面を読む。
fn shoot(
    world: &mut World,
    mode: &str,
    basis: u32,
    (line_break, hanging): (&str, &str),
    script: &str,
    hover: Option<usize>,
) -> Shot {
    assert!(font_is_installed(FONT), "書体 {FONT} がこの PC に無い");
    let vertical = mode != "horizontal_tb";
    // 最初の行の墨が面の端で切れないよう、行送りの始まりの側を空ける。
    let (image, wrap, origin) = match mode {
        "horizontal_tb" => ((LIMIT, BLOCK), "x", (0, 20)),
        "vertical_rl" => ((BLOCK, LIMIT), "y", (BLOCK - 20, 0)),
        "vertical_lr" => ((BLOCK, LIMIT), "y", (20, 0)),
        _ => panic!("知らない書字方向: {mode}"),
    };
    let model = parse_str(
        &format!(
            "charset,UTF-8\n\
             font.name,{FONT}\n\
             font.height,20\n\
             origin.x,{}\n\
             origin.y,{}\n\
             wordwrappoint.{wrap},{basis}\n\
             writing_mode,{mode}\n\
             line_break,{line_break}\n\
             hanging_punctuation,{hanging}\n",
            origin.0, origin.1
        ),
        None,
    );
    let cues = command_cues(script);
    let actor = cues[0].actor.clone();
    let (window, slot) = spawn_reserved_slot(world);
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    runtime.borrow_mut().register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&model, image),
    );
    let (mut sink, _drain) = spawn_emo_text(Rc::clone(&runtime));
    sink.preview(&cues);
    for cue in cues {
        sink.emit(cue);
    }
    sink.close();
    pump_until_idle();

    let mut rt = runtime.borrow_mut();
    present_at(&mut rt, world, ms(10_000)).expect("提示");
    if hover.is_some() {
        rt.inject_choice_hover(&actor, hover);
        present_at(&mut rt, world, ms(10_000)).expect("強調の提示");
    }
    assert_eq!(surface_size(&rt, &actor), image, "{mode}: 面は画像の全域");
    Shot {
        vertical,
        width: image.0,
        pixels: read_back(&rt, world, &actor),
    }
}

#[test]
fn a_row_that_dropped_its_underlined_space_matches_the_row_without_it() {
    let mut world = make_world_with_gpu();
    // DirectWrite は行末の空白に下線を引かない。空白の幅が残ったことは、選択肢の強調の帯に出る。
    for (mode, hover) in MODES.into_iter().flat_map(|m| [(m, None), (m, Some(0))]) {
        let mut shot = |basis, line_break, style: &str, talk: &str| {
            let script = format!("{style}\\q[{talk},yes]");
            let setting = (line_break, "none");
            shoot(&mut world, mode, basis, setting, &script, hover)
        };
        let tag = format!("{mode} 強調 {hover:?}");
        let without = shot(BASIS, "normal", UNDERLINE, "あいうえおかきくけ");
        assert_eq!(without.ink_past_basis(), 0, "{tag}: 前提: 基準で折り返す");
        assert!(
            without != shot(BASIS, "normal", "", "あいうえおかきくけ"),
            "{tag}: 前提: 下線が見えている"
        );
        let first_row = shot(BASIS, "normal", UNDERLINE, "あいうえおかき");
        assert!(
            without.ink().count() > first_row.ink().count(),
            "{tag}: 前提: 2 行目が見えている"
        );
        let displayed = shot(LIMIT, "normal", UNDERLINE, "あいうえおかき ");
        assert_eq!(
            displayed.ink_past_basis() > 0,
            hover.is_some(),
            "{tag}: 前提: 表示した行末の空白には帯だけが付く"
        );
        assert!(
            shot(BASIS, "anywhere", UNDERLINE, "あいうえおかきくけ") == without,
            "{tag}: 前提: 空白が無ければ、禁則の有無で絵は変わらない"
        );
        assert!(
            shot(BASIS, "anywhere", UNDERLINE, "あいうえおかき くけ") != without,
            "{tag}: 前提: 禁則が無ければ、空白が行頭に残って絵が変わる"
        );

        assert!(
            shot(BASIS, "normal", UNDERLINE, "あいうえおかき くけ") == without,
            "{tag}: 空白を消した行の画素が、空白の無い行と違う"
        );
    }
}

#[test]
fn a_hung_mark_is_drawn_as_in_a_balloon_wrapping_at_the_limit() {
    let mut world = make_world_with_gpu();
    // 下線は送り幅の全部に引かれるので、墨の無い側の欠けも画素に出る。
    let talks = ["", UNDERLINE]
        .into_iter()
        .flat_map(|style| ["、", "。"].map(|mark| format!("{style}あいうえおかき{mark}くけ")));
    for (talk, mode) in talks.flat_map(|talk| MODES.map(|mode| (talk.clone(), mode))) {
        let mut shot =
            |basis, hanging| shoot(&mut world, mode, basis, ("normal", hanging), &talk, None);
        assert_eq!(
            shot(BASIS, "none").ink_past_basis(),
            0,
            "{mode} {talk}: 前提: ぶら下げなければ、基準の外に墨は無い"
        );
        let hung = shot(BASIS, "allow-end");
        assert!(
            hung.ink_past_basis() > 0,
            "{mode} {talk}: 前提: 句読点の墨が基準の外にある"
        );

        assert!(
            hung == shot(LIMIT, "none"),
            "{mode} {talk}: ぶら下げた句読点の画素が、基準の内側に置いた字と違う"
        );
    }
}
