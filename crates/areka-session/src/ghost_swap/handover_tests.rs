//! ゴーストの切り替えを表示の切り替えにするテスト（予約の順・断り・予約の外れ）。

use std::sync::mpsc;

use areka_ghost::Admission;
use areka_kanade::ChangeOrigin;
use areka_kanade::talk::{StartKind, TalkId};
use areka_runtime::change_cue::ChangeRequestRaw;
use areka_runtime::spine::RecordedCall;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::world::tick_waker::testing;

use super::super::board::Turn;
use super::super::director::tests::{clock, on_with, shown, tick};
use super::super::enter_tests::{board, boot_extra, named, until_idle};
use super::super::gate::tests::{admit_at, some, start};
use super::super::operation_tests::{ghost, rig, settled};
use super::super::{displayed_seat, mark_closing, suspend, toggle};
use super::*;
use crate::ghost_switch::{
    ChangeRx, GhostSpec, SwitchRequest, SwitchVerdict, drain_change_requests, request_ghost_switch,
    switch_in_flight,
};
use crate::ghost_switch_test_support::SwitchRig;
use crate::seat_closing::stop_tests::finish;

/// A・`extra` を起こし、A を表示中にして交代モードに入れる。C は目録に在る。
fn swapping<const N: usize>(extra: [&str; N]) -> (SwitchRig, GhostSeatId, [GhostSeatId; N]) {
    let mut rig = rig(["A", "B", "C"].map(|f| (f, ghost("", &[]))).into());
    rig.add_ghost_copy("C");
    rig.plant_boot_record("C");
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let extra = extra.map(|folder| boot_extra(&mut rig, folder));
    let everyone: Vec<_> = [a].into_iter().chain(extra).collect();
    assert!(settled(&mut rig, &everyone));
    assert!(toggle(&mut rig.world, a));
    (rig, a, extra)
}

fn ask(world: &mut World, seat: GhostSeatId, ghost: GhostSpec) -> SwitchVerdict {
    let request = SwitchRequest {
        ghost,
        raise_event: true,
        origin: ChangeOrigin::Manual,
        boot_event: None,
    };
    request_ghost_switch(world, seat, request)
}

fn folder(name: &str) -> GhostSpec {
    GhostSpec::Folder(name.to_owned())
}

fn refusals(events: &[CapturedEvent]) -> Vec<[Option<String>; 4]> {
    let keys = ["seat", "ghost", "cause", "reason"];
    named(events, "ghost_swap_switch_refused", keys)
}

/// メニューからも台本からも、隠れている相手へはトークの切れ目で、待ち行列より先に替わる。
/// どの SHIORI も降りず、切り替えのイベントも出ない。
#[test]
fn switch_to_a_hidden_ghost_swaps_the_display_before_the_queue() {
    for from_script in [false, true] {
        let (mut rig, a, [b, c]) = swapping(["B", "C"]);
        let (playing, _) = admit_at(&rig.world, a, &start(90, "A", StartKind::Replacing));
        let (queued, _) = admit_at(&rig.world, b, &start(91, "B", StartKind::Replacing));

        if from_script {
            let (tx, rx) = mpsc::channel();
            areka_placement::seat::put_in_seat_map(&mut rig.world, a, ChangeRx(rx));
            let raw = ChangeRequestRaw {
                name: "C".to_owned(),
                raise_event: true,
            };
            tx.send(raw).expect("受信端が在る");
            drain_change_requests(&mut rig.world);
        } else {
            let verdict = ask(&mut rig.world, a, folder("C"));
            assert_eq!(verdict, SwitchVerdict::DisplaySwitched);
        }
        tick(&mut rig.world);
        let during = displayed_seat(&rig.world);
        {
            let mut board = board(&rig.world);
            let key = board.key_at(a).expect("結んだ鍵");
            assert!(board.ended(key, TalkId(90), dola::now()));
        }
        let events = tick(&mut rig.world);
        let after = displayed_seat(&rig.world);
        let waiting = {
            let board = board(&rig.world);
            board.key_at(b).and_then(|key| board.held_by(key)).is_some()
        };
        let reserved = [a, b, c].map(|seat| switch_in_flight(&rig.world, seat).is_some());
        // 状態の答えを待てば、先に送られた指示は全部 SHIORI へ届いている。
        assert!([a, b, c].iter().all(|&seat| until_idle(&rig, seat)));
        let calls = ["A", "B", "C"].map(|folder| rig.calls(folder));
        finish(&mut rig);

        assert_eq!((playing, queued), (Admission::Pass, Admission::Hold));
        assert_eq!((during, after), (Some(a), Some(c)), "台本={from_script}");
        assert!(waiting, "待ち行列の台本は残る");
        assert_eq!(
            named(&events, "ghost_swap_switched", ["to_seat", "cause"]),
            [some([&c.to_string(), "GhostSwitch"])]
        );
        assert_eq!(reserved, [false; 3]);
        for calls in calls {
            assert_eq!(calls.len(), 1, "読み込み直さない");
            let told = calls.concat().into_iter().any(|call| match call {
                RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } => {
                    id.starts_with("OnGhostChang") || id.starts_with("OnOtherGhostChanged")
                }
                RecordedCall::Unload => true,
            });
            assert!(!told, "降ろさず、切り替えのイベントを送らない");
        }
    }
}

