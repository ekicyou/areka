//! 行ごとの字と不透明度の組・門・起こしのテスト。

use std::sync::Arc;

use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::Visual;

use super::super::box_sync_tests::Fixture;
use super::super::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, budoux_model};
use super::super::region_collapse_tests::{COLLAPSED_BALLOON, IMAGE, model};
use super::super::test_support::{
    balloon, box_layout, box_name, choice_cue, com_world, cue, emote, fake_resolver, geo_model,
    instant, items_at, spawn_reserved_slot,
};
use super::super::{
    ChoiceHitRow, ResolvedBalloonText, ShownBox, TextLayerRuntime, TextSlotBinding,
};
use super::fade::{gate_time, line_fades, slot_visible};
use super::present_frame;
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::layout::{FixedMetrics, PositionedLine};
use crate::place::{PlaceKey, TextPlace};
use crate::state::{TextItem, TextLayerConfig};
use crate::viewbox::LineGlyphFade;

/// 届いた字の列（序数の順）。
fn glyph_texts(items: &[TextItem]) -> Vec<Arc<str>> {
    items
        .iter()
        .filter_map(|item| match item {
            TextItem::Glyph { text } => Some(Arc::clone(text)),
            _ => None,
        })
        .collect()
}

/// 行ごとの組が指す（字, 不透明度）の列。
fn pointed(fades: &[LineGlyphFade], lines: &[PositionedLine]) -> Vec<(Arc<str>, f32)> {
    fades
        .iter()
        .flat_map(|fade| {
            fade.glyphs.iter().map(|&(glyph, opacity)| {
                (Arc::clone(&lines[fade.line].glyphs[glyph].text), opacity)
            })
        })
        .collect()
}

/// `\_l`・印・改行・選択肢を文節の折り返しで流し、どの段階でも行ごとの組が指す字が、その序数の字と同じ。
#[test]
fn line_fades_point_at_the_glyph_of_each_ordinal() {
    const SCRIPT: &str = "\\0今日はとても良い天気ですね。明日も晴れるといいな\\_l[0,80]それでは\\![*]また\\n\\q[はい、また明日,yes]";
    let model = budoux_model().with_text_reveal_raw(Some("fade,100000".into()));
    let mut rig = Rig::new();
    rig.attach("0", &model, NINE_WIDE);
    let mut talk = rig.play(SCRIPT, ANCHOR, Delivery::Staged);
    let place = PlaceKey::balloon(&ActorKey::from("0"));

    let mut last = None;
    for t in talk.times.clone() {
        talk.tick(t);
        let now = talk.at(t);
        let lines = rig.lines(&place, now);
        let rt = rig.runtime.borrow();
        let default = rt.layout_input[&place].reveal;
        let state = rt.state().place_state(&place).expect("届いた場所");
        let glyphs = glyph_texts(state.items());
        let expected: Vec<(Arc<str>, f32)> = state
            .reveal()
            .fading(now, default)
            .map(|g| (Arc::clone(&glyphs[g.ordinal]), g.opacity))
            .collect();
        let fades = line_fades(state, &rt.layout_input[&place], now, &lines);
        assert_eq!(pointed(&fades, &lines), expected, "時刻 {t:?}");
        assert!(
            fades.windows(2).all(|w| w[0].line < w[1].line),
            "行は 1 つずつ昇順"
        );
        last = Some((lines.len(), expected, state.reveal().visible(now)));
    }
    let (rows, expected, visible) = last.expect("段階がある");
    assert!(rows >= 3, "折り返しと `\\_l` と改行で 3 行以上: {rows}");
    assert_eq!(
        expected.len(),
        visible,
        "長いフェードでは見えている字が全部薄れている途中"
    );
    let texts: String = expected.iter().map(|(text, _)| &**text).collect();
    assert!(texts.contains('\u{FFFC}'), "印の字も同じ列に乗る: {texts}");
    assert!(
        texts.ends_with("はい、また明日"),
        "選択肢の字も同じ列に乗る: {texts}"
    );
}

