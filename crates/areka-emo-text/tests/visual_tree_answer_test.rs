//! 写し・範囲だけの描き直しの後の文字の区画の画素を、同じ状態で新しく付けた区画の最初の合成とバイトで比べる（実の見本・実 GPU）。
//!
//! 見本は emo2 の同梱バルーン（`emo2-kakukaku`）と既定バルーン StayseeBalloon、横書きと縦書き
//! （`writing_mode,vertical_rl` を上書きの層に足したモデル）、拡大率 1.0・1.25・1.5・2.0。答えは
//! 同じ世界・同じ装置に同じ台本（cue・ホバー・送りの操作）で新しく付けた区画の最初の合成で、どちらも
//! 入れ物を上がった子孫ごと重ねて読む（`enqueue_surface_read`）。比べる回:
//!
//! - 矢印の送りの後（区画の行が `partial`・`shift_area > 0`＝写した回）。
//! - タイプライターで字が足された後（新しい行が入って送る回を含む）。
//! - 選択肢のホバーが変わった後と、ホイールの送りでホバーが別の選択肢へ移った後。
//! - 文節の折り返しで出した語が次の行へ移った後（送りと同じフレームを含む）。
//! - 色つきの字を描いた区画を外して付け直した後。
//!
//! 行の節の上がった相と戻った相は、時刻を 50ms ずつ差し込み、行の頭を `\_l` で下げた色つきの字の行を
//! 同じフレームに付けた 2 つの区画で同じ回だけ変えて作り、相の同じものどうしで区画の行・バイトの一致・
//! 字の置き場所の述語を確かめる（相は `[surface_promotion]` の記録で読む・上げ下げの相のフレームは
//! 新しい区画と比べない）。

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
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue, TimePoint, TimeSpan};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::time::testing::ms;
use log_capture_kit::CapturedEvent;
use sample_ghost_kit::SampleRoot;
use support::fixture::{
    balloon_metrics, command_cues, emo2_balloon_root, glyph_items, lay_out, read_balloon_file,
};
use support::{
    cue, damage_row, dump_png_on_white, field, make_world_with_gpu, present_at, read_container,
    render_frame, set_frame_time,
};
use wintf::ecs::{Arrangement, Visual, VisualDrawContent, Window};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const STEP: TimeSpan = ms(50);
const QUIET_STEP: TimeSpan = ms(100);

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

    fn physical(self) -> (u32, u32) {
        let (w, h) = self.image();
        let up = |n: u32| (n as f32 * self.k).ceil() as u32;
        (up(w), up(h))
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

/// 写しで済んだ（区画を写し、露出した帯と変わった行の範囲だけを描いた）。
fn assert_copied(row: Option<&Row>, what: &str) {
    let row = assert_range_only(row, what);
    assert!(row.shift_area > 0, "{what}: 写しが捨てられた {row:?}");
    assert!(row.exposed_area < row.surface_area, "{what}: {row:?}");
}

/// 範囲だけを描いた。
fn assert_range_only<'a>(row: Option<&'a Row>, what: &str) -> &'a Row {
    let row = row.unwrap_or_else(|| panic!("{what}: 区画の行が無い"));
    assert_eq!(row.mode, "partial", "{what}: {row:?}");
    assert!(row.area < row.surface_area, "{what}: {row:?}");
    row
}

/// 区画に流す台本の 1 手。新しく付ける区画へ同じ順に流し直す。
#[derive(Clone)]
enum Op {
    Cue(TalkCue),
    Hover(Option<usize>),
    Arrow(ScrollDir),
    Wheel(i32),
}

/// 1 つの区画（文字の層と、差し込み口＝区画の持ち主）。
struct Region {
    rt: TextLayerRuntime,
    window: Entity,
    owner: Entity,
}

/// 1 フレームの観測（区画 0 について）。
struct Frame {
    events: Vec<CapturedEvent>,
    row: Option<Row>,
    /// 送りの節の offset が変わった。
    scrolled: bool,
    /// 見える字が増えた。
    grew: bool,
    /// 区画の中のどれかの節が上げ下げの相に在った（このフレームの前か後）。
    promoted: bool,
}

