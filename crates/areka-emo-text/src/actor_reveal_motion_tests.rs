//! 字の動きの結線のテスト。

use std::f32::consts::PI;

use areka_parsers::balloon::{BalloonModel, Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::World;
use dola::cue::OriginNotice;
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::Visual;

use super::super::box_sync_tests::SHELL_IMAGE;
use super::super::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, balloon_model};
use super::super::region_collapse_tests::{
    COLLAPSED_BALLOON, HEALTHY_BALLOON, IMAGE, model as parsed_model,
};
use super::super::test_support::{
    balloon, balloon_model_of, box_layout, box_name, com_world, cue, cue_at, emote, fake_resolver,
    geo_model, instant, physical, spawn_reserved_slot,
};
use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::fade::{gate_time, line_fades, slot_visible};
use super::margin::needs_margin;
use super::present_frame;
use crate::canvas::{ContentCanvas, ResidentContent};
use crate::layout::{FixedMetrics, PositionedLine};
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::{REVEAL_ARG, RevealMode, TEXT_COMMAND};
use crate::reveal_motion::{Motion, MotionKind};
use crate::state::TextLayerConfig;
use crate::viewbox::{GlyphPose, LineGlyphFade, PosedGlyph};

#[path = "actor_reveal_motion_margin_tests.rs"]
mod margin_tests;
#[path = "actor_reveal_motion_range_tests.rs"]
mod range_tests;

/// 既定の字の大きさ（[`balloon_model`] の書体）。
const SIZE: f32 = 20.0;

fn model(writing_mode: Option<&str>, reveal: &str) -> BalloonModel {
    balloon_model(writing_mode, None).with_text_reveal_raw(Some(reveal.into()))
}

/// 時刻 `now` の行の列と、行ごとの途中の字。
fn rows_at(
    rig: &Rig,
    place: &PlaceKey,
    now: TimePoint,
) -> (Vec<PositionedLine>, Vec<LineGlyphFade>) {
    let mut rt = rig.runtime.borrow_mut();
    rt.advance(now);
    rows_in(&mut rt, place, now)
}

/// 実行時にすでに届いた字だけで、[`rows_at`] と同じ答えを取る。
fn rows_in(
    rt: &mut TextLayerRuntime,
    place: &PlaceKey,
    now: TimePoint,
) -> (Vec<PositionedLine>, Vec<LineGlyphFade>) {
    let lines = rt
        .arrange_for_test(place, &FixedMetrics, now)
        .expect("配置の入力と状態のある場所");
    let state = rt.state().place_state(place).expect("届いた場所");
    let rows = line_fades(state, &rt.layout_input[place], now, &lines);
    (lines, rows)
}

/// `script` を 1 体のバルーンで流し、トークの頭から `t` 後の行の列と途中の字を取る。
fn play_at(
    model: &BalloonModel,
    script: &str,
    t: TimeSpan,
) -> (Vec<PositionedLine>, Vec<LineGlyphFade>) {
    let mut rig = Rig::new();
    rig.attach("0", model, NINE_WIDE);
    let mut talk = rig.play(script, ANCHOR, Delivery::Staged);
    talk.tick(t);
    rows_at(&rig, &balloon("0"), talk.at(t))
}

/// 「跳ねる」の経過の割合 `p` の上がり（画面の上が負）。
fn hop_dy(p: f32, size: f32) -> f32 {
    -0.15 * size * 4.0 * p * (1.0 - p)
}

/// 「揺れる」の経過の割合 `p` の傾き。
fn swing_tilt(p: f32) -> f32 {
    15.0 * (1.0 - p) * (4.0 * PI * p).sin()
}

#[track_caller]
fn near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "{actual} は {expected} でない"
    );
}

#[track_caller]
fn assert_hop(pose: GlyphPose, p: f32, size: f32) {
    near(pose.offset.0, 0.0);
    near(pose.offset.1, hop_dy(p, size));
    assert_eq!(pose.tilt, 0.0);
}

#[track_caller]
fn assert_swing(pose: GlyphPose, p: f32) {
    assert_eq!(pose.offset, (0.0, 0.0));
    near(pose.tilt, swing_tilt(p));
}

fn moving(rows: &[LineGlyphFade]) -> Vec<PosedGlyph> {
    rows.iter().flat_map(|row| row.moving.clone()).collect()
}

