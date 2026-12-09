use std::sync::mpsc;

use areka_placement::scope_add::remove_scope_windows;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use areka_placement::spawn::test_support::{titles, two_scope_placements};
use areka_runtime::balloon_hover::BalloonHover;
use bevy_ecs::world::World;

use super::{bind_pending_input, forget_gone_windows};
use crate::balloon::test_support::{TWO_BOX_SHELL, box_name};
use crate::balloon::{BalloonWiring, wire_balloon_choice};
use crate::shell_box::ShellBoxHover;
use crate::{MouseWiring, wire_mouse_input};

fn wired_two_scopes() -> (World, GhostSeatId, mpsc::Receiver<areka_kanade::KanadeMsg>) {
    let mut world = World::new();
    areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &two_scope_placements(),
        &titles(),
    );
    let seat = GhostSeatId::FIRST;
    let (tx, rx) = mpsc::channel();
    wire_mouse_input(&mut world, tx, "");
    wire_balloon_choice(&mut world);
    bind_pending_input(&mut world, seat);
    (world, seat, rx)
}

fn remember_both_scopes(world: &mut World, seat: GhostSeatId) {
    let name = box_name(TWO_BOX_SHELL, "a");
    for scope in [0, 1] {
        in_seat_map_mut::<MouseWiring>(world, seat)
            .expect("マウスの結線")
            .throttle
            .entry(scope as u32)
            .or_default();
        in_seat_map_mut::<BalloonWiring>(world, seat)
            .expect("バルーンの結線")
            .set_hover(scope, Some(0));
        in_seat_map_mut::<BalloonHover>(world, seat)
            .expect("バルーンの滞在")
            .set_balloon_hover(scope);
        in_seat_map_mut::<ShellBoxHover>(world, seat)
            .expect("箱の滞在")
            .set(scope, Some(name.clone()));
    }
}

/// 窓を外したスコープの入力の覚えだけが消え、残る窓の覚えはそのまま。
#[test]
fn removed_scope_memories_go_and_remaining_ones_stay() {
    let (mut world, seat, _rx) = wired_two_scopes();
    remember_both_scopes(&mut world, seat);

    assert!(remove_scope_windows(&mut world, seat, 1));
    forget_gone_windows(&mut world, seat);

    let mouse = in_seat_map::<MouseWiring>(&world, seat).unwrap();
    assert_eq!(mouse.throttle.keys().copied().collect::<Vec<_>>(), vec![0]);
    let balloon = in_seat_map::<BalloonWiring>(&world, seat).unwrap();
    assert_eq!((balloon.hover(0), balloon.hover(1)), (Some(0), None));
    let hover = in_seat_map::<BalloonHover>(&world, seat).unwrap();
    assert!(hover.is_balloon_hovered(0) && !hover.is_balloon_hovered(1));
    let boxes = in_seat_map::<ShellBoxHover>(&world, seat).unwrap();
    assert!(boxes.get(0).is_some() && boxes.get(1).is_none());
}

/// 結線の無い席・窓の増えただけの席で呼んでも何も壊さない（起動の装着より先に呼ばれてもよい）。
#[test]
fn calling_without_wiring_or_without_removal_is_harmless() {
    let mut world = World::new();
    areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &two_scope_placements(),
        &titles(),
    );
    forget_gone_windows(&mut world, GhostSeatId::FIRST);

    let (mut world, seat, _rx) = wired_two_scopes();
    remember_both_scopes(&mut world, seat);
    forget_gone_windows(&mut world, seat);
    forget_gone_windows(&mut world, seat);
    let mouse = in_seat_map::<MouseWiring>(&world, seat).unwrap();
    assert_eq!(mouse.throttle.len(), 2);
}
