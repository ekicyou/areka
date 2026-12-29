use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use areka_placement::display_scaling::DisplayScaling;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_placement::seat_windows::put_seat_state;
use areka_reactor::{FoundationState, SettingControl, SettingsNotice};
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::{first_seat, session_for_test};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::persist::PersistScope;
use areka_sylphya::persist::withhold::WithholdGuard;
use bevy_ecs::schedule::Schedules;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::menu::reactor_show::FakeFoundation;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use crate::settings::model::{PageKind, page_id};
use crate::settings::tests::{fake_world, refreshed, seat};
use crate::settings::{SettingsDesk, drain_written, on_notice, on_opened, register};
use crate::write_queue::{WriteQueue, push};

const KEY: &str = "areka.window.raiseontalk";

pub(crate) type Fake = Rc<RefCell<FakeFoundation>>;

/// 送り直した記述ごとの、項目の値・変えられるか・受けた番号。
pub(crate) fn fields(fake: &Fake) -> Vec<(bool, bool, EditSerial)> {
    refreshed(fake)
        .iter()
        .flat_map(|description| &description.pages)
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .filter(|item| item.id == RAISE_ON_TALK)
        .map(|item| match item.control {
            SettingControl::Toggle { on, .. } => (on, item.enabled, item.acked),
            ref other => panic!("入／切のはず: {other:?}"),
        })
        .collect()
}

pub(crate) fn open_desk(shown: GhostSeatId) -> SettingsDesk {
    SettingsDesk {
        open: true,
        shown: Some(shown),
        ..SettingsDesk::default()
    }
}

fn script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e")))
}

