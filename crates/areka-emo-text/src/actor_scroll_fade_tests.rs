//! 押し出された行の薄れの結線層のテスト

use areka_parsers::balloon::{BalloonModel, Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::World;
use dola::cue::OriginNotice;
use dola::time::testing::{at_ms, ms};
use dola::time::{TimePoint, TimeSpan};

use super::super::test_support::{
    balloon, balloon_model_of, box_layout, box_name, com_world, cue, cue_at, emote, fake_resolver,
    geo_model, physical,
};
use super::super::{Margin, ResolvedBalloonText, TextArea, TextLayerRuntime, TextSlotBinding};
use super::scroll_fade::{
    Facts, PreviousFrame, position_at, prepare, previous, push_steps, scroll_position,
};
use super::{BreakMemo, arrange_lines, present_frame};
use crate::canvas::ContentCanvas;
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::layout::{FixedMetrics, LayoutEngine};
use crate::place::{PlaceKey, TextPlace};
use crate::region::{ImagePx, ScaleContract};
use crate::scroll_fade::{PushPermit, PushStep, push_cause, scroll_out_opacity};
use crate::scroll_marker::{ScrollChange, ScrollDir};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::{LineSpec, collect_lines};
use crate::viewbox_draw::DrawStats;
use crate::wrap::WrapMode;

const BALLOON_FADE: Option<TimeSpan> = Some(ms(300));

/// 普通のバルーン（スコープ 1）が `fade,300`、箱 a（スコープ 0）が `none` の定義で、同じ台本を出した 2 つの場所の解いた値。
/// 返すのは（普通のバルーンの値, 箱の値, 箱の定義を普通のバルーンの定義で解いた値）。
fn resolved_per_place() -> (Option<TimeSpan>, Option<TimeSpan>, Option<TimeSpan>) {
    resolved_per_place_of("fade,300", "none")
}

/// 普通のバルーン（スコープ 1）が `balloon_raw`、箱 a（スコープ 0）が `box_raw` の定義での [`resolved_per_place`]。
fn resolved_per_place_of(
    balloon_raw: &str,
    box_raw: &str,
) -> (Option<TimeSpan>, Option<TimeSpan>, Option<TimeSpan>) {
    let balloon_model = geo_model().with_text_scroll_out_raw(Some(balloon_raw.into()));
    let source = format!(
        "balloon.a\n{{\nsize,100,50\ntext_scroll_out,{box_raw}\n}}\nsurface0\n{{\nelement1,balloon,a,10,20\n}}\n"
    );
    let source = source.as_str();
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = box_layout(source);
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    for scope in ["0", "1"] {
        rt.apply_cue(&cue(scope, ms(0), CueCommand::Text("あいう".into())));
    }
    let shell_size = (200u32, 300u32);
    let shell = TextSlotBinding::new(slot, window, 1.0, shell_size, shell_size);
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    let name = box_name(&layout, 0, "a");
    let def = layout.def(&name).expect("a の定義");
    rt.register_actor(
        ActorKey::from("1"),
        TextSlotBinding::new(slot, window, 1.0, def.size, def.size),
        ResolvedBalloonText::resolve_with_background(
            &balloon_model,
            def.size,
            DEFAULT_BALLOON_BACKGROUND,
        ),
    );
    present_frame(&mut rt, &mut world, at_ms(10)).expect("提示");
    let boxed = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(name),
    };
    let wrong_box = ResolvedBalloonText::resolve_with_background(
        &balloon_model,
        def.size,
        DEFAULT_BALLOON_BACKGROUND,
    );
    (
        rt.layout_input[&balloon("1")].scroll_out,
        rt.layout_input[&boxed].scroll_out,
        wrong_box.scroll_out,
    )
}

/// 同じ台本でも、場所ごとの定義の値に解ける（普通のバルーンは `fade,300`・箱は `none`）。箱にも普通のバルーンの値を使う形は別の答えになる。
#[test]
fn scroll_out_resolves_per_place_from_each_definition() {
    let (balloon_value, box_value, box_with_balloon_rule) = resolved_per_place();
    assert_eq!(balloon_value, BALLOON_FADE);
    assert_eq!(box_value, None);
    assert_ne!(box_value, box_with_balloon_rule);
}

