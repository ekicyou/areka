//! 引き渡しの依頼の札の答え（待ち・終わった・失われた）と、入った書庫だけを消すことのテスト。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use areka_placement::seat::GhostSeatId;
use areka_session::exit_wait::begin_close;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use bevy_ecs::world::World;
use log_capture_kit::{capture, events_named};
use temp_path_kit::TempPath;
use wintf::ecs::world::WakingSender;

use super::desk::{InstallDesk, desk_world, drain, with_desk};
use super::ends::ArchiveEnd;
use super::procedure::procedure_test_support::{ghost_nar, write_nar};
use super::startup::end_word;
use super::worker::DeskAsk;
use super::{InstallOrder, InstallOrigin, SubmitVerdict, TicketState, submit, ticket_state};
use crate::sample_test_support::switch_rig;

/// 背景のスレッドの代わりに依頼の受信端を持つ窓口。
fn desk_with_worker() -> (World, Receiver<InstallOrder>, WakingSender<DeskAsk>) {
    let mut world = desk_world();
    let (worker, orders) = mpsc::channel();
    let asks = with_desk(&mut world, |desk| {
        desk.worker = Some(worker);
        desk.asks_tx.clone()
    })
    .expect("窓口は据えてある");
    (world, orders, asks)
}

fn hand_over(world: &mut World, ticket: u32, seat: Option<GhostSeatId>) {
    let order = InstallOrder {
        archives: vec![PathBuf::from("C:/a.nar")],
        origin: InstallOrigin::Handoff {
            ticket,
            delete_source: false,
        },
        seat,
    };
    assert_eq!(submit(world, order), SubmitVerdict::Queued);
}

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let (kanade, _) = mpsc::channel();
    let (_, notices) = mpsc::channel();
    add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes: vec![0],
        },
    )
}

#[test]
fn ticket_waits_through_queue_and_work_then_gives_the_ends_once() {
    let (mut world, orders, asks) = desk_with_worker();
    hand_over(&mut world, 1, None);
    hand_over(&mut world, 2, None);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Waiting, "列の中");
    drain(&mut world);
    assert_eq!(orders.try_iter().count(), 1);
    assert_eq!(
        ticket_state(&mut world, 1),
        TicketState::Waiting,
        "扱っている最中"
    );
    assert_eq!(ticket_state(&mut world, 2), TicketState::Waiting, "次の番");
    assert_eq!(ticket_state(&mut world, 3), TicketState::Lost, "知らない札");

    asks.send(DeskAsk::OrderEnds {
        ticket: 1,
        ends: vec![ArchiveEnd::Declined, ArchiveEnd::Abandoned],
    })
    .unwrap();
    drain(&mut world);
    assert_eq!(
        ticket_state(&mut world, 1),
        TicketState::Finished(vec![ArchiveEnd::Declined, ArchiveEnd::Abandoned])
    );
    assert_eq!(
        ticket_state(&mut world, 1),
        TicketState::Lost,
        "取り出した後"
    );
    asks.send(DeskAsk::OrderDone).unwrap();
    drain(&mut world);
    assert_eq!(orders.try_iter().count(), 1, "次の依頼へ進む");
    assert_eq!(ticket_state(&mut world, 2), TicketState::Waiting);
}

#[test]
fn ticket_is_lost_when_the_worker_ends_without_a_result() {
    for end in [DeskAsk::WorkerPanicked, DeskAsk::OrderDone] {
        let (mut world, _orders, asks) = desk_with_worker();
        hand_over(&mut world, 1, None);
        drain(&mut world);
        assert_eq!(ticket_state(&mut world, 1), TicketState::Waiting);
        asks.send(end).unwrap();
        drain(&mut world);
        assert_eq!(ticket_state(&mut world, 1), TicketState::Lost);
    }
}

#[test]
fn ticket_is_lost_when_the_worker_is_gone_before_taking_the_order() {
    let (mut world, orders, _asks) = desk_with_worker();
    drop(orders);
    hand_over(&mut world, 1, None);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Waiting);
    drain(&mut world);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Lost);
}

