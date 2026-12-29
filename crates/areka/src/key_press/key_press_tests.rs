//! 受けた押下から `OnKeyPress` を送る道のテスト。
//!
//! 本物の受け手 `on_ghost_key_down` を偽の窓へ直に呼び、偽の kanade の受信端に届いたものを見る。

use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use areka_actor::ReplySender;
use areka_kanade::{KanadeMsg, KanadeNotice, RaiseOutcome, ShioriMethod};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_swap;
use bevy_ecs::prelude::{Entity, World};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::window::{KeyDown, break_key_run};

use crate::menu::shortcut::on_ghost_key_down;

const VK_RETURN: u16 = 0x0D;
const VK_CONTROL: u16 = 0x11;
const VK_ESCAPE: u16 = 0x1B;
const VK_A: u16 = 0x41;
const VK_B: u16 = 0x42;
const VK_F4: u16 = 0x73;
const VK_PROCESS: u16 = 229;

struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

/// スコープ 0 と 1 の窓を持つ席を足す。
fn add_seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost").join(name),
            kanade: kanade_tx,
            notices,
            scopes: vec![0, 1],
        },
    );
    Seat {
        id,
        kanade,
        _notices: notice_tx,
    }
}

fn char_window(world: &World, seat: &Seat, scope: usize) -> Entity {
    seat_windows(world, seat.id)
        .and_then(|windows| windows.char_window(scope))
        .expect("席のキャラクターの窓")
}

/// 修飾キーなしの最初の押下。
fn first(vk: u16) -> KeyDown {
    KeyDown {
        vk,
        ctrl: false,
        shift: false,
        alt: false,
        repeat: false,
    }
}

fn repeat(vk: u16) -> KeyDown {
    KeyDown {
        repeat: true,
        ..first(vk)
    }
}

/// 押下を受け手へ渡し、OS の既定の動きへ渡すことを確かめる。
fn press(world: &mut World, window: Entity, key: KeyDown) {
    assert!(!on_ghost_key_down(world, window, key), "{key:?}");
}

/// 届いた `OnKeyPress` を 1 つ取り、Reference の並びと返信端を返す。
fn received(seat: &Seat) -> Option<(Vec<String>, ReplySender<RaiseOutcome>)> {
    match seat.kanade.try_recv().ok()? {
        KanadeMsg::RaiseEvent {
            id,
            references,
            method,
            reply,
        } => {
            assert_eq!(id, "OnKeyPress");
            assert_eq!(method, ShioriMethod::Get);
            Some((references, reply.expect("返信端つき")))
        }
        _ => panic!("RaiseEvent のほかは送らない"),
    }
}

#[test]
fn first_presses_arrive_with_five_references() {
    let cases = [
        (first(VK_A), 0, ["a", "65", "1", "0", ""]),
        (
            KeyDown {
                alt: true,
                ..first(VK_RETURN)
            },
            1,
            ["return", "13", "1", "1", "alt"],
        ),
        (
            KeyDown {
                ctrl: true,
                ..first(VK_CONTROL)
            },
            0,
            ["control", "17", "1", "0", "ctrl"],
        ),
    ];
    for (key, scope, expected) in cases {
        let mut world = World::new();
        let seat = add_seat(&mut world, "A");
        let window = char_window(&world, &seat, scope);
        press(&mut world, window, key);
        let (references, _reply) = received(&seat).expect("届く");
        assert_eq!(references, expected);
        assert!(received(&seat).is_none(), "1 回だけ送る");
    }
}

fn balloon_window(world: &World, seat: &Seat, scope: usize) -> Entity {
    seat_windows(world, seat.id)
        .and_then(|windows| windows.balloon_window(scope))
        .expect("席のバルーンの窓")
}

/// A の最初の押下を送り、返事を済ませて、次の繰り返しが送れる 1 続きを置く。
fn hold_accepted(world: &mut World, seat: &Seat, window: Entity) {
    press(world, window, first(VK_A));
    let (_, reply) = received(seat).expect("最初の押下");
    reply.send(RaiseOutcome::NoReply).expect("受け口がある");
}

