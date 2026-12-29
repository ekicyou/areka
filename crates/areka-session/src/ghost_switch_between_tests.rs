//! 切替の「降ろした」と「起こす」の間の待ちと、降ろす失敗の記録の決定論テスト。

use std::sync::mpsc::Receiver;

use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, subscribe};
use areka_interface::marks::{BootHold, BootHoldFor};
use areka_kanade::{ChangeHandoff, ChangeOrigin};
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::AppExit;

use super::between::BetweenHold;
use super::boot_event_tests::running_a_on;
use super::fallback_tests::{root_with, switching_world};
use super::*;
use crate::body_systems::NO_BODY;
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, script_without_unload, standard_script,
};
use crate::session_end::test_support::levels_of;
use areka_interface::switch_in_flight::SwitchStage;

/// `folder` への切替を待たせる印（`seat` は頼んだ席）。
fn mark(folder: &str, seat: Option<GhostSeatId>) -> BootHold {
    BootHold(Some(BootHoldFor {
        folder: folder.to_owned(),
        seat,
    }))
}

/// 待たせた知らせを受けた席と、受けた時に材料が預けてあったか。
#[derive(Default)]
struct Held(Vec<(GhostSeatId, bool)>);

struct Inbox(Receiver<LayerNotice>);

/// 待たせた知らせを [`Held`] へ残す受け手を据える。
fn register_held_receiver(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(Inbox(inbox));
    world.insert_non_send(Held::default());
    world
        .get_resource_or_init::<Schedules>()
        .add_systems(LayerNoticeDrain, |world: &mut World| {
            let notices: Vec<_> = world.non_send::<Inbox>().0.try_iter().collect();
            for notice in notices {
                if let LayerNotice::SwitchBootHeld { seat } = notice {
                    let kept = holding(world);
                    world.non_send_mut::<Held>().0.push((seat, kept));
                }
            }
        });
}

fn scripted(on_boot: &'static str) -> FakeShiori {
    FakeShiori::Scripted(Box::new(move || standard_script(on_boot)))
}

/// 切替で来たときに答える台本。
fn switched_in(on_boot: &'static str) -> FakeShiori {
    FakeShiori::Scripted(Box::new(move || {
        standard_script(on_boot).get("OnGhostChanged", Ok(None))
    }))
}

/// 材料を預かって待っているか。
fn holding(world: &World) -> bool {
    world.get_non_send::<BetweenHold>().is_some()
}

/// B への切替を頼み、待ちに入るまで回す（受理・待ちに入った・B を起こした回数）。
fn switch_to_b_until_held(rig: &mut SwitchRig) -> (SwitchVerdict, bool, usize) {
    let verdict = request_ghost_switch(
        &mut rig.world,
        GhostSeatId::FIRST,
        SwitchRequest {
            ghost: GhostSpec::Folder("B".to_owned()),
            raise_event: false,
            origin: ChangeOrigin::Automatic,
            boot_event: None,
        },
    );
    let held = rig.pump_talking_until(|rig| rig.exit_requested() || holding(&rig.world));
    (verdict, held, rig.calls("B").len())
}

/// 印が待たせる切替は、全窓を閉じた後で起こさずに戻り、段は送り出しのまま材料を預かる。
#[test]
fn switch_to_waits_after_closing_windows_when_the_mark_holds() {
    let tmp = TempPath::new("ghost-switch-between-hold");
    let root = root_with(&tmp, &["A", "B"]);
    let mut world = switching_world(&root, "B");
    world.insert_resource(mark("B", Some(GhostSeatId::FIRST)));

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });

    assert_eq!(
        (
            holding(&world),
            count_event(&events, "windows_closed_for_restart"),
            count_event(&events, "ghost_switch_no_context"),
            count_event(&events, "ghost_switch_booted"),
            world.first_seat_map::<SwitchInFlight>().map(|f| f.stage),
            world.non_send::<AppExit>().is_requested(),
        ),
        (true, 1, 0, 0, Some(SwitchStage::SendOff), false),
        "(待ち・窓を閉じた・起こす試み・起こした・段・終了の指示): {events:?}"
    );
}

/// 待たせた切替は `resume_between` で切替先を起こし、定常に着いて予約と待ちが下りる。
#[test]
fn resume_between_boots_the_held_target() {
    let mut rig = running_a_on(
        NO_BODY,
        vec![("A", scripted(r"\0A\e")), ("B", switched_in(r"\0B\e"))],
    );
    rig.world
        .insert_resource(mark("B", Some(GhostSeatId::FIRST)));

    let held = switch_to_b_until_held(&mut rig);
    let (booted, events) = capture(|| {
        resume_between(&mut rig.world);
        rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (rig.calls("B").len() == 1
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        })
    });
    let after = (
        rig.exit_requested(),
        rig.world.get_non_send::<BetweenHold>().is_some(),
    );
    assert!(rig.shutdown());

    assert_eq!(
        (
            held,
            booted,
            after,
            count_event(&events, "ghost_switch_no_hold")
        ),
        ((SwitchVerdict::Accepted, true, 0), true, (false, false), 0),
        "((受理・待ち・待ちの間に B を起こした回数)・B が定常・(終了・待ちの残り)・待ち無しの記録): {events:?}"
    );
}

