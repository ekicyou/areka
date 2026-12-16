//! 交代モードを使わない間（一度も入っていない時と、切った後）の入口が、普通のモードのままであることのテスト。

use areka_ghost::Admission;
use areka_kanade::talk::StartKind;
use log_capture_kit::{CapturedEvent, capture};

use super::close_all_tests::{FAREWELL, close_calls, closes, unloaded};
use super::director::tests::{shown, tick};
use super::enter_tests::{boot_extra, off_with};
use super::gate::tests::start;
use super::handover::tests::{ask, call_for, folder};
use super::operation_tests::{ghost, rig, run, settled};
use super::*;
use crate::ghost_call::CallVerdict;
use crate::ghost_session::ghost_seats::orderless_target_seat;
use crate::ghost_switch::SwitchVerdict;
use crate::ghost_switch_test_support::SwitchRig;
use crate::other_ghost_notice::send_get;
use crate::seat_closing::stop_tests::finish;
use crate::seat_closing::{request_close, request_close_all};

/// `seat` で一度入ってから切る。
fn enter_and_leave(world: &mut World, seat: GhostSeatId) {
    assert!(toggle(world, seat));
    assert!(!toggle(world, seat));
}

fn swap_records(events: &[CapturedEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|e| e.field_str("event"))
        .filter(|event| event.starts_with("ghost_swap"))
        .collect()
}

/// どの開始も通り、イベントも止めず、1 体の終了も全員の終了も今までどおりの指示を送り、
/// 窓を 1 つも隠さず、交代モードの記録を 1 件も残さない。
#[test]
fn every_entrance_stays_normal_and_no_window_is_hidden() {
    for left in [false, true] {
        let (mut world, seats) = off_with(["A", "B", "C"]);
        let [a, b, c] = &seats;
        if left {
            enter_and_leave(&mut world, b.id);
        }

        let (others_told, mut events) = capture(|| {
            for seat in &seats {
                for kind in [StartKind::Replacing, StartKind::WhenIdle] {
                    let answer = seat.gate.admit(&start(1, "x", kind));
                    assert_eq!(answer, Admission::Pass, "left={left}");
                }
            }
            let told = [a, b, c].map(|s| send_get(&world, s.id, "OnOtherGhostClosed", vec![]));
            request_close(&mut world, b.id, 1);
            told
        });
        events.extend(tick(&mut world));
        let destinations = (displayed_seat(&world), orderless_target_seat(&world));
        let visible = seats.each_ref().map(|seat| shown(&world, seat));
        events.extend(capture(|| request_close_all(&mut world, a.id, 0)).1);

        assert_eq!(others_told, [true; 3], "left={left}");
        assert_eq!(destinations, (None, Some(a.id)), "left={left}");
        assert_eq!(visible, [Some(true); 3], "left={left}");
        assert_eq!(
            seats.each_ref().map(|seat| closes(&seat.input.kanade)),
            [
                vec!["UserAll { scope: 0 }".to_owned()],
                vec!["User { scope: 1 }".to_owned()],
                vec!["UserAll { scope: 0 }".to_owned()],
            ],
            "left={left}"
        );
        assert_eq!(
            seats.each_ref().map(|seat| shown(&world, seat)),
            [Some(true); 3],
            "left={left}"
        );
        assert_eq!(swap_records(&events), [""; 0], "left={left}");
    }
}

/// 本物の実行系で、2 体とも待たされずに起動の台詞を終え、どちらの席からも、動いている相手への
/// 切り替えと「呼ぶ」は断られ、1 体の終了も最後の終了も握手をして別れの台詞を言う。
#[test]
fn running_ghosts_are_refused_and_everyone_says_farewell() {
    for left in [false, true] {
        let mut rig = rig(["A", "B"]
            .map(|f| (f, ghost(r"\0hello\e", FAREWELL)))
            .into());
        rig.boot("A");
        let a = GhostSeatId::FIRST;
        let b = boot_extra(&mut rig, "B");
        let booted = settled(&mut rig, &[a, b]);
        if left {
            enter_and_leave(&mut rig.world, b);
        }

        let (answers, events) = capture(|| {
            [(a, "B"), (b, "A")].map(|(from, to)| {
                let switched = ask(&mut rig.world, from, folder(to));
                (switched, call_for(&mut rig.world, from, folder(to)))
            })
        });
        request_close(&mut rig.world, b, 0);
        let b_left = run(&mut rig, |rig| seats(&rig.world) == [a]);
        let early = rig.exit_requested();
        request_close_all(&mut rig.world, a, 0);
        let ended = run(&mut rig, SwitchRig::exit_requested);
        finish(&mut rig);

        assert!(booted, "left={left}: 起動の台詞が終わらない");
        let refused = |seat| {
            (
                SwitchVerdict::RunningInOtherSeat { seat },
                CallVerdict::RunningInOtherSeat { seat },
            )
        };
        assert_eq!(answers, [refused(b), refused(a)], "left={left}");
        assert_eq!(swap_records(&events), [""; 0], "left={left}");
        assert_eq!((b_left, early, ended), (true, false, true), "left={left}");
        assert_eq!(close_calls(&rig, "B"), ["GET OnClose"], "left={left}");
        assert_eq!(close_calls(&rig, "A"), ["GET OnCloseAll"], "left={left}");
        assert!(unloaded(&rig, "A") && unloaded(&rig, "B"), "left={left}");
    }
}
