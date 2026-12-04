//! 普通のバルーンの窓のホイールの系の檻。
//!
//! 手動の位置（自動の先頭行の 1 行上）にいる文字の層を実 GPU の提示で作り（`manual_balloon_runtime`）、
//! 偽のバルーン窓の子に `PointerState` を載せて系を回す。OS の行数は数える偽で差し替える。

use areka_placement::seat::SeatMapForTest as _;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;

use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::scroll_marker::{ScrollChange, WheelLines};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use wintf::ecs::Window;
use wintf::ecs::pointer::{PointerState, WheelDelta};

use super::super::balloon::test_support::{
    capture_logs, empty_runtime, headless_runtime_wiring, newer_by_one,
};
use super::super::char_watch::char_watch;
use super::super::{MouseWiring, RegionSource};
use super::balloon_wheel_with;
use areka_placement::spawn::BalloonWindowMarker;
use areka_runtime::frame::balloon_runtime_test_support::{
    balloon_is_manual, manual_balloon_runtime,
};
use areka_runtime::hit_region::HitRegion;

/// バルーン窓（scope 0）の子を持ち主にし、回転を載せる。
fn spawn_rotation(world: &mut World, vertical: i16, horizontal: i16) {
    let win = world
        .spawn((
            Window::default(),
            (
                BalloonWindowMarker { scope: 0 },
                areka_placement::spawn::GhostWindowMarker {
                    seat: areka_placement::seat::GhostSeatId::FIRST,
                },
            ),
        ))
        .id();
    world.spawn((
        ChildOf(win),
        PointerState {
            wheel: WheelDelta {
                vertical,
                horizontal,
            },
            ..Default::default()
        },
    ));
}

/// 系を 1 回まわし、OS の行数を読んだ回数を返す（1 目盛り 1 行）。
fn run(world: &mut World) -> u32 {
    let reads = Cell::new(0);
    balloon_wheel_with(world, || {
        reads.set(reads.get() + 1);
        WheelLines::Lines(1)
    });
    reads.get()
}

/// 結線（RuntimeWiring）つきの World と、手動の位置（自動の 1 行上）にいる文字の層。
/// GPU の許可は組の先頭で返す（World の装置より後に捨てる）。
fn rig(
    vertical: i16,
    horizontal: i16,
) -> (
    areka_runtime::spine::GpuPermit,
    World,
    Rc<RefCell<TextLayerRuntime>>,
) {
    let (permit, mut world, runtime) = manual_balloon_runtime("0");
    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&runtime)));
    spawn_rotation(&mut world, vertical, horizontal);
    (permit, world, runtime)
}

/// 上へ（向こう側・正の回転）回すと古い側へ送る。
#[test]
fn wheel_up_scrolls_to_older_lines() {
    let (_permit, mut world, runtime) = rig(120, 0);
    assert_eq!(
        run(&mut world),
        1,
        "回転を受けた tick に 1 回だけ OS の行数を読む"
    );
    assert_eq!(
        newer_by_one(&runtime),
        ScrollChange::Moved,
        "古い側へ 1 行送られ、自動の 2 行上にいる"
    );
    assert!(
        matches!(newer_by_one(&runtime), ScrollChange::Stopped(_)),
        "送ったのはちょうど 1 行（2 行送りなら手動のまま）"
    );
}

/// 下へ（手前・負の回転）回すと新しい側へ送る。自動の 1 行上から 1 行で自動へ戻る。
#[test]
fn wheel_down_scrolls_to_newer_lines() {
    let (_permit, mut world, runtime) = rig(-120, 0);
    assert_eq!(run(&mut world), 1);
    assert!(
        !balloon_is_manual(&runtime, "0"),
        "新しい側へ送られて自動へ戻った"
    );
}

