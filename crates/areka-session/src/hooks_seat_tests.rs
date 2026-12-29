use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_runtime::session_hooks::SessionHooks;
use bevy_ecs::world::World;

use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};

fn fixture(name: &str) -> (SeatFixture, mpsc::Receiver<KanadeMsg>) {
    let (kanade, kanade_rx) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel::<KanadeNotice>();
    let fixture = SeatFixture {
        name: name.to_string(),
        sakura_name: String::new(),
        ghost_dir: PathBuf::from(format!("ghost/{name}")),
        kanade,
        notices,
        scopes: vec![0],
    };
    (fixture, kanade_rx)
}

#[test]
fn hooks_read_the_given_seat_not_the_first_one() {
    let mut world = World::new();
    let (a, rx_a) = fixture("Alpha");
    let (b, rx_b) = fixture("Beta");
    let seat_a = add_seat_for_test(&mut world, a);
    let seat_b = add_seat_for_test(&mut world, b);
    super::install(&mut world);
    let hooks = *world.resource::<SessionHooks>();

    (hooks.kanade)(&world, seat_b)
        .expect("席 B の kanade がある")
        .send(KanadeMsg::Boot)
        .unwrap();

    assert!(matches!(rx_b.try_recv(), Ok(KanadeMsg::Boot)));
    assert!(rx_a.try_recv().is_err());
    assert_eq!((hooks.ghost_ref_name)(&world, seat_a), "Alpha");
    assert_eq!((hooks.ghost_ref_name)(&world, seat_b), "Beta");
}

#[test]
fn menu_open_hook_is_true_only_while_the_menu_gate_is_closed() {
    let mut world = World::new();
    super::install(&mut world);
    let hook = world.resource::<SessionHooks>().menu_open;

    assert!(!hook());
    let gate = areka_runtime::hold::engage();
    assert!(hook());
    assert!(!(areka_runtime::session_hooks::NO_BODY.menu_open)());
    drop(gate);
    assert!(!hook());
}
