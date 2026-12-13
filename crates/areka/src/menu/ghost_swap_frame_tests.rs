//! 「交代モード」の葉の檻。印は入の間だけ付き、選ぶとその席で入り切りが替わる。

use std::path::PathBuf;

use areka_placement::seat::GhostSeatId;
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_swap;
use bevy_ecs::world::World;

use super::ghost_swap_item;
use crate::menu::{Frame, ItemBody, MenuContext, MenuItem};

fn menu() -> MenuContext {
    MenuContext {
        seat: GhostSeatId::FIRST,
        scope: 0,
    }
}

fn item(world: &World) -> MenuItem {
    ghost_swap_item(world, &menu())
}

fn select(world: &mut World) {
    let ItemBody::Action(action) = item(world).body else {
        panic!("葉である");
    };
    action(world, &menu());
}

fn swap_world() -> World {
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(None, PathBuf::from("ghost/A")),
    );
    ghost_swap::install(&mut world);
    ghost_swap::enter_for_test(&mut world, GhostSeatId::FIRST);
    world
}

#[test]
fn item_has_default_label_and_no_shiori_caption() {
    let item = item(&World::new());
    assert_eq!(item.label, "交代モード");
    assert_eq!(item.caption_resource, None);
    assert!(item.enabled);
    assert!(matches!(item.body, ItemBody::Action(_)), "葉である");
}

#[test]
fn mark_follows_the_mode() {
    let mut world = World::new();
    assert_eq!(item(&world).checked, Some(false), "置き場が無ければ切");
    ghost_swap::install(&mut world);
    assert_eq!(item(&world).checked, Some(false), "切の間は印が無い");
    let mut world = swap_world();
    assert_eq!(item(&world).checked, Some(true), "入の間は印が付く");
    select(&mut world);
    assert_eq!(item(&world).checked, Some(false), "切ると印が外れる");
}

#[test]
fn select_toggles_on_and_off_from_the_menu_seat() {
    let mut world = swap_world();
    select(&mut world);
    assert!(!ghost_swap::is_on(&world));
    assert_eq!(ghost_swap::displayed_seat(&world), None);
    select(&mut world);
    assert!(ghost_swap::is_on(&world));
    assert_eq!(
        ghost_swap::displayed_seat(&world),
        Some(GhostSeatId::FIRST),
        "メニューを出した席が表示中になる"
    );
}

#[test]
fn frame_follows_call_ghost() {
    let at = |frame| Frame::ORDER.iter().position(|&f| f == frame);
    assert_eq!(
        at(Frame::GhostSwap),
        at(Frame::CallGhost).map(|i| i + 1),
        "「他のゴーストを呼ぶ」の次"
    );
}