/// 逆向きの組（普通のバルーンが `none`・箱が `fade,500`）でも場所ごとの値に解ける。箱にも普通のバルーンの値を使う形は別の答えになる。
#[test]
fn scroll_out_resolves_per_place_in_the_reverse_pair() {
    let (balloon_value, box_value, box_with_balloon_rule) =
        resolved_per_place_of("none", "fade,500");
    assert_eq!(balloon_value, None);
    assert_eq!(box_value, Some(ms(500)));
    assert_ne!(box_value, box_with_balloon_rule);
}

/// キーの無い定義は薄れさせない。
#[test]
fn scroll_out_defaults_to_instant_without_the_key() {
    let resolved = ResolvedBalloonText::resolve_with_background(
        &geo_model(),
        (100, 50),
        DEFAULT_BALLOON_BACKGROUND,
    );
    assert_eq!(resolved.scroll_out, None);
}

// ── 送りの段の表 ──

/// 字の間隔。フレームの間合いを 25ms にすると 1 フレームに時刻の違う字が 2〜3 つ現れる。
const GLYPH_INTERVAL_MS: u32 = 10;
const SCROLL_OUT_LENGTH: TimeSpan = ms(300);
const TALK_IMAGE: (u32, u32) = (120, 60);

/// 押し出された行 1 つ（押し出しを起こした段とそのフレーム）。
#[derive(Clone, Copy, Debug)]
struct Push {
    line: usize,
    ordinal: usize,
    at: TimePoint,
    frame: TimePoint,
    opacity: Option<f32>,
    /// 外した規則の答え: そのフレームで最後に現れた字の時刻。
    last_glyph_at: TimePoint,
}

/// 送りの段の表を 1 回組んだ記録（塊の数・段の数・配置のやり直しの回数）。
#[derive(Clone, Copy, Debug)]
struct Search {
    groups: usize,
    steps: usize,
    relayouts: usize,
}

#[derive(Default, Debug)]
struct TalkRun {
    pushes: Vec<Push>,
    searches: Vec<Search>,
}

impl TalkRun {
    fn push_times(&self) -> Vec<(usize, TimePoint)> {
        self.pushes.iter().map(|p| (p.line, p.at)).collect()
    }
}

/// 字を 5ms から 10ms おきに出す 80 字の台詞（行の頭の字が 25ms のフレームの最後の字にならない）を、普通のバルーン（8 行に折れ、4 行ほどが見える）へ置いた台。
fn talk_runtime() -> (TextLayerRuntime, PlaceKey) {
    let mut world = World::new();
    let slot = world.spawn_empty().id();
    let window = world.spawn_empty().id();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let talk = "あいうえおかきくけこ".repeat(8);
    let duration = ms(GLYPH_INTERVAL_MS * 80);
    rt.apply_cue(&cue_at("0", ms(5), CueCommand::Text(talk), duration));
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, TALK_IMAGE, TALK_IMAGE),
        ResolvedBalloonText::resolve(&geo_model(), TALK_IMAGE),
    );
    (rt, balloon("0"))
}

