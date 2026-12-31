//! 1 体の終了を受け付けた席のテスト（別れの台詞を待たせない・その間は表示を替えない・次の 1 体に選ばない）。

use areka_ghost::Admission;
use areka_runtime::spine::RecordedCall;
use areka_talk::StartKind;
use dola::time::testing::at_ms;
use log_capture_kit::capture;

use super::director::tests::{clock, hold, on_with, set, shown, talk, tick};
use super::enter_tests::{board, boot_extra, named};
use super::gate::tests::{some, start};
use super::operation_tests::{ghost, rig, run, settled};
use super::*;
use crate::seat_closing::request_close;
use crate::seat_closing::stop_tests::finish;
use areka_interface::seat_closing::SeatClosing;
use areka_interface::swap_board::board::{OCCUPANCY, SwitchCause, Turn};

/// 隠れている席の終了を受け付けると、待っていた台本と予約を捨て、別れの台詞は待たされない。
#[test]
fn farewell_of_a_closing_ghost_is_not_held() {
    let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    world.init_resource::<SeatClosing>();
    for (i, (seat, name)) in [(&b, "B"), (&c, "C")].into_iter().enumerate() {
        hold(seat, i as u64 + 1, name);
    }
    let key = board(&world).key_at(b.id).expect("結んだ鍵");
    board(&world)
        .request_handover(key, SwitchCause::GhostCall)
        .expect("予約できる");

    let ((), events) = capture(|| request_close(&mut world, b.id, 0));

    let seat = b.id.to_string();
    assert_eq!(
        named(
            &events,
            "ghost_swap_dropped",
            ["seat", "ghost", "talk_id", "reason"]
        ),
        [some([&seat, "B", "1", "closing"])]
    );
    assert_eq!(
        named(
            &events,
            "ghost_swap_switch_refused",
            ["seat", "cause", "reason"]
        ),
        [some([&seat, "GhostCall", "target_stopped"])]
    );
    let answers = [(&b, "B"), (&c, "C")]
        .map(|(seat, name)| seat.gate.admit(&start(9, name, StartKind::Replacing)));
    assert_eq!(answers, [Admission::Pass, Admission::Hold]);
    drop(a);
}

/// 表示中のゴーストが止まりかけの間は、番が来ていても表示を替えない。
#[test]
fn no_switch_while_the_displayed_ghost_is_closing() {
    for closing in [false, true] {
        let now = clock();
        let (mut world, [a, b]) = on_with(&now, ["A", "B"]);
        world.init_resource::<SeatClosing>();
        talk(&a, 1, "A");
        hold(&b, 2, "B");
        if closing {
            request_close(&mut world, a.id, 0);
        }
        set(&now, at_ms(0) + OCCUPANCY);
        tick(&mut world);
        assert_eq!(
            [shown(&world, &a), shown(&world, &b)],
            [Some(closing), Some(!closing)]
        );
    }
}

/// 表示中の席が降りた時、止まりかけの席を次の 1 体に選ばない。
#[test]
fn closing_ghost_is_never_chosen_for_the_vacant_display() {
    let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    world.init_resource::<SeatClosing>();
    request_close(&mut world, b.id, 0);
    assert!(board(&world).vacate(a.id).held.is_empty());
    tick(&mut world);
    assert_eq!(
        [shown(&world, &b), shown(&world, &c)],
        [Some(false), Some(true)]
    );
}

/// 終了を受け付けたゴーストの別れの台詞の最中に、ほかのゴーストから交代モードに入ると、別れの台詞は
/// 止まり、終了はそのまま最後まで進む。
#[test]
fn farewell_stopped_by_entering_still_lets_the_ghost_go() {
    let farewell = ghost("", &[("OnClose", r"\0bye\e")]);
    let mut rig = rig(vec![("A", ghost("", &[])), ("B", farewell)]);
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let b = boot_extra(&mut rig, "B");
    let ready = settled(&mut rig, &[a, b]);

    assert!(toggle(&mut rig.world, b));
    request_close(&mut rig.world, b, 0);
    // 台詞の時計を進めないので、別れの台詞は自分では終わらない。
    let talking = rig.wait_for(|| board(&rig.world).turn_due(dola::now()) == Turn::Playing);
    assert!(!toggle(&mut rig.world, b));
    let (entered, events) = capture(|| toggle(&mut rig.world, a));
    let gone = rig.wait_for(|| {
        let calls = rig.calls("B").concat();
        calls.iter().any(|c| matches!(c, RecordedCall::Unload))
    });
    let left = run(&mut rig, |rig| !seats(&rig.world).contains(&b));
    finish(&mut rig);

    assert_eq!((ready, talking, entered), (true, true, true));
    assert_eq!(
        named(&events, "ghost_swap_dropped", ["seat", "reason"]),
        [some([&b.to_string(), "hidden_on_enter"])]
    );
    assert_eq!((gone, left), (true, true));
}
