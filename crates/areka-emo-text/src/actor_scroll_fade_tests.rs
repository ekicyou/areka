//! 押し出された行の薄れの結線層のテスト

use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::prelude::World;
use dola::cue::OriginNotice;
use dola::time::testing::{at_ms, ms};
use dola::time::{TimePoint, TimeSpan};

use super::super::test_support::{
    balloon, box_layout, box_name, com_world, cue, cue_at, emote, fake_resolver, geo_model,
};
use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::scroll_fade::{position_at, push_steps, scroll_position};
use super::{BreakMemo, present_frame};
use crate::canvas::ContentCanvas;
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::layout::{FixedMetrics, LayoutEngine};
use crate::place::{PlaceKey, TextPlace};
use crate::region::{ImagePx, ScaleContract};
use crate::reveal_fade::RevealMode;
use crate::scroll_fade::{PushPermit, PushStep, push_cause, scroll_out_opacity};
use crate::state::TextLayerConfig;
use crate::viewbox::{LineSpec, collect_lines};

const BALLOON_FADE: RevealMode = RevealMode::Fade(dola::time::TimeSpan::from_millis(300));

/// 普通のバルーン（スコープ 1）が `fade,300`、箱 a（スコープ 0）が `none` の定義で、同じ台本を出した 2 つの場所の解いた値。
/// 返すのは（普通のバルーンの値, 箱の値, 箱の定義を普通のバルーンの定義で解いた値）。
fn resolved_per_place() -> (RevealMode, RevealMode, RevealMode) {
    let balloon_model = geo_model().with_text_scroll_out_raw(Some("fade,300".into()));
    let source = "balloon.a\n{\nsize,100,50\ntext_scroll_out,none\n}\nsurface0\n{\nelement1,balloon,a,10,20\n}\n";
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
    assert_eq!(box_value, RevealMode::Instant);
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
    assert_eq!(resolved.scroll_out, RevealMode::Instant);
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
        coarse.pushes.iter().any(|p| p.opacity < Some(1.0)),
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
    let positions: Vec<i32> = (0..32).map(|g| -14 * (g as i32 / 10)).collect();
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
