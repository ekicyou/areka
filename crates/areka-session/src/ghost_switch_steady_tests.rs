//! 席の「定常に入った」印が、知らせの届いた席にだけ付き、その席のゴーストを起こし直すと外れることのテスト。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadTarget};
use areka_kanade::{ChangeOrigin, KanadeNotice};
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_runtime::reload_args::DescriptNotes;
use bevy_ecs::world::World;
use wintf::ecs::world::tick_waker::testing;

use super::boot_event_tests::running_a;
use super::*;
use crate::ghost_quit::run_ghost_quit_phase;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_session::ghost_seats::{front_seat, is_steady};
use crate::ghost_switch_test_support::{FakeShiori, standard_script};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use areka_interface::switch_in_flight::SwitchStage;

/// 2 体目だけが定常に入っても先頭の席に印は付かず、付けたときに次の刻みを起こす。
#[test]
fn only_the_seat_that_settled_is_marked_and_the_tick_is_woken() {
    let mut world = World::new();
    let [(a, a_tx), (b, b_tx)] = ["A", "B"].map(|name| {
        let (kanade, _rx) = mpsc::channel();
        let (tx, notices) = mpsc::channel();
        let seat = add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: String::new(),
                ghost_dir: PathBuf::from(format!("ghost/{name}")),
                kanade,
                notices,
                scopes: vec![0],
            },
        );
        (seat, tx)
    });
    let marks = |world: &World| [a, b].map(|seat| is_steady(world, seat));
    let _lock = testing::lock();

    b_tx.send(KanadeNotice::Steady).expect("B の受信端");
    testing::clear();
    run_ghost_quit_phase(&mut world);
    assert!(testing::woken(), "次の刻みを起こす");
    assert_eq!(front_seat(&world), Some(a));
    assert_eq!(marks(&world), [false, true]);

    a_tx.send(KanadeNotice::Steady).expect("A の受信端");
    run_ghost_quit_phase(&mut world);
    assert_eq!(marks(&world), [true, true]);
}

fn switch_to_b(world: &mut World) -> bool {
    let request = SwitchRequest {
        ghost: GhostSpec::Folder("B".to_owned()),
        raise_event: false,
        origin: ChangeOrigin::Automatic,
        boot_event: None,
    };
    request_ghost_switch(world, GhostSeatId::FIRST, request) == SwitchVerdict::Accepted
}

fn reload(world: &mut World, target: ReloadTarget) -> bool {
    let request = ReloadRequest {
        target,
        origin: ReloadOrigin::Script,
        notes: DescriptNotes::default(),
    };
    request_reload(world, GhostSeatId::FIRST, request) == ReloadVerdict::Accepted
}

/// 切り替え・ゴーストの読み直し・SHIORI の読み直しのどれでも、起こし直したゴーストが定常に入るまで印は無い。
#[test]
fn a_reborn_ghost_is_unmarked_until_it_settles_again() {
    type Ask = fn(&mut World) -> bool;
    let asks: [(&str, Ask); 3] = [
        ("切り替え", switch_to_b),
        ("ゴーストの読み直し", |w| {
            reload(w, ReloadTarget::Ghost)
        }),
        ("SHIORI の読み直し", |w| {
            reload(w, ReloadTarget::Shiori)
        }),
    ];
    for (label, ask) in asks {
        let seat = GhostSeatId::FIRST;
        let a = FakeShiori::Scripted(Box::new(|| {
            standard_script(r"\0A\e")
                .notify("OnDestroy", Ok(()))
                .get("OnGhostChanged", Ok(Some(r"\0A\e".to_owned())))
        }));
        let b = FakeShiori::Scripted(Box::new(|| {
            standard_script(r"\0B\e").get("OnGhostChanged", Ok(None))
        }));
        let mut rig = running_a(vec![("A", a), ("B", b)]);
        // 足場は A の定常到達を読み捨てている。
        on_notice(&mut rig.world, seat, KanadeNotice::Steady);
        let before = is_steady(&rig.world, seat);

        let accepted = ask(&mut rig.world);
        let mut welcoming = Vec::new();
        let settled = rig.pump_talking_until(|rig| {
            let stage = switch_in_flight(&rig.world, seat).map(|f| f.stage);
            if matches!(stage, Some(SwitchStage::Welcoming { .. })) {
                welcoming.push(is_steady(&rig.world, seat));
            }
            rig.exit_requested()
                || (!welcoming.is_empty()
                    && stage.is_none()
                    && in_seat_map::<ReloadInFlight>(&rig.world, seat).is_none())
        });
        let exited = rig.exit_requested();
        let after = is_steady(&rig.world, seat);
        assert!(rig.shutdown(), "{label}: 降ろせる");

        welcoming.dedup();
        assert_eq!(
            (before, accepted, settled, exited, welcoming, after),
            (true, true, true, false, vec![false], true),
            "{label}: 前の印・受理・届いた・終了の指示・迎え入れの間の印・後の印"
        );
    }
}
