//! ゴーストの切り替えをくり返しても、前のゴーストの文字の描画資源が残らないことのテスト。
//!
//! 土台は [`lap_rig_of`]（偽の SHIORI のゴースト A・B、実 GPU、偽の窓）。切り替えは本番の入口
//! [`request_ghost_switch`] から通し、新しく生えた窓にも偽の窓ハンドルを付ける。

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use areka_emo_text::actor::TextLayerRuntime;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_kanade::ChangeOrigin;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::seat_windows;
use areka_placement::test_support::give_fake_handles;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::spine::D2dRefs;
use bevy_ecs::schedule::Schedules;
use dola::cue::ActorKey;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;
use wintf::ecs::{DPI, Input};

use super::shell_balloon_switch_session_balloon_tests::scope0_text;
use super::shell_balloon_switch_session_lap_test_support::{LapRig, NO_TICKS, UNBOUNDED};
use super::shell_balloon_switch_session_lap_tests::lap_rig_of;
use crate::ghost_switch::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch};
use crate::ghost_switch_test_support::{FakeShiori, standard_script};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const TEXT: &str = "こんにちは";

fn greeting() -> FakeShiori {
    let script = format!(r"\0\s[0]{TEXT}\e");
    FakeShiori::Scripted(Box::new(move || {
        standard_script(&script).get("OnGhostChanged", Ok(Some(script.clone())))
    }))
}

fn runtime(lap: &LapRig) -> &Rc<RefCell<TextLayerRuntime>> {
    lap.rig
        .world
        .first_seat_map::<RuntimeWiring>()
        .expect("席に結線が在る")
        .runtime()
}

/// 台詞を最後まで出し、トークが終わるまで回す。
fn talk_to_the_end(lap: &mut LapRig, stage: &str) {
    let actor = ActorKey::from("0");
    let settled = lap.frames_until(UNBOUNDED, |rig| {
        rig.world
            .first_seat_map::<RuntimeWiring>()
            .is_some_and(|wiring| {
                wiring.talk_ends > 0 && wiring.runtime().borrow().surface(&actor).is_some()
            })
            && scope0_text(rig) == TEXT
    });
    assert!(settled, "{stage}: 字を出し終えない");
}

/// `to` へ切り替え、台詞を出し終えるまで回す。前のゴーストの文字の実行時が残っていれば真。
fn switch_to(lap: &mut LapRig, to: &str, stage: &str) -> bool {
    let previous: Weak<_> = Rc::downgrade(runtime(lap));
    let boots = lap.rig.calls(to).len();
    let verdict = request_ghost_switch(
        &mut lap.rig.world,
        SEAT,
        SwitchRequest {
            ghost: GhostSpec::Folder(to.to_owned()),
            raise_event: false,
            origin: ChangeOrigin::Manual,
            boot_event: None,
        },
    );
    assert_eq!(verdict, SwitchVerdict::Accepted, "{stage}");
    let arrived = lap.frames_until(NO_TICKS, |rig| {
        rig.world.first_seat_map::<SwitchInFlight>().is_none()
            && rig.calls(to).len() > boots
            && seat_windows(&rig.world, SEAT).is_some()
    });
    assert!(arrived, "{stage}: 切り替えが終わらない");

    let world = &mut lap.rig.world;
    let windows = seat_windows(world, SEAT).unwrap().clone();
    give_fake_handles(world, &windows);
    // `WindowHandle` の付与の hook が偽の窓の DPI を遅延で書くので、流してから置く。
    world.flush();
    for scope in windows.scopes() {
        for window in [windows.char_window(scope), windows.balloon_window(scope)] {
            world
                .entity_mut(window.unwrap())
                .insert(DPI::from_dpi(96, 96));
        }
    }
    talk_to_the_end(lap, stage);
    previous.upgrade().is_some()
}

/// A → B → A → B → A と替えると、切り替えるたびに前のゴーストの文字の実行時が落ち、3 回目の A の
/// D2D の装置の参照は 2 回目の A から増えない。
///
/// 最初の A は窓の作り方が違うので、数を文に出すだけで比べない。
#[test]
fn switching_ghosts_back_and_forth_releases_the_previous_text_resources() {
    let mut lap = lap_rig_of(vec![("A", greeting()), ("B", greeting())], &[]);
    lap.rig.plant_boot_record("B");
    lap.rig
        .world
        .insert_resource(WintfTaskPool::with_threads(1));
    lap.rig
        .world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_task_pool_commands);
    let refs = D2dRefs::of(&lap.rig.world);

    talk_to_the_end(&mut lap, "最初の A");
    let mut counts = vec![("最初の A", refs.count())];
    let mut left = Vec::new();
    for (to, stage) in [
        ("B", "1 回目の B"),
        ("A", "2 回目の A"),
        ("B", "2 回目の B"),
        ("A", "3 回目の A"),
    ] {
        if switch_to(&mut lap, to, stage) {
            left.push(stage);
        }
        counts.push((stage, refs.count()));
    }
    let shutdown_ok = lap.rig.shutdown();

    assert!(
        left.is_empty(),
        "前のゴーストの文字の実行時が残った切り替え: {left:?}（D2D の参照の数: {counts:?}）"
    );
    let (second, third) = (counts[2].1, counts[4].1);
    assert!(
        third <= second,
        "D2D の参照の数が 2 回目の A の {second} から 3 回目の A の {third} へ増えた（全部の段: {counts:?}）"
    );
    assert!(shutdown_ok, "ゴーストを降ろせない");
}
