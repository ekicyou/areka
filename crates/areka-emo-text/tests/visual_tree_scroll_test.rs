//! 文字の区画の描画面の描き方を `wintf::damage` の行で固める（実の見本・実 GPU・本番の提示の道）。
//!
//! 見本は emo2 の同梱バルーン（`emo2-kakukaku`・Yu Gothic UI 28）と既定バルーン StayseeBalloon
//! （ＭＳ ゴシック 12）。縦書きは `writing_mode,vertical_rl` を上書きの層に足したモデル。拡大率は
//! 1.0・1.25・1.5・2.0。どのフレームも [`TextLayerRuntime`] → `present_frame` → wintf の段の順に
//! 回し、区画の持ち主の `[render_surface] damage` の行を読む。時刻は 50ms ずつ差し込む。
//!
//! - 送りだけのフレーム（矢印の送り）: `mode=partial`・`shift_area > 0`・`exposed_area < surface_area`。
//! - タイプライターで字が足されたフレーム: `mode=partial`・`area < surface_area`。新しい行が入って
//!   送るフレームは、さらに `shift_area > 0`。
//! - 変化の無いフレーム: 行が出ない。区画の位置だけが変わったフレーム: 行が出ないか `mode=skip`。
//! - 送りと行の変化が重なるフレーム（文節の折り返しで語が次の行へ移る・ホイールの送りでホバーが
//!   別の選択肢へ移る）: `mode=partial`・`shift_area > 0`。
//!
//! 送りの節が上がっている（`[surface_promotion] activated` から `demoted` まで）フレームは、
//! 区画の行に写しが出ないので、写しの判定から外す。

#[path = "support/mod.rs"]
mod support;

use std::sync::LazyLock;

use areka_emo_text::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use areka_emo_text::layout::{LayoutEngine, WrapPlan};
use areka_emo_text::place::PlaceKey;
use areka_emo_text::scroll_marker::{ScrollChange, ScrollDir, WheelLines};
use areka_emo_text::segment::segment_plan;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::writing::WritingMode;
use areka_parsers::balloon::{BalloonModel, parse_str};
use areka_sakura::contract::{ActorKey, CueCommand, TimePoint, TimeSpan};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::time::testing::ms;
use log_capture_kit::CapturedEvent;
use sample_ghost_kit::SampleRoot;
use support::fixture::{
    balloon_metrics, command_cues, emo2_balloon_root, glyph_items, read_balloon_file,
};
use support::{
    cue, damage_row, field, make_world_with_gpu, present_at, render_frame, set_frame_time,
    spawn_reserved_slot,
};
use wintf::ecs::Arrangement;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const STEP: TimeSpan = ms(50);
const SCROLL_NODE: &str = "emo-text-scroll";

static STAYSEE: LazyLock<SampleRoot> = LazyLock::new(|| {
    SampleRoot::acquire("StayseeBalloon").expect("StayseeBalloon は登記済みの検体")
});

/// 色つきの字（😀・👨‍👩‍👧）を含む台詞。2 周して、どの見本・書き方でもあふれさせる。
const LINES: [&str; 14] = [
    "おっはよー！今日も😀いくで",
    "めっちゃええ朝やん！",
    "昼間から晴れて👨\u{200D}👩\u{200D}👧と散歩",
    "ほなまたね",
    "ぎゅっと詰めた行です",
    "夜は😀星を見る",
    "あしたも晴れ",
    "おしまい！",
    "もう一行😀",
    "まだ続く",
    "長い台詞の続き",
    "ほな",
    "さいごの行です",
    "おわり",
];

/// 文節で折り返す台詞（「今日は／とても／良い／天気ですね。」）。
const PHRASES: &str = "今日はとても良い天気ですね。";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sample {
    Emo2,
    Staysee,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    sample: Sample,
    vertical: bool,
    k: f32,
}

impl Case {
    fn image(self) -> (u32, u32) {
        match self.sample {
            Sample::Emo2 => (400, 224),
            Sample::Staysee => (335, 205),
        }
    }