/// 表示しない空白（空文字の字）は薄れる字にも動く字にも入らず、後ろの字の番号はずれない。
#[test]
fn undisplayed_spaces_are_neither_fading_nor_moving() {
    for (reveal, moves) in [("fade,100000", false), ("swing,100000", true)] {
        let model = budoux_model().with_text_reveal_raw(Some(reveal.into()));
        let mut rig = Rig::new();
        rig.attach("0", &model, NINE_WIDE);
        let mut talk = rig.play("\\0あ い \\nう \\n \\nえ", ANCHOR, Delivery::Staged);
        let place = PlaceKey::balloon(&ActorKey::from("0"));
        for t in talk.times.clone() {
            talk.tick(t);
        }
        let now = talk.at(*talk.times.last().expect("時刻がある"));
        let mut lines = rig.lines(&place, now);
        for glyph in lines.iter_mut().flat_map(|line| &mut line.glyphs) {
            if &*glyph.text == " " {
                (glyph.text, glyph.advance) = ("".into(), 0.0);
            }
        }
        let rt = rig.runtime.borrow();
        let state = rt.state().place_state(&place).expect("届いた場所");
        let got: Vec<(usize, Vec<usize>)> =
            line_fades(state, &rt.layout_input[&place], now, &lines)
                .iter()
                .map(|fade| {
                    let glyphs = fade
                        .glyphs
                        .iter()
                        .map(|&(glyph, _)| glyph)
                        .collect::<Vec<_>>();
                    let moving = fade
                        .moving
                        .iter()
                        .map(|g| g.glyph as usize)
                        .collect::<Vec<_>>();
                    let (seen, other) = if moves {
                        (moving, glyphs)
                    } else {
                        (glyphs, moving)
                    };
                    assert!(other.is_empty(), "{reveal}: {other:?}");
                    (fade.line, seen)
                })
                .collect();
        assert_eq!(
            got,
            [(0, vec![0, 2]), (1, vec![0]), (3, vec![0])],
            "{reveal}"
        );
    }
}

/// 薄れている途中の字が無ければ空。
#[test]
fn line_fades_are_empty_without_fading_glyphs() {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), NINE_WIDE);
    let mut talk = rig.play("\\0あいう", ANCHOR, Delivery::Staged);
    let place = PlaceKey::balloon(&ActorKey::from("0"));
    let end = *talk.times.last().expect("時刻がある");
    talk.tick(end);
    let lines = rig.lines(&place, talk.at(end));
    let rt = rig.runtime.borrow();
    let state = rt.state().place_state(&place).expect("届いた場所");
    let fades = line_fades(state, &rt.layout_input[&place], talk.at(end), &lines);
    assert!(fades.is_empty() && fades.capacity() == 0);
}

const SHELL_WITH_INSTANT_BOX: &str = "\
balloon.a
{
size,100,50
text_reveal,none
}
surface0
{
element1,balloon,a,10,20
}
";

/// 普通のバルーンが `fade`・箱が `none` の定義で、同じ台本の字が場所ごとに別の現れ方になる。
#[test]
fn each_place_follows_its_own_definition() {
    let mut world = World::new();
    let (window, slot) = spawn_reserved_slot(&mut world);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = box_layout(SHELL_WITH_INSTANT_BOX);
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    let image = (200u32, 100u32);
    let balloon_slot = world.spawn_empty().id();
    let balloon_window = world.spawn_empty().id();
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(balloon_slot, balloon_window, 1.0, image, image),
        ResolvedBalloonText::resolve(
            &geo_model().with_text_reveal_raw(Some("fade".into())),
            image,
        ),
    );
    let mut f = Fixture {
        world,
        rt,
        layout,
        window,
        slot,
        picture: None,
    };
    f.rt.apply_cue(&cue("0", ms(0), CueCommand::Text("あいう".into())));
    f.show("0");
    f.rt.apply_cue(&cue("0", ms(0), CueCommand::Text("あいう".into())));
    f.sync(Some(1.0));

    let balloon = PlaceKey::balloon(&ActorKey::from("0"));
    let boxed = f.key(0, "a");
    for place in [&balloon, &boxed] {
        assert_eq!(
            items_at(&f.rt, "0", place.place.clone()).len(),
            3,
            "{place:?} に 3 字"
        );
    }
    assert!(matches!(boxed.place, TextPlace::Box(_)));

    let now = at_ms(120);
    let fading_glyphs = |rt: &mut TextLayerRuntime, place: &PlaceKey| -> usize {
        let lines = rt
            .arrange_for_test(place, &FixedMetrics, now)
            .expect("配置の入力と状態のある場所");
        let state = rt.state().place_state(place).expect("届いた場所");
        line_fades(state, &rt.layout_input[place], now, &lines)
            .iter()
            .map(|fade| fade.glyphs.len())
            .sum()
    };
    assert_eq!(
        fading_glyphs(&mut f.rt, &balloon),
        3,
        "普通のバルーンは fade"
    );
    assert_eq!(fading_glyphs(&mut f.rt, &boxed), 0, "箱は none");
}

/// その場所の門の鍵の時刻（提示と同じ差し込み口の見えを渡す）。
fn gate_at(
    rt: &TextLayerRuntime,
    world: &World,
    place: &PlaceKey,
    now: TimePoint,
) -> Option<TimePoint> {
    gate_time(rt, place, slot_visible(rt, world, place), now)
}

