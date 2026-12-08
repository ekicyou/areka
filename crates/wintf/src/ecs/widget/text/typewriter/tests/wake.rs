//! 刻みを省く門の下でも文字が進むよう、次の時刻を預ける係

use super::*;
use crate::ecs::world::{TICK_WAKE_TEST_LOCK, tick_wake};

fn lock() -> std::sync::MutexGuard<'static, ()> {
    TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn rearm_raised() -> bool {
    let flag = tick_wake::REARM.bits();
    tick_wake::take(dola::now()).bits & flag == flag
}

#[test]
fn next_due_follows_the_next_timeline_item() {
    let timeline = make_glyph_timeline(3, ms(50));
    let mut talk = TypewriterTalk::new(vec![], at_ms(1000));
    assert_eq!(talk.next_due(&timeline), Some(at_ms(1050)));

    let _ = talk.update(at_ms(1060), &timeline);
    assert_eq!(talk.next_due(&timeline), Some(at_ms(1100)));

    talk.pause(at_ms(1070));
    assert_eq!(talk.next_due(&timeline), None);

    talk.resume(at_ms(1070));
    let _ = talk.update(at_ms(2000), &timeline);
    assert!(talk.is_completed());
    assert_eq!(talk.next_due(&timeline), None);
}

#[test]
fn next_due_counts_waits_and_events_from_their_end() {
    let target = Entity::from_raw_u32(1).expect("entity");
    let timeline = wait_then_fire_timeline(target);
    let mut talk = TypewriterTalk::new(vec![], at_ms(0));
    let _ = talk.update(at_ms(450), &timeline);
    assert_eq!(talk.next_due(&timeline), Some(at_ms(1400)));
}

fn text_layout() -> crate::com::shared::DWriteTextLayout {
    use crate::bindings::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT_NORMAL, IDWriteFontCollection,
    };
    use crate::com::dwrite::{DWriteFactoryExt, dwrite_create_factory};
    use windows_core::HSTRING;
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("dwrite factory");
    let factory = factory.get();
    let format = factory
        .create_text_format(
            &HSTRING::from("メイリオ"),
            None::<&IDWriteFontCollection>,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            16.0,
            &HSTRING::from("ja-JP"),
        )
        .expect("text format");
    let layout = factory
        .create_text_layout(&HSTRING::from("xxx"), &format, 200.0, 100.0)
        .expect("text layout");
    crate::com::shared::DWriteTextLayout::new(layout)
}

fn update_world(now_ms: i64) -> (World, Schedule) {
    let mut world = World::new();
    world.insert_resource(crate::ecs::graphics::FrameTime(at_ms(now_ms)));
    let mut schedule = Schedule::default();
    schedule.add_systems(crate::ecs::widget::text::typewriter_draw::update_typewriters);
    (world, schedule)
}

#[test]
fn a_playing_talk_arms_the_time_of_its_next_glyph() {
    let _guard = lock();
    let (mut world, mut schedule) = update_world(1060);
    let entity = world.spawn(TypewriterTalk::new(vec![], at_ms(1000))).id();
    world.flush();
    world.entity_mut(entity).insert(TypewriterLayoutCache::new(
        text_layout(),
        make_glyph_timeline(3, ms(50)),
    ));
    let _ = tick_wake::take(dola::TimePoint::MAX);

    schedule.run(&mut world);

    assert!(
        tick_wake::take(at_ms(1100)).deadline_due,
        "次の文字の時刻を預けていない"
    );
}

#[test]
fn building_the_layout_asks_for_the_next_frame() {
    let _guard = lock();
    let (mut world, mut schedule) = new_layout_world();
    let entity = world
        .spawn((
            Typewriter::default(),
            sized(200.0, 100.0),
            text_talk("あいう"),
        ))
        .id();
    world.flush();
    let _ = tick_wake::take(dola::now());

    schedule.run(&mut world);

    assert!(
        world.get::<TypewriterLayoutCache>(entity).is_some(),
        "前提: 控えができる"
    );
    assert!(rearm_raised(), "控えを作っても REARM を立てていない");
}

#[test]
fn inserting_or_resuming_a_talk_asks_for_the_next_frame() {
    let _guard = lock();
    let mut world = World::new();
    let _ = tick_wake::take(dola::now());
    let entity = world.spawn(TypewriterTalk::new(vec![], at_ms(0))).id();
    assert!(rearm_raised(), "トークを入れても REARM を立てていない");

    let mut talk = world.get_mut::<TypewriterTalk>(entity).expect("talk");
    talk.pause(at_ms(10));
    let _ = tick_wake::take(dola::now());
    talk.resume(at_ms(20));
    assert!(rearm_raised(), "再開しても REARM を立てていない");
}

#[test]
fn skipping_a_talk_asks_for_the_next_frame() {
    let _guard = lock();
    let timeline = make_glyph_timeline(3, ms(50));
    let mut talk = TypewriterTalk::new(vec![], at_ms(0));
    let _ = tick_wake::take(dola::now());
    let _ = talk.skip(&timeline);
    assert!(talk.is_completed(), "前提: 飛ばすと完了する");
    assert!(rearm_raised(), "飛ばしても REARM を立てていない");
}
