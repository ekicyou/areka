//! 受けた押下から `OnKeyPress` を送る道のテスト。
//!
//! 本物の受け手 `on_ghost_key_down` を偽の窓へ直に呼び、偽の kanade の受信端に届いたものを見る。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use areka_actor::ReplySender;
use areka_kanade::{KanadeMsg, KanadeNotice, RaiseOutcome, ShioriMethod};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use bevy_ecs::prelude::{Entity, World};
use log_capture_kit::capture;
use wintf::ecs::window::KeyDown;

use crate::menu::shortcut::on_ghost_key_down;

const VK_RETURN: u16 = 0x0D;
const VK_CONTROL: u16 = 0x11;
const VK_A: u16 = 0x41;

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

#[test]
fn a_repeat_after_the_reply_is_sent_with_the_next_count() {
    let mut world = World::new();
    let seat = add_seat(&mut world, "A");
    let window = char_window(&world, &seat, 0);
    press(&mut world, window, first(VK_A));
    let (_, reply) = received(&seat).expect("最初の押下");
    reply.send(RaiseOutcome::NoReply).expect("受け口がある");
    press(&mut world, window, repeat(VK_A));
    let (references, _reply) = received(&seat).expect("繰り返し");
    assert_eq!(references[2], "2");
}

#[test]
fn an_unsendable_press_leaves_one_line_without_the_key() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let ((), events) = capture(|| press(&mut world, window, first(VK_A)));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(events[0].field_str("event"), Some("key_press_not_sent"));
    assert_eq!(events[0].field_str("reason"), Some("no_seat"));
    assert_eq!(events[0].field("vk"), None);
}