    /// 見本の 2 層のモデル。`extra` は上書きの層の末尾に足す行。
    fn model(self, extra: &str) -> BalloonModel {
        let mut overlay = String::new();
        let dir = match self.sample {
            Sample::Emo2 => {
                let dir = emo2_balloon_root();
                overlay.push_str(&read_balloon_file(&dir, "balloons0s.txt"));
                dir
            }
            Sample::Staysee => STAYSEE.folder().to_path_buf(),
        };
        if self.vertical {
            overlay.push_str("\r\nwriting_mode,vertical_rl\r\n");
        }
        overlay.push_str(extra);
        // 画素と範囲の期待は動きも余白も無い字の面のもの（見本の字の現れ方には左右されない）。
        parse_str(&read_balloon_file(&dir, "descript.txt"), Some(&overlay))
            .with_text_reveal_raw(None)
    }

    fn resolved(self, extra: &str) -> ResolvedBalloonText {
        let resolved = ResolvedBalloonText::resolve(&self.model(extra), self.image());
        assert_eq!(
            resolved.mode != WritingMode::HorizontalTb,
            self.vertical,
            "{self:?} の書き方"
        );
        resolved
    }
}

/// 区画の行の欄。
#[derive(Debug)]
struct Row {
    mode: String,
    area: u64,
    surface_area: u64,
    shift_area: u64,
    exposed_area: u64,
}

impl Row {
    fn read(row: &CapturedEvent) -> Row {
        Row {
            mode: row.field_str("mode").expect("mode の欄").to_owned(),
            area: field(row, "area"),
            surface_area: field(row, "surface_area"),
            shift_area: field(row, "shift_area"),
            exposed_area: field(row, "exposed_area"),
        }
    }
}

/// 1 フレームの観測。
#[derive(Debug)]
struct Frame {
    row: Option<Row>,
    /// 送りの節の offset が変わった。
    scrolled: bool,
    /// 見える字が増えた。
    grew: bool,
    /// 送りの節が上がった相に在った。
    promoted: bool,
}

/// 1 つの区画を本番の提示の道で回す台。`world` を先に放つ（色つきの字の命令の列を、記録した DC
/// より先に放つ）ため、欄の順を変えない。
struct Bench {
    world: World,
    rt: TextLayerRuntime,
    actor: ActorKey,
    case: Case,
    promoted: bool,
    shown: usize,
}

impl Bench {
    fn new(case: Case, resolved: ResolvedBalloonText) -> Bench {
        let mut world = make_world_with_gpu();
        let (window, slot) = spawn_reserved_slot(&mut world);
        let image = case.image();
        let physical = (
            (image.0 as f32 * case.k).ceil() as u32,
            (image.1 as f32 * case.k).ceil() as u32,
        );
        let actor = ActorKey::from("0");
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.register_actor(
            actor.clone(),
            TextSlotBinding::new(slot, window, case.k, physical, image),
            resolved,
        );
        Bench {
            world,
            rt,
            actor,
            case,
            promoted: false,
            shown: 0,
        }
    }

    fn place(&self) -> PlaceKey {
        PlaceKey::balloon(&self.actor)
    }

    fn apply(&mut self, at: TimeSpan, command: CueCommand, interval: TimeSpan) {
        self.rt.apply_cue(&cue("0", at, command, interval));
    }

    fn owner(&self) -> Option<Entity> {
        self.rt.surface(&self.actor).map(|s| s.owner())
    }

    fn scroll_offset(&mut self) -> Option<(f32, f32)> {
        let owner = self.owner()?;
        let mut q = self.world.query::<(&Name, &ChildOf, &Arrangement)>();
        q.iter(&self.world)
            .find(|(n, c, _)| n.as_str() == SCROLL_NODE && c.parent() == owner)
            .map(|(_, _, a)| (a.offset.x, a.offset.y))
    }

    fn visible(&self, t: TimeSpan) -> usize {
        self.rt
            .state()
            .visible_glyphs(&self.actor, TimePoint::ZERO + t)
    }

