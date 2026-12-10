//! 文字の相が、薄れている途中の字の在る間だけ次の画面の更新を予約する所。
//!
//! 起こしの旗はプロセスで 1 つなので、「置かない」側は相が読む純判断の値（起こしの口と次の字の時刻）で確かめる。

use areka_emo_text::actor::{ResolvedBalloonText, TextSlotBinding};
use areka_sakura::sysvar::SystemVarSnapshot;
use areka_sakura::{CueCommand, TalkCue};
use bevy_ecs::hierarchy::ChildOf;
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::Visual;
use wintf::ecs::world::tick_waker::testing;

use super::scale_text::next_reveal;
use super::test_support::{gpu_on, headless_wiring_with, tick_wake_lock, zero_clock};
use super::*;

fn actor() -> ActorKey {
    ActorKey::from("0")
}

/// 普通のバルーンの定義 `descript` に 3 字を長さ `span` で出した結線（実 GPU）。返り値の最後は差し込み口。
fn rig(descript: &str, span: TimeSpan) -> (crate::spine::GpuPermit, World, RuntimeWiring, Entity) {
    let (permit, mut world) = {
        let mut world = std::mem::take(wintf::ecs::world::EcsWorld::new().world_mut());
        let permit = gpu_on(&mut world);
        (permit, world)
    };
    let window = world.spawn_empty().id();
    let slot = world.spawn((Visual::default(), ChildOf(window))).id();
    world.flush();
    let image = (120, 40);
    let mut rt = TextLayerRuntime::new(areka_emo_text::state::TextLayerConfig::default());
    rt.register_actor(
        actor(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&areka_parsers::balloon::parse_str(descript, None), image),
    );
    rt.apply_cue(&TalkCue::scheduled(
        TimePoint::ZERO,
        TimeSpan::ZERO,
        actor(),
        CueCommand::Text("あいう".into()),
        span,
    ));
    let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
    wiring.runtime = Rc::new(RefCell::new(rt));
    (permit, world, wiring, slot)
}

fn wants(wiring: &RuntimeWiring, world: &World, now: TimePoint) -> bool {
    wiring.runtime().borrow().wants_next_frame(world, now)
}

fn next_glyph(wiring: &RuntimeWiring, now: TimePoint) -> Option<TimePoint> {
    let runtime = wiring.runtime().borrow();
    let times = runtime
        .state()
        .actor_state(&actor())
        .expect("当たった")
        .reveal()
        .times()
        .to_vec();
    next_reveal([&times[..]].into_iter(), now)
}

/// 字が一度に現れて 100ms で薄れる間は毎フレーム次の画面の更新を予約し、薄れ切ったフレームの後は予約しない。
#[test]
fn the_text_phase_wakes_every_frame_while_glyphs_fade_and_stops_once_they_settle() {
    let _wake = tick_wake_lock();
    let (_permit, mut world, mut wiring, _) = rig("text_reveal,fade,100\n", TimeSpan::ZERO);

    for t in [10, 50, 90] {
        let now = at_ms(t);
        testing::clear();
        run_text_phase(&mut wiring, GhostSeatId::FIRST, &mut world, Some(now));
        assert_eq!(next_glyph(&wiring, now), None, "前提: 字は現れ切っている");
        assert!(wants(&wiring, &world, now), "{t}ms は薄れている途中");
        assert!(
            testing::woken(),
            "{t}ms のフレームは次の画面の更新を予約する"
        );
    }
    for t in [100, 116] {
        let now = at_ms(t);
        run_text_phase(&mut wiring, GhostSeatId::FIRST, &mut world, Some(now));
        assert!(!wants(&wiring, &world, now), "{t}ms は薄れ切った後");
        assert_eq!(next_glyph(&wiring, now), None, "{t}ms は予約しない");
    }
}

/// 現れ方の指定が無いバルーンでは、起こしの口はいつも偽で、予約は次に現れる字の時刻だけ。
#[test]
fn without_a_reveal_definition_only_the_next_glyph_is_armed() {
    let _wake = tick_wake_lock();
    let (_permit, mut world, mut wiring, _) = rig("", ms(150));
    let times = [at_ms(0), at_ms(50), at_ms(100)];

    for (&shown, upcoming) in times.iter().zip([Some(times[1]), Some(times[2]), None]) {
        testing::clear();
        run_text_phase(&mut wiring, GhostSeatId::FIRST, &mut world, Some(shown));
        assert!(!wants(&wiring, &world, shown), "{shown} で起こしの口は偽");
        assert_eq!(next_glyph(&wiring, shown), upcoming, "{shown} の次の字");
        if let Some(upcoming) = upcoming {
            assert!(
                testing::due_by(upcoming),
                "{shown} のフレームは {upcoming} に起こす"
            );
        }
    }
}

/// 差し込み口が隠れた場所だけが薄れている間は、文字の相は何も予約しない。
#[test]
fn a_hidden_slot_that_alone_is_fading_arms_nothing() {
    let _wake = tick_wake_lock();
    let (_permit, mut world, mut wiring, slot) = rig("text_reveal,fade,100\n", TimeSpan::ZERO);
    run_text_phase(&mut wiring, GhostSeatId::FIRST, &mut world, Some(at_ms(10)));
    assert!(
        wants(&wiring, &world, at_ms(10)),
        "前提: 見えている間は起こす"
    );

    world
        .get_mut::<Visual>(slot)
        .expect("差し込み口")
        .is_visible = false;
    for t in [20, 50] {
        let now = at_ms(t);
        run_text_phase(&mut wiring, GhostSeatId::FIRST, &mut world, Some(now));
        assert!(!wants(&wiring, &world, now), "{t}ms は隠れている");
        assert_eq!(next_glyph(&wiring, now), None, "{t}ms は次の字も無い");
    }
}

/// 台本の現れ方の指示が在っても無くても、トークの終わりの時刻（占有区間の終わり）は同じ。
#[test]
fn the_reveal_directive_does_not_move_the_talk_end() {
    let end = |script: &str| {
        let instructions = areka_parsers::sakura::parse(script);
        areka_sakura::compile(&instructions, &SystemVarSnapshot::default())
            .sheet
            .relative_end()
    };
    assert_eq!(
        end(r"\0\![text,reveal,fade,150]あいう\w9えお\e"),
        end(r"\0あいう\w9えお\e")
    );
}