/// 待たせるのは、切替先のフォルダが印と同じ（大文字小文字は見ない）で、印の席が無いか切り替える席と同じ切替だけ。
/// 待たせる切替は `switch_to` が戻る前に受け手へ知らせ、待たせない切替は知らせずにその場で起こす。
#[test]
fn only_the_switch_named_by_the_mark_is_held_and_told() {
    let tmp = TempPath::new("ghost-switch-between-mark");
    let root = root_with(&tmp, &["A", "B"]);
    let first = GhostSeatId::FIRST;
    let mut seats = World::new();
    let [_, another] = ["A", "C"].map(|name| {
        let names = GhostSeatNames {
            name: name.to_owned(),
            sakura_name: String::new(),
        };
        GhostSeatIndex::allocate(&mut seats, names).0
    });
    let cases = [
        ("印が無い", BootHold(None), false, 0),
        ("頼んだ席", mark("B", Some(first)), true, 0),
        ("大文字小文字が違う", mark("b", Some(first)), true, 0),
        ("頼んだ席が決まっていない", mark("B", None), true, 0),
        ("切替先が違う", mark("A", Some(first)), false, 1),
        (
            "切替先が違い、席も決まっていない",
            mark("A", None),
            false,
            1,
        ),
        ("頼んだ席でない席", mark("B", Some(another)), false, 1),
    ];
    for (what, mark, held, skipped) in cases {
        let mut world = switching_world(&root, "B");
        register_held_receiver(&mut world);
        world.insert_resource(mark);

        let ((), events) = capture(|| switch_to(&mut world, first, ChangeHandoff { script: None }));

        let told = std::mem::take(&mut world.non_send_mut::<Held>().0);
        let skips: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("install_overwrite_skipped"))
            .map(|e| (e.level, e.target.as_str()))
            .collect();
        assert_eq!(
            (
                holding(&world),
                told,
                count_event(&events, "ghost_switch_no_context"),
                skips,
            ),
            (
                held,
                if held { vec![(first, true)] } else { vec![] },
                usize::from(!held),
                vec![(tracing::Level::DEBUG, "areka::install::desk::overwrite"); skipped],
            ),
            "{what}: (待ち・(知らせの席, 材料が在る)・起こす試み・見送りの記録): {events:?}"
        );
    }
}

/// 印が無ければその場で起こしに行く。待ちの無い `resume_between` は warn を 1 件残すだけ。
#[test]
fn switch_to_boots_at_once_without_a_mark() {
    let tmp = TempPath::new("ghost-switch-between-no-hold");
    let root = root_with(&tmp, &["A", "B"]);
    let mut world = switching_world(&root, "B");

    let ((), events) = capture(|| {
        switch_to(
            &mut world,
            GhostSeatId::FIRST,
            ChangeHandoff { script: None },
        )
    });
    let ((), resumed) = capture(|| resume_between(&mut world));

    assert_eq!(
        (
            world.get_non_send::<BetweenHold>().is_some(),
            count_event(&events, "ghost_switch_no_context"),
            levels_of(&resumed, "ghost_switch_no_hold"),
            count_event(&resumed, "ghost_switch_no_context"),
        ),
        (false, 1, vec![tracing::Level::WARN], 0),
        "(印の残り・起こす試み・待ち無しの記録・続きで起こす試み): {events:?} / {resumed:?}"
    );
}

/// 待たせた切替先を起こせなければ既定ゴーストへ戻して定常に着く。
#[test]
fn resume_between_falls_back_to_default_when_the_target_fails() {
    let mut rig = running_a_on(
        NO_BODY,
        vec![
            ("A", scripted(r"\0A\e")),
            ("B", FakeShiori::WiringFail),
            (DEFAULT_GHOST_FOLDER, scripted(r"\0emo2\e")),
        ],
    );
    rig.world
        .insert_resource(mark("B", Some(GhostSeatId::FIRST)));

    let held = switch_to_b_until_held(&mut rig);
    let (fell_back, events) = capture(|| {
        resume_between(&mut rig.world);
        rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (rig.calls(DEFAULT_GHOST_FOLDER).len() == 1
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        })
    });
    let after = (
        rig.exit_requested(),
        rig.world.get_non_send::<BetweenHold>().is_some(),
    );
    assert!(rig.shutdown());

    assert_eq!(
        (
            (held.0, held.1),
            fell_back,
            after,
            count_event(&events, "ghost_switch_boot_failed"),
        ),
        ((SwitchVerdict::Accepted, true), true, (false, false), 1),
        "((受理・待ち)・既定が定常・(終了・待ちの残り)・起動の失敗): {events:?}"
    );
}

/// 降ろす `shutdown` が失敗したら「降ろした」の info は出さず、失敗の error だけが残る。
#[test]
fn take_down_reports_down_only_when_shutdown_succeeds() {
    let mut rig = running_a_on(
        NO_BODY,
        vec![("A", FakeShiori::Scripted(Box::new(script_without_unload)))],
    );

    let ((), events) = capture(|| take_down(&mut rig.world, GhostSeatId::FIRST));

    assert_eq!(
        (
            count_event(&events, "ghost_switch_down_failed"),
            count_event(&events, "ghost_switch_down_ms"),
        ),
        (1, 0),
        "(降ろす失敗・降ろした): {events:?}"
    );
}
