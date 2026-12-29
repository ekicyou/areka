//! 全員の終了のテスト（別れは表示中の 1 体だけ・待っていた台本は捨てる・隠れていた窓は出さない）。

use std::sync::mpsc::Receiver;

use areka_kanade::{CloseReason, KanadeMsg};
use areka_placement::seat::put_in_seat_map;
use areka_runtime::spine::RecordedCall;
use bevy_ecs::lifecycle::{Despawn, Remove};
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::WindowHidden;

use super::board::{OCCUPANCY, SwitchCause};
use super::director::tests::{clock, hold, on_with, set, shown, tick};
use super::enter_tests::{board, named, off_with, status};
use super::gate::tests::some;
use super::operation_tests::{OWN, displayed_with_own_talk_held, ghost, rig, run, settled};
use super::*;
use crate::boot_resolve::read_last_ghost;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_session::ghost_seats::{install as install_seats, unseat};
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_switch_test_support::SwitchRig;
use crate::seat_arrival::ArrivalPending;
use crate::seat_closing::stop_tests::finish;
use crate::seat_closing::{begin_app_ending, request_close, request_close_all};
use areka_interface::exit::{ExitOrigin, FirstExit};

const BYE: (&str, &str) = ("OnCloseAll", r"\0bye\e");
pub(super) const FAREWELL: &[(&str, &str)] = &[BYE, ("OnClose", r"\0bye\e")];

/// 表示中の A・起動の台本を待たせて隠れている B・黙って隠れている C。
fn three_ghosts() -> (SwitchRig, [GhostSeatId; 3]) {
    let mut rig = rig(vec![
        ("A", ghost("", FAREWELL)),
        ("B", ghost(r"\0hello\e", FAREWELL)),
        ("C", ghost("", FAREWELL)),
    ]);
    rig.add_ghost_copy("C");
    rig.plant_boot_record("C");
    board(&rig.world).enter_remembered();
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let [b, c] = ["B", "C"].map(|folder| {
        let dir = rig.root.ghost_dir(folder);
        boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::Startup).expect("2 体目以降")
    });
    assert!(settled(&mut rig, &[a, c]));
    assert!(rig.wait_for(|| withholds_events(&rig.world, b)));
    (rig, [a, b, c])
}

/// 終わりの語（`OnCloseAll`・`OnClose`）の届いた並び。
pub(super) fn close_calls(rig: &SwitchRig, folder: &str) -> Vec<String> {
    let calls = rig.calls(folder).concat();
    let close = calls.iter().filter_map(|call| match call {
        RecordedCall::Get { id, .. } => Some(("GET", id)),
        RecordedCall::Notify { id, .. } => Some(("NOTIFY", id)),
        _ => None,
    });
    close
        .filter(|(_, id)| id.starts_with("OnClose"))
        .map(|(kind, id)| format!("{kind} {id}"))
        .collect()
}

pub(super) fn unloaded(rig: &SwitchRig, folder: &str) -> bool {
    let calls = rig.calls(folder).concat();
    calls.iter().any(|c| matches!(c, RecordedCall::Unload))
}

fn dropped(events: &[CapturedEvent]) -> Vec<[Option<String>; 4]> {
    named(
        events,
        "ghost_swap_dropped",
        ["seat", "ghost", "talk_id", "reason"],
    )
}

fn counts(events: &[CapturedEvent]) -> Vec<[Option<String>; 2]> {
    named(events, "ghost_swap_suspended", ["dropped", "reason"])
}

pub(super) fn closes(rx: &Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::CloseRequest { reason } => Some(format!("{reason:?}")),
            _ => None,
        })
        .collect()
}

const HIDDEN_END: [&str; 2] = ["NOTIFY OnCloseAll", "NOTIFY OnClose"];