/// 同じ世界・同じ装置に区画を並べて回す台。`world` を先に放つ（色つきの字の命令の列を、記録した
/// 実行部の DC より先に放つ）ため、欄の順を変えない。
struct Bench {
    world: World,
    regions: Vec<Region>,
    /// 台本の手を受ける区画の数（先頭から）。後ろは比べのために新しく付けて止めた区画。
    live: usize,
    ops: Vec<Op>,
    case: Case,
    resolved: ResolvedBalloonText,
    actor: ActorKey,
    /// 上げの用意から戻りまでの節の数。
    promoting: i64,
    shown: usize,
}

impl Bench {
    fn new(case: Case, resolved: ResolvedBalloonText, live: &[&str]) -> Bench {
        let mut bench = Bench {
            world: make_world_with_gpu(),
            regions: Vec::new(),
            live: live.len(),
            ops: Vec::new(),
            case,
            resolved,
            actor: ActorKey::from("0"),
            promoting: 0,
            shown: 0,
        };
        for name in live {
            bench.spawn(name);
        }
        bench
    }

    /// 名前つきの差し込み口（窓の子）に区画を登録する（区画の行を持ち主の名前で引くため名前を変える）。
    fn spawn(&mut self, name: &str) -> usize {
        let window = self.world.spawn(Window::default()).id();
        let slot = self
            .world
            .spawn((
                Name::new(name.to_owned()),
                Visual::default(),
                ChildOf(window),
            ))
            .id();
        self.world.flush();
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        let binding = self.binding(window, slot);
        rt.register_actor(self.actor.clone(), binding, self.resolved.clone());
        let owner = slot;
        self.regions.push(Region { rt, window, owner });
        self.regions.len() - 1
    }

    fn binding(&self, window: Entity, slot: Entity) -> TextSlotBinding {
        let c = self.case;
        TextSlotBinding::new(slot, window, c.k, c.physical(), c.image())
    }

    fn place(&self) -> PlaceKey {
        PlaceKey::balloon(&self.actor)
    }

    fn push(&mut self, op: Op) -> ScrollChange {
        let place = self.place();
        let mut changes = Vec::new();
        for r in &mut self.regions[..self.live] {
            changes.push(play(&mut r.rt, &self.actor, &place, &op));
        }
        assert!(
            changes.windows(2).all(|w| w[0] == w[1]),
            "{:?}: 区画ごとに送りの答えが違う {changes:?}",
            self.case
        );
        self.ops.push(op);
        changes[0]
    }

    fn apply(&mut self, at: TimeSpan, command: CueCommand, interval: TimeSpan) {
        self.push(Op::Cue(cue("0", at, command, interval)));
    }

    fn scroll_offset(&self, region: usize) -> Option<(f32, f32)> {
        let scroll = *self
            .world
            .get::<Children>(self.regions[region].owner)?
            .first()?;
        self.world
            .get::<Arrangement>(scroll)
            .map(|a| (a.offset.x, a.offset.y))
    }

    fn visible(&self, t: TimeSpan) -> usize {
        self.regions[0]
            .rt
            .state()
            .visible_glyphs(&self.actor, TimePoint::ZERO + t)
    }

    /// 台本の手を受ける区画を時刻 `t` で提示し、wintf の段を 1 回回す。
    fn frame(&mut self, t: TimeSpan) -> Frame {
        let before = self.scroll_offset(0);
        let (events, was, _) = self.run(t, false);
        let row = damage_row(&self.world, &events, self.regions[0].owner).map(Row::read);
        let after = self.scroll_offset(0);
        let now = self.visible(t);
        let shown = std::mem::replace(&mut self.shown, now);
        Frame {
            events,
            row,
            scrolled: before.is_some() && before != after,
            grew: now > shown,
            promoted: was > 0 || self.promoting > 0,
        }
    }

    /// 時刻 `t` の提示と wintf の段を回す（`fresh` なら同じ台本の新しい区画を足す）。
    fn run(&mut self, t: TimeSpan, fresh: bool) -> (Vec<CapturedEvent>, i64, Option<usize>) {
        set_frame_time(&mut self.world, TimePoint::ZERO + t);
        for r in &mut self.regions[..self.live] {
            present_at(&mut r.rt, &mut self.world, t).expect("present_frame");
        }
        let fresh = fresh.then(|| self.attach_fresh(t));
        let events = render_frame(&mut self.world);
        let was = self.promoting;
        for e in &events {
            match e.message() {
                "[surface_promotion] promoted" => self.promoting += 1,
                "[surface_promotion] demoted" => self.promoting -= 1,
                _ => {}
            }
        }
        (events, was, fresh)
    }