    fn frame(&mut self, t: TimeSpan) -> Frame {
        let before = self.scroll_offset();
        set_frame_time(&mut self.world, TimePoint::ZERO + t);
        present_at(&mut self.rt, &mut self.world, t).expect("present_frame");
        let events = render_frame(&mut self.world);
        for e in &events {
            if e.field("entity") != Some(SCROLL_NODE) {
                continue;
            }
            match e.message() {
                "[surface_promotion] activated" => self.promoted = true,
                "[surface_promotion] demoted" => self.promoted = false,
                _ => {}
            }
        }
        let owner = self.owner().expect("装着した区画");
        let row = damage_row(&self.world, &events, owner).map(Row::read);
        let after = self.scroll_offset();
        let now = self.visible(t);
        let shown = std::mem::replace(&mut self.shown, now);
        Frame {
            row,
            scrolled: before.is_some() && before != after,
            grew: self.shown > shown,
            promoted: self.promoted,
        }
    }

    fn label(&self, what: &str, t: TimeSpan) -> String {
        format!("{:?} {what} t={t:?}", self.case)
    }
}

/// 写しで済んだ（区画を写し、露出した帯と変わった行の範囲だけを描いた）。
fn assert_copied(frame: &Frame, what: &str) {
    let row = frame
        .row
        .as_ref()
        .unwrap_or_else(|| panic!("{what}: 区画の行が無い"));
    assert_eq!(row.mode, "partial", "{what}: {row:?}");
    assert!(row.shift_area > 0, "{what}: 写しが捨てられた {row:?}");
    assert!(row.exposed_area < row.surface_area, "{what}: {row:?}");
}

/// 範囲だけを描いた。
fn assert_range_only(frame: &Frame, what: &str) {
    let row = frame
        .row
        .as_ref()
        .unwrap_or_else(|| panic!("{what}: 区画の行が無い"));
    assert_eq!(row.mode, "partial", "{what}: {row:?}");
    assert!(row.area < row.surface_area, "{what}: {row:?}");
}

/// 台詞をタイプライターで出し、字が足されたフレームと新しい行が入って送るフレームを確かめ、
/// 出し終えた後の変化なし・送りだけ・位置だけのフレームを確かめる。
fn typewriter_then_arrows(case: Case) {
    let mut bench = Bench::new(case, case.resolved(""));
    let mut at = TimeSpan::ZERO;
    for (i, line) in LINES.iter().chain(LINES.iter()).enumerate() {
        if i > 0 {
            bench.apply(at, CueCommand::NewLine { ratio: 1.0 }, STEP);
        }
        bench.apply(at, CueCommand::Text((*line).to_owned()), STEP);
        at = at + STEP.mul_div(line.chars().count() as u64, 1);
    }

    let mut t = TimeSpan::ZERO;
    bench.frame(t);
    let (mut typed, mut typed_scrolls) = (0, 0);
    while t < at + STEP {
        t = t + STEP;
        let frame = bench.frame(t);
        let what = bench.label("タイプライター", t);
        if !frame.grew {
            assert!(frame.row.is_none(), "{what}: 変化なしで行が出た {frame:?}");
            continue;
        }
        typed += 1;
        assert_range_only(&frame, &what);
        if frame.scrolled && !frame.promoted {
            typed_scrolls += 1;
            assert_copied(&frame, &what);
        }
    }
    assert!(typed > 0, "{case:?}: 字が足されたフレームが無い");
    assert!(typed_scrolls > 0, "{case:?}: タイプライターの送りが無い");

    t = t + STEP;
    let frame = bench.frame(t);
    assert!(
        frame.row.is_none(),
        "{}: 変化なしで行が出た {frame:?}",
        bench.label("出し終えた後", t)
    );

    let place = bench.place();
    let mut arrows = 0;
    for dir in [ScrollDir::Older, ScrollDir::Newer] {
        for _ in 0..6 {
            if bench.rt.scroll_manual_at(&place, dir, 1) == ScrollChange::Unchanged {
                break;
            }
            t = t + STEP;
            let frame = bench.frame(t);
            let what = bench.label(&format!("矢印の送り {dir:?}"), t);
            assert!(frame.scrolled, "{what}: 送りの節が動かない");
            if !frame.promoted {
                arrows += 1;
                assert_copied(&frame, &what);
            }
        }
    }
    assert!(arrows > 0, "{case:?}: 送りだけのフレームを確かめていない");

    position_only(&mut bench, t);
}

