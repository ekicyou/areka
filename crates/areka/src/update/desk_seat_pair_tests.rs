use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::BasewareRoot;
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::GhostSeatId;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::reload::test_support::boot_context_named;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use temp_path_kit::TempPath;
use wintf::ecs::world::WakingSender;

use super::*;
use crate::seat_cues::test_support::put_fake_cues_for_test;
use crate::session_tests::write_descript;
use crate::update::TargetKind;
use crate::update::update_test_support::raised;

struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    script: WakingSender<RawUpdateRequest>,
    _notices: Sender<KanadeNotice>,
}

fn seat(world: &mut World, base: &BasewareRoot, name: &str) -> Seat {
    let ghost_dir = base.ghost_dir(name);
    write_descript(
        &ghost_dir.join("ghost").join("master"),
        &format!("name,{name}"),
    );
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir,
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    let script = put_fake_cues_for_test(world, id).1;
    Seat {
        id,
        kanade: kanade_rx,
        script,
        _notices: notice_tx,
    }
}

#[test]
fn a_script_update_on_b_targets_b_and_a_refusal_goes_back_to_the_asking_seat() {
    let root = TempPath::new("areka-update-seat-pair");
    let base = BasewareRoot::new(root.path().to_path_buf());
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::update::register(&mut world);
    world.insert_resource(boot_context_named(root.path(), &base, "a", "kaku"));
    let (worker, jobs) = mpsc::channel();
    world.non_send_mut::<UpdateDesk>().worker = Some(worker);
    let a = seat(&mut world, &base, "a");
    let b = seat(&mut world, &base, "b");

    b.script
        .send(RawUpdateRequest::Current(vec![TargetKind::Ghost]))
        .expect("受け端は生きている");
    drain(&mut world);
    let job = jobs.try_recv().expect("B の要求が背景スレッドへ渡る");
    assert_eq!(job.order.seat, b.id, "注文は B の席を持つ");
    assert_eq!(
        job.order.ghost_dir,
        base.ghost_dir("b"),
        "対象は B のゴースト"
    );
    assert_eq!(
        job.order
            .targets
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        vec!["b"],
        "名前も B のもの"
    );
    job.kanade
        .send(KanadeMsg::RaiseEvent {
            id: "OnUpdateBegin".to_owned(),
            references: Vec::new(),
            method: areka_kanade::ShioriMethod::Get,
            reply: None,
        })
        .expect("B の kanade の受け端は生きている");
    assert_eq!(
        raised(&b.kanade).len(),
        1,
        "結果の知らせの送り口は B の kanade"
    );

    a.script
        .send(RawUpdateRequest::Current(vec![TargetKind::Ghost]))
        .expect("受け端は生きている");
    drain(&mut world);
    let refused: Vec<String> = raised(&a.kanade).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(
        refused,
        vec!["OnUpdateFailure".to_owned()],
        "走っている間の A の要求の断りは A へ届く"
    );
    assert!(raised(&b.kanade).is_empty(), "A の断りは B へ届かない");
}