/// 隠れている席からの要求は、相手が動いていてもいなくても断り、見つからない相手は今の記録のまま断る。
#[test]
fn requests_that_cannot_be_served_leave_the_display_alone() {
    let (mut rig, a, [b]) = swapping(["B"]);

    let (verdicts, events) = capture(|| {
        [(b, "A"), (b, "C"), (a, "nobody")].map(|(seat, to)| ask(&mut rig.world, seat, folder(to)))
    });
    tick(&mut rig.world);
    let displayed = displayed_seat(&rig.world);
    let reserved = [a, b].map(|seat| switch_in_flight(&rig.world, seat).is_some());
    finish(&mut rig);

    assert_eq!(
        verdicts,
        [
            SwitchVerdict::NotDisplayed,
            SwitchVerdict::NotDisplayed,
            SwitchVerdict::NotFound
        ]
    );
    let refused = some([&b.to_string(), "B", "GhostSwitch", "not_displayed"]);
    assert_eq!(refusals(&events), [refused.clone(), refused]);
    let unknown = named(&events, "ghost_switch_unknown", ["seat", "reason"]);
    assert_eq!(unknown, [some([&a.to_string(), "name"])]);
    assert_eq!((displayed, reserved), (Some(a), [false; 2]));
}

/// 予約は進行役を起こし、重ねた予約は前の予約を置き換えて記録する。
#[test]
fn reservation_wakes_the_director_and_replaces_the_previous_one() {
    let _lock = testing::lock();
    let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    testing::clear();
    let first = to_running(&world, a.id, b.id, SwitchCause::GhostSwitch);
    let woken = testing::woken();
    let (second, events) = capture(|| to_running(&world, a.id, c.id, SwitchCause::GhostCall));
    tick(&mut world);

    assert_eq!((first, woken, second), (Ok(()), true, Ok(())));
    assert_eq!(
        refusals(&events),
        [some([&b.id.to_string(), "B", "GhostSwitch", "replaced"])]
    );
    assert_eq!(
        named(
            &events,
            "ghost_swap_switch_reserved",
            ["seat", "to_seat", "cause"]
        ),
        [some([&a.id.to_string(), &c.id.to_string(), "GhostCall"])]
    );
    assert_eq!(
        [&a, &b, &c].map(|seat| shown(&world, seat)),
        [Some(false), Some(false), Some(true)]
    );
}

/// 予約の相手が替わる前に終了に入ると、予約を外して記録し、表示中のゴーストが出たままになる。
#[test]
fn reservation_is_dropped_when_the_target_stops_first() {
    let (mut world, [a, b]) = on_with(&clock(), ["A", "B"]);
    let talking = a.gate.admit(&start(1, "A", StartKind::Replacing));
    assert_eq!(talking, Admission::Pass);
    to_running(&world, a.id, b.id, SwitchCause::GhostSwitch).expect("予約できる");
    tick(&mut world);

    let id = b.id.to_string();
    let (_, events) = capture(|| mark_closing(&world, b.id));
    a.gate.ended(TalkId(1));
    tick(&mut world);

    assert_eq!(
        refusals(&events),
        [some([&id, "B", "GhostSwitch", "target_stopped"])]
    );
    assert_eq!(shown(&world, &a), Some(true));
}

/// 止まりかけの相手と門の無い相手・求め手への予約は理由つきで断り、入でない時は記録せずに返す。
#[test]
fn reservation_is_refused_with_its_reason() {
    let (world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    let key = |seat| board(&world).key_at(seat).expect("結んだ鍵");
    let (b_key, c_key, a_key) = (key(b.id), key(c.id), key(a.id));
    let ask = |to| capture(|| to_running(&world, a.id, to, SwitchCause::GhostCall));
    let refused = |reason| vec![some([&a.id.to_string(), "A", "GhostCall", reason])];

    drop(board(&world).mark_closing(b_key));
    let (stopping, events) = ask(b.id);
    assert_eq!(stopping, Err(HandoverRefusal::TargetStopped));
    assert_eq!(refusals(&events), refused("target_stopped"));

    drop(board(&world).retire(c_key));
    let (gateless, events) = ask(c.id);
    assert_eq!(gateless, Err(HandoverRefusal::NoGate));
    assert_eq!(refusals(&events), refused("no_gate"));

    drop(board(&world).retire(a_key));
    assert_eq!(ask(b.id).0, Err(HandoverRefusal::NoGate));
    assert_eq!(board(&world).turn_due(at_ms(0)), Turn::Idle);

    suspend(&world, "close_all");
    let (closing, events) = ask(b.id);
    assert_eq!(closing, Err(HandoverRefusal::ModeOff));
    assert!(refusals(&events).is_empty());
}