/// 区画の位置だけを動かす（描画範囲と台詞の原点を左へ 4 image px ずらしたモデルで登録し直す）。
fn position_only(bench: &mut Bench, mut t: TimeSpan) {
    let case = bench.case;
    let model = case.model("");
    let (vr, origin) = (model.validrect(), model.origin());
    let left = vr.left().unwrap_or(0);
    assert!(left >= 4, "{case:?}: 左へずらせる描画範囲 {vr:?}");
    let mut extra = format!(
        "\r\nvalidrect.left,{}\r\nvalidrect.right,{}\r\n",
        left - 4,
        vr.right().unwrap_or(0) - 4
    );
    if let Some(x) = origin.x() {
        extra.push_str(&format!("origin.x,{}\r\n", x - 4));
    }
    let moved = case.resolved(&extra);
    let before = case.resolved("");
    assert_eq!(moved.region.left(), before.region.left() - 4.0);
    assert_eq!(moved.region.right(), before.region.right() - 4.0);

    let owner = bench.owner().expect("装着した区画");
    let offset_of = |w: &World| w.get::<Arrangement>(owner).map(|a| (a.offset, a.size));
    let size = bench.rt.surface(&bench.actor).expect("区画").size();
    let placed = offset_of(&bench.world);

    let binding = {
        let image = case.image();
        let physical = (
            (image.0 as f32 * case.k).ceil() as u32,
            (image.1 as f32 * case.k).ceil() as u32,
        );
        let slot = owner;
        let window = bench
            .world
            .get::<ChildOf>(slot)
            .expect("差し込み口の窓")
            .parent();
        TextSlotBinding::new(slot, window, case.k, physical, image)
    };
    bench.rt.register_actor(bench.actor.clone(), binding, moved);
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("位置だけ", t);
    let now = offset_of(&bench.world);
    assert_eq!(
        bench.rt.surface(&bench.actor).expect("区画").size(),
        size,
        "{what}: 寸は変えない"
    );
    assert_ne!(
        now.map(|p| p.0),
        placed.map(|p| p.0),
        "{what}: 区画が動いていない"
    );
    if let Some(row) = &frame.row {
        assert_eq!(row.mode, "skip", "{what}: 位置だけで描き直した {row:?}");
    }
}

/// 文節の折り返しで、出した語が送りと同じフレームに次の行へ移る回を確かめる。あふれさせた後の
/// 最後の行に 1 字ずつ届け、届いた字までしか知らない状態で並べさせる。
fn phrase_wrap_with_scroll(case: Case) {
    let resolved = case.resolved("\r\nbudoux_newline,1\r\n");
    let text: String = PHRASES.repeat(6);
    let moves = phrase_moves(&resolved, &text);
    let mut bench = Bench::new(case, resolved);
    for i in 0..40 {
        if i > 0 {
            bench.apply(ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0));
        }
        bench.apply(ms(0), CueCommand::Text("あ".to_owned()), ms(0));
    }
    bench.apply(ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0));
    let mut t = TimeSpan::ZERO;
    bench.frame(t);

    let mut checked = 0;
    for (n, ch) in text.chars().enumerate() {
        t = t + STEP;
        bench.apply(t, CueCommand::Text(ch.to_string()), ms(0));
        let frame = bench.frame(t);
        let what = bench.label(&format!("文節の折り返し {n} 字目"), t);
        assert_range_only(&frame, &what);
        if frame.scrolled && !frame.promoted {
            assert_copied(&frame, &what);
            if moves.contains(&n) {
                checked += 1;
            }
        }
    }
    // 1 列に 1 字の emo2 の縦書きでは文節が列に収まらず、語は移らない。
    let can_move = !(case.sample == Sample::Emo2 && case.vertical);
    assert_eq!(
        moves.is_empty(),
        !can_move,
        "{case:?}: 語が移る字 {moves:?}"
    );
    if can_move {
        assert!(
            checked > 0,
            "{case:?}: 語が次の行へ移って送るフレームが無い（移る字 {moves:?}）"
        );
    }
}