/// 普通のバルーンに 3 字を一度に出し、長さ 100ms で薄れさせる実行時（実 GPU）。返り値の 3 つ目は差し込み口。
fn fading_balloon() -> (World, TextLayerRuntime, Entity) {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, (120, 60), (120, 60)),
        ResolvedBalloonText::resolve(
            &geo_model().with_text_reveal_raw(Some("fade,100".into())),
            (120, 60),
        ),
    );
    rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
    (world, rt, slot)
}

/// 薄れている間は毎フレーム提示し、薄れ切ったフレームを 1 回提示した次のフレームから門で抜ける。
#[test]
fn the_gate_stays_open_while_glyphs_fade_and_closes_after_one_settled_frame() {
    let (mut world, mut rt, _) = fading_balloon();
    let place = balloon("0");
    for (t, fading, hits) in [
        (10, true, 0),
        (20, true, 0),
        (60, true, 0),
        (100, false, 0),
        (110, false, 1),
        (120, false, 2),
    ] {
        let now = at_ms(t);
        present_frame(&mut rt, &mut world, now).expect("提示");
        assert_eq!(rt.frame_gate_hits, hits, "{t}ms で門で抜けた数");
        assert_eq!(
            gate_at(&rt, &world, &place, now),
            fading.then_some(now),
            "{t}ms の門の時刻"
        );
        assert_eq!(rt.wants_next_frame(&world, now), fading, "{t}ms の起こし");
    }
}

/// 隠れた差し込み口の場所は、字が薄れている途中でも数えない。
#[test]
fn a_hidden_slot_is_not_counted_while_glyphs_fade() {
    let (mut world, mut rt, slot) = fading_balloon();
    let place = balloon("0");
    present_frame(&mut rt, &mut world, at_ms(10)).expect("提示");
    assert!(
        rt.wants_next_frame(&world, at_ms(20)),
        "前提: 見えている間は起こす"
    );

    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = false;
    present_frame(&mut rt, &mut world, at_ms(20)).expect("隠した後の提示");
    assert_eq!(gate_at(&rt, &world, &place, at_ms(30)), None);
    assert!(!rt.wants_next_frame(&world, at_ms(30)));
}

/// 描画範囲の潰れた場所（描き手を持たない）は、差し込み口が見えていて字が薄れている途中でも数えない。
#[test]
fn a_place_without_a_renderer_is_not_counted_while_glyphs_fade() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&instant("0", CueCommand::Text("あいう".into())));
    rt.register_actor_binding(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        &model(&format!("{COLLAPSED_BALLOON}text_reveal,fade,100\n")),
    );
    present_frame(&mut rt, &mut world, at_ms(10)).expect("潰れた場所があっても提示は Ok");
    let place = balloon("0");
    let now = at_ms(20);
    assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を持たない");
    assert_eq!(
        slot_visible(&rt, &world, &place),
        Some(true),
        "前提: 差し込み口は見えている"
    );
    let default = rt.layout_input[&place].reveal;
    assert!(
        rt.state()
            .place_state(&place)
            .expect("届いた場所")
            .reveal()
            .has_fading(now, default),
        "前提: 字は薄れている途中"
    );
    assert_eq!(gate_at(&rt, &world, &place, now), None);
    assert!(!rt.wants_next_frame(&world, now));
}

/// 箱 a（サーフェス 0・(10,20)・100×50）の定義に現れ方の行 `reveal` を足した束。
fn shell(reveal: &str) -> String {
    format!(
        "balloon.a\n{{\nsize,100,50\n{reveal}\n}}\nsurface0\n{{\nelement1,balloon,a,10,20\n}}\n"
    )
}

/// スコープ 0 は箱 a へ、スコープ 1 は同じ定義を普通のバルーンとして、同じ台本（地の文と選択肢）を出す。
fn twin(reveal: &str) -> (World, TextLayerRuntime, PlaceKey) {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let layout = box_layout(&shell(reveal));
    rt.set_box_layout(&mut world, layout.clone(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    for scope in ["0", "1"] {
        rt.apply_cue(&cue(scope, ms(0), CueCommand::Text("あいう".into())));
        rt.apply_cue(&choice_cue(scope, ms(300), "OnYes", "はい", &["r0"]));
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
            &def.model,
            def.size,
            DEFAULT_BALLOON_BACKGROUND,
        ),
    );
    let boxed = PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(name),
    };
    (world, rt, boxed)
}