/// 待っていた台本は捨てられ、別れの台詞は表示中の 1 体だけが話し、隠れているゴーストは終了の
/// 知らせだけを受けて先に降りる。次の起動の並びには全員が残る。
#[test]
fn close_all_drops_waiting_scripts_and_plays_only_the_displayed_farewell() {
    let (mut rig, [a, b, _]) = three_ghosts();

    let ((), events) = capture(|| request_close_all(&mut rig.world, a, 0));
    let left = seats(&rig.world);
    // 台詞の時計を進めないので、別れの台詞は自分では終わらない。
    let talking = rig.wait_for(|| status(&rig, a).render().contains("talking"));
    let early = rig.exit_requested();
    let ended = run(&mut rig, SwitchRig::exit_requested);
    finish(&mut rig);

    assert_eq!(
        (left, talking, early, ended),
        (vec![a], true, false, true),
        "{events:?}"
    );
    assert_eq!(close_calls(&rig, "A"), ["GET OnCloseAll"]);
    for folder in ["B", "C"] {
        assert_eq!(close_calls(&rig, folder), HIDDEN_END, "{folder}");
        assert!(unloaded(&rig, folder), "{folder}");
    }
    assert_eq!(counts(&events), [some(["1", "close_all"])]);
    let gone = named(&events, "ghost_swap_dropped", ["seat", "ghost", "reason"]);
    assert_eq!(gone, [some([&b.to_string(), "B", "close_all"])]);
    let last = read_last_ghost(&rig.app_dir());
    assert_eq!(last.as_deref(), Some("A|B|C"));
}

/// 表示中のゴーストが自分の台本を待たせていても、捨てる指示と終了の指示のどちらが先に着いても、
/// 別れの台詞まで進んで終わる。
#[test]
fn displayed_ghost_with_a_waiting_script_closes_in_either_order() {
    for drop_first in [false, true] {
        let (mut rig, b) = displayed_with_own_talk_held(&[OWN, BYE]);
        let reason = CloseReason::UserAll { scope: 0 };
        if drop_first {
            suspend(&rig.world, "close_all");
            assert!(super::enter_tests::until_idle(&rig, b));
            request_close_all(&mut rig.world, b, 0);
        } else {
            let sessions = rig.world.non_send::<GhostSeats>();
            let kanade = sessions.get(b).and_then(|s| s.kanade()).expect("kanade");
            kanade
                .send(KanadeMsg::CloseRequest { reason })
                .expect("kanade が動いている");
            assert!(status(&rig, b).render().contains("talking"));
            suspend(&rig.world, "close_all");
        }
        let ended = run(&mut rig, |rig| unloaded(rig, "B"));
        finish(&mut rig);

        assert!(ended, "drop_first={drop_first}: 終了が進まない");
        assert_eq!(close_calls(&rig, "B"), ["GET OnCloseAll"]);
    }
}

/// 隠れているゴーストの実行系が、捨てる指示より先に終了の指示で止まっても、後始末は最後まで進む。
#[test]
fn hidden_ghost_stopped_before_the_drop_still_goes_down() {
    let (mut rig, [a, b, _]) = three_ghosts();
    let reason = CloseReason::UserAll { scope: 0 };
    {
        let sessions = rig.world.non_send::<GhostSeats>();
        let kanade = sessions.get(b).and_then(|s| s.kanade()).expect("kanade");
        kanade
            .send(KanadeMsg::ForceQuit { reason })
            .expect("kanade が動いている");
    }
    assert!(rig.wait_for(|| unloaded(&rig, "B")));

    request_close_all(&mut rig.world, a, 0);
    let ended = run(&mut rig, SwitchRig::exit_requested);
    finish(&mut rig);

    assert!(ended);
    assert_eq!(close_calls(&rig, "B"), HIDDEN_END);
}

/// 表示中のゴーストが既に 1 体の終了で止まりかけでも、隠れているゴーストが降りて終わりまで進む。
/// 並びの記憶は普通のモードと同じで、先に終わらせた 1 体と、呼ばれて起動の台詞を終えていない 1 体は残らない。
#[test]
fn close_all_finishes_while_the_displayed_ghost_is_already_closing() {
    let (mut rig, [a, _, c]) = three_ghosts();
    let called = ArrivalPending::Called {
        caller: a,
        caller_folder: "A".to_owned(),
    };
    put_in_seat_map(&mut rig.world, c, called);

    request_close(&mut rig.world, a, 0);
    request_close_all(&mut rig.world, a, 0);
    let left = seats(&rig.world);
    let ended = run(&mut rig, SwitchRig::exit_requested);
    finish(&mut rig);

    assert_eq!((left, ended), (vec![a], true));
    assert_eq!(close_calls(&rig, "A"), ["GET OnClose"]);
    assert_eq!(close_calls(&rig, "B"), HIDDEN_END);
    assert_eq!(read_last_ghost(&rig.app_dir()).as_deref(), Some("B"));
}

