use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::BasewareRoot;
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::GhostSeatId;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::ghost_seats::unseat;
use areka_session::reload::test_support::boot_context_named;
use areka_session::seat_closing::on_unwired_close;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::world::WakingSender;

use crate::seat_cues::test_support::put_fake_cues_for_test;
use crate::session_tests::{events_named, write_descript};
use crate::update::desk::{UpdateDesk, ask_reload_for_test, drain, update_current, with_desk};
use crate::update::update_test_support::raised;
use crate::update::worker::UpdateJob;
use crate::update::{RawUpdateRequest, TargetKind, UpdateTail};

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

fn desk_world(root: &TempPath, base: &BasewareRoot) -> (World, Receiver<UpdateJob>) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::update::register(&mut world);
    world.insert_resource(boot_context_named(root.path(), base, "a", "kaku"));
    let (worker, jobs) = mpsc::channel();
    with_desk(&mut world, |desk| desk.worker = Some(worker));
    (world, jobs)
}

fn tail() -> UpdateTail {
    vec![
        ("OnUpdateComplete", vec!["changed".to_owned()]),
        ("OnUpdateResult", vec!["ghost\x01OK\x011".to_owned()]),
    ]
}

#[test]
fn unseating_the_running_update_seat_records_its_work_and_drops_the_late_result() {
    let root = TempPath::new("areka-update-seat-gone");
    let base = BasewareRoot::new(root.path().to_path_buf());
    let (mut world, jobs) = desk_world(&root, &base);
    let a = seat(&mut world, &base, "a");
    let b = seat(&mut world, &base, "b");
    update_current(&mut world, b.id);
    assert_eq!(jobs.try_iter().count(), 1, "B の依頼を背景へ渡す");
    b.script
        .send(RawUpdateRequest::Current(vec![TargetKind::Ghost]))
        .expect("受け端は生きている");
    drain(&mut world);
    assert!(
        world.non_send::<UpdateDesk>().held.is_some(),
        "答え待ちの間の B の要求は預かる"
    );
    with_desk(&mut world, |desk| {
        desk.after_switch = Some((base.ghost_dir("b"), tail()))
    });

    let ((), events) = capture(|| on_unwired_close(&mut world, b.id, 0));

    let unseated = events_named(&events, "seat_unseated");
    assert_eq!(unseated.len(), 1, "B を降ろす: {events:?}");
    let dropped = events_named(&events, "seat_work_dropped");
    let mut kinds: Vec<_> = dropped
        .iter()
        .map(|e| {
            (
                e.field_str("kind").unwrap_or(""),
                e.field_str("stage").unwrap_or(""),
            )
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        vec![
            ("update_order", "awaiting_exec"),
            ("update_request", "held"),
            ("update_tail", "after_switch"),
        ],
        "B あての預かりと走っている依頼を記録する: {events:?}"
    );
    for e in &dropped {
        assert_eq!(
            e.field("seat"),
            unseated[0].field("seat"),
            "降ろした席で辿れる"
        );
        assert_eq!(e.field_str("ghost"), Some("b"), "ゴーストの名前を残す");
    }
    let desk = world.non_send::<UpdateDesk>();
    assert!(
        desk.held.is_none() && desk.after_switch.is_none(),
        "B あての預かりは残らない"
    );

    ask_reload_for_test(&world, base.ghost_dir("b"), tail());
    let ((), events) = capture(|| drain(&mut world));

    let late = events_named(&events, "update_tail_dropped");
    assert_eq!(late.len(), 1, "後で届いた結果を捨てる: {events:?}");
    assert_eq!(
        late[0].field("seat"),
        Some(b.id.to_string().as_str()),
        "捨てる机の記録も降ろした席で辿れる"
    );
    assert_eq!(late[0].field_str("ghost"), Some("b"), "{events:?}");
    assert_eq!(late[0].field_str("reason"), Some("seat_gone"));
    let at_a: Vec<_> = raised(&a.kanade).into_iter().map(|(id, _, _)| id).collect();
    assert_eq!(
        at_a,
        ["OnOtherGhostClosed"],
        "A へは B が閉じた知らせだけが届き、更新の仕事は届かない"
    );
}

#[test]
fn an_orderless_reload_after_the_startup_seat_left_goes_to_the_remaining_seat() {
    let root = TempPath::new("areka-update-seat-gone-orderless");
    let base = BasewareRoot::new(root.path().to_path_buf());
    let (mut world, _jobs) = desk_world(&root, &base);
    let a = seat(&mut world, &base, "a");
    let b = seat(&mut world, &base, "b");

    on_unwired_close(&mut world, a.id, 0);
    ask_reload_for_test(&world, base.ghost_dir("b"), tail());
    let ((), events) = capture(|| drain(&mut world));

    let asked = events_named(&events, "update_reload_requested");
    assert_eq!(asked.len(), 1, "{events:?}");
    assert_eq!(
        asked[0].field("seat"),
        Some(b.id.to_string().as_str()),
        "席なしの読み直しは残った B の席へ頼む"
    );
    assert_eq!(asked[0].field_str("ghost"), Some("b"));
    assert_eq!(asked[0].field("verdict"), Some("Accepted"));
}

#[test]
fn unseating_the_last_seat_leaves_no_update_work_and_drops_the_late_result() {
    let root = TempPath::new("areka-update-seat-gone-last");
    let base = BasewareRoot::new(root.path().to_path_buf());
    let (mut world, jobs) = desk_world(&root, &base);
    let a = seat(&mut world, &base, "a");
    update_current(&mut world, a.id);
    assert_eq!(jobs.try_iter().count(), 1, "A の依頼を背景へ渡す");
    a.script
        .send(RawUpdateRequest::Current(vec![TargetKind::Ghost]))
        .expect("受け端は生きている");
    drain(&mut world);
    with_desk(&mut world, |desk| {
        desk.after_switch = Some((base.ghost_dir("a"), tail()))
    });

    let (session, events) = capture(|| unseat(&mut world, a.id));

    assert!(session.is_some(), "A の席を忘れる");
    let mut kinds: Vec<_> = events_named(&events, "seat_work_dropped")
        .iter()
        .map(|e| {
            (
                e.field_str("kind").unwrap_or(""),
                e.field_str("stage").unwrap_or(""),
                e.field_str("ghost").unwrap_or(""),
            )
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        vec![
            ("update_order", "awaiting_exec", "a"),
            ("update_request", "held", "a"),
            ("update_tail", "after_switch", "a"),
        ],
        "席が 0 になっても A あての仕掛かりを記録して捨てる: {events:?}"
    );
    let desk = world.non_send::<UpdateDesk>();
    assert!(
        desk.held.is_none() && desk.after_switch.is_none(),
        "宛先の無い預かりは残らない"
    );

    ask_reload_for_test(&world, base.ghost_dir("a"), tail());
    let ((), events) = capture(|| drain(&mut world));

    let late = events_named(&events, "update_tail_dropped");
    assert_eq!(late.len(), 1, "後で届いた結果を捨てる: {events:?}");
    assert_eq!(late[0].field_str("reason"), Some("seat_gone"));
    assert_eq!(late[0].field_str("ghost"), Some("a"), "{events:?}");
    assert!(
        events_named(&events, "update_reload_requested").is_empty(),
        "席の無い読み直しは頼まない: {events:?}"
    );
}