/// 現れる時刻のフレームで字が定位置に在り、次のフレームの姿は経過どおりで、字ごとに違う。
#[test]
fn each_glyph_is_there_at_its_reveal_time_and_posed_by_its_own_elapsed_time() {
    const FRAME: u32 = 16;
    let mut rig = Rig::new();
    rig.attach("0", &model(None, "hop,300"), NINE_WIDE);
    let mut talk = rig.play("\\0あいうえお", ANCHOR, Delivery::Staged);
    let place = balloon("0");
    for newest in 0..5u32 {
        for late in [0, FRAME] {
            let now = newest * 50 + late;
            talk.tick(ms(now));
            let (lines, rows) = rows_at(&rig, &place, talk.at(ms(now)));
            assert_eq!(lines[0].glyphs.len(), newest as usize + 1, "{now}ms の字");
            let glyphs = moving(&rows);
            assert_eq!(glyphs.len(), newest as usize + 1, "{now}ms の動いている字");
            for (i, glyph) in glyphs.iter().enumerate() {
                assert_eq!((glyph.glyph, glyph.opacity), (i as u32, 1.0));
                assert_hop(glyph.pose, (now - i as u32 * 50) as f32 / 300.0, SIZE);
            }
            let mut heights: Vec<f32> = glyphs.iter().map(|g| g.pose.offset.1).collect();
            heights.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            assert_eq!(heights.len(), glyphs.len(), "{now}ms で隣の字と違う姿");
        }
    }
}

const SHELL_WITH_SWINGING_BOX: &str = "\
balloon.a
{
size,100,50
text_reveal,swing,400
}
surface0
{
element1,balloon,a,10,20
}
";

/// スコープ 0 と 1 のバルーンが「跳ねる」、スコープ 0 の箱 a が「揺れる」の実行時と、箱とその装着先。
fn balloons_and_box() -> (Rig, PlaceKey, TextSlotBinding) {
    let mut rig = Rig::new();
    let layout = box_layout(SHELL_WITH_SWINGING_BOX);
    let (window, slot) = spawn_reserved_slot(&mut rig.world);
    rig.runtime.borrow_mut().set_box_layout(
        &mut rig.world,
        layout.clone(),
        fake_resolver(),
        vec![],
    );
    for actor in ["0", "1"] {
        rig.attach(actor, &model(None, "hop,400"), NINE_WIDE);
    }
    let shell = TextSlotBinding::new(slot, window, 1.0, physical(SHELL_IMAGE, 1.0), SHELL_IMAGE);
    let boxed = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(box_name(&layout, 0, "a")),
    };
    (rig, boxed, shell)
}

/// 3 つの場所に 1 字ずつ出す台本の、`now` での（バルーン 0・箱・バルーン 1）の姿。
fn poses_of_places(rig: &Rig, boxed: &PlaceKey, now: TimePoint) -> [GlyphPose; 3] {
    [balloon("0"), boxed.clone(), balloon("1")].map(|place| {
        let glyphs = moving(&rows_at(rig, &place, now).1);
        assert_eq!(glyphs.len(), 1, "{place:?} に動いている字が 1 つ");
        glyphs[0].pose
    })
}

/// バルーンと箱は自分の定義の動きに従い、台本の指示は全部の場所の字に効き、次の台本では定義へ戻る。
#[test]
fn places_follow_their_own_definition_and_a_directive_rules_all_of_them_for_one_talk() {
    let (mut rig, boxed, shell) = balloons_and_box();
    // 字は 0ms・50ms・100ms に現れる。
    let run = |rig: &mut Rig, script: &str, anchor| {
        let mut talk = rig.play(script, anchor, Delivery::Staged);
        for t in [0, 50, 100, 130] {
            talk.tick(ms(t));
            rig.runtime.borrow_mut().advance(talk.at(ms(t)));
        }
        // 箱は、字の届いた場所だけが同期で登録される。
        rig.runtime
            .borrow_mut()
            .sync_box_bindings(&mut rig.world, &[(ActorKey::from("0"), Some((shell, 0)))]);
        poses_of_places(rig, &boxed, talk.at(ms(130)))
    };
    let [p0, p1, p2] = [130.0, 80.0, 30.0].map(|elapsed| elapsed / 400.0);

    let own = run(&mut rig, "\\0\\s[-1]あ\\s[0]い\\1う", ANCHOR);
    assert_hop(own[0], p0, SIZE);
    assert_swing(own[1], p1);
    assert_hop(own[2], p2, SIZE);

    let directed = run(
        &mut rig,
        "\\0\\s[-1]\\![text,reveal,swing,800]あ\\s[0]い\\1う",
        at_ms(200_000),
    );
    for (pose, p) in directed.into_iter().zip([p0, p1, p2]) {
        assert_swing(pose, p / 2.0);
    }

    let next = run(&mut rig, "\\0\\s[-1]あ\\s[0]い\\1う", at_ms(300_000));
    assert_eq!(next, own, "次の台本では場所の定義へ戻る");
}