#[test]
fn ticket_is_lost_when_its_seat_goes_down_in_the_queue() {
    let (mut world, _orders, _asks) = desk_with_worker();
    let (a, b) = (seat(&mut world, "a"), seat(&mut world, "b"));
    with_desk(&mut world, |desk| desk.busy = true);
    hand_over(&mut world, 1, Some(a));
    hand_over(&mut world, 2, Some(b));
    assert_eq!(ticket_state(&mut world, 1), TicketState::Waiting);
    areka_session::seat_closing::on_unwired_close(&mut world, a, 0);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Lost);
    assert_eq!(ticket_state(&mut world, 2), TicketState::Waiting);
}

#[test]
fn exit_loses_the_queued_ticket_and_still_takes_the_running_result() {
    let (mut world, _orders, asks) = desk_with_worker();
    hand_over(&mut world, 1, None);
    drain(&mut world);
    hand_over(&mut world, 2, None);
    assert_eq!(ticket_state(&mut world, 2), TicketState::Waiting);
    let _ = begin_close(&mut world);
    assert_eq!(ticket_state(&mut world, 2), TicketState::Lost);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Waiting);
    let ends = vec![ArchiveEnd::Abandoned];
    asks.send(DeskAsk::OrderEnds {
        ticket: 1,
        ends: ends.clone(),
    })
    .unwrap();
    drain(&mut world);
    assert_eq!(ticket_state(&mut world, 1), TicketState::Finished(ends));
}

/// 本番の道筋（受付 → 窓口 → 背景のスレッド → 手続き → 偽の SHIORI）で、入る書庫 2 本の間に読めない
/// 書庫を挟んで引き渡す。失敗の知らせは 1 件だけゴーストへ届き、残りも入る。
#[test]
fn handed_over_archives_are_deleted_only_when_installed_and_asked() {
    for delete_source in [true, false] {
        let mut rig = switch_rig(vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| {
                standard_script(r"\0A\e")
                    .get("OnInstallBegin", Ok(None))
                    .get("OnInstallBegin", Ok(None))
                    .get("OnInstallBegin", Ok(None))
                    .get("OnInstallCompleteEx", Ok(None))
                    .get("OnInstallCompleteEx", Ok(None))
                    .get("OnInstallComplete", Ok(None))
                    .get("OnInstallComplete", Ok(None))
                    .get("OnInstallFailure", Ok(None))
            })),
        )]);
        rig.boot("A");
        assert!(rig.wait_steady(), "A が定常に着く");

        let dir = TempPath::under_target("install-ticket");
        let first = write_nar(&dir, "first.nar", ghost_nar("first", &[]));
        let broken = dir.child("broken.nar");
        std::fs::write(&broken, b"not a nar").expect("書ける");
        let second = write_nar(&dir, "second.nar", ghost_nar("second", &[]));
        let archives = vec![first, broken, second];
        let order = InstallOrder {
            archives: archives.clone(),
            origin: InstallOrigin::Handoff {
                ticket: 7,
                delete_source,
            },
            seat: None,
        };
        assert_eq!(submit(&mut rig.world, order), SubmitVerdict::Queued);

        let (finished, events) = capture(|| {
            rig.pump_input_until(|rig| {
                let desk = rig.world.non_send::<InstallDesk>();
                desk.queue.is_empty() && !desk.busy
            })
        });
        assert!(finished, "依頼が終わる（期限切れ）: {events:?}");
        let TicketState::Finished(ends) = ticket_state(&mut rig.world, 7) else {
            panic!("結果が届く: {events:?}");
        };
        let words: Vec<_> = ends.iter().map(|end| end_word(Some(end))).collect();
        assert_eq!(words, ["installed", "failed", "installed"]);
        let left: Vec<_> = archives.iter().map(|path| path.exists()).collect();
        assert_eq!(left, [!delete_source, true, !delete_source]);
        let deleted = events_named(&events, "startup_source_deleted").len();
        assert_eq!(deleted, if delete_source { 2 } else { 0 }, "{events:?}");
        assert!(
            events_named(&events, "ghost_switch_requested").is_empty(),
            "{events:?}"
        );
        assert!(rig.shutdown());
    }
}
