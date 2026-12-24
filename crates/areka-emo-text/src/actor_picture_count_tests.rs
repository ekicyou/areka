//! 字の絵を作る回数と描き直す回数、場所ごとの絵の取っ手の寿命の検査。

use std::rc::Rc;

use areka_sakura::contract::{ActorKey, CueCommand, FONT_TAG_CARRIER};
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{With, World};
use dola::TimePoint;
use dola::time::testing::at_ms;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::box_sync_tests::{SHELL_IMAGE, layout};
use super::test_support::{
    balloon, box_layout, com_world, emote, fake_resolver, first_box_key, geo_model, insert_gpu,
    instant, physical, spawn_reserved_slot, text,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::PlaceKey;
use crate::state::TextLayerConfig;
use crate::viewbox_draw::nodes::LinePictures;
use crate::viewbox_draw::{FAIL_RECORDING, LayerPictures};

const DONE: TimePoint = TimePoint::MAX;
const IMAGE: (u32, u32) = (120, 60);

/// `actors` の普通のバルーンに字を描いた文字の層。
fn balloons(world: &mut World, actors: &[(&str, (Entity, Entity))]) -> TextLayerRuntime {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    for (actor, (window, slot)) in actors {
        rt.apply_cue(&text(actor, "あ"));
        let binding = TextSlotBinding::new(*slot, *window, 1.0, IMAGE, IMAGE);
        rt.register_actor_binding(ActorKey::from(*actor), binding, &geo_model());
    }
    present_frame(&mut rt, world, DONE).expect("提示");
    rt
}

/// 場所の取っ手へ 1 件を覚えさせ、写しを返す（描き手のほかにも持ち手が残る形）。
fn filled(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> Rc<LayerPictures> {
    let layer = Rc::clone(&rt.place_pictures[place].layer);
    layer.remember_sample(world.resource::<GraphicsCore>());
    assert_eq!(layer.count(), 1, "前提: 覚えが 1 件");
    layer
}

/// 場所の描き手と表が、どちらも `layer` を持つか。
fn uses(rt: &TextLayerRuntime, place: &PlaceKey, layer: &Rc<LayerPictures>) -> bool {
    Rc::ptr_eq(&rt.place_pictures[place].layer, layer)
        && Rc::ptr_eq(rt.surfaces[place].executor.pictures(), layer)
}

/// 箱に字を描き、`shell` の絵 0 に登録した文字の層。
fn boxed(world: &mut World, shell: TextSlotBinding) -> (TextLayerRuntime, PlaceKey) {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_box_layout(world, layout(), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&text("0", "あ"));
    show(&mut rt, world, shell);
    let place = first_box_key(&rt);
    (rt, place)
}

fn show(rt: &mut TextLayerRuntime, world: &mut World, shell: TextSlotBinding) {
    rt.sync_box_bindings(world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    present_frame(rt, world, DONE).expect("提示");
}

#[test]
fn a_talk_boundary_that_discards_the_box_painter_keeps_its_pictures() {
    let (mut world, window, slot) = com_world();
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    let (mut rt, place) = boxed(&mut world, shell);
    let layer = filled(&rt, &world, &place);

    rt.apply_cue(&instant("0", CueCommand::ClearAll));
    show(&mut rt, &mut world, shell);
    assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
    assert_eq!(layer.count(), 1);

    rt.apply_cue(&text("0", "い"));
    show(&mut rt, &mut world, shell);
    assert!(uses(&rt, &place, &layer), "作り直した描き手も同じ取っ手");
    assert_eq!(layer.count(), 1);
}

#[test]
fn a_scale_or_color_space_change_keeps_the_glyphs_and_drops_the_pool() {
    let (mut world, window, slot) = com_world();
    let mut rt = balloons(&mut world, &[("0", (window, slot))]);
    let place = balloon("0");
    let layer = filled(&rt, &world, &place);

    for compose in [ComposeMode::U8, ComposeMode::F16] {
        let mut scaled = TextSlotBinding::new(slot, window, 1.25, physical(IMAGE, 1.25), IMAGE);
        scaled.compose = compose;
        let pooled = layer.pool_sample(world.resource::<GraphicsCore>());
        assert!(rt.refresh_actor_binding(&place.actor, scaled, &geo_model()));
        assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
        present_frame(&mut rt, &mut world, DONE).expect("提示");

        assert!(uses(&rt, &place, &layer), "作り直した描き手も同じ取っ手");
        assert_eq!(layer.count(), 1);
        assert_eq!(pooled.strong_count(), 0, "{compose:?} の前の控え");
    }
}

#[test]
fn a_new_device_clears_every_place_of_the_layer_that_saw_it() {
    let (mut world, window, slot) = com_world();
    let (second, third) = (
        spawn_reserved_slot(&mut world),
        spawn_reserved_slot(&mut world),
    );
    let mut rt = balloons(&mut world, &[("0", (window, slot)), ("1", second)]);
    let mut later = balloons(&mut world, &[("0", third)]);
    let places = [balloon("0"), balloon("1")];
    let layers = places.each_ref().map(|place| filled(&rt, &world, place));
    let other = filled(&later, &world, &places[0]);
    for layer in &layers {
        assert!(layer.shares_store(&other), "World の置き場は 1 つ");
    }

    insert_gpu(&mut world);
    present_frame(&mut rt, &mut world, DONE).expect("新しい装置の提示");
    for (place, layer) in places.iter().zip(&layers) {
        assert_eq!(layer.count(), 0, "{place:?}");
        assert!(!uses(&rt, place, layer), "{place:?} は新しい取っ手");
    }
    assert_eq!(other.count(), 1, "まだ装置の替わりを見ていない文字の層");

    present_frame(&mut later, &mut world, DONE).expect("新しい装置の提示");
    assert_eq!(other.count(), 0);
}

#[test]
fn forgetting_an_actor_clears_only_its_pictures_even_while_a_retired_painter_lives() {
    let (mut world, window, slot) = com_world();
    let second = spawn_reserved_slot(&mut world);
    let mut rt = balloons(&mut world, &[("0", (window, slot)), ("1", second)]);
    let (gone, kept) = (balloon("0"), balloon("1"));
    let (gone_layer, kept_layer) = (filled(&rt, &world, &gone), filled(&rt, &world, &kept));
    let scaled = TextSlotBinding::new(slot, window, 1.25, physical(IMAGE, 1.25), IMAGE);
    assert!(rt.refresh_actor_binding(&gone.actor, scaled, &geo_model()));

    rt.forget_actor(&mut world, &gone.actor);
    assert_eq!(rt.retired_renders.len(), 1, "前提: 退役の描き手が残る");
    assert_eq!(gone_layer.count(), 0);
    assert!(!rt.place_pictures.contains_key(&gone));
    assert!(uses(&rt, &kept, &kept_layer));
    assert_eq!(kept_layer.count(), 1);
}

#[test]
fn new_box_definitions_clear_the_boxes_and_keep_the_balloon() {
    let (mut world, window, slot) = com_world();
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    let (mut rt, boxed) = boxed(&mut world, shell);
    let (window, slot) = spawn_reserved_slot(&mut world);
    rt.apply_cue(&text("1", "あ"));
    let binding = TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE);
    rt.register_actor_binding(ActorKey::from("1"), binding, &geo_model());
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    let kept = balloon("1");
    let (box_layer, kept_layer) = (filled(&rt, &world, &boxed), filled(&rt, &world, &kept));

    // 描き手が先に捨てられていても、箱の場所の全部を外す。
    rt.apply_cue(&instant("0", CueCommand::Clear));
    show(&mut rt, &mut world, shell);
    assert!(!rt.surfaces.contains_key(&boxed), "前提: 描き手を捨てた");
    assert_eq!(box_layer.count(), 1);

    rt.set_box_layout(&mut world, layout(), fake_resolver(), vec![]);
    assert_eq!(box_layer.count(), 0);
    assert!(!rt.place_pictures.contains_key(&boxed));
    assert!(uses(&rt, &kept, &kept_layer));
    assert_eq!(kept_layer.count(), 1);
}

#[test]
fn a_failed_frame_clears_only_the_place_that_failed() {
    let (mut world, window, slot) = com_world();
    let second = spawn_reserved_slot(&mut world);
    let mut rt = balloons(&mut world, &[("0", (window, slot)), ("1", second)]);
    let (failed, drawn) = (balloon("0"), balloon("1"));
    let layers = [&failed, &drawn].map(|place| filled(&rt, &world, place));
    let underline = |on: &str| {
        CueCommand::command_carrier(FONT_TAG_CARRIER, vec!["underline".into(), on.into()])
    };
    rt.apply_cue(&instant("0", underline("1")));
    rt.apply_cue(&instant("0", CueCommand::Text("い".into())));
    rt.apply_cue(&instant("1", CueCommand::Text("い".into())));

    let core = world.resource::<GraphicsCore>();
    let pooled = layers.each_ref().map(|layer| layer.pool_sample(core));
    FAIL_RECORDING.set(true);
    let result = present_frame(&mut rt, &mut world, DONE);
    FAIL_RECORDING.set(false);
    assert!(result.is_err(), "前提: 描く途中の失敗");
    assert_eq!(layers.each_ref().map(|l| l.count()), [0, 1]);
    let kept = pooled.each_ref().map(|sample| sample.strong_count());
    assert_eq!(kept, [0, 1], "同じ拡大率と色空間で描けた場所の控えは残る");

    present_frame(&mut rt, &mut world, DONE).expect("次のフレーム");
    assert!(uses(&rt, &failed, &layers[0]), "失敗しても取っ手は残る");
}

#[test]
fn a_drawn_frame_ends_within_the_pool_limit() {
    let (mut world, window, slot) = com_world();
    let mut rt = balloons(&mut world, &[("0", (window, slot))]);
    let layer = filled(&rt, &world, &balloon("0"));
    let pooled = layer.pool_sample(world.resource::<GraphicsCore>());
    layer.pool_nothing();
    rt.apply_cue(&instant("0", CueCommand::Text("い".into())));
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    assert_eq!(pooled.strong_count(), 0);
}

/// 後に描くものが無くても、表示していた分の絵は上限を越えて残らない。
#[test]
fn a_frame_that_only_discards_a_painter_ends_within_the_pool_limit() {
    let (mut world, window, slot) = com_world();
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    let (mut rt, place) = boxed(&mut world, shell);
    let layer = Rc::clone(&rt.place_pictures[&place].layer);
    let mut rows = world.query_filtered::<Entity, With<LinePictures>>();
    let row = rows.single(&world).expect("行の節は 1 つ");
    let shown = layer.hold_by_row(&mut world, row);
    layer.pool_nothing();

    rt.apply_cue(&instant("0", CueCommand::ClearAll));
    show(&mut rt, &mut world, shell);
    assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
    assert_eq!(shown.strong_count(), 0);
}

/// 途中の字の絵は描き手の覚えも使うので、描き手を落としてから収める。
#[test]
fn a_painter_discarded_in_mid_fade_leaves_no_pictures_over_the_pool_limit() {
    let (mut world, window, slot) = com_world();
    let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let fading = "balloon.a\n{\nsize,100,50\ntext_reveal,fade,100000\n}\nsurface0\n{\nelement1,balloon,a,10,20\n}\n";
    rt.set_box_layout(&mut world, box_layout(fading), fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    rt.apply_cue(&text("0", "あ"));
    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), Some((shell, 0)))]);
    present_frame(&mut rt, &mut world, at_ms(200)).expect("提示");
    let place = first_box_key(&rt);
    let baked = rt.surfaces[&place].executor.fade_bakes();
    assert_eq!(baked, (1, 1), "前提: 途中の字の行を描いた");
    let layer = Rc::clone(&rt.place_pictures[&place].layer);
    assert_eq!(layer.pooled_sizes().len(), 2, "前提: 残りの絵と字の絵");
    layer.pool_nothing();

    rt.sync_box_bindings(&mut world, &[(ActorKey::from("0"), None)]);
    assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
    assert_eq!(layer.pooled_sizes(), []);
}