/// 横書きの中心は送りの幅の真ん中・行の下端から字の大きさの半分だけ上で、ずれは字の大きさに比例する。
#[test]
fn horizontal_center_hangs_from_the_line_bottom_by_half_of_each_glyph_size() {
    let (lines, rows) = play_at(&model(None, "hop,300"), "\\0あ\\f[height,40]いa", ms(120));
    let line = &lines[0];
    assert_eq!(line.rect.bottom - line.rect.top, 40.0, "前提: 行の丈");
    let glyphs = moving(&rows);
    for (glyph, (size, x, elapsed)) in
        glyphs
            .iter()
            .zip([(20.0, 10.0, 120.0), (40.0, 40.0, 70.0), (40.0, 70.0, 20.0)])
    {
        assert_eq!(glyph.pose.center, (x, line.rect.bottom - size / 2.0));
        assert_hop(glyph.pose, elapsed / 300.0, size);
    }
    assert_eq!(glyphs.len(), 3);
}

/// 縦書きの中心は、字の大きさによらず行の真ん中・送りの幅の真ん中。ずれの軸は画面の上のまま。
#[test]
fn vertical_center_is_the_middle_of_the_line_and_hop_still_goes_up() {
    for mode in ["vertical_rl", "vertical_lr"] {
        let (lines, rows) = play_at(
            &model(Some(mode), "hop,300"),
            "\\0あ\\f[height,40]い\\n\\f[height,20]う",
            ms(130),
        );
        let found: Vec<(f32, f32)> = moving(&rows).iter().map(|g| g.pose.center).collect();
        let middle = |line: usize| (lines[line].rect.left + lines[line].rect.right) / 2.0;
        assert_eq!(
            found,
            [(middle(0), 10.0), (middle(0), 40.0), (middle(1), 10.0)],
            "{mode}"
        );
        let first = rows[0].moving[0].pose;
        assert_hop(first, 130.0 / 300.0, 20.0);
        assert!(first.offset.1 < 0.0, "{mode}: 画面の上へ");
    }
}

/// 文字の領域が画像の左上から離れていても、中心は行を記録する座標（文字の領域の左上が原点）で、行の節の変形と行の中の字の真ん中の和に等しい。
#[test]
fn the_center_is_in_the_space_of_the_recorded_line_when_the_text_region_is_inset() {
    for mode in [None, Some("vertical_rl"), Some("vertical_lr")] {
        let model = balloon_model_of(
            Origin::new(Some(0), Some(0)),
            ValidRect::new(Some(50), None, Some(30), None),
            Font::new(None, Some(20), FontColor::new(None, None, None)),
            mode,
            None,
        )
        .with_text_reveal_raw(Some("swing,300".into()));
        let (lines, rows) = play_at(&model, "\\0あ\\f[height,40]い\\nう", ms(130));
        let resolved = ResolvedBalloonText::resolve(&model, NINE_WIDE);
        assert_eq!(
            (resolved.region.left(), resolved.region.top()),
            (30.0, 50.0),
            "前提: 文字の領域の左上"
        );
        let canvas = ContentCanvas::from_layout(&lines, &resolved.region, resolved.mode);
        let mut sizes = [20.0, 40.0, 40.0].into_iter();
        for row in &rows {
            let resident = &canvas.residents[row.line];
            let ResidentContent::GlyphRun(run) = &resident.content else {
                panic!("字の行: {resident:?}");
            };
            let (dx, dy) = resident.transform.offset();
            let rect = &lines[row.line].rect;
            assert_eq!((rect.left - dx, rect.top - dy), (30.0, 50.0), "{mode:?}");
            for g in &row.moving {
                let glyph = &run.glyphs[g.glyph as usize];
                let size: f32 = sizes.next().expect("動いている字は 3 つ");
                let inline = glyph.inline_pos + glyph.advance / 2.0;
                let local = match mode {
                    None => (inline, run.size.1 - size / 2.0),
                    Some(_) => (run.size.0 / 2.0, inline),
                };
                assert_eq!(g.pose.center, (dx + local.0, dy + local.1), "{mode:?}");
            }
        }
        assert_eq!(sizes.next(), None, "{mode:?}: 3 字とも動いている");
    }
}

