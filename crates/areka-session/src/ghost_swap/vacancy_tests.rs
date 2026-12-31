//! 席が居なくなった時のテスト（次の 1 体が出る・降りた席へは替わらない・既定のゴーストは隠れたまま起きる）。

use areka_ghost::Admission;
use areka_talk::{StartKind, StartTalk, TalkId};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::world::tick_waker::testing;

use super::director::tests::{clock, hold, on_with, play_out, shown, tick};
use super::enter_tests::{board, boot_extra, named};
use super::gate::tests::{admit_at, some, start};
use super::handover::forget_seat;
use super::operation_tests::{ghost, rig, run, settled};
use super::windows::tests::Seat;
use super::*;
use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
use crate::ghost_session::ghost_seats::{install as install_seats, unseat};
use crate::ghost_switch::switch_in_flight;
use crate::ghost_switch_test_support::FakeShiori;
use crate::seat_closing::request_close;
use crate::seat_closing::stop_tests::finish;
use areka_interface::swap_board::board::{SwitchCause, Turn};

fn three() -> (World, [Seat; 3]) {
    let (mut world, seats) = on_with(&clock(), ["A", "B", "C"]);
    install_seats(&mut world);
    (world, seats)
}

/// 表示中の席自身の台本を、待ち行列の先頭に並べる。
fn hold_own_first(world: &World, seat: GhostSeatId, ghost: &str) {
    // ほかに待つ台本が在る間だけ、表示中のゴーストの「話していないときだけ」の開始が並ぶ。
    let other = {
        let mut board = board(world);
        let other = board.enroll();
        let _ = board.admit(other, &StartTalk::new(TalkId(1), "x"), dola::now());
        other
    };
    let (answer, _) = admit_at(world, seat, &start(50, ghost, StartKind::WhenIdle));
    assert_eq!(answer, Admission::Hold);
    drop(board(world).retire(other));
}

fn dropped(events: &[CapturedEvent]) -> Vec<[Option<String>; 4]> {
    named(
        events,
        "ghost_swap_dropped",
        ["seat", "ghost", "talk_id", "reason"],
    )
}

/// 表示中の席が降りると、その席自身の先頭の台本は外れ、次に待っている台本の持ち主が出る。
#[test]
fn vacated_display_passes_its_own_waiting_script_over_to_the_next_owner() {
    let (mut world, [a, b, c]) = three();
    hold_own_first(&world, a.id, "A");
    hold(&c, 3, "C");

    let (_, events) = capture(|| unseat(&mut world, a.id));
    tick(&mut world);

    assert_eq!(
        dropped(&events),
        [some([&a.id.to_string(), "A", "50", "owner_stopped"])]
    );
    assert_eq!(
        [shown(&world, &b), shown(&world, &c)],
        [Some(false), Some(true)]
    );
}

/// 台本と予約を持つ隠れている席が降りると、両方を外して記録し、表示はその席へ替わらない。
#[test]
fn display_never_switches_to_a_hidden_seat_that_left() {
    let (mut world, [a, b, c]) = three();
    hold(&b, 2, "B");
    let key = board(&world).key_at(b.id).expect("結んだ鍵");
    board(&world)
        .request_handover(key, SwitchCause::GhostCall)
        .expect("予約できる");

    // 門は落とさない（実行系の後始末は後から終わる）。
    let (_, events) = capture(|| unseat(&mut world, b.id));
    tick(&mut world);

    let seat = b.id.to_string();
    assert_eq!(dropped(&events), [some([&seat, "B", "2", "owner_stopped"])]);
    assert_eq!(
        named(
            &events,
            "ghost_swap_switch_refused",
            ["seat", "ghost", "cause", "reason"]
        ),
        [some([&seat, "B", "GhostCall", "target_stopped"])]
    );
    assert_eq!(board(&world).displayed_seat(), Some(a.id));
    assert_eq!(
        [shown(&world, &a), shown(&world, &c)],
        [Some(true), Some(false)]
    );
}

