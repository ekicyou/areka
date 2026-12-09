use dola::time::testing::{at_ms, ms};

use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::prelude::World;
use wintf::ecs::OwnSurface;

use super::test_support::{
    capture_alive, com_world, cue, geo_model, level_count, opaque_count, read_back,
};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding, present_frame};
use crate::state::TextLayerConfig;

fn warns_of(f: impl FnOnce()) -> usize {
    let ((), events) = capture_alive(f);
    level_count(&events, tracing::Level::WARN)
}

#[test]
fn a_forgotten_actor_leaves_no_text_attachment_or_warn_memory() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("2");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("アヒル".into())));
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text("残る".into())));
    present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決の見送り");

    let image = (120u32, 60u32);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    present_frame(&mut rt, &mut world, at_ms(1000)).expect("装着");
    assert!(rt.is_attached(&actor));
    assert!(opaque_count(&read_back(&rt, &mut world, &actor)) > 0);

    rt.forget_actor(&mut world, &actor);

    assert!(!rt.is_attached(&actor), "描き手が残らない");
    assert!(rt.state().actor_state(&actor).is_none(), "文字が残らない");
    assert!(
        world.get::<OwnSurface>(slot).is_none(),
        "差し込み口から文字の面を外す"
    );
    assert!(
        rt.state().actor_state(&ActorKey::from("0")).is_some(),
        "ほかの actor の文字は残る"
    );

    rt.apply_cue(&cue("2", ms(2000), CueCommand::Text("また".into())));
    let mut bare = World::new();
    let warns = warns_of(|| {
        present_frame(&mut rt, &mut bare, at_ms(2000)).expect("未解決の見送り");
    });
    assert_eq!(
        warns, 1,
        "装着先と警告の覚えが消えたので、忘れた actor の未解決はまた warn 1 件"
    );
}

#[test]
fn an_expected_actor_is_not_warned_while_unresolved() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.expect_actor(ActorKey::from("2"));
    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("待つ".into())));
    rt.apply_cue(&cue("3", ms(0), CueCommand::Text("対照".into())));
    let mut world = World::new();

    let ((), events) = capture_alive(|| {
        present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決の見送り");
        present_frame(&mut rt, &mut world, at_ms(100)).expect("再試行");
    });
    assert_eq!(
        level_count(&events, tracing::Level::WARN),
        1,
        "印の無い対照の 1 件だけが warn"
    );
    assert!(
        events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .all(|e| e.field("actor") == Some("3")),
        "印を置いた actor は warn にならない"
    );
}

#[test]
fn an_expected_actor_wakes_the_next_frame_while_unresolved() {
    use wintf::ecs::world::tick_waker::testing;
    let _guard = testing::lock();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.expect_actor(ActorKey::from("2"));
    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("待つ".into())));
    let mut world = World::new();
    testing::clear();
    present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決の見送り");
    assert!(testing::woken(), "窓を作っている途中は次のフレームを起こす");
}

#[test]
fn forgetting_an_actor_also_removes_its_expect_mark() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let actor = ActorKey::from("2");
    rt.expect_actor(actor.clone());
    let mut world = World::new();
    rt.forget_actor(&mut world, &actor);

    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("失敗の後".into())));
    let warns = warns_of(|| {
        present_frame(&mut rt, &mut world, at_ms(0)).expect("未解決の見送り");
    });
    assert_eq!(warns, 1, "印が消えたので未解決は warn に戻る");
}

#[test]
fn forgetting_after_the_slot_is_gone_leaves_no_painter_and_no_warn() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("2");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("アヒル".into())));
    let image = (120u32, 60u32);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    present_frame(&mut rt, &mut world, at_ms(0)).expect("装着");
    assert!(rt.is_attached(&actor));

    assert!(
        world.despawn(slot),
        "表示対象を外すと差し込み口が先に消える"
    );
    let warns = warns_of(|| rt.forget_actor(&mut world, &actor));

    assert_eq!(warns, 0, "差し込み口が先に消えていても warn を出さない");
    assert!(!rt.is_attached(&actor), "描き手が残らない");
    assert!(rt.state().actor_state(&actor).is_none(), "文字が残らない");
}

#[test]
fn a_painter_retired_before_the_slot_went_is_dropped_without_a_warn_on_the_next_present() {
    let (mut world, window, slot) = com_world();
    let actor = ActorKey::from("2");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.apply_cue(&cue("2", ms(0), CueCommand::Text("アヒル".into())));
    let image = (120u32, 60u32);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    present_frame(&mut rt, &mut world, at_ms(0)).expect("装着");
    let place = rt
        .surfaces
        .keys()
        .find(|k| k.actor == actor)
        .cloned()
        .expect("描き手の場所");
    let render = rt.surfaces.remove(&place).expect("描き手");
    rt.retired_renders.push(render);

    assert!(world.despawn(slot), "同じフレームに表示対象を外した");
    rt.forget_actor(&mut world, &actor);
    let warns = warns_of(|| {
        present_frame(&mut rt, &mut world, at_ms(100)).expect("提示");
    });

    assert_eq!(warns, 0, "差し込み口の消えた退役の描き手は外さずに捨てる");
    assert!(rt.retired_renders.is_empty());
}

#[test]
fn registering_the_actor_removes_its_expect_mark() {
    let (_world, window, slot) = com_world();
    let actor = ActorKey::from("2");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.expect_actor(actor.clone());
    let image = (120u32, 60u32);
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    assert!(
        !rt.expected.contains(&actor),
        "窓ができたら印は消え、後の未解決は warn に戻る"
    );
}