    /// 前のフレームと同じ時刻 `t` でもう 1 回回し（台本の手を受ける区画は何も描かない）、その回に
    /// 同じ台本で新しく付けた区画の最初の合成と、区画 0 の入れ物がバイトで一致する。
    fn assert_matches_fresh(&mut self, t: TimeSpan, what: &str) {
        let (events, _, fresh) = self.run(t, true);
        let row = damage_row(&self.world, &events, self.regions[0].owner).map(Row::read);
        assert!(
            row.as_ref().is_none_or(|r| r.mode == "skip"),
            "{what}: 比べの回に区画が描いた {row:?}"
        );
        self.assert_same(0, fresh.expect("新しい区画"), what);
    }

    fn size(&self, i: usize) -> (u32, u32) {
        let surface = self.regions[i].rt.surface(&self.actor);
        surface.expect("区画").size()
    }

    /// 今までの台本を新しい区画へ流し、時刻 `t` で提示する（送りの手は一度提示した後に流す）。
    fn attach_fresh(&mut self, t: TimeSpan) -> usize {
        let n = self.regions.len();
        let i = self.spawn(&format!("fresh-{n}"));
        let place = self.place();
        let rt = &mut self.regions[i].rt;
        let (before, scrolls): (Vec<Op>, Vec<Op>) = self
            .ops
            .iter()
            .cloned()
            .partition(|op| matches!(op, Op::Cue(_) | Op::Hover(_)));
        for op in &before {
            play(rt, &self.actor, &place, op);
        }
        present_at(rt, &mut self.world, t).expect("新しい区画の提示");
        if !scrolls.is_empty() {
            for op in &scrolls {
                play(rt, &self.actor, &place, op);
            }
            present_at(rt, &mut self.world, t).expect("新しい区画の送りの提示");
        }
        i
    }

    /// 区画 `a` と `b` の入れ物（上がった子孫を重ねたもの）がバイトで一致する。
    fn assert_same(&self, a: usize, b: usize, what: &str) {
        let pa = read_container(&self.world, self.regions[a].owner);
        let pb = read_container(&self.world, self.regions[b].owner);
        let (w, h) = self.size(a);
        assert_eq!((w, h), self.size(b), "{what}: 寸が違う");
        if pa == pb {
            return;
        }
        let (xa, xb) = (pa.as_chunks::<4>().0, pb.as_chunks::<4>().0);
        let diff: Vec<usize> = (0..xa.len()).filter(|&i| xa[i] != xb[i]).collect();
        let c = self.case;
        let dump = |i: usize, px: &[u8]| {
            let name = format!("answer-{:?}-{}-{}-{i}.png", c.sample, c.vertical, c.k);
            dump_png_on_white(&name, px, w, h)
        };
        panic!(
            "{what}: 区画 {a} と {b} の画素が {} 個違う（最初は x={} y={}: {:?} と {:?}・{} と {}）",
            diff.len(),
            diff[0] % w as usize,
            diff[0] / w as usize,
            &pa[diff[0] * 4..diff[0] * 4 + 4],
            &pb[diff[0] * 4..diff[0] * 4 + 4],
            dump(a, &pa),
            dump(b, &pb),
        );
    }

    fn label(&self, what: &str, t: TimeSpan) -> String {
        format!("{:?} {what} t={t:?}", self.case)
    }
}

fn play(rt: &mut TextLayerRuntime, actor: &ActorKey, place: &PlaceKey, op: &Op) -> ScrollChange {
    match op {
        Op::Cue(c) => {
            rt.apply_cue(c);
            ScrollChange::Unchanged
        }
        Op::Hover(h) => {
            rt.inject_choice_hover(actor, *h);
            ScrollChange::Unchanged
        }
        Op::Arrow(dir) => rt.scroll_manual_at(place, *dir, 1),
        Op::Wheel(delta) => rt.wheel_at(place, *delta, WheelLines::Lines(1)),
    }
}

