//! 交代モードの入り切りのテスト（窓・隠す側のトークの中断・待っていた台本の再生・断り）。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use areka_ghost::Admission;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::{KanadeMsg, StatusQueryReply};
use areka_runtime::spine::RecordedCall;
use areka_talk::StartKind;
use dola::TimeSpan;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::board::SwitchCause;
use super::gate::tests::{fields, some, start, world_at};
use super::windows::tests::{Seat, marks, seat};
use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::seat_closing::{begin_app_ending, request_close, request_close_all};
use areka_interface::seat_closing::SeatClosing;

pub(super) fn board(world: &World) -> MutexGuard<'_, Board> {
    lock(&world.resource::<GhostSwap>().board)
}

/// 窓（HWND は偽）と門を持つ席が並ぶ、交代モードが切の World。
pub(super) fn off_with<const N: usize>(names: [&str; N]) -> (World, [Seat; N]) {
    let mut world = world_at(&Arc::new(Mutex::new(at_ms(0))));
    world.insert_resource(crate::body_systems::NO_BODY);
    world.init_resource::<SeatClosing>();
    let seats = names.map(|name| seat(&mut world, name));
    (world, seats)
}

fn hidden<const N: usize>(world: &World, seats: &[Seat; N]) -> [Vec<bool>; N] {
    std::array::from_fn(|i| marks(world, seats[i].id))
}

/// 入れると操作した席だけが出たまま残りが隠れ、切ると全員が出て、待っていた台本を届いた順に放す。
#[test]
fn toggling_shows_only_the_operated_ghost_and_then_everyone() {
    let (mut world, seats) = off_with(["A", "B", "C"]);
    let [a, b, c] = &seats;

    let (entered, events) = capture(|| toggle(&mut world, b.id));
    assert!(entered);
    assert_eq!(
        hidden(&world, &seats),
        [vec![true; 4], vec![false; 4], vec![true; 4]]
    );
    let record = events_named(&events, "ghost_swap_entered");
    assert_eq!(record.len(), 1);
    assert_eq!(
        fields(record[0], ["seat", "ghost", "hidden"]),
        some([&b.id.to_string(), "B", "2"])
    );
    assert!(events_named(&events, "ghost_swap_dropped").is_empty());

    for (seat, talk_id, ghost) in [(c, 1, "C"), (a, 2, "A")] {
        let held = seat
            .gate
            .admit(&start(talk_id, ghost, StartKind::Replacing));
        assert_eq!(held, Admission::Hold);
    }
    let reserved = board(&world).key_at(a.id).expect("結んだ鍵");
    board(&world)
        .request_handover(reserved, SwitchCause::GhostSwitch)
        .expect("予約できる");

    let (entered, events) = capture(|| toggle(&mut world, c.id));
    assert!(!entered);
    assert_eq!(hidden(&world, &seats), [(); 3].map(|()| vec![false; 4]));
    assert_eq!(events_named(&events, "ghost_swap_left").len(), 1);
    // 偽の席には dispatcher が無いので、放した先が無いことの記録に届いた順が出る。
    let order: Vec<_> = events_named(&events, "ghost_swap_release_undelivered")
        .into_iter()
        .map(|e| fields(e, ["ghost", "talk_id", "position"]))
        .collect();
    assert_eq!(order, [some(["C", "1", "1"]), some(["A", "2", "2"])]);
    let dropped = events_named(&events, "ghost_swap_switch_refused");
    assert_eq!(
        fields(dropped[0], ["seat", "ghost", "cause", "reason"]),
        some([&a.id.to_string(), "A", "GhostSwitch", "mode_left"])
    );
}

/// 全員の終了の最中は入りも切りも断り、窓を動かさずに理由を記録する。
#[test]
fn toggling_is_refused_while_everyone_is_closing() {
    let closings: [fn(&mut World, GhostSeatId); 3] = [
        |world, seat| request_close_all(world, seat, 0),
        |world, _| begin_app_ending(world),
        |world, _| drop(board(world).suspend()),
    ];
    // 「すべて終了」は隠れている席を降ろすので、残っている席の窓だけを見る。
    let state = |world: &World| {
        let left = super::seats(world);
        let marks: Vec<_> = left.iter().map(|&seat| marks(world, seat)).collect();
        (left, marks, board(world).mode())
    };
    for close in closings {
        for on in [false, true] {
            let (mut world, seats) = off_with(["A", "B"]);
            if on {
                assert!(toggle(&mut world, seats[0].id));
            }
            close(&mut world, seats[0].id);
            let before = state(&world);

            let (entered, events) = capture(|| toggle(&mut world, seats[0].id));

            assert!(!entered);
            assert_eq!(state(&world), before);
            let refused = events_named(&events, "ghost_swap_switch_refused");
            assert_eq!(refused.len(), 1);
            assert_eq!(
                fields(refused[0], ["seat", "ghost", "reason"]),
                some([&seats[0].id.to_string(), "A", "closing"])
            );
        }
    }
}