/// 押下を渡しても何も届かないことを確かめ、出た記録を返す。
fn press_unsent(
    world: &mut World,
    seat: &Seat,
    window: Entity,
    key: KeyDown,
) -> Vec<CapturedEvent> {
    let ((), events) = capture(|| press(world, window, key));
    assert!(received(seat).is_none(), "{key:?}");
    events
}

/// 記録が 1 行だけで、キーを載せていないことを確かめる。
fn assert_one_line(events: &[CapturedEvent], level: Level, event: &str, reason: Option<&str>) {
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, level);
    assert_eq!(events[0].field_str("event"), Some(event));
    assert_eq!(events[0].field_str("reason"), reason);
    assert_eq!(events[0].field("vk"), None);
}

fn assert_not_sent(events: &[CapturedEvent], level: Level, reason: &str) {
    assert_one_line(events, level, "key_press_not_sent", Some(reason));
}

/// 席 1 つと、返事の済んだ A の 1 続き。
fn holding() -> (World, Seat, Entity) {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    hold_accepted(&mut world, &seat, window);
    (world, seat, window)
}

#[test]
fn repeats_while_waiting_are_dropped_and_not_counted() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    let (_, reply) = received(&seat).expect("最初の押下");
    for _ in 0..2 {
        let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
        assert!(events.is_empty(), "{events:?}");
    }
    reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    press(&mut world, window, repeat(VK_A));
    let (references, reply) = received(&seat).expect("2 回目");
    assert_eq!(references, ["a", "65", "2", "0", ""]);
    reply.send(RaiseOutcome::Script).expect("受け口がある");
    press(&mut world, window, repeat(VK_A));
    let (references, _reply) = received(&seat).expect("3 回目");
    assert_eq!(references[2], "3");
}

#[test]
fn another_key_is_sent_in_order_while_a_reply_is_pending() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    press(&mut world, window, first(VK_B));
    let (a, _a_reply) = received(&seat).expect("A");
    let (b, b_reply) = received(&seat).expect("B");
    assert_eq!(a, ["a", "65", "1", "0", ""]);
    assert_eq!(b, ["b", "66", "1", "0", ""]);
    b_reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    press_unsent(&mut world, &seat, window, repeat(VK_A));
    press(&mut world, window, repeat(VK_B));
    assert_eq!(received(&seat).expect("B の繰り返し").0[2], "2");
}

#[test]
fn a_refused_press_stops_the_repeats_until_pressed_again() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    let (_, reply) = received(&seat).expect("最初の押下");
    reply.send(RaiseOutcome::NotSteady).expect("受け口がある");
    for _ in 0..2 {
        let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
        assert!(events.is_empty(), "{events:?}");
    }
    press(&mut world, window, first(VK_A));
    assert_eq!(received(&seat).expect("押し直し").0[2], "1");
}

#[test]
fn a_first_press_counts_from_one_even_over_a_live_hold() {
    let (mut world, seat, window) = holding();
    for vk in [VK_A, VK_B, VK_A] {
        press(&mut world, window, first(vk));
        let (references, reply) = received(&seat).expect("押し直し");
        assert_eq!(references[1..3], [vk.to_string(), "1".to_owned()]);
        reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    }
}

#[test]
fn a_refusal_partway_stops_the_repeats_until_pressed_again() {
    let (mut world, seat, window) = holding();
    press(&mut world, window, repeat(VK_A));
    let (references, reply) = received(&seat).expect("2 回目");
    assert_eq!(references[2], "2");
    reply.send(RaiseOutcome::NotSteady).expect("受け口がある");
    for _ in 0..2 {
        let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
        assert!(events.is_empty(), "{events:?}");
    }
    press(&mut world, window, first(VK_A));
    assert_eq!(received(&seat).expect("押し直し").0[2], "1");
}

#[test]
fn an_ime_key_is_held_like_any_other_key() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_PROCESS));
    let (_, reply) = received(&seat).expect("最初の押下");
    reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    press(&mut world, window, repeat(VK_PROCESS));
    let (references, reply) = received(&seat).expect("2 回目");
    assert_eq!(references, ["229", "229", "2", "0", ""]);
    reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    press(&mut world, window, first(VK_PROCESS));
    assert_eq!(received(&seat).expect("押し直し").0[2], "1");
}

