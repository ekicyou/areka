use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_actor::{ReplyReceiver, reply_channel};
use areka_kanade::{KanadeMsg, KanadeNotice, RaiseOutcome};
use areka_placement::seat::{GhostSeatId, forget_seat};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use bevy_ecs::world::World;
use log_capture_kit::capture;
use wintf::ecs::world::WakingSender;

use crate::install::desk::{InstallDesk, desk_world, drain, with_desk};
use crate::install::worker::DeskAsk;
use crate::install::{InstallOrder, InstallOrigin, submit};
use crate::session_tests::events_named;
use crate::update::update_test_support::raised;

struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    _notices: Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    Seat {
        id,
        kanade: kanade_rx,
        _notices: notice_tx,
    }
}

fn ids(kanade: &Receiver<KanadeMsg>) -> Vec<String> {
    raised(kanade).into_iter().map(|(id, _, _)| id).collect()
}

fn ask_raise(asks: &WakingSender<DeskAsk>, resend: bool) -> ReplyReceiver<RaiseOutcome> {
    let (reply, answer) = reply_channel();
    asks.send(DeskAsk::Raise {
        id: "OnInstallComplete",
        references: Vec::new(),
        resend,
        reply,
    })
    .expect("窓口の頼みの受信端は生きている");
    answer
}

fn order(seat: Option<GhostSeatId>) -> InstallOrder {
    InstallOrder {
        archives: vec![PathBuf::from("x.nar")],
        origin: InstallOrigin::Menu,
        seat,
    }
}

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

#[test]
fn closing_one_seat_drops_its_install_work_and_records_it_under_the_unseated_seat() {
    let (mut world, orders, asks) = desk_with_worker();
    let a = seat(&mut world, "a");
    let b = seat(&mut world, "b");
    submit(&mut world, order(Some(b.id)));
    drain(&mut world);
    assert_eq!(orders.try_iter().count(), 1, "B の注文を背景へ渡す");
    let _sent = ask_raise(&asks, false);
    drain(&mut world);
    let held = ask_raise(&asks, true);
    submit(&mut world, order(Some(b.id)));
    drain(&mut world);
    assert!(
        world.non_send::<InstallDesk>().held.is_some(),
        "送り直しの頼みは定常を待って手元に残る"
    );
    let _ = (a.kanade.try_iter().count(), b.kanade.try_iter().count());

    let ((), events) =
        capture(|| areka_session::seat_closing::on_unwired_close(&mut world, b.id, 0));

    let unseated = events_named(&events, "seat_unseated");
    assert_eq!(unseated.len(), 1, "B を降ろす: {events:?}");
    let dropped = events_named(&events, "seat_work_dropped");
    let mut kinds: Vec<_> = dropped
        .iter()
        .map(|e| {
            (
                e.field_str("kind").unwrap_or(""),
                e.field_str("stage").unwrap_or(""),
            )
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        vec![
            ("install_event", "held"),
            ("install_order", "queued"),
            ("install_order", "running"),
        ],
        "B あての保留・待っている注文・走っている注文を記録する: {events:?}"
    );
    for e in &dropped {
        assert_eq!(
            e.field("seat"),
            unseated[0].field("seat"),
            "降ろした席で辿れる"
        );
        assert_eq!(e.field_str("ghost"), Some("b"), "ゴーストの名前を残す");
    }
    let desk = world.non_send::<InstallDesk>();
    assert!(
        desk.held.is_none() && desk.queue.is_empty(),
        "B あての仕掛かりは残らない"
    );
    assert!(held.recv().is_err(), "捨てた保留の返事は閉じる");
    drain(&mut world);
    assert_eq!(
        ids(&a.kanade),
        ["OnOtherGhostClosed"],
        "A へは B が閉じた知らせだけが届き、インストールの仕事は届かない"
    );
}

#[test]
fn forgetting_the_last_seat_drops_orderless_work_with_a_record() {
    let (mut world, _orders, asks) = desk_with_worker();
    with_desk(&mut world, |desk| desk.busy = true);
    let held = ask_raise(&asks, false);
    drain(&mut world);
    submit(&mut world, order(None));
    {
        let desk = world.non_send::<InstallDesk>();
        assert!(
            desk.held.as_ref().is_some_and(|h| h.seat.is_none()),
            "席が無いうちの保留は席を持たない"
        );
        assert_eq!(desk.queue.len(), 1);
    }
    let a = seat(&mut world, "a");

    let ((), events) = capture(|| forget_seat(&mut world, a.id));

    let dropped = events_named(&events, "orderless_dropped");
    let mut kinds: Vec<_> = dropped
        .iter()
        .map(|e| e.field_str("kind").unwrap_or(""))
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, vec!["install_event", "install_order"], "{events:?}");
    let desk = world.non_send::<InstallDesk>();
    assert!(
        desk.held.is_none() && desk.queue.is_empty(),
        "宛先の無い仕掛かりは残らない"
    );
    assert!(held.recv().is_err(), "捨てた保留の返事は閉じる");
}

#[test]
fn after_the_startup_seat_goes_down_an_orderless_order_lands_on_the_remaining_seat() {
    let (mut world, orders, asks) = desk_with_worker();
    let a = seat(&mut world, "a");
    let b = seat(&mut world, "b");
    submit(&mut world, order(None));
    drain(&mut world);
    assert_eq!(orders.try_iter().count(), 1, "席なしの注文を背景へ渡す");
    let _first = ask_raise(&asks, false);
    drain(&mut world);
    let at_a: Vec<_> = a.kanade.try_iter().collect();
    assert_eq!(at_a.len(), 1, "席が揃っているうちは起動の席へ当たる");
    assert_eq!(b.kanade.try_iter().count(), 0);

    areka_session::seat_closing::on_unwired_close(&mut world, a.id, 0);
    let _second = ask_raise(&asks, false);
    drain(&mut world);

    assert_eq!(
        (
            crate::install::order_seat::order_seat(&world),
            ids(&a.kanade),
            ids(&b.kanade),
        ),
        (
            Some(b.id),
            vec![],
            vec![
                "OnOtherGhostClosed".to_owned(),
                "OnInstallComplete".to_owned()
            ]
        ),
        "起動の席が降りた後は残った席へ当たる（その前に A が閉じた知らせが届く）"
    );
}