/// `frame_ms` おきのフレームで台詞を最後まで回し、各フレームで描く行の集まりから先頭の側へ外れた行の
/// 押し出しを起こした段を、送りの段の表と `push_cause` で求める（行の節の同期が引き取るときと同じ判定）。
fn run_talk(rt: &mut TextLayerRuntime, place: &PlaceKey, frame_ms: i64, end_ms: i64) -> TalkRun {
    let resolved = rt.layout_input[place].clone();
    let mode = resolved.mode;
    let contract = ScaleContract::new(1.0, None);
    let size = (
        contract.physical_extent(ImagePx(resolved.region.right() - resolved.region.left())),
        contract.physical_extent(ImagePx(resolved.region.bottom() - resolved.region.top())),
    );
    let mut run = TalkRun::default();
    let mut previous: Option<(usize, i32, Vec<LineSpec>)> = None;
    let mut t = 0;
    while t <= end_ms {
        let now = at_ms(t);
        let lines = rt
            .arrange_for_test(place, &FixedMetrics, now)
            .expect("配置");
        let window = LayoutEngine::visible_window_scaled(&lines, &resolved.region, mode, &contract);
        let current = scroll_position(&window, &contract);
        let canvas = ContentCanvas::from_layout(&lines, &resolved.region, mode);
        let drawn = collect_lines(&canvas, 1.0, &[], current, mode, size);
        let times = rt.state.place_state(place).expect("状態").reveal().times();
        let visible = rt
            .state
            .place_state(place)
            .expect("状態")
            .reveal()
            .visible(now);
        if let Some((before_visible, before, before_drawn)) = &previous
            && visible > *before_visible
        {
            let mut relayouts = 0;
            let mut breaks = BreakMemo::default();
            let steps = push_steps(times, *before_visible..visible, *before, current, |at| {
                relayouts += 1;
                position_at(
                    &rt.state,
                    &mut rt.lookahead,
                    &mut rt.cursor_warn,
                    place,
                    &resolved,
                    &FixedMetrics,
                    &mut breaks,
                    &contract,
                    at,
                )
            });
            if let Some(steps) = steps {
                let shown = &times[*before_visible..visible];
                run.searches.push(Search {
                    groups: 1 + shown.windows(2).filter(|w| w[0] != w[1]).count(),
                    steps: steps.len(),
                    relayouts,
                });
                let permit = PushPermit {
                    first_visible_line: window.first_visible_line,
                    before: *before,
                    steps,
                    length: SCROLL_OUT_LENGTH,
                };
                let pushed = before_drawn.iter().filter(|line| {
                    line.index < window.first_visible_line
                        && !drawn.iter().any(|d| d.index == line.index)
                });
                for line in pushed {
                    if let Some((step, _)) = push_cause(line.range, mode, size, &permit) {
                        let step = permit.steps[step];
                        run.pushes.push(Push {
                            line: line.index,
                            ordinal: step.ordinal,
                            at: step.at,
                            frame: now,
                            opacity: scroll_out_opacity(now, step.at, SCROLL_OUT_LENGTH),
                            last_glyph_at: times[visible - 1],
                        });
                    }
                }
            }
        }
        previous = Some((visible, current, drawn));
        t += frame_ms;
    }
    run
}

fn talk_run(frame_ms: i64) -> TalkRun {
    let (mut rt, place) = talk_runtime();
    run_talk(&mut rt, &place, frame_ms, 1_000)
}

/// 1 フレームに時刻の違う字が 2〜3 つ現れる 25ms のフレームでも、各押し出しの時刻は 5ms のフレームで回した
/// 同じ台本の時刻と同じ。そのフレームで最後に現れた字の時刻を使う形は 25ms の回で違う答えになる。
#[test]
fn push_times_do_not_depend_on_the_frame_interval() {
    let fine = talk_run(5);
    let coarse = talk_run(25);
    assert!(fine.pushes.len() >= 2, "押し出しが起きる台本: {fine:?}");
    assert!(
        coarse.searches.iter().any(|s| s.groups >= 2),
        "25ms のフレームには時刻の違う塊が 2 つ以上現れる: {coarse:?}"
    );
    assert_eq!(coarse.push_times(), fine.push_times());
    let last_glyph: Vec<(usize, TimePoint)> = coarse
        .pushes
        .iter()
        .map(|p| (p.line, p.last_glyph_at))
        .collect();
    assert_ne!(last_glyph, fine.push_times());
}

/// 字が 1 つずつ現れるフレームでは配置をやり直さない。
#[test]
fn one_glyph_per_frame_needs_no_relayout() {
    let fine = talk_run(5);
    assert!(!fine.searches.is_empty());
    assert!(
        fine.searches
            .iter()
            .all(|s| s.groups == 1 && s.relayouts == 0)
    );
}