#[test]
fn a_dropped_reply_stops_the_repeats_and_leaves_one_line() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    drop(received(&seat).expect("最初の押下"));
    let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
    assert_not_sent(&events, Level::INFO, "kanade_stopped");
    let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
    assert!(events.is_empty(), "{events:?}");
    press(&mut world, window, first(VK_A));
    assert_eq!(received(&seat).expect("押し直し").0[2], "1");
}

#[test]
fn the_next_first_press_reports_a_dropped_reply() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    drop(received(&seat).expect("最初の押下"));
    let ((), events) = capture(|| press(&mut world, window, first(VK_B)));
    assert!(received(&seat).is_some(), "新しい押下は送る");
    let stopped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("reason") == Some("kanade_stopped"))
        .cloned()
        .collect();
    assert_not_sent(&stopped, Level::INFO, "kanade_stopped");
}

#[test]
fn a_cut_run_stops_the_repeats_until_pressed_again() {
    let (mut world, seat, window) = holding();
    break_key_run();
    press_unsent(&mut world, &seat, window, repeat(VK_A));
    press(&mut world, window, first(VK_A));
    assert_eq!(received(&seat).expect("押し直し").0[2], "1");
}

#[test]
fn closing_the_menu_with_escape_sends_nothing_until_pressed_again() {
    let (mut world, seat, window) = holding();
    drop(areka_runtime::hold::engage());
    press_unsent(&mut world, &seat, window, repeat(VK_ESCAPE));
    press_unsent(&mut world, &seat, window, repeat(VK_A));
    press(&mut world, window, first(VK_ESCAPE));
    assert_eq!(
        received(&seat).expect("押し直し").0,
        ["escape", "27", "1", "0", ""]
    );
}

#[test]
fn nothing_is_sent_while_the_menu_is_open() {
    let (mut world, seat, window) = holding();
    let menu = areka_runtime::hold::engage();
    let events = press_unsent(&mut world, &seat, window, first(VK_A));
    assert_one_line(
        &events,
        Level::DEBUG,
        "key_press_skipped",
        Some("menu_open"),
    );
    let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
    assert!(events.is_empty(), "{events:?}");
    drop(menu);
    press_unsent(&mut world, &seat, window, repeat(VK_A));
}

#[test]
fn alt_f4_is_left_to_the_os_and_ends_the_hold() {
    for shift in [false, true] {
        let (mut world, seat, window) = holding();
        let alt_f4 = KeyDown {
            alt: true,
            shift,
            ..first(VK_F4)
        };
        let events = press_unsent(&mut world, &seat, window, alt_f4);
        assert_one_line(&events, Level::DEBUG, "key_press_skipped", Some("os_close"));
        let held = KeyDown {
            repeat: true,
            ..alt_f4
        };
        let events = press_unsent(&mut world, &seat, window, held);
        assert!(events.is_empty(), "{events:?}");
        press_unsent(&mut world, &seat, window, repeat(VK_A));
    }
}

#[test]
fn ctrl_alt_f4_is_sent() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    let key = KeyDown {
        ctrl: true,
        alt: true,
        ..first(VK_F4)
    };
    press(&mut world, window, key);
    let (references, _reply) = received(&seat).expect("届く");
    assert_eq!(references, ["f4", "115", "1", "0", "ctrl,alt"]);
}

#[test]
fn nothing_is_sent_while_the_ghost_is_booting() {
    let (mut world, seat, window) = holding();
    ghost_swap::install(&mut world);
    ghost_swap::mark_booting_for_test(&mut world, seat.id);
    let events = press_unsent(&mut world, &seat, window, first(VK_A));
    assert_not_sent(&events, Level::INFO, "booting");
}

#[test]
fn a_repeat_that_cannot_be_sent_ends_the_hold() {
    let (mut world, seat, window) = holding();
    let session = take_session(&mut world, &seat);
    let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
    assert_not_sent(&events, Level::INFO, "switching");
    store_session_for_test(&mut world, seat.id, session);
    let events = press_unsent(&mut world, &seat, window, repeat(VK_A));
    assert!(events.is_empty(), "1 続きは残らない: {events:?}");
}

