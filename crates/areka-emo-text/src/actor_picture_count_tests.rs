//! 字の絵を作る回数と描き直す回数、場所ごとの絵の取っ手の寿命の検査。

use std::rc::Rc;

use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{With, World};
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand};
use dola::time::testing::at_ms;
use wintf::ecs::color::ComposeMode;
use wintf::ecs::{GraphicsCore, enqueue_surface_read};

use super::box_sync_tests::{SHELL_IMAGE, layout, select};
use super::test_support::{
    balloon, box_layout, box_name, com_world, emote, fake_resolver, first_box_key, geo_model,
    insert_gpu, instant, physical, render_frame, spawn_reserved_slot, text,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::{PlaceKey, TextPlace};
use crate::state::TextLayerConfig;
use crate::viewbox_draw::nodes::LinePictures;
use crate::viewbox_draw::test_support::{replay, require_hardware, same_pixels, shown_rows};
use crate::viewbox_draw::{FAIL_RECORDING, LayerPictures, REUSE_OFF};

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

/// 描き手がもう無い箱の場所も、装置の替わりと actor を忘れるときに外す。
#[test]
fn a_box_without_a_painter_is_cleared_with_its_device_and_its_actor() {
    for forget in [false, true] {
        let (mut world, window, slot) = com_world();
        let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
        let (mut rt, place) = boxed(&mut world, shell);
        let layer = filled(&rt, &world, &place);
        rt.apply_cue(&instant("0", CueCommand::ClearAll));
        show(&mut rt, &mut world, shell);
        assert!(!rt.surfaces.contains_key(&place), "前提: 描き手を捨てた");
        assert_eq!(layer.count(), 1);
        if forget {
            rt.forget_actor(&mut world, &place.actor);
        } else {
            insert_gpu(&mut world);
            show(&mut rt, &mut world, shell);
        }
        assert_eq!(layer.count(), 0, "忘れる={forget}");
        assert!(!rt.place_pictures.contains_key(&place));
    }
}

#[test]
fn boxes_of_the_same_name_of_two_actors_have_their_own_pictures() {
    let (mut world, window, slot) = com_world();
    let (second, second_slot) = spawn_reserved_slot(&mut world);
    let boxes = layout();
    let places = ["0", "1"].map(|actor| PlaceKey {
        actor: ActorKey::from(actor),
        place: TextPlace::Box(box_name(&boxes, 0, "a")),
    });
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.set_box_layout(&mut world, boxes, fake_resolver(), vec![]);
    let shown = [("0", slot, window), ("1", second_slot, second)].map(|(actor, slot, window)| {
        rt.apply_cue(&emote(actor, "0"));
        rt.apply_cue(&text(actor, "あ"));
        let shell = TextSlotBinding::new(slot, window, 1.0, SHELL_IMAGE, SHELL_IMAGE);
        (ActorKey::from(actor), Some((shell, 0)))
    });
    rt.sync_box_bindings(&mut world, &shown);
    present_frame(&mut rt, &mut world, DONE).expect("提示");
    let layers = places.each_ref().map(|place| filled(&rt, &world, place));
    assert!(!Rc::ptr_eq(&layers[0], &layers[1]));

    rt.forget_actor(&mut world, &places[0].actor);
    assert_eq!(layers.each_ref().map(|layer| layer.count()), [0, 1]);
    assert!(uses(&rt, &places[1], &layers[1]));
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

/// 箱 a（2 行）と b を置き、サーフェス 1 では a だけが動く。
fn two_boxes(reveal: &str) -> String {
    let a = format!("balloon.a\n{{\nsize,100,50\ntext_reveal,{reveal}\n}}\n");
    let b = format!("balloon.b\n{{\nsize,60,40\ntext_reveal,{reveal}\n}}\n");
    let at = |surface: u32, x: u32| {
        let a = format!("element1,balloon,a,{x},20");
        format!("surface{surface}\n{{\n{a}\nelement2,balloon,b,0,100\n}}\n")
    };
    format!("{a}{b}{}{}", at(0, 10), at(1, 30))
}

/// 絵の（寸, 画素）。
type SizedPixels = ((u32, u32), Vec<u8>);

/// 場所の行ごとの（描く範囲の寸, 再生した画素）。
fn rows_of(rt: &TextLayerRuntime, world: &World, place: &PlaceKey) -> Vec<SizedPixels> {
    let render = &rt.surfaces[place];
    let compose = render.surface.compose();
    let rows = shown_rows(world, render.surface.lines().scroll()).into_iter();
    rows.map(|row| {
        let at = row.area;
        let size = ((at.right - at.left) as u32, (at.bottom - at.top) as u32);
        let raw = replay(render.executor.dc(), [&row.list], at, compose);
        (size, raw)
    })
    .collect()
}

/// 箱 a の描き手を捨てて作り直す回をくり返した記録。
struct Rebuilt {
    /// 回ごとの、a と b の行。
    rows: Vec<[Vec<SizedPixels>; 2]>,
    /// 回ごとの、a と b の区画の（寸, 画素）。最後の 1 つは、始めの回に頼み、a の描き手を捨てた後に受け取った a。
    screens: Vec<SizedPixels>,
    /// 始めの回の後に、行のための絵を（作った数, 貸した数）。
    pictures: (u32, u32),
}

fn rebuild_a(reveal: &str, k: f32, compose: ComposeMode, off: bool, broken: bool) -> Rebuilt {
    let (mut world, window, slot) = com_world();
    require_hardware(world.resource::<GraphicsCore>());
    let mut shell = TextSlotBinding::new(slot, window, k, physical(SHELL_IMAGE, k), SHELL_IMAGE);
    shell.compose = compose;
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let boxes = box_layout(&two_boxes(reveal));
    let places = ["a", "b"].map(|name| PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(box_name(&boxes, 0, name)),
    });
    rt.set_box_layout(&mut world, boxes, fake_resolver(), vec![]);
    rt.apply_cue(&emote("0", "0"));
    let write = |text: &str| instant("0", CueCommand::Text(text.into()));
    rt.apply_cue(&write("あ\u{1f600}い"));
    rt.apply_cue(&instant("0", CueCommand::NewLine { ratio: 1.0 }));
    rt.apply_cue(&write("漢\u{1f34e}字"));
    rt.apply_cue(&select("0", "b"));
    rt.apply_cue(&write("う\u{1f308}j"));

    REUSE_OFF.set(off);
    let mut out = Rebuilt {
        rows: Vec::new(),
        screens: Vec::new(),
        pictures: (0, 0),
    };
    let mut asked = None;
    // 3 回目の後は木を描かないので、4 回目は、木に残る前の列の絵を借りる。
    for (round, surface) in [0, 1, 0, 1].into_iter().enumerate() {
        let of_a = |rt: &TextLayerRuntime| rt.surfaces.get(&places[0]).map(|r| r.surface.owner());
        let owner = of_a(&rt);
        let shown = [(ActorKey::from("0"), Some((shell, surface)))];
        rt.sync_box_bindings(&mut world, &shown);
        assert!(of_a(&rt).is_none(), "{round}: 前提: 描き手を捨てた");
        present_frame(&mut rt, &mut world, at_ms(200)).expect("提示");
        assert_ne!(of_a(&rt), owner, "{round}: 前提: 同じ回に作り直した");
        out.rows
            .push(places.each_ref().map(|p| rows_of(&rt, &world, p)));
        if round != 2 {
            render_frame(&mut world);
            for place in &places {
                let surface = &rt.surfaces[place].surface;
                let screen = surface.read_back(&world).expect("read_back");
                out.screens.push((surface.size(), screen));
            }
        }
        let layer = &rt.place_pictures[&places[0]].layer;
        if round == 0 {
            let size = rt.surfaces[&places[0]].surface.size();
            let owner = of_a(&rt).expect("描いた後");
            let read = enqueue_surface_read(&world, owner).expect("読み戻しを積む");
            asked = Some((size, read.expect("合成した後")));
            out.pictures = layer.row_tally();
            layer.lend_held(broken);
        } else if round == 1 {
            // 描いた絵の上書きは、前の回の画面の写しより後に GPU へ届く。
            let (size, read) = asked.take().expect("始めの回の読み戻し");
            out.screens
                .push((size, read.finish().expect("読み戻しを待つ")));
        }
    }
    let after = rt.place_pictures[&places[0]].layer.row_tally();
    out.pictures = (after.0 - out.pictures.0, after.1 - out.pictures.1);
    REUSE_OFF.set(false);
    out
}

/// 箱の描き手を捨てた同じ回に、新しい描き手が前の絵を借りて描いても、どの行も画面も、新しい絵へ描いた画素と同じ。
/// 描き手の残る箱は、行が替わらない。札の残る絵を貸すと、作り直した箱の行どうしが混ざる。
#[test]
fn a_painter_rebuilt_in_the_same_frame_borrows_the_pictures_and_keeps_the_pixels() {
    for reveal in ["none", "fade,400", "swing,400"] {
        for k in [1.0, 1.25, 1.5, 2.0] {
            for compose in [ComposeMode::U8, ComposeMode::F16] {
                let what = format!("{reveal} {k} {compose:?}");
                let want = rebuild_a(reveal, k, compose, true, false);
                let got = rebuild_a(reveal, k, compose, false, false);
                let (made, lent) = got.pictures;
                assert_eq!((made, lent), (0, want.pictures.1), "{what}: 前の絵を借りる");
                assert!(lent >= 6, "{what}: {lent}");
                for (round, (want, got)) in want.rows.iter().zip(&got.rows).enumerate() {
                    for (want, got) in want.iter().zip(got) {
                        assert_eq!(want.len(), got.len(), "{what} {round}");
                        for ((size, want), (_, got)) in want.iter().zip(got) {
                            same_pixels(&format!("{what} {round}"), *size, compose, want, got);
                        }
                    }
                }
                assert!(
                    got.rows.iter().all(|[_, b]| *b == got.rows[0][1]),
                    "{what}: b"
                );
                for (n, ((size, want), (_, got))) in
                    want.screens.iter().zip(&got.screens).enumerate()
                {
                    // 読み戻しは、どちらの色空間でも 8 ビット。
                    let what = format!("{what} 画面 {n}");
                    same_pixels(&what, *size, ComposeMode::U8, want, got);
                }
                // 動いている字の絵は寸ちょうどなので、寸の違う行どうしでは混ざらない。
                if reveal.starts_with("swing") {
                    continue;
                }
                for attempt in 1..=3 {
                    let broken = rebuild_a(reveal, k, compose, false, true);
                    let mixed = |(want, got): &(&[_; 2], &[_; 2])| want[0] != got[0];
                    let mixed = want.rows.iter().zip(&broken.rows).filter(mixed);
                    assert_eq!(mixed.count(), 3, "{what}: {attempt} 回目に崩れない");
                }
            }
        }
    }
}