/// 動いている字は濃さも姿の並びで持ち、動きが終わってまだ薄れている字だけが不透明度の組へ入る。
#[test]
fn a_moving_glyph_carries_its_opacity_and_never_joins_the_fade_groups() {
    let (_, rows) = play_at(&model(None, "fade,1000,hop,100"), "\\0あいう", ms(150));
    assert_eq!(rows.len(), 1);
    let faded: Vec<(usize, f32)> = rows[0].glyphs.clone();
    assert_eq!(
        faded,
        [(0, 0.15), (1, 0.1)],
        "動きが終わった字は薄れているだけ"
    );
    let [last] = rows[0].moving[..] else {
        panic!("動いている字は最後の 1 字: {rows:?}");
    };
    assert_eq!((last.glyph, last.opacity), (2, 0.05));
    assert_hop(last.pose, 0.5, SIZE);
}

/// 動きの終わった字は、どちらの並びにも無い。
#[test]
fn settled_glyphs_are_in_neither_list() {
    let (lines, rows) = play_at(&model(None, "swing,100"), "\\0あい", ms(150));
    assert_eq!(lines[0].glyphs.len(), 2);
    assert!(rows.is_empty(), "{rows:?}");
}

/// 配置の値が有限でない行の字は、動かさずに置く。
#[test]
fn a_glyph_without_a_finite_center_stays_at_home() {
    let mut rig = Rig::new();
    rig.attach("0", &model(None, "swing,100"), NINE_WIDE);
    let mut talk = rig.play("\\0あ", ANCHOR, Delivery::Staged);
    talk.tick(ms(40));
    let now = talk.at(ms(40));
    let mut lines = rig.lines(&balloon("0"), now);
    lines[0].rect.bottom = f32::INFINITY;
    let rt = rig.runtime.borrow();
    let state = rt.state().place_state(&balloon("0")).expect("届いた場所");
    let resolved: &ResolvedBalloonText = &rt.layout_input[&balloon("0")];
    let pose = moving(&line_fades(state, resolved, now, &lines))[0].pose;
    assert_eq!((pose.offset, pose.tilt), ((0.0, 0.0), 0.0));
    assert!(pose.center.0.is_finite() && pose.center.1.is_finite());
}

/// 時刻 `now` に届いている字と先渡しから、場所に余白が要るか。
fn margin_at(rig: &Rig, place: &PlaceKey, now: TimePoint) -> bool {
    let mut rt = rig.runtime.borrow_mut();
    rt.advance(now);
    needs_margin(
        rt.layout_input[place].reveal,
        &rt.lookahead,
        rt.state(),
        place,
    )
}

/// `script` を流し、`times` のそれぞれまで届けたときに、バルーン 0 に余白が要るか。
fn margins_over<const N: usize>(
    rig: &Rig,
    script: &str,
    anchor: TimePoint,
    delivery: Delivery,
    times: [u32; N],
) -> [bool; N] {
    let mut talk = rig.play(script, anchor, delivery);
    times.map(|t| {
        talk.tick(ms(t));
        margin_at(rig, &balloon("0"), talk.at(ms(t)))
    })
}

fn rig_with(reveal: &str) -> Rig {
    let mut rig = Rig::new();
    for actor in ["0", "1"] {
        rig.attach(actor, &model(None, reveal), NINE_WIDE);
    }
    rig
}

/// 場所の既定に動きが在れば、字が届く前から余白が要る。フェードだけの既定では要らない。
#[test]
fn a_default_motion_needs_the_margin_before_any_glyph() {
    for (reveal, expected) in [
        ("hop", true),
        ("fade,300,swing,300", true),
        ("fade", false),
        ("none", false),
    ] {
        assert_eq!(
            margin_at(&rig_with(reveal), &balloon("0"), ANCHOR),
            expected,
            "{reveal}"
        );
    }
}