/// 門の無い席（SHIORI へ結べずに起きたゴースト）は表示中にできないので、入れるのを断る。
#[test]
fn entering_from_a_seat_without_a_gate_is_refused() {
    let (mut world, seats) = off_with(["A", "B"]);
    let key = board(&world).key_at(seats[0].id).expect("結んだ鍵");
    drop(board(&world).retire(key));

    let (entered, events) = capture(|| toggle(&mut world, seats[0].id));

    assert!(!entered);
    assert_eq!(board(&world).mode(), Mode::Off);
    assert_eq!(
        fields(
            events_named(&events, "ghost_swap_switch_refused")[0],
            ["reason"]
        ),
        some(["no_gate"])
    );
}

/// 入れた時点で終了を受け付けている席の別れの台詞は、隠れても持たれない。
#[test]
fn ghost_already_closing_keeps_its_farewell_when_entering() {
    let (mut world, seats) = off_with(["A", "B", "C"]);
    request_close(&mut world, seats[1].id, 0);

    assert!(toggle(&mut world, seats[0].id));

    let answers = [(1, "B"), (2, "C")]
        .map(|(i, name)| seats[i].gate.admit(&start(1, name, StartKind::Replacing)));
    assert_eq!(answers, [Admission::Pass, Admission::Hold]);
}

const CHOICE: &str = r"\0\q[yes,OnYes]\e";

/// 起動の台本に `on_boot` を返し、時刻のイベントに黙って答える偽の SHIORI。
fn ghost(on_boot: &'static str) -> FakeShiori {
    FakeShiori::Scripted(Box::new(move || {
        standard_script(on_boot).get("OnSecondChange", Ok(None))
    }))
}

/// `scripts` の起動の台本を持つゴーストの検体。
fn rig(scripts: Vec<(&'static str, &'static str)>) -> SwitchRig {
    let mut rig = SwitchRig::new(scripts.into_iter().map(|(f, s)| (f, ghost(s))).collect());
    rig.add_ghost_copy("C");
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig
}

pub(super) fn boot_extra(rig: &mut SwitchRig, folder: &str) -> GhostSeatId {
    let dir = rig.root.ghost_dir(folder);
    boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::TestEntry).expect("2 体目以降")
}

pub(super) fn status(rig: &SwitchRig, seat: GhostSeatId) -> StatusQueryReply {
    let (reply, answer) = areka_actor::reply_channel();
    let seats = rig.world.non_send::<GhostSeats>();
    let kanade = seats.get(seat).and_then(|s| s.kanade()).expect("kanade");
    kanade
        .send(KanadeMsg::StatusQuery { reply })
        .expect("kanade が動いている");
    answer
        .recv_timeout(Duration::from_secs(10))
        .expect("状態の答え")
}

/// 台詞の時計を進めながら、`seats` の全員が選択肢の答えを待つまで回す。
pub(super) fn until_choosing(rig: &SwitchRig, seats: &[GhostSeatId]) -> bool {
    let mut at = dola::now();
    rig.wait_for(|| {
        at = at + TimeSpan::from_millis(100);
        seats.iter().all(|&seat| {
            let sessions = rig.world.non_send::<GhostSeats>();
            let dispatcher = sessions.get(seat).and_then(|s| s.dispatcher());
            let _ = dispatcher
                .expect("dispatcher")
                .send(DispatcherMsg::Tick { now: at });
            choosing(rig, seat)
        })
    })
}

pub(super) fn until_idle(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    rig.wait_for(|| !status(rig, seat).render().contains("talking"))
}

fn choosing(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    status(rig, seat).render().contains("choosing")
}