/// 届いた字までで並べたとき、前に出した字の行が変わる字の番号（0 始まり）。
fn phrase_moves(resolved: &ResolvedBalloonText, text: &str) -> Vec<usize> {
    let metrics = balloon_metrics(resolved);
    let line_of_each = |prefix: &str| -> Vec<usize> {
        let items = glyph_items(prefix);
        let plan = segment_plan(&items);
        let lines = LayoutEngine::layout(
            &items,
            prefix.chars().count(),
            &resolved.region,
            resolved.mode,
            resolved.font.height,
            &metrics,
            WrapPlan::Segmented(&plan),
        );
        lines
            .iter()
            .enumerate()
            .flat_map(|(i, l)| std::iter::repeat_n(i, l.glyphs.len()))
            .collect()
    };
    let chars: Vec<char> = text.chars().collect();
    let mut prev = Vec::new();
    let mut moves = Vec::new();
    for n in 0..chars.len() {
        let prefix: String = chars[..=n].iter().collect();
        let now = line_of_each(&prefix);
        if prev.iter().zip(&now).any(|(a, b)| a != b) {
            moves.push(n);
        }
        prev = now;
    }
    moves
}

/// ホイールの送りと同じフレームに、ホバーが別の選択肢へ移る回を確かめる。
fn wheel_moves_hover(case: Case) {
    let script: String = (1..=24).map(|i| format!("\\q[{i:02},id{i}]\\n")).collect();
    let mut bench = Bench::new(case, case.resolved(""));
    for c in command_cues(&script) {
        bench.rt.apply_cue(&c);
    }
    let mut t = ms(100_000);
    bench.frame(t);
    let shown = bench
        .rt
        .choice_hit_rows(&bench.actor)
        .iter()
        .map(|r| r.ordinal)
        .max()
        .expect("見えている選択肢");
    assert!(shown > 0, "{case:?}: 選択肢が 1 つしか見えない");

    bench.rt.inject_choice_hover(&bench.actor, Some(shown));
    t = t + STEP;
    bench.frame(t);

    let place = bench.place();
    let change = bench.rt.wheel_at(&place, 120, WheelLines::Lines(1));
    assert_ne!(
        change,
        ScrollChange::Unchanged,
        "{case:?}: ホイールで送れない"
    );
    bench.rt.inject_choice_hover(&bench.actor, Some(shown - 1));
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("ホイールの送りとホバーの移り", t);
    assert!(frame.scrolled, "{what}: 送りの節が動かない");
    if !frame.promoted {
        assert_copied(&frame, &what);
    }
}

fn each_scale(sample: Sample, vertical: bool, scenario: fn(Case)) {
    for k in SCALES {
        scenario(Case {
            sample,
            vertical,
            k,
        });
    }
}

macro_rules! scenario_tests {
    ($($name:ident: $sample:expr, $vertical:expr, $scenario:ident;)*) => {
        $(
            #[test]
            fn $name() {
                each_scale($sample, $vertical, $scenario);
            }
        )*
    };
}

scenario_tests! {
    emo2_horizontal_typing_draws_ranges_and_arrow_scrolls_copy: Sample::Emo2, false, typewriter_then_arrows;
    emo2_vertical_typing_draws_ranges_and_arrow_scrolls_copy: Sample::Emo2, true, typewriter_then_arrows;
    staysee_horizontal_typing_draws_ranges_and_arrow_scrolls_copy: Sample::Staysee, false, typewriter_then_arrows;
    staysee_vertical_typing_draws_ranges_and_arrow_scrolls_copy: Sample::Staysee, true, typewriter_then_arrows;
    emo2_horizontal_phrase_wrap_with_scroll_copies: Sample::Emo2, false, phrase_wrap_with_scroll;
    emo2_vertical_phrase_wrap_with_scroll_copies: Sample::Emo2, true, phrase_wrap_with_scroll;
    staysee_horizontal_phrase_wrap_with_scroll_copies: Sample::Staysee, false, phrase_wrap_with_scroll;
    staysee_vertical_phrase_wrap_with_scroll_copies: Sample::Staysee, true, phrase_wrap_with_scroll;
    emo2_horizontal_wheel_moving_the_hover_copies: Sample::Emo2, false, wheel_moves_hover;
    emo2_vertical_wheel_moving_the_hover_copies: Sample::Emo2, true, wheel_moves_hover;
    staysee_horizontal_wheel_moving_the_hover_copies: Sample::Staysee, false, wheel_moves_hover;
    staysee_vertical_wheel_moving_the_hover_copies: Sample::Staysee, true, wheel_moves_hover;
}