/// 台本の途中からの動きでも、最初の字が届いた回に余白が要る。
#[test]
fn a_motion_later_in_the_segment_needs_the_margin_with_the_first_glyph() {
    for reveal in ["none", "fade"] {
        let rig = rig_with(reveal);
        let script = "\\0あ\\_w[500]\\![text,reveal,hop]い";
        assert_eq!(
            margins_over(&rig, script, ANCHOR, Delivery::Staged, [0, 100, 1000]),
            [true; 3],
            "{reveal}"
        );
    }
}

/// 動きの無い台詞・字に付かない動きの指示・ほかの場所の動きでは、余白は要らない。
#[test]
fn a_talk_without_moving_glyphs_in_the_place_needs_no_margin() {
    for script in [
        "\\0あ\\_w[500]い",
        "\\0あ\\![text,reveal,fade,300]\\_w[500]い",
        "\\0あ\\_w[500]い\\![text,reveal,hop]",
        "\\0あ\\1\\![text,reveal,hop]\\_w[500]い",
    ] {
        assert_eq!(
            margins_over(
                &rig_with("fade"),
                script,
                ANCHOR,
                Delivery::Staged,
                [0, 100, 1000]
            ),
            [false; 3],
            "{script}"
        );
    }
}

/// 余白が要るのは動きの在る区間だけで、消去の前後の区間とも、前の台本とも混ざらない。
#[test]
fn only_the_segment_with_a_motion_needs_the_margin() {
    let rig = rig_with("none");
    let moving_first = "\\0\\![text,reveal,hop]あ\\_w[500]\\c\\![text,reveal,none]い";
    let moving_last = "\\0あ\\_w[500]\\c\\![text,reveal,hop]あ";
    for (script, anchor, expected) in [
        (moving_first, 100_000, [true, false]),
        (moving_last, 200_000, [false, true]),
        ("\\0あ\\_w[500]い", 300_000, [false, false]),
    ] {
        assert_eq!(
            margins_over(&rig, script, at_ms(anchor), Delivery::Staged, [0, 1000]),
            expected,
            "{script}"
        );
    }
}

/// 先渡しの全文が無ければ、動く字が届いてから余白が要る。
#[test]
fn without_the_full_text_the_arrived_glyphs_decide() {
    for (script, expected) in [
        ("\\0あ\\_w[500]\\![text,reveal,hop]い", [false, true]),
        ("\\0あ\\_w[500]い", [false, false]),
    ] {
        let rig = rig_with("none");
        assert_eq!(
            margins_over(&rig, script, ANCHOR, Delivery::WithoutPreview, [0, 1000]),
            expected,
            "{script}"
        );
    }
}

/// 届いた字が全文と食い違えば、全文の動きでなく届いた字の動きで決まる。
#[test]
fn a_full_text_that_disagrees_with_the_arrived_glyphs_is_not_asked() {
    let rig = rig_with("none");
    let mut talk = rig.play(
        "\\0あ\\_w[500]\\![text,reveal,hop]い",
        ANCHOR,
        Delivery::Staged,
    );
    talk.tick(ms(0));
    let place = balloon("0");
    assert!(
        margin_at(&rig, &place, ANCHOR),
        "前提: 一致している間は全文で決まる"
    );
    rig.emit(instant("0", CueCommand::Text("ん".into())));
    assert!(!margin_at(&rig, &place, ANCHOR));
    talk.tick(ms(1000));
    assert!(margin_at(&rig, &place, talk.at(ms(1000))), "動く字が届いた");
}

/// 実 GPU の世界で提示するバルーンの字の大きさ（[`geo_model`] の既定）。
const PRESENTED_SIZE: f32 = 12.0;
const LENGTH_MS: u32 = 400;

/// 不透明のまま [`LENGTH_MS`] だけ動く現れ方。
fn opaque_motion(kind: MotionKind) -> RevealMode {
    RevealMode {
        fade: None,
        motion: Some(Motion {
            kind,
            length: ms(LENGTH_MS),
        }),
    }
}

/// 現れ方の既定が `reveal` の、字の届いていない普通のバルーンと、その差し込み口。
fn presented_balloon(reveal: RevealMode) -> (World, TextLayerRuntime, Entity) {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let mut resolved = ResolvedBalloonText::resolve(&geo_model(), (120, 60));
    resolved.reveal = reveal;
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, (120, 60), (120, 60)),
        resolved,
    );
    (world, rt, slot)
}