/// 台詞をタイプライターで出し、字が足されたフレーム（新しい行が入って送る回を含む）と、出し終えた
/// 後の矢印の送りのフレームを、新しい区画と比べる。
fn typewriter_then_arrows(case: Case) {
    let mut bench = Bench::new(case, case.resolved(""), &["main"]);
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
        if !frame.grew || frame.promoted {
            continue;
        }
        typed += 1;
        let what = bench.label("タイプライター", t);
        assert_range_only(frame.row.as_ref(), &what);
        // 送る回は必ず比べ、ほかの字が足された回は間引いて比べる。
        if frame.scrolled {
            assert_copied(frame.row.as_ref(), &what);
            typed_scrolls += 1;
            bench.assert_matches_fresh(t, &what);
        } else if typed % 6 == 0 {
            bench.assert_matches_fresh(t, &what);
        }
    }
    assert!(typed > 0, "{case:?}: 字が足されたフレームを比べていない");
    assert!(
        typed_scrolls > 0,
        "{case:?}: タイプライターの送りを比べていない"
    );

    let mut arrows = 0;
    for dir in [ScrollDir::Older, ScrollDir::Newer] {
        for _ in 0..6 {
            if bench.push(Op::Arrow(dir)) == ScrollChange::Unchanged {
                break;
            }
            t = t + STEP;
            let frame = bench.frame(t);
            let what = bench.label(&format!("矢印の送り {dir:?}"), t);
            assert!(frame.scrolled, "{what}: 送りの節が動かない");
            if !frame.promoted {
                assert_copied(frame.row.as_ref(), &what);
                bench.assert_matches_fresh(t, &what);
                arrows += 1;
            }
        }
    }
    assert!(arrows > 0, "{case:?}: 送りの後を比べていない");
}

