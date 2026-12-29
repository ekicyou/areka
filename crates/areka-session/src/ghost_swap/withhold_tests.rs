//! 台本が順番待ちの隠れているゴーストへ、時刻のほかのイベントを送らないことのテスト。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::sync::{Arc, Mutex};

use areka_ghost::Admission;
use areka_kanade::KanadeMsg;
use areka_runtime::session_hooks::SessionHooks;
use areka_talk::StartKind;
use dola::time::testing::at_ms;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::gate::tests::{fields, some, start, world_at};
use super::windows::tests::{Seat, seat};
use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_session::GhostSeatOrigin;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::other_ghost_notice::{send_get, send_to_recipients};
use areka_interface::seat_closing::SeatClosing;

const NOTICE: &str = "OnOtherGhostClosed";

/// A が表示中、B の台本が待っていて、C は台本を待たせていない 3 体。
fn b_waits() -> (World, [Seat; 3]) {
    let mut world = world_at(&Arc::new(Mutex::new(at_ms(0))));
    crate::hooks::install(&mut world);
    world.insert_resource(crate::body_systems::NO_BODY);
    world.init_resource::<SeatClosing>();
    let seats = ["A", "B", "C"].map(|name| seat(&mut world, name));
    assert!(toggle(&mut world, seats[0].id));
    let held = seats[1].gate.admit(&start(1, "B", StartKind::Replacing));
    assert_eq!(held, Admission::Hold);
    (world, seats)
}

/// 席へ届いた知らせの名前。
fn raised(seat: &Seat) -> Vec<String> {
    seat.kanade
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::RaiseEvent { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

#[test]
fn other_ghost_notice_is_not_sent_to_a_ghost_with_a_waiting_script() {
    let (mut world, seats) = b_waits();
    let b = seats[1].id;

    let (sent, events) = capture(|| {
        (
            send_to_recipients(&world, &[], NOTICE, vec![]),
            send_get(&world, b, "OnGhostCallComplete", vec![]),
        )
    });

    assert_eq!(sent, (2, false));
    assert_eq!(
        seats.each_ref().map(raised),
        [vec![NOTICE.to_owned()], vec![], vec![NOTICE.to_owned()]]
    );
    let withheld: Vec<_> = events_named(&events, "ghost_swap_event_withheld")
        .into_iter()
        .map(|e| fields(e, ["seat", "ghost", "name"]))
        .collect();
    assert_eq!(
        withheld,
        [
            some([&b.to_string(), "B", NOTICE]),
            some([&b.to_string(), "B", "OnGhostCallComplete"])
        ]
    );
    assert!(events_named(&events, "other_ghost_notice_send_failed").is_empty());

    // 切ると配信が戻り、止めていた間の知らせは後から届かない。
    toggle(&mut world, seats[0].id);
    assert!(send_get(&world, b, "OnOtherGhostBooted", vec![]));
    assert_eq!(raised(&seats[1]), ["OnOtherGhostBooted"]);
}

/// 止めるのは台本が待っている隠れている席だけで、自分の台本が並んでいても表示中の席へは送る。
#[test]
fn only_the_hidden_ghost_with_a_waiting_script_is_withheld_through_the_hook() {
    let (world, seats) = b_waits();
    let own = seats[0].gate.admit(&start(2, "A", StartKind::WhenIdle));
    assert_eq!(own, Admission::Hold, "A 自身の台本も並ぶ");

    let hook = world.resource::<SessionHooks>().events_withheld;

    assert_eq!(
        seats.each_ref().map(|seat| hook(&world, seat.id)),
        [false, true, false]
    );
}

/// 本物の実行系で、台本を待たせていない隠れているゴーストへは知らせが届き、返した台本が待ち行列に並ぶ。
/// 並んだ後の知らせは送らない。
#[test]
fn hidden_ghost_without_a_waiting_script_gets_the_notice_and_its_reply_is_queued() {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| {
                standard_script("").get(NOTICE, Ok(Some(r"\0bye\e".to_owned())))
            })),
        ),
        ("B", FakeShiori::Scripted(Box::new(|| standard_script("")))),
    ]);
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let steady = rig.wait_steady();
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B");
    let entered = toggle(&mut rig.world, b);

    let sent = send_get(&rig.world, a, NOTICE, vec![]);
    let queued = rig.wait_for(|| withholds_events(&rig.world, a));
    let again = send_get(&rig.world, a, NOTICE, vec![]);

    let b_session = take_seat_session_for_test(&mut rig.world, b);
    let b_down = b_session.is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok());
    let down = (b_down, rig.shutdown());
    assert_eq!(
        (steady, entered, sent, queued, again),
        (true, true, true, true, false)
    );
    assert_eq!(down, (true, true));
}