/// 全員の終了で隠れていた窓は、隠す印を外されないまま閉じる。
#[test]
fn hidden_windows_stay_hidden_on_close_all() {
    #[derive(Resource, Default)]
    struct Watched {
        shown: usize,
        closed: Vec<Entity>,
    }
    let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    install_seats(&mut world);
    hold(&b, 1, "B");
    world.init_resource::<Watched>();
    world.add_observer(
        |on: On<Despawn<WindowHidden>>, mut watched: ResMut<Watched>| {
            watched.closed.push(on.entity);
        },
    );
    world.add_observer(
        |on: On<Remove<WindowHidden>>, mut watched: ResMut<Watched>| {
            if !watched.closed.contains(&on.entity) {
                watched.shown += 1;
            }
        },
    );

    request_close_all(&mut world, a.id, 2);
    tick(&mut world);

    assert_eq!(seats(&world), [a.id]);
    assert_eq!(shown(&world, &a), Some(true));
    let watched = world.resource::<Watched>();
    assert_eq!((watched.shown, watched.closed.len()), (0, 8));
    assert_eq!(closes(&a.input.kanade), ["UserAll { scope: 2 }"]);
    for hidden in [&b, &c] {
        assert!(closes(&hidden.input.kanade).is_empty());
    }
}

/// OS のセッションの終了では、待っていた台本と予約を全部捨てて 1 件ごとに記録し、以後は番が来ても
/// 表示を替えない。重ねて全員の終了に入っても記録は増えない。
#[test]
fn app_ending_drops_everything_and_never_switches_the_display() {
    let now = clock();
    let (mut world, [a, b, c]) = on_with(&now, ["A", "B", "C"]);
    hold(&c, 3, "C");
    hold(&b, 2, "B");
    let key = board(&world).key_at(b.id).expect("結んだ鍵");
    board(&world)
        .request_handover(key, SwitchCause::GhostCall)
        .expect("予約できる");

    let ((), events) = capture(|| {
        begin_app_ending(&mut world);
        begin_app_ending(&mut world);
    });
    set(&now, at_ms(0) + OCCUPANCY);
    tick(&mut world);

    let [b_id, c_id] = [&b, &c].map(|seat| seat.id.to_string());
    assert_eq!(counts(&events), [some(["2", "app_ending"])]);
    assert_eq!(
        dropped(&events),
        [
            some([&c_id, "C", "3", "app_ending"]),
            some([&b_id, "B", "2", "app_ending"])
        ]
    );
    assert_eq!(
        named(
            &events,
            "ghost_swap_switch_refused",
            ["seat", "ghost", "cause", "reason"]
        ),
        [some([&b_id, "B", "GhostCall", "app_ending"])]
    );
    assert_eq!(
        [&a, &b, &c].map(|seat| shown(&world, seat)),
        [Some(true), Some(false), Some(false)]
    );
}

/// 交代モードが切なら、全員と今までどおり握手する。
#[test]
fn close_all_from_off_mode_shakes_hands_with_everyone() {
    let (mut world, all) = off_with(["A", "B", "C"]);

    let ((), events) = capture(|| request_close_all(&mut world, all[1].id, 1));

    for seat in &all {
        assert_eq!(closes(&seat.input.kanade), ["UserAll { scope: 1 }"]);
    }
    assert_eq!(seats(&world), all.each_ref().map(|seat| seat.id));
    assert!(counts(&events).is_empty());
}

/// 門の無い席（SHIORI へ結べずに起きたゴースト）は隠れていないので、交代モードの間も握手する。
#[test]
fn seat_without_a_gate_still_shakes_hands() {
    let (mut world, [a, b]) = on_with(&clock(), ["A", "B"]);
    let key = board(&world).key_at(b.id).expect("結んだ鍵");
    drop(board(&world).retire(key));

    request_close_all(&mut world, a.id, 0);

    assert_eq!(closes(&b.input.kanade), ["UserAll { scope: 0 }"]);
    assert_eq!(seats(&world), [a.id, b.id]);
}

/// 表示中のゴーストが降りた直後で、次の 1 体が出る前でも、隠れている全員を降ろしてアプリを終える。
#[test]
fn close_all_with_nobody_displayed_ends_the_app() {
    let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    install_seats(&mut world);
    world.insert_non_send(wintf::AppExit::new());
    drop(unseat(&mut world, a.id));

    request_close_all(&mut world, b.id, 0);

    assert_eq!(seats(&world), []);
    assert!(closes(&c.input.kanade).is_empty());
    let first = world.get_resource::<FirstExit>().map(|f| f.0.clone());
    assert_eq!(first, Some(ExitOrigin::OsClose));
    assert!(world.non_send::<wintf::AppExit>().is_requested());
}
