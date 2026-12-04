use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::{GhostSeatIndex, seat_scope};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::world::World;
use wintf::ecs::WindowHandle;

use super::{SeatFixture, add_seat_for_test};
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};

struct Ends {
    kanade: mpsc::Receiver<KanadeMsg>,
    notices: mpsc::Sender<KanadeNotice>,
}

fn fixture(name: &str, sakura: &str, scopes: Vec<usize>) -> (SeatFixture, Ends) {
    let (kanade_tx, kanade_rx) = mpsc::channel();
    let (notice_tx, notice_rx) = mpsc::channel();
    let fixture = SeatFixture {
        name: name.to_string(),
        sakura_name: sakura.to_string(),
        ghost_dir: PathBuf::from(format!("ghost/{name}")),
        kanade: kanade_tx,
        notices: notice_rx,
        scopes,
    };
    let ends = Ends {
        kanade: kanade_rx,
        notices: notice_tx,
    };
    (fixture, ends)
}

#[test]
fn two_seats_each_reach_their_own_windows_and_fake_kanade() {
    let mut world = World::new();
    let (a, ends_a) = fixture("Alpha", "あるふぁ", vec![0, 1]);
    let (b, ends_b) = fixture("Beta", "べーた", vec![0, 1]);

    let seat_a = add_seat_for_test(&mut world, a);
    let seat_b = add_seat_for_test(&mut world, b);
    assert_ne!(seat_a, seat_b);

    let index = world.resource::<GhostSeatIndex>();
    assert_eq!(
        index.in_boot_order().collect::<Vec<_>>(),
        vec![seat_a, seat_b]
    );

    for (seat, name, ends) in [(seat_a, "Alpha", &ends_a), (seat_b, "Beta", &ends_b)] {
        let entity = world.resource::<GhostSeatIndex>().entity(seat).unwrap();
        assert_eq!(
            world.get::<GhostSeatOrigin>(entity),
            Some(&GhostSeatOrigin::TestEntry)
        );
        assert_eq!(areka_placement::seat::seat_ghost_name(&world, seat), name);

        let windows = seat_windows(&world, seat).expect("席に窓の正本がある");
        for scope in [0, 1] {
            for window in [windows.char_window(scope), windows.balloon_window(scope)] {
                let window = window.expect("スコープの窓がある");
                assert_eq!(seat_scope(&world, window), Some((seat, scope)));
                assert!(world.get::<WindowHandle>(window).is_none());
            }
        }

        let session = world.non_send::<GhostSeats>();
        let session = session.get(seat).expect("席にセッションが居る");
        session
            .kanade()
            .expect("偽の kanade の送り口がある")
            .send(KanadeMsg::Boot)
            .unwrap();
        assert!(matches!(ends.kanade.try_recv(), Ok(KanadeMsg::Boot)));
        assert_eq!(session.ghost_dir(), PathBuf::from(format!("ghost/{name}")));
    }

    let windows_a = seat_windows(&world, seat_a).unwrap().clone();
    let windows_b = seat_windows(&world, seat_b).unwrap().clone();
    assert_ne!(windows_a.char_window(0), windows_b.char_window(0));
    assert!(ends_a.kanade.try_recv().is_err());
    assert!(ends_b.kanade.try_recv().is_err());
}

#[test]
fn notices_sent_to_one_seat_stay_in_that_seat() {
    let mut world = World::new();
    let (a, ends_a) = fixture("Alpha", "", vec![0]);
    let (b, _ends_b) = fixture("Beta", "", vec![0]);
    let seat_a = add_seat_for_test(&mut world, a);
    let seat_b = add_seat_for_test(&mut world, b);

    ends_a.notices.send(KanadeNotice::Steady).unwrap();

    let seats = world.non_send::<GhostSeats>();
    assert!(seats.get(seat_b).unwrap().notices().try_recv().is_err());
    assert!(matches!(
        seats.get(seat_a).unwrap().notices().try_recv(),
        Ok(KanadeNotice::Steady)
    ));
}
