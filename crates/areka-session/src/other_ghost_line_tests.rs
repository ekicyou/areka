use std::sync::mpsc;

use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, forget_seat};
use areka_sylphya::PersistKey;

use super::*;

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.to_owned(),
            sakura_name: format!("{name}sakura"),
        },
    )
    .0
}

fn bound_seat(world: &mut World, name: &str) -> (GhostSeatId, mpsc::Sender<OtherGhostCue>) {
    let id = seat(world, name);
    let (tx, rx) = mpsc::channel();
    hold(world, rx);
    bind(world, id);
    (id, tx)
}

#[test]
fn a_bound_seat_starts_with_notice_off() {
    let mut world = World::new();
    let (id, _tx) = bound_seat(&mut world, "a");

    assert!(in_seat_map::<OtherGhostLink>(&world, id).is_some());
    assert_eq!(notice_mode(&world, id), TalkNoticeMode::Off);
}

#[test]
fn setting_the_notice_changes_only_that_seat() {
    let mut world = World::new();
    let (a, a_tx) = bound_seat(&mut world, "a");
    let (b, _b_tx) = bound_seat(&mut world, "b");

    a_tx.send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::Before))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    assert_eq!(notice_mode(&world, a), TalkNoticeMode::Before);
    assert_eq!(notice_mode(&world, b), TalkNoticeMode::Off);
}

#[test]
fn the_last_value_on_the_line_wins() {
    let mut world = World::new();
    let (a, a_tx) = bound_seat(&mut world, "a");

    a_tx.send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::Before))
        .unwrap();
    a_tx.send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::After))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    assert_eq!(notice_mode(&world, a), TalkNoticeMode::After);
}

#[test]
fn rebinding_the_seat_resets_the_notice_to_off_on_the_new_line() {
    let mut world = World::new();
    let (a, old_tx) = bound_seat(&mut world, "a");
    old_tx
        .send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::After))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    let (new_tx, new_rx) = mpsc::channel();
    hold(&mut world, new_rx);
    bind(&mut world, a);
    assert_eq!(notice_mode(&world, a), TalkNoticeMode::Off);

    old_tx
        .send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::Before))
        .unwrap_err();
    new_tx
        .send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::Before))
        .unwrap();
    drain_other_ghost_lines(&mut world);
    assert_eq!(notice_mode(&world, a), TalkNoticeMode::Before);
}

#[test]
fn binding_without_a_held_line_leaves_the_seat_alone() {
    let mut world = World::new();
    let (a, a_tx) = bound_seat(&mut world, "a");
    a_tx.send(OtherGhostCue::SetTalkNotice(TalkNoticeMode::After))
        .unwrap();
    drain_other_ghost_lines(&mut world);

    bind(&mut world, a);

    assert_eq!(notice_mode(&world, a), TalkNoticeMode::After);
}

#[test]
fn forgetting_the_seat_drops_its_link() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    register(&mut world);
    let (a, _a_tx) = bound_seat(&mut world, "a");
    let (b, _b_tx) = bound_seat(&mut world, "b");

    forget_seat(&mut world, a);

    assert!(in_seat_map::<OtherGhostLink>(&world, a).is_none());
    assert!(in_seat_map::<OtherGhostLink>(&world, b).is_some());
    assert_eq!(notice_mode(&world, a), TalkNoticeMode::Off);
}

#[test]
fn the_notice_has_no_place_in_the_memory_file() {
    for key in [
        "otherghosttalk",
        "areka.otherghosttalk",
        "areka.other_ghost.talk",
        "areka.other_ghost.notice",
    ] {
        assert_eq!(PersistKey::from_canonical_key(key), None, "{key}");
    }
    let source = include_str!("other_ghost_line.rs").to_lowercase();
    assert!(!source.contains("persist"));
    assert!(!source.contains("sylphya"));
}