/// 文節の折り返しで、出した語が次の行へ移る回（送りと同じフレームを含む）を新しい区画と比べる。
/// あふれさせた後の最後の行に 1 字ずつ届け、届いた字までしか知らない状態で並べさせる。
fn phrase_wrap_with_scroll(case: Case) {
    let resolved = case.resolved("\r\nbudoux_newline,1\r\n");
    let text: String = PHRASES.repeat(6);
    let moves = phrase_moves(&resolved, &text);
    let mut bench = Bench::new(case, resolved, &["main"]);
    for i in 0..40 {
        if i > 0 {
            bench.apply(ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0));
        }
        bench.apply(ms(0), CueCommand::Text("あ".to_owned()), ms(0));
    }
    bench.apply(ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0));
    let mut t = TimeSpan::ZERO;
    bench.frame(t);

    let (mut moved, mut moved_scrolls) = (0, 0);
    for (n, ch) in text.chars().enumerate() {
        t = t + STEP;
        bench.apply(t, CueCommand::Text(ch.to_string()), ms(0));
        let frame = bench.frame(t);
        let what = bench.label(&format!("文節の折り返し {n} 字目"), t);
        assert_range_only(frame.row.as_ref(), &what);
        if moves.contains(&n) && !frame.promoted {
            if frame.scrolled {
                assert_copied(frame.row.as_ref(), &what);
                moved_scrolls += 1;
            }
            bench.assert_matches_fresh(t, &what);
            moved += 1;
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
        assert!(moved > 0, "{case:?}: 語が移った後を比べていない");
        assert!(
            moved_scrolls > 0,
            "{case:?}: 語が次の行へ移って送るフレームを比べていない（移る字 {moves:?}）"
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

/// 選択肢のホバーが変わった後と、ホイールの送りと同じフレームにホバーが別の選択肢へ移った後を
/// 新しい区画と比べる。
fn hover_and_wheel(case: Case) {
    let script: String = (1..=24).map(|i| format!("\\q[{i:02},id{i}]\\n")).collect();
    let mut bench = Bench::new(case, case.resolved(""), &["main"]);
    for c in command_cues(&script) {
        bench.push(Op::Cue(c));
    }
    let mut t = ms(100_000);
    bench.frame(t);
    let shown = bench.regions[0]
        .rt
        .choice_hit_rows(&bench.actor)
        .iter()
        .map(|r| r.ordinal)
        .max()
        .expect("見えている選択肢");
    assert!(shown > 0, "{case:?}: 選択肢が 1 つしか見えない");

    bench.push(Op::Hover(Some(shown)));
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("ホバーの変化", t);
    assert!(!frame.scrolled, "{what}: 送っていない");
    assert_range_only(frame.row.as_ref(), &what);
    assert!(!frame.promoted, "{what}: 上げ下げの相");
    bench.assert_matches_fresh(t, &what);

    let change = bench.push(Op::Wheel(120));
    assert_ne!(
        change,
        ScrollChange::Unchanged,
        "{what}: ホイールで送れない"
    );
    bench.push(Op::Hover(Some(shown - 1)));
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("ホイールの送りとホバーの移り", t);
    assert!(frame.scrolled, "{what}: 送りの節が動かない");
    assert!(!frame.promoted, "{what}: 上げ下げの相");
    assert_copied(frame.row.as_ref(), &what);
    bench.assert_matches_fresh(t, &what);
}

/// 色つきの字を描いた区画を、描画範囲を潰して外し、戻して付け直した後を新しい区画と比べる。
fn detach_and_reattach(case: Case) {
    let mut bench = Bench::new(case, case.resolved(""), &["main"]);
    for (i, line) in LINES.iter().enumerate() {
        if i > 0 {
            bench.apply(ms(0), CueCommand::NewLine { ratio: 1.0 }, ms(0));
        }
        bench.apply(ms(0), CueCommand::Text((*line).to_owned()), ms(0));
    }
    let mut t = ms(1_000);
    bench.frame(t);
    assert!(bench.regions[0].rt.surface(&bench.actor).is_some());

    let model = case.model("");
    let left = model.validrect().left().unwrap_or(0);
    let collapsed = case.resolved(&format!("\r\nvalidrect.right,{left}\r\n"));
    assert!(collapsed.region.is_collapsed(), "{case:?}: 潰れた描画範囲");
    let binding = bench.binding(bench.regions[0].window, bench.regions[0].owner);
    let (actor, rt) = (bench.actor.clone(), &mut bench.regions[0].rt);
    rt.register_actor(actor.clone(), binding, collapsed);
    t = t + STEP;
    bench.frame(t);
    assert!(
        bench.regions[0].rt.surface(&actor).is_none(),
        "{case:?}: 潰れた区画は外れる"
    );
    t = t + STEP;
    bench.frame(t);

    let resolved = bench.resolved.clone();
    bench.regions[0].rt.register_actor(actor, binding, resolved);
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("付け直し", t);
    let row = frame.row.as_ref().expect("付け直した区画の行");
    assert_eq!(row.mode, "full", "{what}: 付け直した区画は全部描く {row:?}");
    bench.assert_matches_fresh(t, &what);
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

fn inside(rect: &Rect, x: i64, y: i64) -> bool {
    x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3
}

/// 区画の行の節（区画の座標の範囲・節の並びの順）。
fn line_nodes(world: &World, owner: Entity) -> Vec<(Entity, Rect)> {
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
            let rect = outward(
                b.left + off.0,
                b.top + off.1,
                b.right + off.0,
                b.bottom + off.1,
            );
            (line, rect)
        })
        .collect()
}

/// 字の置き場所の述語（区画 `i` の入れ物の読み戻し・上がった子孫込み）:
///
/// 1. 墨は行の節の範囲の和の外に 1 画素も無い。
/// 2. 行の節は、並べ方の答えの続いた行に同じ順で 1 つずつ当たり（範囲が答えの行矩形を含む）、区画に
///    かかる答えの行はどれも節を持つ。
/// 3. 区画に収まる答えの字の枠（字の送り × 行の範囲の丈）のどれにも墨が在る。
/// 4. 各行の最後の字の後ろの枠（同じ送り）の、ほかの行の範囲に入らない画素に墨が無い。
fn assert_placement(bench: &Bench, i: usize, what: &str) {
    let region = &bench.regions[i];
    let (w, h) = bench.size(i);
    let (wi, hi) = (w as i64, h as i64);
    let bytes = read_container(&bench.world, region.owner);
    let ink = |x: i64, y: i64| bytes[((y * wi + x) * 4 + 3) as usize] != 0;
    let ink_in = |r: Rect, skip: &dyn Fn(i64, i64) -> bool| {
        (r.1.max(0)..r.3.min(hi))
            .flat_map(|y| (r.0.max(0)..r.2.min(wi)).map(move |x| (x, y)))
            .filter(|&(x, y)| ink(x, y) && !skip(x, y))
            .count()
    };
    let nodes = line_nodes(&bench.world, region.owner);
    let ranges: Vec<Rect> = nodes.iter().map(|n| n.1).collect();

    let k = bench.case.k;
    let vertical = bench.case.vertical;
    let off = bench.scroll_offset(i).unwrap_or((0.0, 0.0));
    let (ox, oy) = (bench.resolved.region.left(), bench.resolved.region.top());
    let state = region.rt.state().actor_state(&bench.actor);
    let all: Vec<_> = lay_out(&bench.resolved, state.expect("区画の状態").items())
        .into_iter()
        .map(|line| {
            let r = &line.rect;
            let want = outward(
                (r.left - ox) * k + off.0,
                (r.top - oy) * k + off.1,
                (r.right - ox) * k + off.0,
                (r.bottom - oy) * k + off.1,
            );
            (want, line)
        })
        .collect();
    let contains =
        |r: &Rect, want: &Rect| r.0 <= want.0 && r.1 <= want.1 && r.2 >= want.2 && r.3 >= want.3;
    let first = all
        .iter()
        .position(|(want, _)| ranges.first().is_some_and(|r| contains(r, want)))
        .unwrap_or_else(|| panic!("{what}: 最初の行の節に当たる答えの行が無い: {ranges:?}"));
    let answer = &all[first..(first + ranges.len()).min(all.len())];
    assert_eq!(
        answer.len(),
        ranges.len(),
        "{what}: 答えより行の節が多い: {ranges:?}"
    );
    let meets = |want: &Rect| want.0 < wi && want.2 > 0 && want.1 < hi && want.3 > 0;
    for (j, (want, _)) in all.iter().enumerate() {
        assert!(
            !meets(want) || (first..first + ranges.len()).contains(&j),
            "{what}: 区画にかかる答えの行 {j} {want:?} に節が無い: {ranges:?}"
        );
    }

    let stray = (0..hi)
        .flat_map(|y| (0..wi).map(move |x| (x, y)))
        .filter(|&(x, y)| ink(x, y) && !ranges.iter().any(|r| inside(r, x, y)))
        .count();
    assert_eq!(stray, 0, "{what}: 行の範囲の外の墨");

    let (head, inline_off) = if vertical { (oy, off.1) } else { (ox, off.0) };
    let frame_of = |range: &Rect, lo: f32, hi_: f32| {
        let (lo, hi_) = ((lo - head) * k + inline_off, (hi_ - head) * k + inline_off);
        if vertical {
            (range.0, lo.floor() as i64, range.2, hi_.ceil() as i64)
        } else {
            (lo.floor() as i64, range.1, hi_.ceil() as i64, range.3)
        }
    };
    let whole = |r: &Rect| r.0 >= 0 && r.1 >= 0 && r.2 <= wi && r.3 <= hi;
    let mut frames = 0;
    for (n, (range, (want, line))) in ranges.iter().zip(answer).enumerate() {
        assert!(
            contains(range, want),
            "{what}: 行 {n} の範囲 {range:?} は答えの行矩形 {want:?} を含む"
        );
        for g in &line.glyphs {
            let frame = frame_of(range, g.inline_pos, g.inline_pos + g.advance);
            if !whole(&frame) {
                continue;
            }
            assert!(
                ink_in(frame, &|_, _| false) > 0,
                "{what}: 行 {n} の字「{}」の枠 {frame:?} に墨が無い",
                g.text
            );
            frames += 1;
        }
        let last = line.glyphs.last().expect("空の行は出ない");
        let end = last.inline_pos + last.advance;
        let past = frame_of(range, end, end + last.advance);
        let others = |x: i64, y: i64| {
            ranges
                .iter()
                .enumerate()
                .any(|(m, r)| m != n && inside(r, x, y))
        };
        assert_eq!(
            ink_in(past, &others),
            0,
            "{what}: 行 {n} の最後の字の後ろの枠 {past:?} に墨がある（答えより字が多い）"
        );
    }
    assert!(frames > 0, "{what}: 字の枠を 1 つも確かめていない");
}

/// 行の頭を下げた行の節（区画 `i` の中でただ 1 つ）。
fn indented_line(bench: &Bench, i: usize) -> Entity {
    let head = |r: &Rect| if bench.case.vertical { r.1 } else { r.0 };
    let nodes = line_nodes(&bench.world, bench.regions[i].owner);
    let found: Vec<_> = nodes.iter().filter(|(_, r)| head(r) > 0).collect();
    assert_eq!(
        found.len(),
        1,
        "{:?}: 行の頭を下げた行の節: {nodes:?}",
        bench.case
    );
    found[0].0
}

/// 節 `name` の `[surface_promotion] {verdict}` の記録。
fn promotion<'a>(events: &'a [CapturedEvent], name: &str, verdict: &str) -> Vec<&'a CapturedEvent> {
    let message = format!("[surface_promotion] {verdict}");
    events
        .iter()
        .filter(|e| e.message() == message && e.field("entity") == Some(name))
        .collect()
}

