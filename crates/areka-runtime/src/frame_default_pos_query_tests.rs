//! 台本の並べ直しが SHIORI の既定位置の照会の答えを待つ道の統合の檻（毎フレームの位置の線の drain）。

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;

use areka_kanade::resources::ResourceOutcome;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_placement::shiori_defaults;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::window::drain_window_pos_commands;

use super::RuntimeWiring;
use super::default_pos_query::poll;
use super::run_move_drain_with;
use super::shared_test_support::{answer, bare_world, wiring, world_with_kanade};
use super::test_support::{all_shown, capture_logs, pos_of, size_of};
use crate::move_cue::{PositionCue, parse_move_directive};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const MOVE_TO: i32 = 40;

fn boot_values(x: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("sakura.defaultx".to_owned(), x.to_owned())])
}

fn move_to_x() -> PositionCue {
    let tokens = vec![format!("--X={MOVE_TO}"), "--base=global".to_owned()];
    PositionCue::instant_move(parse_move_directive(0, &tokens).directive)
}

fn queue_reset_then_move(tx: &Sender<PositionCue>) {
    tx.send(PositionCue::ResetWindowPos { flow: None })
        .expect("送れる");
    tx.send(move_to_x()).expect("送れる");
}

fn drain(wiring: &RuntimeWiring, world: &mut World) {
    run_move_drain_with(wiring, &all_shown, SEAT, world);
}

fn center_x(world: &World, window: Entity) -> i32 {
    let (pos, size) = (
        pos_of(world, window).expect("位置"),
        size_of(world, window).expect("大きさ"),
    );
    pos.x + size.width / 2
}

fn left_x(world: &World, window: Entity) -> i32 {
    pos_of(world, window).expect("位置").x
}

#[test]
fn a_move_after_a_script_reset_waits_for_the_answer_and_lands_last() {
    let (mut w, rx) = world_with_kanade();
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    let before = pos_of(&w, window);
    queue_reset_then_move(&tx);

    drain(&wiring, &mut w);
    assert_eq!(pos_of(&w, window), before, "答えの前に動いた");
    assert_eq!(wiring.move_held.borrow().len(), 2, "後の移動が追い越した");

    answer(&rx, |id| match id {
        "sakura.defaultx" => ResourceOutcome::Value("500".to_owned()),
        _ => ResourceOutcome::NoContent,
    });
    poll(&mut w, SEAT);
    drain(&wiring, &mut w);
    assert!(wiring.move_held.borrow().is_empty());
    assert_eq!(
        left_x(&w, window),
        MOVE_TO,
        "移動が並べ直しの後に当たっていない"
    );
    let _ = drain_window_pos_commands();
}

#[test]
fn a_script_reset_resolves_from_the_answered_values_not_the_ones_on_hand() {
    let (mut w, rx) = world_with_kanade();
    shiori_defaults::replace(&mut w, SEAT, boot_values("300"));
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    tx.send(PositionCue::ResetWindowPos { flow: None })
        .expect("送れる");

    drain(&wiring, &mut w);
    answer(&rx, |id| match id {
        "sakura.defaultx" => ResourceOutcome::Value("500".to_owned()),
        _ => ResourceOutcome::NoContent,
    });
    poll(&mut w, SEAT);
    drain(&wiring, &mut w);
    assert_eq!(center_x(&w, window), 500);
    let _ = drain_window_pos_commands();
}

#[test]
fn an_answer_of_only_no_content_resets_with_the_boot_read_ahead_values() {
    let (mut w, rx) = world_with_kanade();
    shiori_defaults::replace(&mut w, SEAT, boot_values("300"));
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    tx.send(PositionCue::ResetWindowPos { flow: None })
        .expect("送れる");

    drain(&wiring, &mut w);
    answer(&rx, |_| ResourceOutcome::NoContent);
    poll(&mut w, SEAT);
    drain(&wiring, &mut w);
    assert_eq!(
        center_x(&w, window),
        300,
        "起動の先読みの値で並べ直していない"
    );
    let _ = drain_window_pos_commands();
}

#[test]
fn a_reset_that_cannot_ask_warns_once_and_uses_the_values_on_hand() {
    let mut w = bare_world();
    shiori_defaults::replace(&mut w, SEAT, boot_values("300"));
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    queue_reset_then_move(&tx);

    let logs = capture_logs(|| drain(&wiring, &mut w));
    let failed: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("default_pos_query_failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{logs:?}");
    assert!(failed[0].contains("level=WARN") && failed[0].contains("no_kanade"));
    assert!(wiring.move_held.borrow().is_empty(), "送れないのに預かった");
    assert_eq!(left_x(&w, window), MOVE_TO);
    let _ = drain_window_pos_commands();

    tx.send(PositionCue::ResetWindowPos { flow: None })
        .expect("送れる");
    drain(&wiring, &mut w);
    assert_eq!(center_x(&w, window), 300, "今ある値で並べ直していない");
    let _ = drain_window_pos_commands();
}

#[test]
fn a_send_failure_releases_the_held_cues_on_the_next_round_with_the_values_on_hand() {
    let (mut w, rx) = world_with_kanade();
    drop(rx);
    shiori_defaults::replace(&mut w, SEAT, boot_values("300"));
    let (tx, wiring) = wiring();
    let window = w.first_seat_windows().char_window(0).expect("窓");
    queue_reset_then_move(&tx);

    let logs = capture_logs(|| drain(&wiring, &mut w));
    let failed: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("default_pos_query_failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{logs:?}");
    assert!(failed[0].contains("level=WARN") && failed[0].contains("send_failed"));
    assert_eq!(wiring.move_held.borrow().len(), 2, "送る前に当たった");

    drain(&wiring, &mut w);
    assert!(wiring.move_held.borrow().is_empty());
    assert_eq!(left_x(&w, window), MOVE_TO);
    let _ = drain_window_pos_commands();
}
