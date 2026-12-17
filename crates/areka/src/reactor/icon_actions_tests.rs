//! 左クリックで手前へ出す窓の組の決定論テスト（HWND の無い偽の窓）。

use std::sync::mpsc::{self, Receiver};

use areka_kanade::KanadeMsg;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;

fn seat(world: &mut World, ghost: &str) -> (GhostSeatId, Receiver<KanadeMsg>) {
    let (kanade, shiori) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: ghost.to_owned(),
            sakura_name: String::new(),
            ghost_dir: format!("ghost/{ghost}").into(),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    (id, shiori)
}

fn windows_of(world: &World, seat: GhostSeatId) -> Vec<Entity> {
    let w = seat_windows(world, seat).expect("窓の正本");
    (0..2)
        .flat_map(|s| [w.char_window(s).unwrap(), w.balloon_window(s).unwrap()])
        .collect()
}

fn give_handles(world: &mut World, windows: &[Entity], base: usize) {
    for (i, &window) in windows.iter().enumerate() {
        world
            .entity_mut(window)
            .insert(WindowHandle::from_raw((base + i) as *mut c_void));
    }
}

fn all_shown(_: *mut c_void) -> bool {
    true
}

fn queue_text(ops: &[(BandOp, &[Entity])]) -> String {
    let mut queue = WindowBandQueue::default();
    for (op, windows) in ops {
        queue.push(*op, windows.to_vec());
    }
    format!("{queue:?}")
}

fn queued(world: &World) -> Option<String> {
    world
        .get_resource::<WindowBandQueue>()
        .map(|q| format!("{q:?}"))
}

#[test]
fn raises_only_the_clicked_seats_visible_windows() {
    let mut world = World::new();
    let (a, shiori_a) = seat(&mut world, "A");
    let (b, shiori_b) = seat(&mut world, "B");
    let wa = windows_of(&world, a);
    let wb = windows_of(&world, b);
    give_handles(&mut world, &wa, 0x100);
    give_handles(&mut world, &wb, 0x200);
    world.entity_mut(wa[1]).insert(WindowHidden);
    // wa[3] は OS の上で見えていない
    let off = 0x100 + 3;

    assert!(raise_where(&mut world, a, |raw| raw as usize != off));

    let expected = [wa[0], wa[2]];
    assert_eq!(
        queued(&world),
        Some(queue_text(&[(BandOp::Raise, &expected)]))
    );
    assert!(shiori_a.try_recv().is_err() && shiori_b.try_recv().is_err());
}

#[test]
fn raising_twice_gives_the_same_set() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);

    assert!(raise_where(&mut world, a, all_shown));
    assert!(raise_where(&mut world, a, all_shown));

    assert_eq!(
        queued(&world),
        Some(queue_text(&[(BandOp::Raise, &wa), (BandOp::Raise, &wa)]))
    );
}

#[test]
fn nothing_is_queued_when_no_window_is_visible() {
    let mut world = World::new();
    let (a, shiori) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);
    for &w in &wa {
        world.entity_mut(w).insert(WindowHidden);
    }

    let (raised, lines) = capture_lines(LineFormat::LevelFields, || {
        raise_where(&mut world, a, all_shown)
    });

    assert!(!raised);
    assert!(queued(&world).is_none());
    let ignored: Vec<_> = lines
        .iter()
        .filter(|l| l.contains("event=\"tray_icon_click_ignored\""))
        .collect();
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(ignored[0].contains("reason=\"no_visible_window\""));
    assert!(ignored[0].contains("action=\"raise\""));
    assert!(shiori.try_recv().is_err());
}

#[test]
fn windows_without_a_handle_are_not_visible() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");

    assert!(!raise_where(&mut world, a, all_shown));
    assert!(queued(&world).is_none());
}

#[test]
fn real_visibility_check_rejects_handles_that_are_not_windows() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);

    assert!(!raise_seat_windows(&mut world, a));
    assert!(queued(&world).is_none());
}