/// 時刻 `t` のフレームを提示し、その後に次のフレームを起こすかを返す。門の時刻も同じ答えであること。
#[track_caller]
fn wakes_after(rt: &mut TextLayerRuntime, world: &mut World, place: &PlaceKey, t: i64) -> bool {
    let now = at_ms(t);
    present_frame(rt, world, now).expect("提示");
    let wakes = rt.wants_next_frame(world, now);
    let gate = gate_time(rt, place, slot_visible(rt, world, place), now);
    assert_eq!(gate, wakes.then_some(now), "{t}ms の門の時刻");
    wakes
}

/// 面に残っている行の節の数。
fn line_nodes(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> usize {
    world
        .get::<Children>(rt.surfaces[place].surface.scroll_node())
        .map_or(0, |children| children.len())
}

fn line_records(rt: &TextLayerRuntime, place: &PlaceKey) -> u64 {
    rt.surfaces[place].executor.stats().line_records
}

/// 不透明な字でも、姿が 0 を通るフレームを含めて動きの間は毎フレーム起こし、落ち着いたフレームを 1 回描いた次から門で抜ける。
#[test]
fn an_opaque_motion_wakes_every_frame_even_where_its_pose_is_zero() {
    for kind in [MotionKind::Hop, MotionKind::Swing, MotionKind::Probe] {
        let (mut world, mut rt, _) = presented_balloon(opaque_motion(kind));
        rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
        let place = balloon("0");
        for t in [0, 10, 100, 200, 300, 399] {
            assert!(
                wakes_after(&mut rt, &mut world, &place, t),
                "{kind:?} {t}ms"
            );
            assert_eq!(rt.frame_gate_hits, 0, "{kind:?} {t}ms は門が開く");
            let glyphs = moving(&rows_in(&mut rt, &place, at_ms(t)).1);
            assert_eq!(glyphs.len(), 3, "{kind:?} {t}ms");
            for PosedGlyph { opacity, pose, .. } in glyphs {
                assert_eq!(opacity, 1.0);
                if t % 100 == 0 {
                    near(pose.offset.0, 0.0);
                    near(pose.tilt, 0.0);
                }
                if t == 0 || (t % 100 == 0 && kind == MotionKind::Swing) {
                    near(pose.offset.1, 0.0);
                }
            }
        }

        let before = line_records(&rt, &place);
        assert!(!wakes_after(&mut rt, &mut world, &place, 400), "{kind:?}");
        assert!(rows_in(&mut rt, &place, at_ms(400)).1.is_empty());
        assert_eq!(
            (rt.frame_gate_hits, line_records(&rt, &place)),
            (0, before + 1),
            "{kind:?} 落ち着いた行を 1 回描く"
        );
        for (t, hits) in [(410, 1), (420, 2)] {
            assert!(!wakes_after(&mut rt, &mut world, &place, t), "{kind:?}");
            assert_eq!(rt.frame_gate_hits, hits, "{kind:?} {t}ms");
        }
    }
}

/// 動いている間のフレームはどれも行を置き直すが、焼くのは字が足されたフレームだけ。落ち着いたフレームは今の道で 1 回描く。
#[test]
fn frames_that_only_pose_glyphs_place_the_line_without_baking_it() {
    for kind in [MotionKind::Hop, MotionKind::Swing, MotionKind::Probe] {
        let (mut world, mut rt, _) = presented_balloon(opaque_motion(kind));
        let place = balloon("0");
        rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
        let mut counts = |t| {
            present_frame(&mut rt, &mut world, at_ms(t)).expect("提示");
            (
                line_records(&rt, &place),
                rt.surfaces[&place].executor.fade_bakes(),
            )
        };
        for (i, t) in [0, 30, 110, 210, 330].into_iter().enumerate() {
            assert_eq!(counts(t), (i as u64 + 1, (1, 2)), "{kind:?} {t}ms");
        }
        assert_eq!(counts(i64::from(LENGTH_MS)), (6, (1, 2)), "{kind:?}");
    }
}

/// 動いている途中に消された字は、次のフレームで面から消え、起こさない。
#[test]
fn clearing_moving_glyphs_removes_them_at_once_and_wakes_nothing() {
    for command in [CueCommand::Clear, CueCommand::ClearAll] {
        let (mut world, mut rt, _) = presented_balloon(opaque_motion(MotionKind::Swing));
        rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
        let place = balloon("0");
        assert!(wakes_after(&mut rt, &mut world, &place, 90));
        assert_eq!(line_nodes(&rt, &world, &place), 1, "前提: 1 行");

        rt.apply_cue(&instant("0", command.clone()));
        assert!(
            !rt.wants_next_frame(&world, at_ms(90)),
            "{command:?} が届いた時点"
        );
        for t in [110, 120] {
            assert!(
                !wakes_after(&mut rt, &mut world, &place, t),
                "{command:?} {t}ms"
            );
            assert_eq!(line_nodes(&rt, &world, &place), 0, "{command:?} {t}ms");
        }
    }
}

/// 動いている途中で差し込み口が隠れたバルーンは起こさない。
#[test]
fn a_hidden_balloon_wakes_nothing_for_its_moving_glyphs() {
    let (mut world, mut rt, slot) = presented_balloon(opaque_motion(MotionKind::Hop));
    rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
    let place = balloon("0");
    assert!(wakes_after(&mut rt, &mut world, &place, 100));

    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = false;
    for t in [110, 200, 300] {
        assert!(!wakes_after(&mut rt, &mut world, &place, t), "{t}ms");
    }
}

/// 動いている途中で、箱を隠す印が立つか、箱の無い絵へ替わるか、シェルの差し込み口が隠れると起こさない。
#[test]
fn a_box_taken_off_the_screen_wakes_nothing_for_its_moving_glyphs() {
    type Close = fn(&mut World, &mut TextLayerRuntime, TextSlotBinding);
    fn sync(world: &mut World, rt: &mut TextLayerRuntime, shell: TextSlotBinding, picture: u32) {
        rt.sync_box_bindings(world, &[(ActorKey::from("0"), Some((shell, picture)))]);
    }
    let closings: [(&str, Close); 3] = [
        ("箱を隠す印", |world, rt, shell| {
            rt.hide_boxes(&ActorKey::from("0"));
            sync(world, rt, shell, 0);
        }),
        ("箱の無い絵", |world, rt, shell| {
            sync(world, rt, shell, 1)
        }),
        ("差し込み口", |world, _, shell| {
            world
                .get_mut::<Visual>(shell.slot)
                .expect("差し込み口")
                .is_visible = false;
        }),
    ];
    for (label, close) in closings {
        let (mut world, window, slot) = com_world();
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        let layout = box_layout(SHELL_WITH_SWINGING_BOX);
        rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
        rt.apply_cue(&emote("0", "0"));
        rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
        let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
        sync(&mut world, &mut rt, shell, 0);
        let boxed = PlaceKey {
            actor: ActorKey::from("0"),
            place: TextPlace::Box(box_name(&layout, 0, "a")),
        };
        assert!(
            wakes_after(&mut rt, &mut world, &boxed, 110),
            "前提: {label}"
        );

        close(&mut world, &mut rt, shell);
        for t in [120, 130] {
            assert!(
                !wakes_after(&mut rt, &mut world, &boxed, t),
                "{label} {t}ms"
            );
        }
    }
}

/// 動いている途中で文字の領域が潰れたバルーンは、差し込み口が見えていても起こさない。
#[test]
fn a_collapsed_region_wakes_nothing_for_its_moving_glyphs() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let attach = |rt: &mut TextLayerRuntime, region: &str| {
        rt.register_actor_binding(
            ActorKey::from("0"),
            TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
            &parsed_model(&format!("{region}text_reveal,hop,{LENGTH_MS}\n")),
        );
    };
    attach(&mut rt, HEALTHY_BALLOON);
    rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
    let place = balloon("0");
    assert!(wakes_after(&mut rt, &mut world, &place, 100));

    attach(&mut rt, COLLAPSED_BALLOON);
    for t in [110, 120] {
        assert!(!wakes_after(&mut rt, &mut world, &place, t), "{t}ms");
        let state = rt.state().place_state(&place).expect("届いた場所");
        assert!(
            state
                .reveal()
                .has_fading(at_ms(t), rt.layout_input[&place].reveal),
            "前提: 字は動いている途中"
        );
        assert_eq!(slot_visible(&rt, &world, &place), Some(true), "前提");
    }
}