/// 横の回転と回転なしは読まない（OS の行数も読まない）。
#[test]
fn horizontal_or_no_rotation_is_ignored() {
    for (vertical, horizontal) in [(0, 120), (0, 0)] {
        let (_permit, mut world, runtime) = rig(vertical, horizontal);
        assert_eq!(run(&mut world), 0, "OS の行数を読まない");
        assert!(
            matches!(newer_by_one(&runtime), ScrollChange::Stopped(_)),
            "位置は動かない（自動の 1 行上のまま）"
        );
    }
}

/// 120 に満たない回転は持ち越し、合わせて 1 目盛りで送る。
#[test]
fn partial_rotations_carry_over() {
    let (_permit, mut world, runtime) = rig(60, 0);
    run(&mut world);
    run(&mut world);
    assert_eq!(newer_by_one(&runtime), ScrollChange::Moved);
    assert!(
        matches!(newer_by_one(&runtime), ScrollChange::Stopped(_)),
        "送ったのはちょうど 1 行（2 行送りなら手動のまま）"
    );
}

/// キャラ窓の見張りと同じ段で回しても、バルーンの窓の回転は `OnMouseWheel` にならない。
#[test]
fn balloon_wheel_does_not_queue_on_mouse_wheel() {
    fn mock(scope: u32, x: i64, y: i64) -> HitRegion {
        HitRegion {
            scope,
            region: Some("Head".into()),
            surface_point: (x, y),
        }
    }
    let (_permit, mut world, runtime) = rig(120, 0);
    let (tx, rx) = mpsc::channel();
    world.put_first_seat_map(MouseWiring::with_clock(
        tx,
        RegionSource::Mock(mock),
        Box::new(|| 0),
    ));
    char_watch(&mut world);
    run(&mut world);
    // 溜めの期限を越えても吐き出すものが無い。
    world.first_seat_map_mut::<MouseWiring>().unwrap().now_ms = Box::new(|| 10_000);
    char_watch(&mut world);
    assert!(rx.try_iter().next().is_none(), "kanade へ何も送らない");
    assert!(
        world
            .first_seat_map::<MouseWiring>()
            .unwrap()
            .wheel
            .is_empty(),
        "ホイールの溜めに積まれない"
    );
    assert_eq!(
        newer_by_one(&runtime),
        ScrollChange::Moved,
        "送りは効いている"
    );
    assert!(
        matches!(newer_by_one(&runtime), ScrollChange::Stopped(_)),
        "送ったのはちょうど 1 行（2 行送りなら手動のまま）"
    );
}

/// 結線（RuntimeWiring）が無いときは debug を出して何もしない（OS の行数も読まない）。
#[test]
fn without_runtime_wiring_does_nothing() {
    let mut world = World::new();
    spawn_rotation(&mut world, 120, 0);
    let mut reads = 0;
    let logs = capture_logs(|| reads = run(&mut world));
    assert_eq!(reads, 0);
    assert!(
        logs.iter()
            .any(|l| l.contains("level=DEBUG") && l.contains("balloon_wheel_no_runtime")),
        "{logs:?}"
    );
}

/// OS の行数 `u32::MAX`（`WHEEL_PAGESCROLL`）は 1 画面ずつ、それ以外はその行数。
#[test]
fn wheel_lines_from_maps_the_page_scroll_value_to_page_and_others_to_lines() {
    assert_eq!(super::wheel_lines_from(u32::MAX), WheelLines::Page);
    assert_eq!(super::wheel_lines_from(5), WheelLines::Lines(5));
}

/// 文字の層を借りられないと ERROR を 1 行残してその tick の回転を見送る（OS の行数は読む）。
#[test]
fn borrow_failure_is_recorded_once_and_the_tick_is_skipped() {
    let runtime = empty_runtime();
    let mut world = World::new();
    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&runtime)));
    spawn_rotation(&mut world, 120, 0);

    let _held = runtime.borrow_mut();
    let mut reads = 0;
    let logs = capture_logs(|| reads = run(&mut world));

    assert_eq!(reads, 1);
    let errors = logs
        .iter()
        .filter(|l| l.contains("level=ERROR") && l.contains("balloon_runtime_borrow_failed"))
        .count();
    assert_eq!(errors, 1, "{logs:?}");
}