/// 1 フレームの数え: 見えている字の数・箱の見えている字の数・当たりの写し（普通のバルーン・箱）・箱の写し。
type Counts = (
    usize,
    usize,
    Vec<ChoiceHitRow>,
    Vec<ChoiceHitRow>,
    Vec<ShownBox>,
);

fn counts(rt: &TextLayerRuntime, boxed: &PlaceKey, now: TimePoint) -> Counts {
    let balloon = balloon("1");
    (
        rt.state().visible_glyphs(&ActorKey::from("1"), now),
        rt.state()
            .place_state(boxed)
            .map_or(0, |s| s.reveal().visible(now)),
        rt.choice_hit_rows_at(&balloon).to_vec(),
        rt.choice_hit_rows_at(boxed).to_vec(),
        rt.shown_boxes(&ActorKey::from("0")).to_vec(),
    )
}

/// 同じ台本・同じ時刻で、フェードの有無によらず見えている字の数・箱の見えている字の数・当たりの写しが同じ。
/// 薄れている途中の選択肢の行も当たりの写しにある。
#[test]
fn fading_does_not_change_visible_counts_or_choice_hits() {
    let (mut fade_world, mut faded, fade_box) = twin("text_reveal,fade,400");
    let (mut plain_world, mut plain, plain_box) = twin("text_reveal,none");
    let balloon = balloon("1");
    let mut fading_choice_hit = false;
    for t in (0..=1000).step_by(50) {
        let now = at_ms(t);
        present_frame(&mut faded, &mut fade_world, now).expect("フェードありの提示");
        present_frame(&mut plain, &mut plain_world, now).expect("フェードなしの提示");
        let answer = counts(&faded, &fade_box, now);
        assert_eq!(answer, counts(&plain, &plain_box, now), "{t}ms");
        let state = faded.state().place_state(&balloon).expect("届いた場所");
        let default = faded.layout_input[&balloon].reveal;
        // 地の文の 3 字の後の序数が選択肢の字。
        let choice_fading = state.reveal().fading(now, default).any(|g| g.ordinal >= 3);
        fading_choice_hit |= choice_fading && !answer.2.is_empty();
    }
    assert!(
        fading_choice_hit,
        "薄れている途中の選択肢の行が当たりの写しにある"
    );
}

/// その場所の（行の記録の回数, 配置の作り直しの回数, 残りの絵を焼いた回数, 字の絵を焼いた枚数）の累計。
fn draw_counts(rt: &TextLayerRuntime, place: &PlaceKey) -> (u64, u32, usize, usize) {
    let render = &rt.surfaces[place];
    let (rest, glyph) = render.executor.fade_bakes();
    (
        render.executor.stats().line_records,
        render.frame_rebuilds,
        rest,
        glyph,
    )
}

/// キーも指示も無い台本では、行の記録と配置の作り直しは字が足されたフレームだけで、焼き分けは 1 度も無い。
#[test]
fn the_default_path_records_only_on_frames_that_add_glyphs_and_never_splits() {
    let (mut world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, (120, 60), (120, 60)),
        ResolvedBalloonText::resolve(&geo_model(), (120, 60)),
    );
    // 1 字 50ms: 0ms・50ms・100ms に 1 字ずつ足される。
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("アヒル".into())));
    let place = balloon("0");
    for t in [0, 20, 60, 80, 110, 300, 600] {
        present_frame(&mut rt, &mut world, at_ms(t)).expect("提示");
    }
    assert_eq!(draw_counts(&rt, &place), (3, 3, 0, 0));
}

/// 薄れている途中のフレームは字の絵を焼いて置き、薄れ切ったフレームで今の道の記録 1 回へ戻る。
#[test]
fn a_fading_glyph_is_drawn_and_the_settled_frame_returns_to_the_default_path() {
    let (mut world, mut rt, _) = fading_balloon();
    let place = balloon("0");
    present_frame(&mut rt, &mut world, at_ms(10)).expect("提示");
    let fading = draw_counts(&rt, &place);
    assert_eq!(
        (fading.2, fading.3),
        (1, 1),
        "3 字は同じ不透明度の 1 組: 残りの絵 1・字の絵 1"
    );

    present_frame(&mut rt, &mut world, at_ms(60)).expect("提示");
    let opacity_only = draw_counts(&rt, &place);
    assert_eq!(
        (opacity_only.2, opacity_only.3),
        (fading.2, fading.3),
        "不透明度だけのフレームは焼かない"
    );

    present_frame(&mut rt, &mut world, at_ms(100)).expect("提示");
    let settled = draw_counts(&rt, &place);
    assert_eq!(
        (settled.0, settled.2, settled.3),
        (opacity_only.0 + 1, fading.2, fading.3),
        "薄れ切ったフレームは今の道の記録 1 回で、焼かない"
    );
}