/// 最初の席に「B」、2 つ目の席に「A」の本物の実行系を据える。
pub(crate) fn two_seats() -> (SwitchRig, [GhostSeatId; 2], Fake) {
    let mut rig = switch_rig(vec![("A", script()), ("B", script())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    let first = first_seat(&rig.world).expect("最初の席");
    let second = seat(&mut rig.world, "a", 100, true);
    move_session(&mut rig.world, first, second);
    rig.boot("B");
    let (_, fake) = fake_world(FoundationState::Usable);
    rig.world.insert_non_send(Rc::clone(&fake));
    (rig, [first, second], fake)
}

fn move_session(world: &mut World, from: GhostSeatId, to: GhostSeatId) {
    let session = take_seat_session_for_test(world, from).expect("移す実行系がある");
    store_session_for_test(world, to, session);
}

pub(crate) fn shutdown(rig: &mut SwitchRig, [first, second]: [GhostSeatId; 2]) -> bool {
    let down = rig.shutdown();
    move_session(&mut rig.world, second, first);
    rig.shutdown() && down
}

fn toggle(world: &mut World, on: bool, serial: u64) {
    on_notice(
        world,
        SettingsNotice::Changed {
            item: RAISE_ON_TALK,
            value: SettingValue::Toggle(on),
            serial: EditSerial(serial),
        },
    );
}

/// 積んだ書きが終わるのを待ち、答えを片づける。
fn settle(world: &mut World) {
    let (tx, rx) = mpsc::channel();
    push(
        world,
        Box::new(move || {
            let _ = tx.send(());
        }),
    )
    .expect("積める");
    rx.recv_timeout(SPIN_WAIT).expect("書きの列が進む");
    drain_written(world);
}

/// 席ごとの、覚えた値と席の値。
pub(crate) fn values(world: &World, seats: [GhostSeatId; 2]) -> [(Option<String>, bool); 2] {
    seats.map(|seat| {
        (
            seat_kvs(world, seat)
                .expect("席の記憶")
                .get_in(PersistScope::Ghost, KEY),
            seat_raise_on_talk(world, seat).is_on(),
        )
    })
}

fn changed_lines(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "setting_changed")
        .into_iter()
        .map(|e| {
            (
                e.field("before").unwrap_or_default().to_owned(),
                e.field("after").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[test]
fn only_the_shown_seat_is_written_off_the_ui_thread_and_the_field_follows() {
    let (mut rig, seats, fake) = two_seats();
    let text = |on: bool| format!("Toggle({on})");
    let mut rounds = Vec::new();
    for (shown, on, serial) in [
        (seats[1], false, 1),
        (seats[0], false, 2),
        (seats[1], true, 3),
    ] {
        rig.world.insert_non_send(open_desk(shown));
        let (hold, held) = mpsc::channel::<()>();
        push(
            &mut rig.world,
            Box::new(move || {
                let _ = held.recv();
            }),
        )
        .expect("積める");

        toggle(&mut rig.world, on, serial);
        let queued = seat_raise_on_talk(&rig.world, shown).is_on();
        drop(hold);
        let ((), events) = capture(|| settle(&mut rig.world));

        rounds.push((queued, values(&rig.world, seats), changed_lines(&events)));
    }
    let sent = fields(&fake);
    let down = shutdown(&mut rig, seats);

    let off = || (Some("false".to_owned()), false);
    assert_eq!(
        (rounds, sent, down),
        (
            vec![
                (true, [(None, true), off()], vec![(text(true), text(false))]),
                (true, [off(), off()], vec![(text(true), text(false))]),
                (
                    false,
                    [off(), (Some("true".to_owned()), true)],
                    vec![(text(false), text(true))]
                ),
            ],
            vec![
                (false, true, EditSerial(1)),
                (false, true, EditSerial(2)),
                (true, true, EditSerial(3)),
            ],
            true
        ),
        "（列が進む前の席の値・席ごとの覚えた値と席の値・記録／送り直し／降ろせた）"
    );
}

#[test]
fn a_write_that_fails_or_is_withheld_returns_the_field_to_the_remembered_value() {
    for (withheld, event, level) in [
        (true, "setting_withheld", Level::WARN),
        (false, "setting_write_failed", Level::ERROR),
    ] {
        let mut rig = switch_rig(vec![("A", script())]);
        rig.world.insert_resource(WintfTaskPool::with_threads(1));
        rig.wire_app_memory();
        rig.plant_boot_record("A");
        rig.boot("A");
        let a = first_seat(&rig.world).expect("A の席");
        let (_, fake) = fake_world(FoundationState::Usable);
        rig.world.insert_non_send(Rc::clone(&fake));
        rig.world.insert_non_send(open_desk(a));
        toggle(&mut rig.world, false, 1);
        settle(&mut rig.world);

        let guard = withheld.then(|| WithholdGuard::under(rig.root.dir()));
        if !withheld {
            session_for_test(&rig.world)
                .and_then(|session| session.runtime())
                .expect("席に実行系がある")
                .sylphya_publisher()
                .close();
        }
        toggle(&mut rig.world, true, 2);
        let ((), events) = capture(|| settle(&mut rig.world));
        let on = seat_raise_on_talk(&rig.world, a).is_on();
        drop(guard);
        let down = rig.shutdown();

        assert_eq!(
            (
                events_named(&events, event)
                    .iter()
                    .map(|e| (e.level, e.field("item").map(str::to_owned)))
                    .collect::<Vec<_>>(),
                changed_lines(&events),
                on,
                fields(&fake),
                down,
            ),
            (
                vec![(level, Some(RAISE_ON_TALK.0.to_string()))],
                Vec::new(),
                false,
                vec![(false, true, EditSerial(1)), (false, true, EditSerial(2))],
                true
            ),
            "{event}"
        );
    }
}

#[test]
fn without_the_seat_memory_the_window_leaves_a_warn_and_goes_back() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    world.insert_non_send(open_desk(a));

    let ((), events) = capture(|| toggle(&mut world, false, 6));

    let warned: Vec<_> = events_named(&events, "setting_write_unavailable")
        .into_iter()
        .map(|e| {
            (
                e.level,
                e.field("item").map(str::to_owned),
                e.field("seat").map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        (
            warned,
            fields(&fake),
            world.get_non_send::<WriteQueue>().is_none()
        ),
        (
            vec![(
                Level::WARN,
                Some(RAISE_ON_TALK.0.to_string()),
                Some(a.get().to_string())
            )],
            vec![(true, true, EditSerial(6))],
            true
        )
    );
}

#[test]
fn a_value_that_is_not_a_toggle_is_not_queued() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    world.insert_non_send(open_desk(a));

    let ((), events) = capture(|| {
        on_notice(
            &mut world,
            SettingsNotice::Changed {
                item: RAISE_ON_TALK,
                value: SettingValue::Slider(0),
                serial: EditSerial(4),
            },
        )
    });

    assert_eq!(
        (
            events_named(&events, "setting_rejected").len(),
            fields(&fake)
        ),
        (1, vec![(true, true, EditSerial(4))])
    );
}

#[test]
fn a_readonly_run_shows_the_remembered_value_but_does_not_let_it_change() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    put_seat_state(&mut world, a, RaiseOnTalkSetting::new(false));
    world.insert_resource(areka_session::readonly::ReadOnlyRun);
    world.insert_non_send(open_desk(a));

    on_opened(&mut world);

    assert_eq!(fields(&fake), [(false, false, EditSerial(0))]);
}

/// 開いている間に相手を選び替えても、出しているゴーストが切り替わっても、表示は今の席の値になる。
#[test]
fn the_open_field_follows_the_picked_seat_and_a_switched_ghost() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    world.init_resource::<Schedules>();
    register(&mut world);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 100, true);
    put_seat_state(&mut world, b, RaiseOnTalkSetting::new(false));
    drain_written(&mut world);
    world.insert_non_send(open_desk(a));
    on_opened(&mut world);

    on_notice(
        &mut world,
        SettingsNotice::SubjectSelected {
            page: page_id(PageKind::ThisGhost),
            index: 1,
            serial: EditSerial(1),
        },
    );
    let entity = world.resource::<GhostSeatIndex>().entity(b).expect("席");
    world.entity_mut(entity).insert(GhostSeatNames {
        name: "b2".to_owned(),
        sakura_name: String::new(),
    });
    put_seat_state(&mut world, b, RaiseOnTalkSetting::new(true));
    put_seat_state(&mut world, b, DisplayScaling::default());
    drain_written(&mut world);

    let on: Vec<_> = fields(&fake).into_iter().map(|(on, ..)| on).collect();
    assert_eq!(on, [true, false, true]);
}

/// 窓で変えた値の書きが列に残ったままゴーストを降ろしても、記憶が閉じる前に書かれる。
#[test]
fn a_change_still_queued_when_the_ghost_goes_down_is_remembered() {
    let (mut rig, seats, _fake) = two_seats();
    rig.world.insert_non_send(open_desk(seats[0]));
    push(
        &mut rig.world,
        Box::new(|| std::thread::sleep(std::time::Duration::from_millis(500))),
    )
    .expect("積める");
    toggle(&mut rig.world, false, 1);

    let (down, events) = capture(|| {
        let down = shutdown(&mut rig, seats);
        settle(&mut rig.world);
        down
    });
    assert!(down);
    assert_eq!(
        changed_lines(&events),
        [("Toggle(true)".to_owned(), "Toggle(false)".to_owned())]
    );
}
