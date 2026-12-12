//! 字の動きの結線のテスト。

use std::f32::consts::PI;

use areka_parsers::balloon::BalloonModel;
use areka_sakura::contract::ActorKey;
use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};

use super::super::box_sync_tests::SHELL_IMAGE;
use super::super::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, balloon_model};
use super::super::test_support::{
    balloon, box_layout, box_name, fake_resolver, physical, spawn_reserved_slot,
};
use super::super::{ResolvedBalloonText, TextSlotBinding};
use super::fade::line_fades;
use crate::layout::PositionedLine;
use crate::place::{PlaceKey, TextPlace};
use crate::viewbox::{GlyphPose, LineGlyphFade, PosedGlyph};

/// 既定の字の大きさ（[`balloon_model`] の書体）。
const SIZE: f32 = 20.0;

fn model(writing_mode: Option<&str>, reveal: &str) -> BalloonModel {
    balloon_model(writing_mode, None).with_text_reveal_raw(Some(reveal.into()))
}

/// 時刻 `now` の行の列と、行ごとの途中の字。
fn rows_at(
    rig: &Rig,
    place: &PlaceKey,
    now: dola::TimePoint,
) -> (Vec<PositionedLine>, Vec<LineGlyphFade>) {
    let lines = rig.lines(place, now);
    let rt = rig.runtime.borrow();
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
    -0.3 * size * 4.0 * p * (1.0 - p)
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
fn poses_of_places(rig: &Rig, boxed: &PlaceKey, now: dola::TimePoint) -> [GlyphPose; 3] {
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