/// 塊がまとめて現れるフレームのやり直しの回数は「境の数 × log2(塊の数)」以内で、押し出しの時刻は
/// 細かいフレームの答えと同じ。
#[test]
fn many_groups_relayout_within_the_bound() {
    let fine = talk_run(5);
    let burst = talk_run(400);
    let many: Vec<&Search> = burst.searches.iter().filter(|s| s.groups >= 16).collect();
    assert!(!many.is_empty(), "{burst:?}");
    for s in &burst.searches {
        let log2 = (s.groups as f64).log2().ceil() as usize;
        assert!(s.relayouts <= s.steps * log2, "{s:?}");
    }
    assert!(many.iter().any(|s| s.relayouts > 0));
    let fine_times = fine.push_times();
    assert!(!burst.pushes.is_empty());
    for push in &burst.pushes {
        assert!(fine_times.contains(&(push.line, push.at)), "{push:?}");
    }
}

/// 押し出しのフレームの不透明度は、そのフレームの時刻で押し出しの時刻から測った値（フレームの時刻を
/// 押し出しの時刻とみなした 1 ではない）。
#[test]
fn opacity_at_the_push_frame_is_that_frame_value() {
    let fine = talk_run(5);
    let coarse = talk_run(25);
    for push in &coarse.pushes {
        let (_, fine_at) = fine
            .push_times()
            .into_iter()
            .find(|&(l, _)| l == push.line)
            .unwrap();
        assert_eq!(
            push.opacity,
            scroll_out_opacity(push.frame, fine_at, SCROLL_OUT_LENGTH)
        );
    }
    assert!(
        coarse
            .pushes
            .iter()
            .any(|p| matches!(p.opacity, Some(o) if o < 1.0)),
        "{coarse:?}"
    );
}

/// 台詞の起点を置き直すと、押し出しの時刻は置き直した後の時刻に従う（段は序数を持ち、時刻は序数から引ける）。
#[test]
fn push_times_follow_a_moved_talk_origin() {
    let shift = ms(7);
    let notice = OriginNotice {
        effective_at: TimePoint::ZERO,
        origin: TimePoint::ZERO + shift,
        previous: Some(TimePoint::ZERO),
    };
    let base = talk_run(25);

    let (mut rt, place) = talk_runtime();
    rt.state.apply_origin_notice(&notice);
    let moved = run_talk(&mut rt, &place, 25, 1_000);
    let expected: Vec<(usize, TimePoint)> =
        base.pushes.iter().map(|p| (p.line, p.at + shift)).collect();
    assert_eq!(moved.push_times(), expected);

    let (mut rt, place) = talk_runtime();
    let before = run_talk(&mut rt, &place, 25, 1_000);
    rt.state.apply_origin_notice(&notice);
    let times = rt.state.place_state(&place).unwrap().reveal().times();
    for push in &before.pushes {
        assert_eq!(times[push.ordinal], push.at + shift, "{push:?}");
    }
}

/// 送りの位置を塊ごとに全部求めて、変わった塊だけを並べた答え（二分探索の期待の値）。
fn each_group(times: &[TimePoint], positions: &[i32], before: i32) -> Vec<PushStep> {
    let mut prev = before;
    let mut steps = Vec::new();
    for (g, &p) in positions.iter().enumerate() {
        if p != prev {
            steps.push(PushStep {
                ordinal: g,
                at: times[g],
                committed: p,
            });
            prev = p;
        }
    }
    steps
}

/// 塊 g の位置を `positions[g]` で答え、聞かれた塊を数える。
fn ask<'a>(
    times: &'a [TimePoint],
    positions: &'a [i32],
    asked: &'a mut Vec<usize>,
) -> impl FnMut(TimePoint) -> Option<i32> + 'a {
    move |at| {
        let g = times.iter().position(|&t| t == at).expect("塊の時刻");
        asked.push(g);
        Some(positions[g])
    }
}

fn group_times(n: usize) -> Vec<TimePoint> {
    (0..n).map(|g| at_ms(10 * (g as i64 + 1))).collect()
}

/// 送りが進むだけの見本: 境の塊だけが段に残り、最後の塊は聞かず、同じ塊を 2 度聞かない。
#[test]
fn steps_keep_only_boundary_groups() {
    let times = group_times(32);
    let positions: Vec<i32> = (0..32).map(|g| -14 * (g / 10)).collect();
    let current = positions[31];
    let mut asked = Vec::new();
    let steps = push_steps(
        &times,
        0..32,
        0,
        current,
        ask(&times, &positions, &mut asked),
    )
    .expect("段");
    assert_eq!(steps, each_group(&times, &positions, 0));
    assert_eq!(steps.len(), 3);
    assert!(!asked.contains(&31));
    let mut unique = asked.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), asked.len(), "{asked:?}");
    assert!(asked.len() <= steps.len() * 5, "{asked:?}");
    assert!(asked.len() < 31);
}