/// 長く動く台詞の途中で次の台詞に切り替わると、前の字のためにも、指示の無い次の字のためにも起こさない。
#[test]
fn the_next_talk_wakes_nothing_for_the_motions_of_the_previous_one() {
    let (mut world, mut rt, _) = presented_balloon(RevealMode::default());
    let args = [REVEAL_ARG, "hop", "10000"].map(str::to_string).to_vec();
    rt.apply_cue(&instant(
        "0",
        CueCommand::command_carrier(TEXT_COMMAND, args),
    ));
    rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
    let place = balloon("0");
    assert!(wakes_after(&mut rt, &mut world, &place, 100));

    rt.apply_cue(&cue("0", ms(200), CueCommand::ClearAll));
    rt.apply_cue(&cue("0", ms(200), CueCommand::Text("い".into())));
    for t in [200, 210, 300] {
        assert!(!wakes_after(&mut rt, &mut world, &place, t), "{t}ms");
        let (lines, rows) = rows_in(&mut rt, &place, at_ms(t));
        assert_eq!((lines[0].glyphs.len(), rows.len()), (1, 0), "{t}ms");
    }
}

/// 動いている途中で台詞の起点が動くと、姿も起こしも、ずれた後の現れる時刻から決まる。
#[test]
fn a_moved_talk_origin_moves_the_pose_and_the_wake() {
    const REVEAL_AT: u32 = 250;
    const PREVIOUS: i64 = 1_000;
    // (起点の動き, その後の各フレームの時刻と、動いていれば現れてからの経過)。
    for (delta, frames) in [
        (
            1_000,
            [
                (270, None),
                (1_300, Some(50)),
                (1_640, Some(390)),
                (1_650, None),
            ],
        ),
        (
            -200,
            [(270, Some(220)), (440, Some(390)), (450, None), (640, None)],
        ),
    ] {
        let (mut world, mut rt, _) = presented_balloon(opaque_motion(MotionKind::Hop));
        let text = CueCommand::Text("あ".into());
        rt.apply_cue(&cue_at("0", ms(REVEAL_AT), text, TimeSpan::ZERO));
        let place = balloon("0");
        assert!(wakes_after(&mut rt, &mut world, &place, 260), "前提");

        rt.state.apply_origin_notice(&OriginNotice {
            effective_at: TimePoint::ZERO,
            origin: at_ms(PREVIOUS + delta),
            previous: Some(at_ms(PREVIOUS)),
        });
        for (t, elapsed) in frames {
            assert_eq!(
                wakes_after(&mut rt, &mut world, &place, t),
                elapsed.is_some(),
                "{delta}ms 動いた後の {t}ms"
            );
            let glyphs = moving(&rows_in(&mut rt, &place, at_ms(t)).1);
            assert_eq!(glyphs.len(), elapsed.iter().len());
            if let Some(elapsed) = elapsed {
                let p = elapsed as f32 / LENGTH_MS as f32;
                assert_hop(glyphs[0].pose, p, PRESENTED_SIZE);
            }
        }
    }
}

