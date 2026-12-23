//! 並べ直しの前の SHIORI の既定位置の照会の檻（預かり・答え・全部 `NoContent`・送れない）。

use std::collections::BTreeMap;

use areka_kanade::resources::ResourceOutcome;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatWindowsForTest as _, seat_state};
use areka_placement::shiori_defaults::{self, query_keys};
use bevy_ecs::world::World;
use wintf::ecs::window::drain_window_pos_commands;

use super::{ResetGate, after_release, gate, poll};
use crate::frame::run_move_drain_with;
use crate::frame::shared_test_support::{answer, bare_world, wiring, world_with_kanade};
use crate::frame::test_support::{all_shown, capture_logs, pos_of, size_of};
use crate::move_cue::PositionCue;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// 預かりの判定が並べ直しに当たったときの口の 1 巡（答えが要るなら照会を送る）。
fn judge_reset(world: &mut World) -> bool {
    let mut gate: ResetGate = gate(world, SEAT);
    let ready = gate.ready();
    after_release(world, SEAT, gate);
    ready
}

fn shiori_kv(world: &World) -> BTreeMap<String, String> {
    seat_state::<DefaultPlacementBasis>(world, SEAT)
        .expect("材料")
        .shiori_kv
        .clone()
}

#[test]
fn a_reset_asks_shiori_once_and_holds_until_the_answer() {
    let (mut w, rx) = world_with_kanade();
    assert!(!judge_reset(&mut w), "答えの前に並べ直しが進んだ");
    assert!(!judge_reset(&mut w), "答えの前に並べ直しが進んだ");
    let names = answer(&rx, |_| ResourceOutcome::NoContent);
    let expected: Vec<String> = query_keys(0..2).iter().map(|k| k.key()).collect();
    assert_eq!(names, expected);
    assert_eq!(names.len(), 16);
    assert!(rx.try_recv().is_err(), "答えを待つ間に照会を重ねて送った");
}

#[test]
fn an_answer_replaces_the_shiori_values_and_releases_the_reset_once() {
    let (mut w, rx) = world_with_kanade();
    shiori_defaults::replace(
        &mut w,
        SEAT,
        BTreeMap::from([("kero.defaultx".to_owned(), "100".to_owned())]),
    );
    judge_reset(&mut w);
    answer(&rx, |id| match id {
        "sakura.defaultx" => ResourceOutcome::Value("500".to_owned()),
        "sakura.defaulty" => ResourceOutcome::Value(String::new()),
        _ => ResourceOutcome::NoContent,
    });
    poll(&mut w, SEAT);
    assert_eq!(
        shiori_kv(&w),
        BTreeMap::from([("sakura.defaultx".to_owned(), "500".to_owned())])
    );
    assert!(judge_reset(&mut w), "答えの後も並べ直しが進まない");
    assert!(!judge_reset(&mut w), "1 つの答えで 2 度の並べ直しが進んだ");
}

#[test]
fn an_answer_of_only_no_content_keeps_the_values_on_hand() {
    let (mut w, rx) = world_with_kanade();
    let on_hand = BTreeMap::from([("sakura.defaultx".to_owned(), "300".to_owned())]);
    shiori_defaults::replace(&mut w, SEAT, on_hand.clone());
    judge_reset(&mut w);
    answer(&rx, |_| ResourceOutcome::NoContent);
    poll(&mut w, SEAT);
    assert_eq!(shiori_kv(&w), on_hand);
    assert!(judge_reset(&mut w));
}

#[test]
fn without_kanade_the_reset_goes_ahead_with_one_warning() {
    let mut w = bare_world();
    let mut ready = false;
    let logs = capture_logs(|| ready = judge_reset(&mut w));
    assert!(ready, "送れないのに並べ直しを預かった");
    let failed: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("default_pos_query_failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{logs:?}");
    assert!(failed[0].contains("level=WARN") && failed[0].contains("no_kanade"));
}

#[test]
fn a_kanade_that_is_gone_releases_the_reset_on_the_next_round_with_one_warning() {
    let (mut w, rx) = world_with_kanade();
    drop(rx);
    let on_hand = BTreeMap::from([("sakura.defaultx".to_owned(), "300".to_owned())]);
    shiori_defaults::replace(&mut w, SEAT, on_hand.clone());
    let mut first = true;
    let logs = capture_logs(|| first = judge_reset(&mut w));
    assert!(!first, "送る前に並べ直しが進んだ");
    let failed: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("default_pos_query_failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{logs:?}");
    assert!(failed[0].contains("level=WARN") && failed[0].contains("send_failed"));
    assert!(
        judge_reset(&mut w),
        "送れなかったのに並べ直しを預かり続けた"
    );
    assert_eq!(shiori_kv(&w), on_hand);
    assert!(!judge_reset(&mut w), "1 つの印で 2 度の並べ直しが進んだ");
}

#[test]
fn a_dropped_receiver_releases_the_reset_with_one_warning() {
    let (mut w, rx) = world_with_kanade();
    judge_reset(&mut w);
    drop(rx.try_recv().expect("照会が送られた"));
    let logs = capture_logs(|| poll(&mut w, SEAT));
    assert_eq!(
        logs.iter()
            .filter(|l| l.contains("default_pos_query_failed") && l.contains("dropped"))
            .count(),
        1,
        "{logs:?}"
    );
    assert!(judge_reset(&mut w));
}

#[test]
fn a_script_reset_and_the_cues_after_it_wait_for_the_answer() {
    let (mut w, rx) = world_with_kanade();
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    let before = pos_of(&w, window);
    tx.send(PositionCue::ResetWindowPos { flow: None })
        .expect("送れる");
    tx.send(PositionCue::ResetSticky).expect("送れる");
    run_move_drain_with(&wiring, &all_shown, SEAT, &mut w);
    assert_eq!(pos_of(&w, window), before, "答えの前に並べ直した");
    assert_eq!(wiring.move_held.borrow().len(), 2, "後の指令が追い越した");

    answer(&rx, |id| match id {
        "sakura.defaultx" => ResourceOutcome::Value("500".to_owned()),
        _ => ResourceOutcome::NoContent,
    });
    poll(&mut w, SEAT);
    run_move_drain_with(&wiring, &all_shown, SEAT, &mut w);
    assert!(wiring.move_held.borrow().is_empty());
    let (pos, size) = (pos_of(&w, window).unwrap(), size_of(&w, window).unwrap());
    assert_eq!(pos.x + size.width / 2, 500, "答えの値で並べ直していない");
    let _ = drain_window_pos_commands();
}

#[test]
fn a_second_reset_in_the_same_round_asks_again() {
    let (mut w, rx) = world_with_kanade();
    judge_reset(&mut w);
    answer(&rx, |_| ResourceOutcome::NoContent);
    poll(&mut w, SEAT);
    let mut gate = gate(&w, SEAT);
    assert!(gate.ready());
    assert!(!gate.ready(), "1 つの答えで 2 度の並べ直しが進んだ");
    after_release(&mut w, SEAT, gate);
    answer(&rx, |_| ResourceOutcome::NoContent);
}