/// 同じ時刻にまとめて現れた字は塊 1 つ: 配置をやり直さず、段はその塊と今の送りの位置。
#[test]
fn one_group_is_one_step_without_relayout() {
    let times = vec![at_ms(5), at_ms(20), at_ms(20), at_ms(20)];
    let mut asked = Vec::new();
    let steps = push_steps(&times, 1..4, 0, -14, ask(&times, &[0; 4], &mut asked));
    assert_eq!(
        steps,
        Some(vec![PushStep {
            ordinal: 1,
            at: at_ms(20),
            committed: -14
        }])
    );
    assert!(asked.is_empty());
}

/// 送りが戻る塊を見たフレームは塊を 1 つずつ配置し直す（聞くのは最後の塊を除く全部を 1 度ずつ）。
/// 戻った塊も段に残る。
#[test]
fn a_backward_group_falls_back_to_each_group() {
    let times = group_times(8);
    let positions = [0, -14, -14, -14, -7, -28, -28, -28];
    let mut asked = Vec::new();
    let steps = push_steps(&times, 0..8, 0, -28, ask(&times, &positions, &mut asked)).expect("段");
    assert_eq!(steps, each_group(&times, &positions, 0));
    assert!(steps.iter().any(|s| s.ordinal == 4), "{steps:?}");
    asked.sort();
    assert_eq!(asked, (0..7).collect::<Vec<_>>());
}

/// 配置が答えを返さなければ段の表を作らない。送りの位置が動いていなければ聞かない。
#[test]
fn no_steps_without_layout_or_movement() {
    let times = group_times(4);
    assert_eq!(push_steps(&times, 0..4, 0, -14, |_| None), None);
    let mut asked = 0;
    let none = push_steps(&times, 0..4, -14, -14, |_| {
        asked += 1;
        Some(0)
    });
    assert_eq!((none, asked), (None, 0));
}

// ── 押し出しの許しと全部の放し（提示の道を通す・実 GPU） ──

/// 押し出された行が台帳に残り続ける長さ（台詞の間に薄れ切らない）。
const LONG_FADE: &str = "fade,5000";
const FRAME_MS: i64 = 5;
const TALK_END_MS: i64 = 1_000;

fn talk_model(scroll_out: Option<&str>) -> BalloonModel {
    geo_model().with_text_scroll_out_raw(scroll_out.map(str::to_string))
}

/// [`talk_runtime`] と同じ台詞を、提示の道を通せる世界（実 GPU）で `model` の普通のバルーンへ置いた台。
fn talk_rig(model: &BalloonModel) -> (World, TextLayerRuntime, PlaceKey, Entity) {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let talk = "あいうえおかきくけこ".repeat(8);
    let duration = ms(GLYPH_INTERVAL_MS * 80);
    rt.apply_cue(&cue_at("0", ms(5), CueCommand::Text(talk), duration));
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, TALK_IMAGE, TALK_IMAGE),
        ResolvedBalloonText::resolve(model, TALK_IMAGE),
    );
    (world, rt, balloon("0"), window)
}

fn present(rt: &mut TextLayerRuntime, world: &mut World, t: i64) {
    present_frame(rt, world, at_ms(t)).expect("提示");
}

/// 台帳の行の序数（描き手が無ければ空）。
fn ledger(rt: &mut TextLayerRuntime, place: &PlaceKey) -> Vec<usize> {
    rt.surfaces
        .get_mut(place)
        .map(|render| render.surface.lines_mut().fade_ordinals().collect())
        .unwrap_or_default()
}

fn committed(rt: &TextLayerRuntime, place: &PlaceKey) -> i32 {
    rt.surfaces[place].executor.scroll_state().committed
}