fn take_session(world: &mut World, seat: &Seat) -> GhostSession {
    take_seat_session_for_test(world, seat.id).expect("席のセッション")
}

#[test]
fn nothing_is_sent_while_the_seat_has_no_session() {
    let (mut world, seat, window) = holding();
    let _session = take_session(&mut world, &seat);
    let events = press_unsent(&mut world, &seat, window, first(VK_A));
    assert_not_sent(&events, Level::INFO, "switching");
}

#[test]
fn a_hidden_seat_waiting_its_turn_sends_nothing() {
    let mut world = World::new();
    let shown = add_seat(&mut world, "A");
    let hidden = add_seat(&mut world, "B");
    let window = char_window(&world, &hidden, 0);
    ghost_swap::install(&mut world);
    ghost_swap::enter_for_test(&mut world, shown.id);
    ghost_swap::hold_for_test(&mut world, hidden.id);
    let events = press_unsent(&mut world, &hidden, window, first(VK_A));
    assert_one_line(&events, Level::INFO, "ghost_swap_event_withheld", None);
}

#[test]
fn a_session_without_a_kanade_sender_sends_nothing() {
    let (mut world, seat, window) = holding();
    store_session_for_test(
        &mut world,
        seat.id,
        GhostSession::for_test(None, PathBuf::from("ghost")),
    );
    let events = press_unsent(&mut world, &seat, window, first(VK_A));
    assert_not_sent(&events, Level::WARN, "no_kanade");
}

#[test]
fn a_stopped_kanade_leaves_one_line() {
    let mut world = World::new();
    let mut seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    seat.kanade = mpsc::channel().1;
    let events = press_unsent(&mut world, &seat, window, first(VK_A));
    assert_not_sent(&events, Level::WARN, "send_failed");
}

#[test]
fn only_the_seat_that_received_the_press_gets_it() {
    let mut world = World::new();
    let a = add_seat(&mut world, "A");
    let b = add_seat(&mut world, "B");
    let window_a = char_window(&world, &a, 0);
    let window_b = char_window(&world, &b, 0);
    hold_accepted(&mut world, &b, window_b);
    assert!(received(&a).is_none());
    press_unsent(&mut world, &b, window_a, repeat(VK_A));
    assert!(received(&a).is_none(), "移った先には届かない");
}

#[test]
fn a_hold_does_not_move_to_the_balloon_of_the_same_ghost() {
    let (mut world, seat, window) = holding();
    let balloon = balloon_window(&world, &seat, 0);
    press_unsent(&mut world, &seat, balloon, repeat(VK_A));
    press(&mut world, window, repeat(VK_A));
    assert_eq!(
        received(&seat)
            .expect("続きが切れていなければ元の窓では続く")
            .0[2],
        "2"
    );
}

#[test]
fn a_balloon_window_reports_its_scope() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let balloon = balloon_window(&world, &seat, 1);
    press(&mut world, balloon, first(VK_A));
    let (references, _reply) = received(&seat).expect("届く");
    assert_eq!(references, ["a", "65", "1", "1", ""]);
}

#[test]
fn an_ime_key_is_sent_as_229_and_logged_only_at_debug() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    let ((), events) = capture(|| press(&mut world, window, first(VK_PROCESS)));
    let (references, _reply) = received(&seat).expect("届く");
    assert_eq!(references, ["229", "229", "1", "0", ""]);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, Level::DEBUG);
    assert_eq!(events[0].field_str("event"), Some("key_press_sent"));
    assert!(events[0].field("vk").is_some());
}

#[test]
fn a_repeat_without_a_hold_is_dropped_silently() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    let events = press_unsent(&mut world, &seat, window, repeat(VK_PROCESS));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn an_unsendable_press_leaves_one_line_without_the_key() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let ((), events) = capture(|| press(&mut world, window, first(VK_A)));
    assert_not_sent(&events, Level::WARN, "no_seat");
}
