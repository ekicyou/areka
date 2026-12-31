use std::sync::mpsc;

use areka_interface::layer_notice::{LayerNotice, tell};
use areka_placement::scope_add::remove_scope_windows;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::test_support::{titles, two_scope_placements};
use areka_runtime::balloon_hover::BalloonHover;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use bevy_ecs::world::World;
use wintf::ecs::pointer::OnPointerPressed;
use wintf::ecs::world::tick_waker::testing;

use super::{bind_pending_input, forget_gone_windows, register_notice_receiver};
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

/// 登録した受け手は、席の窓が増減した知らせで、今の窓の全部へ受け手を付け、外したスコープの覚えを
/// 消す。1 つの知らせで働くのは 1 回だけ。
#[test]
fn the_registered_receiver_attaches_and_forgets_once_per_notice() {
    let _wakes = testing::lock();
    let (mut world, seat, _rx) = wired_two_scopes();
    register_notice_receiver(&mut world);
    remember_both_scopes(&mut world, seat);
    assert!(remove_scope_windows(&mut world, seat, 1));
    let gw = seat_windows(&world, seat).expect("席の窓").clone();
    let windows = [gw.char_window(0), gw.balloon_window(0)].map(|w| w.expect("スコープ 0 の窓"));
    let attached = |world: &World| windows.map(|w| world.get::<OnPointerPressed>(w).is_some());

    tell(&world, LayerNotice::SeatWindowsChanged { seat });
    assert_eq!(attached(&world), [false; 2], "送るだけでは受け手は走らない");
    drain_layer_notices(&mut world);
    assert_eq!(attached(&world), [true; 2]);
    let hover = in_seat_map::<BalloonHover>(&world, seat).unwrap();
    assert!(hover.is_balloon_hovered(0) && !hover.is_balloon_hovered(1));

    for window in windows {
        world.entity_mut(window).remove::<OnPointerPressed>();
    }
    tell(&world, LayerNotice::SeatSteady { seat });
    drain_layer_notices(&mut world);
    assert_eq!(attached(&world), [false; 2], "前の知らせは済んでいる");
}