/// 提示の前に控える、そのフレームの許しと全部の放しの事実（提示の道と同じ値を読む）。描き手が無ければ `None`。
fn facts_before(rt: &TextLayerRuntime, place: &PlaceKey, now: TimePoint) -> Option<Facts> {
    let render = rt.surfaces.get(place)?;
    let resolved = &rt.layout_input[place];
    Some(Facts {
        length: resolved.scroll_out,
        previous: previous(render.frame_memo.as_ref(), resolved),
        visible: rt.state.place_state(place)?.reveal().visible(now),
        clears: rt.state.clears_at(place),
        manual: rt.scrolls.get(place).is_some_and(|s| s.is_manual()),
        cleared: render.executor.clear_requested(),
    })
}

/// 台帳に行が入るまで提示を進め、入ったフレームの時刻を返す。
fn present_until_pushed(rt: &mut TextLayerRuntime, world: &mut World, place: &PlaceKey) -> i64 {
    let mut t = 0;
    while ledger(rt, place).is_empty() {
        assert!(t <= TALK_END_MS, "台詞の間に押し出しが起きる");
        present(rt, world, t);
        t += FRAME_MS;
    }
    t - FRAME_MS
}

/// 自動の送りで字が増えて送りが進んだフレームだけ、押し出された行が台帳に入る（台帳は減らない）。
#[test]
fn only_auto_frames_that_advance_the_scroll_push_lines_into_the_fades() {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some(LONG_FADE)));
    let mut pushes = 0;
    let mut t = 0;
    while t <= TALK_END_MS {
        let facts = facts_before(&rt, &place, at_ms(t));
        let before = rt
            .surfaces
            .contains_key(&place)
            .then(|| (ledger(&mut rt, &place).len(), committed(&rt, &place)));
        present(&mut rt, &mut world, t);
        let after = (ledger(&mut rt, &place).len(), committed(&rt, &place));
        if let (Some(facts), Some(before)) = (facts, before) {
            assert!(after.0 >= before.0, "{t}ms: {before:?} → {after:?}");
            if after.0 > before.0 {
                pushes += 1;
                assert_ne!(after.1, before.1, "{t}ms: 送りが進んだフレーム");
                assert!(facts.permit().is_some(), "{t}ms: {facts:?}");
                assert!(!facts.drop_all(), "{t}ms: {facts:?}");
            }
        }
        t += FRAME_MS;
    }
    assert!(pushes >= 2, "押し出しが起きる台本: {pushes}");
}

/// 押し出しの判定へ渡す入力は、面に余白が在っても無くても同じ（面の大きさでなく文字の領域の大きさを渡す）。
#[test]
fn the_push_is_judged_by_the_text_region_whatever_the_margin() {
    let model = talk_model(Some(LONG_FADE));
    let (mut world, mut rt, place, _) = talk_rig(&model);
    let t = present_until_pushed(&mut rt, &mut world, &place);
    let judged = |margin: Margin| {
        let (mut world, mut rt, place, window) = talk_rig(&model);
        for t in (0..t).step_by(FRAME_MS as usize) {
            present(&mut rt, &mut world, t);
        }
        let now = at_ms(t);
        let render = rt.surfaces.get_mut(&place).expect("描き手");
        let region = render.surface.region_size();
        let slot = world.spawn_empty().id();
        let binding = TextSlotBinding::new(slot, window, 1.0, TALK_IMAGE, TALK_IMAGE);
        let area = TextArea {
            margin,
            ..TextArea::flat(region, (0.0, 0.0))
        };
        render.surface = TextSurface::attach(&mut world, &binding, &area).expect("付ける");
        let resolved = &rt.layout_input[&place];
        let contract = ScaleContract::new(1.0, None);
        let lines = arrange_lines(
            &rt.state,
            &mut rt.lookahead,
            &mut rt.cursor_warn,
            &place,
            resolved,
            &render.metrics,
            &mut render.break_memo,
            now,
        )
        .expect("配置");
        let window =
            LayoutEngine::visible_window_scaled(&lines, &resolved.region, resolved.mode, &contract);
        let previous = previous(render.frame_memo.as_ref(), resolved);
        prepare(
            &rt.state,
            &mut rt.lookahead,
            &mut rt.cursor_warn,
            render,
            &place,
            resolved,
            &contract,
            previous,
            rt.state
                .place_state(&place)
                .expect("状態")
                .reveal()
                .visible(now),
            rt.state.clears_at(&place),
            false,
            &window,
            now,
        );
        let frame = render.surface.lines().scroll_out().cloned();
        (frame.expect("押し出しの入力"), region)
    };
    let (flat, region) = judged(Margin::default());
    assert!(flat.push.is_some(), "前提: 押し出しの起きるフレーム");
    assert_eq!(flat.size, region);
    let (margined, _) = judged(Margin {
        left: 4,
        top: 60,
        right: 2,
        bottom: 60,
    });
    assert_eq!(margined, flat);
}