/// 席が降りたら進行役を起こす（次の刻みを待つ物がほかに無くても次の 1 体が出る）。
#[test]
fn leaving_seat_wakes_the_director() {
    let _lock = testing::lock();
    let (mut world, [a, ..]) = three();
    testing::clear();
    forget_seat(&mut world, a.id);
    assert!(testing::woken());
}

/// 表示中のゴーストだけが終わると残りの 1 体が出て、以後の台本は待たされない。
#[test]
fn last_remaining_ghost_is_shown_and_talks_normally() {
    let mut rig = rig(vec![("A", ghost("", &[])), ("B", ghost("", &[]))]);
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let b = boot_extra(&mut rig, "B");
    let ready = settled(&mut rig, &[a, b]);
    assert!(toggle(&mut rig.world, b));

    request_close(&mut rig.world, b, 0);
    let left = run(&mut rig, |rig| !seats(&rig.world).contains(&b));
    let events = tick(&mut rig.world);
    let displayed = displayed_seat(&rig.world);
    let answers = [StartKind::WhenIdle, StartKind::Replacing]
        .map(|kind| admit_at(&rig.world, a, &start(90, "A", kind)).0);
    finish(&mut rig);

    assert_eq!((ready, left, displayed), (true, true, Some(a)));
    assert_eq!(
        named(&events, "ghost_swap_switched", ["to_seat", "cause"]),
        [some([&a.to_string(), "Vacancy"])]
    );
    assert_eq!(answers, [Admission::Pass; 2]);
}

/// 表示中のゴーストが自分の台本を先頭に待たせたまま異常で降りても、残りのゴーストが出る。
#[test]
fn fault_of_the_displayed_ghost_shows_the_remaining_one() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        (default, ghost("", &[])),
        ("B", FakeShiori::ConnectFail),
    ]);
    rig.plant_boot_record(default);
    rig.boot(default);
    let a = GhostSeatId::FIRST;
    let ready = settled(&mut rig, &[a]);
    let b = boot_extra(&mut rig, "B");
    assert!(toggle(&mut rig.world, b));
    hold_own_first(&rig.world, b, "B");

    let (left, events) = capture(|| run(&mut rig, |rig| !seats(&rig.world).contains(&b)));
    tick(&mut rig.world);
    let displayed = displayed_seat(&rig.world);
    finish(&mut rig);

    assert_eq!((ready, left, displayed), (true, true, Some(a)));
    let gone = dropped(&events);
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert_eq!(gone[0][3].as_deref(), Some("owner_stopped"));
}

/// 隠れていた席が異常で止まると、既定のゴーストは隠れたまま起き、起動の台本は番を待ってから再生される。
#[test]
fn fault_of_a_hidden_ghost_boots_the_default_hidden_with_its_script_waiting() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", ghost("", &[])),
        ("B", FakeShiori::ConnectFail),
        (default, ghost(r"\0hello\e", &[])),
    ]);
    rig.plant_boot_record(default);
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let ready = settled(&mut rig, &[a]);
    let b = boot_extra(&mut rig, "B");
    assert!(toggle(&mut rig.world, a));

    let waiting = |world: &World| {
        let board = board(world);
        board.key_at(b).and_then(|key| board.held_by(key)).is_some()
    };
    let booted = run(&mut rig, |rig| {
        !rig.calls(default).is_empty()
            && switch_in_flight(&rig.world, b).is_none()
            && waiting(&rig.world)
    });
    let during = (displayed_seat(&rig.world), seats(&rig.world));
    let hidden = board(&rig.world).is_hidden(b);
    tick(&mut rig.world);
    let after = displayed_seat(&rig.world);
    let playing = board(&rig.world).turn_due(dola::now()) == Turn::Playing;
    let played = play_out(&rig, b);
    finish(&mut rig);

    assert_eq!((ready, booted, hidden), (true, true, true));
    assert_eq!(during, (Some(a), vec![a, b]));
    assert_eq!((after, playing, played), (Some(b), true, true));
}