/// 行の頭を下げた色つきの字の行を、同じフレームに付けた区画 C と D で同じ回だけ変えて上げ、上がった
/// 相（変化・送り）と戻った相（戻りの回・送り）で、区画の行・バイトの一致・置き場所を確かめる。
fn promoted_then_returned(case: Case) {
    const NAMES: [&str; 2] = ["C-line", "D-line"];
    let indent = ["\\_l[@8,@0]", "\\_l[@0,@8]"][usize::from(case.vertical)];
    // 上げる行の後に空の行を 1 つ挟み、古い側へ 1 行送っても上げた行が区画の縁にかからないようにする。
    let fillers: String = (0..24).map(|_| "ほ\\n").collect();
    let script = format!("{fillers}{indent}😀\\n\\nお");
    let mut bench = Bench::new(case, case.resolved(""), &["C", "D"]);
    for c in command_cues(&script) {
        bench.push(Op::Cue(c));
    }
    let mut t = ms(100_000);
    bench.frame(t);
    let lines = [indented_line(&bench, 0), indented_line(&bench, 1)];
    for (e, name) in lines.iter().zip(NAMES) {
        bench.world.entity_mut(*e).insert(Name::new(name));
    }

    let touch = |bench: &mut Bench| {
        for e in lines {
            bench
                .world
                .get_mut::<VisualDrawContent>(e)
                .expect("行の節の中身")
                .set_changed();
        }
    };
    let activated = (2..=12).any(|_| {
        t = t + STEP;
        touch(&mut bench);
        let frame = bench.frame(t);
        let [c, d] = NAMES.map(|n| !promotion(&frame.events, n, "activated").is_empty());
        assert_eq!(c, d, "{}: C と D の上がる回", bench.label("上げ", t));
        c
    });
    let what = bench.label("上げ", t);
    assert!(activated, "{what}: 上げた行が上がらない");

    t = t + STEP;
    touch(&mut bench);
    let frame = bench.frame(t);
    let what = bench.label("上がった相の変化", t);
    let row = frame.row.as_ref().expect("区画の行");
    assert_eq!(
        row.mode, "skip",
        "{what}: 区画は上がった行を描かない {row:?}"
    );
    let own = frame
        .events
        .iter()
        .find(|e| e.message() == "[render_surface] damage" && e.field("entity") == Some(NAMES[0]))
        .map(Row::read)
        .unwrap_or_else(|| panic!("{what}: 上がった持ち主の行が無い"));
    assert_eq!(own.mode, "partial", "{what}: 上がった持ち主 {own:?}");
    bench.assert_same(0, 1, &what);
    assert_placement(&bench, 0, &what);

    let change = bench.push(Op::Arrow(ScrollDir::Older));
    assert_ne!(change, ScrollChange::Unchanged, "{what}: 送れない");
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("上がった相の送り", t);
    assert!(frame.scrolled, "{what}: 送りの節が動かない");
    for name in NAMES {
        let demoted = promotion(&frame.events, name, "demoted");
        assert!(demoted.is_empty(), "{what}: {name} が戻った {demoted:?}");
    }
    assert_copied(frame.row.as_ref(), &what);
    bench.assert_same(0, 1, &what);
    assert_placement(&bench, 0, &what);

    let mut returned = None;
    for _ in 0..40 {
        t = t + QUIET_STEP;
        let frame = bench.frame(t);
        let [c, d] = NAMES.map(|n| promotion(&frame.events, n, "demoted"));
        assert_eq!(
            c.is_empty(),
            d.is_empty(),
            "{}: C と D の戻る回",
            bench.label("戻り", t)
        );
        if !c.is_empty() {
            let what = bench.label("戻りの回", t);
            let demoted = c;
            assert!(
                demoted
                    .iter()
                    .any(|e| e.field_str("reason") == Some("quiet")),
                "{what}: 静かで戻る {demoted:?}"
            );
            assert_range_only(frame.row.as_ref(), &what);
            returned = Some(what);
            break;
        }
        assert!(
            frame.row.is_none(),
            "{}: 変化なしで区画の行が出た",
            bench.label("静か", t)
        );
    }
    let what = returned.unwrap_or_else(|| panic!("{case:?}: 上げた行が戻らない"));
    bench.assert_same(0, 1, &what);
    assert_placement(&bench, 0, &what);
    bench.assert_matches_fresh(t, &what);

    let change = bench.push(Op::Arrow(ScrollDir::Newer));
    assert_ne!(change, ScrollChange::Unchanged, "{what}: 送れない");
    t = t + STEP;
    let frame = bench.frame(t);
    let what = bench.label("戻った相の送り", t);
    assert!(frame.scrolled, "{what}: 送りの節が動かない");
    assert!(!frame.promoted, "{what}: 上げ下げの相");
    assert_copied(frame.row.as_ref(), &what);
    bench.assert_same(0, 1, &what);
    assert_placement(&bench, 0, &what);
    bench.assert_matches_fresh(t, &what);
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
    emo2_horizontal_typing_and_arrow_scrolls_match_a_fresh_region: Sample::Emo2, false, typewriter_then_arrows;
    emo2_vertical_typing_and_arrow_scrolls_match_a_fresh_region: Sample::Emo2, true, typewriter_then_arrows;
    staysee_horizontal_typing_and_arrow_scrolls_match_a_fresh_region: Sample::Staysee, false, typewriter_then_arrows;
    staysee_vertical_typing_and_arrow_scrolls_match_a_fresh_region: Sample::Staysee, true, typewriter_then_arrows;
    emo2_horizontal_phrase_wrap_with_scroll_matches_a_fresh_region: Sample::Emo2, false, phrase_wrap_with_scroll;
    emo2_vertical_phrase_wrap_with_scroll_matches_a_fresh_region: Sample::Emo2, true, phrase_wrap_with_scroll;
    staysee_horizontal_phrase_wrap_with_scroll_matches_a_fresh_region: Sample::Staysee, false, phrase_wrap_with_scroll;
    staysee_vertical_phrase_wrap_with_scroll_matches_a_fresh_region: Sample::Staysee, true, phrase_wrap_with_scroll;
    emo2_horizontal_hover_and_wheel_match_a_fresh_region: Sample::Emo2, false, hover_and_wheel;
    emo2_vertical_hover_and_wheel_match_a_fresh_region: Sample::Emo2, true, hover_and_wheel;
    staysee_horizontal_hover_and_wheel_match_a_fresh_region: Sample::Staysee, false, hover_and_wheel;
    staysee_vertical_hover_and_wheel_match_a_fresh_region: Sample::Staysee, true, hover_and_wheel;
    emo2_horizontal_reattach_after_color_glyphs_matches_a_fresh_region: Sample::Emo2, false, detach_and_reattach;
    emo2_vertical_reattach_after_color_glyphs_matches_a_fresh_region: Sample::Emo2, true, detach_and_reattach;
    staysee_horizontal_reattach_after_color_glyphs_matches_a_fresh_region: Sample::Staysee, false, detach_and_reattach;
    staysee_vertical_reattach_after_color_glyphs_matches_a_fresh_region: Sample::Staysee, true, detach_and_reattach;
    emo2_horizontal_promoted_and_returned_lines_match_like_phase: Sample::Emo2, false, promoted_then_returned;
    emo2_vertical_promoted_and_returned_lines_match_like_phase: Sample::Emo2, true, promoted_then_returned;
    staysee_horizontal_promoted_and_returned_lines_match_like_phase: Sample::Staysee, false, promoted_then_returned;
    staysee_vertical_promoted_and_returned_lines_match_like_phase: Sample::Staysee, true, promoted_then_returned;
}