/// 手動の位置が在るフレームで台帳が空になり、字が増えて手動を捨てて自動へ戻るフレームでも、送りは進むが
/// 押し出された行を台帳に入れない。手動の位置を見ない形はそのフレームで許しを出す。
#[test]
fn manual_position_and_the_return_to_auto_issue_no_permit() {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some(LONG_FADE)));
    let t = present_until_pushed(&mut rt, &mut world, &place);
    assert_ne!(
        rt.scroll_manual_at(&place, ScrollDir::Older, 1),
        ScrollChange::Unchanged
    );
    let facts = facts_before(&rt, &place, at_ms(t)).expect("描き手");
    assert!(facts.manual && facts.drop_all(), "{facts:?}");
    present(&mut rt, &mut world, t);
    assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new());

    let manual_committed = committed(&rt, &place);
    let back = t + 2 * GLYPH_INTERVAL_MS as i64;
    let facts = facts_before(&rt, &place, at_ms(back)).expect("描き手");
    assert!(facts.manual, "{facts:?}");
    present(&mut rt, &mut world, back);
    assert!(!rt.scrolls[&place].is_manual(), "字が増えて自動へ戻った");
    assert_ne!(committed(&rt, &place), manual_committed, "送りが進んだ");
    assert_eq!(facts.permit(), None);
    assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new());

    let ignoring_manual = Facts {
        manual: false,
        ..facts
    };
    assert!(ignoring_manual.permit().is_some(), "{ignoring_manual:?}");
}

/// 定義（`validrect`・書体・書字方向）の替わりで置き直したフレームで台帳が空になり、許しは出ない。
/// 置き直しで消さない形（入力が同じとみなす形）は台帳を残す。
#[test]
fn a_relayout_drops_the_fades_and_issues_no_permit() {
    let changed = [
        balloon_model_of(
            Origin::new(Some(0), Some(0)),
            ValidRect::new(Some(2), None, Some(2), None),
            Font::new(None, None, FontColor::new(None, None, None)),
            None,
            None,
        ),
        balloon_model_of(
            Origin::new(Some(0), Some(0)),
            ValidRect::new(None, None, None, None),
            Font::new(None, Some(14), FontColor::new(None, None, None)),
            None,
            None,
        ),
        balloon_model_of(
            Origin::new(Some(0), Some(0)),
            ValidRect::new(None, None, None, None),
            Font::new(None, None, FontColor::new(None, None, None)),
            Some("vertical_rl"),
            None,
        ),
    ];
    for model in changed {
        let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some(LONG_FADE)));
        let t = present_until_pushed(&mut rt, &mut world, &place);
        let (slot, window) = (rt.routing[&place].slot, rt.routing[&place].window);
        rt.register_actor(
            ActorKey::from("0"),
            TextSlotBinding::new(slot, window, 1.0, TALK_IMAGE, TALK_IMAGE),
            ResolvedBalloonText::resolve(
                &model
                    .clone()
                    .with_text_scroll_out_raw(Some(LONG_FADE.into())),
                TALK_IMAGE,
            ),
        );
        let next = t + FRAME_MS;
        let facts = facts_before(&rt, &place, at_ms(next)).expect("描き手");
        present(&mut rt, &mut world, next);
        assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new(), "{model:?}");
        assert!(facts.drop_all() && facts.permit().is_none(), "{facts:?}");

        let kept = Facts {
            previous: facts.previous.map(|p| PreviousFrame {
                same_input: true,
                ..p
            }),
            ..facts
        };
        assert!(!kept.drop_all(), "{kept:?}");
    }
}

