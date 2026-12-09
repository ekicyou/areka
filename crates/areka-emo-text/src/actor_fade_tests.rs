//! 行ごとの字と不透明度の組・門・起こしのテスト。

use std::sync::Arc;

use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::prelude::World;
use dola::time::testing::{at_ms, ms};

use super::super::box_sync_tests::Fixture;
use super::super::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, budoux_model};
use super::super::test_support::{
    box_layout, cue, fake_resolver, geo_model, items_at, spawn_reserved_slot,
};
use super::super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use super::fade::line_fades;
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
            .map(|(ordinal, opacity)| (Arc::clone(&glyphs[ordinal]), opacity))
            .collect();
        let fades = line_fades(state, default, now, &lines);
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
    let fades = line_fades(state, rt.layout_input[&place].reveal, talk.at(end), &lines);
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
        let default = rt.layout_input[place].reveal;
        let state = rt.state().place_state(place).expect("届いた場所");
        line_fades(state, default, now, &lines)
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