pub(super) fn named<const N: usize>(
    events: &[CapturedEvent],
    event: &str,
    keys: [&str; N],
) -> Vec<[Option<String>; N]> {
    events_named(events, event)
        .into_iter()
        .map(|e| fields(e, keys))
        .collect()
}

fn down(rig: &mut SwitchRig, extra: &[GhostSeatId]) -> bool {
    let extra_down = extra.iter().all(|&seat| {
        let session = take_seat_session_for_test(&mut rig.world, seat);
        session.is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok())
    });
    extra_down & rig.shutdown()
}

/// 入れると、隠す側の選択肢の待ちだけが番号つきで止まり、次の刻みから GET の `OnSecondChange` が届く。
/// 利用者の中断のイベントは出ず、表示中のゴーストの選択肢の待ちは続く。
#[test]
fn entering_stops_only_the_hidden_talk_and_the_ghost_is_free_at_the_next_tick() {
    let mut rig = rig(vec![("A", CHOICE), ("B", CHOICE)]);
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let b = boot_extra(&mut rig, "B");
    let ready = until_choosing(&rig, &[a, b]);

    let (entered, events) = capture(|| toggle(&mut rig.world, a));
    let b_idle = until_idle(&rig, b);
    let a_kept = choosing(&rig, a);
    rig.world
        .non_send::<GhostSeats>()
        .get(b)
        .and_then(|s| s.kanade())
        .expect("B の kanade")
        .send(KanadeMsg::Tick { now: dola::now() })
        .expect("kanade が動いている");
    let b_calls = || rig.calls("B").concat();
    let second = |call: &RecordedCall| match call {
        RecordedCall::Get { id, references } if id == "OnSecondChange" => {
            Some(references.get(3).cloned())
        }
        _ => None,
    };
    let b_asked = rig.wait_for(|| b_calls().iter().any(|c| second(c).is_some()));
    let b_calls = b_calls();

    // 表示中だった A のトークが続いていたことを、A を隠す側にして止まることで確かめる。
    assert!(!toggle(&mut rig.world, a));
    let (_, swapped) = capture(|| toggle(&mut rig.world, b));
    let a_idle = until_idle(&rig, a);
    let down = down(&mut rig, &[b]);

    assert_eq!((ready, entered, b_idle, a_kept), (true, true, true, true));
    assert_eq!(
        named(&events, "ghost_swap_dropped", ["seat", "reason"]),
        [some([&b.to_string(), "hidden_on_enter"])]
    );
    assert!(b_asked);
    assert_eq!(
        b_calls.iter().filter_map(second).collect::<Vec<_>>(),
        [Some("1".to_owned())]
    );
    assert!(
        !b_calls.iter().any(|c| matches!(c,
            RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } if id.starts_with("OnBalloon"))),
        "{b_calls:?}"
    );
    assert_eq!(
        named(&swapped, "ghost_swap_dropped", ["seat"]),
        [some([&a.to_string()])]
    );
    assert_eq!((a_idle, down), (true, true));
}

/// 切ると、待っていた台本が届いた順に放され、それぞれのゴーストで実際に再生される。
#[test]
fn leaving_plays_every_waiting_script_in_arrival_order() {
    let mut rig = rig(vec![("A", ""), ("B", CHOICE), ("C", CHOICE)]);
    board(&rig.world).enter_remembered();
    rig.boot("A");
    let held = ["C", "B"].map(|folder| {
        let seat = boot_extra(&mut rig, folder);
        let key = board(&rig.world).key_at(seat).expect("結んだ鍵");
        let waits = rig.wait_for(|| board(&rig.world).held_by(key).is_some());
        (seat, waits)
    });
    let [(c, c_held), (b, b_held)] = held;

    let (entered, events) = capture(|| toggle(&mut rig.world, b));
    let played = until_choosing(&rig, &[b, c]);

    assert!(toggle(&mut rig.world, GhostSeatId::FIRST));
    let idle = [b, c].map(|seat| until_idle(&rig, seat));
    let down = down(&mut rig, &[b, c]);

    assert_eq!((c_held, b_held, entered, played), (true, true, false, true));
    assert_eq!(
        named(&events, "ghost_swap_released", ["seat", "position"]),
        [some([&c.to_string(), "1"]), some([&b.to_string(), "2"])]
    );
    assert_eq!(
        named(&events, "ghost_swap_left", ["released"]),
        [some(["2"])]
    );
    assert_eq!((idle, down), ([true, true], true));
}