/// 拡大率の替わりは描き手ごと作り直すので、前のフレームの覚えも台帳も無く、作り直したフレームに台帳は空。
#[test]
fn a_scale_change_issues_no_permit() {
    let model = talk_model(Some(LONG_FADE));
    let (mut world, mut rt, place, _) = talk_rig(&model);
    let t = present_until_pushed(&mut rt, &mut world, &place);
    let (slot, window) = (rt.routing[&place].slot, rt.routing[&place].window);
    let scaled = TextSlotBinding::new(slot, window, 1.25, TALK_IMAGE, physical(TALK_IMAGE, 1.25));
    assert!(rt.refresh_actor_binding(&ActorKey::from("0"), scaled, &model));
    assert!(
        facts_before(&rt, &place, at_ms(t)).is_none(),
        "描き手を作り直す"
    );
    present(&mut rt, &mut world, t + 2 * GLYPH_INTERVAL_MS as i64);
    assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new());
}

/// 消去の後のフレームは台帳が空で、許しは出ない。
#[test]
fn a_clear_drops_the_fades_and_issues_no_permit() {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(Some(LONG_FADE)));
    let t = present_until_pushed(&mut rt, &mut world, &place);
    rt.apply_cue(&cue("0", ms(0), CueCommand::Clear));
    let next = t + FRAME_MS;
    let facts = facts_before(&rt, &place, at_ms(next)).expect("描き手");
    present(&mut rt, &mut world, next);
    assert!(facts.drop_all() && facts.permit().is_none(), "{facts:?}");
    assert_eq!(ledger(&mut rt, &place), Vec::<usize>::new());
}

/// 文節の折り返しで字が増えて送りが進んだフレームでは許しが出て、押し出された行が台帳に入る。
#[test]
fn a_word_wrap_reflow_that_advances_the_scroll_is_permitted() {
    let model = balloon_model_of(
        Origin::new(Some(0), Some(0)),
        ValidRect::new(None, None, None, None),
        Font::new(None, None, FontColor::new(None, None, None)),
        None,
        Some("1"),
    )
    .with_text_scroll_out_raw(Some(LONG_FADE.into()));
    let (mut world, mut rt, place, _) = talk_rig(&model);
    assert_eq!(rt.layout_input[&place].wrap, WrapMode::BudouxWordWrap);
    present_until_pushed(&mut rt, &mut world, &place);
    assert!(!ledger(&mut rt, &place).is_empty());
}

/// 台詞を最後まで提示した各フレームの（台帳の行の数, 行の記録・足し・消しの累計, 送りの節の子の数）。
fn presented_answers(scroll_out: Option<&str>) -> Vec<(usize, (u64, u64, u64), usize)> {
    let (mut world, mut rt, place, _) = talk_rig(&talk_model(scroll_out));
    let mut answers = Vec::new();
    let mut t = 0;
    while t <= TALK_END_MS {
        present(&mut rt, &mut world, t);
        let render = &rt.surfaces[&place];
        let children = world
            .get::<Children>(render.surface.scroll_node())
            .map_or(0, |c| c.len());
        let DrawStats {
            line_records,
            line_spawns,
            line_despawns,
            ..
        } = render.executor.stats();
        let stats = (line_records, line_spawns, line_despawns);
        answers.push((ledger(&mut rt, &place).len(), stats, children));
        t += FRAME_MS;
    }
    answers
}

/// `none`・キー無し・`fade,0` では入力を作らず、提示の答えが同じ。`fade,0` を有効と読む形（薄れる場所の答え）は違う。
#[test]
fn none_missing_and_zero_length_present_the_same_answer() {
    let missing = presented_answers(None);
    assert!(missing.iter().all(|&(fades, _, _)| fades == 0));
    assert_eq!(presented_answers(Some("none")), missing);
    assert_eq!(presented_answers(Some("fade,0")), missing);
    assert_ne!(presented_answers(Some("fade,300")), missing);
}

#[path = "actor_scroll_fade_wake_tests.rs"]
mod wake_tests;

#[path = "actor_scroll_fade_manual_tests.rs"]
mod manual_tests;