/// 届いた字を即座に落ち着かせると、次のフレームを描いて全部の字が定位置に不透明で在り、まだ現れていなかった字も現れた時点でそうなる。
#[test]
fn finishing_puts_every_arrived_glyph_at_home_on_the_next_frame() {
    let (mut world, mut rt, _) = presented_balloon(RevealMode {
        fade: Some(ms(LENGTH_MS)),
        ..opaque_motion(MotionKind::Probe)
    });
    // 字は 0ms・50ms・100ms に現れる。
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("あいう".into())));
    let place = balloon("0");
    assert!(wakes_after(&mut rt, &mut world, &place, 60));
    assert_eq!(moving(&rows_in(&mut rt, &place, at_ms(60)).1).len(), 2);

    rt.finish_fades();
    for (t, visible) in [(70, 2), (110, 3)] {
        let before = line_records(&rt, &place);
        assert!(!wakes_after(&mut rt, &mut world, &place, t), "{t}ms");
        assert_eq!(
            (rt.frame_gate_hits, line_records(&rt, &place)),
            (0, before + 1),
            "{t}ms のフレームで描く"
        );
        let (lines, rows) = rows_in(&mut rt, &place, at_ms(t));
        assert_eq!((lines[0].glyphs.len(), rows.len()), (visible, 0), "{t}ms");
    }
}
