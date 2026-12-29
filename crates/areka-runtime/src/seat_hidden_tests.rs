//! 席の窓へ隠す印を付け外しする部分のテスト。

use areka_interface::swap_board::board::Board;
use areka_placement::test_support::ensure_first_seat;
use tracing::Level;
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::frame::zorder_test_support::spawn_scopes;

/// 2 スコープの窓を持つ席が 1 つだけ在り、`setup` の済んだ盤を置いた World。
fn world_with(setup: impl FnOnce(&mut Board, GhostSeatId)) -> (World, GhostSeatId) {
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);
    spawn_scopes(&mut world, &[0, 1]);
    let swap = SwapBoard::default();
    setup(&mut lock(&swap.0), seat);
    world.insert_resource(swap);
    (world, seat)
}

fn marks(world: &World, seat: GhostSeatId) -> Vec<bool> {
    window_entities(world, seat)
        .map(|window| world.entity(window).contains::<WindowHidden>())
        .collect()
}

/// 隠す席は印の無い窓だけを並べ、付けた後は並べる窓が無い。出す席になれば印を外す。
#[test]
fn only_windows_that_differ_from_the_board_are_touched() {
    let (mut world, seat) = world_with(|board, seat| {
        let key = board.enroll();
        let _ = board.bind(key, seat);
        let other = board.enroll();
        board.enter(other);
    });
    let windows: Vec<Entity> = window_entities(&world, seat).collect();
    world.entity_mut(windows[0]).insert(WindowHidden);

    let first = plan(&world, seat);
    assert!(first.hidden);
    assert_eq!(first.stale, windows[1..]);
    assert_eq!(
        marks(&world, seat),
        [true, false, false, false],
        "並べるだけでは変えない"
    );

    {
        let _lock = testing::lock();
        testing::clear();
        apply(&mut world, &first);
        assert!(testing::woken(), "変えたら次の刻みを起こす");
    }
    assert_eq!(marks(&world, seat), [true; 4]);
    assert_eq!(plan(&world, seat).stale, []);

    let _ = lock(&world.resource::<SwapBoard>().0).leave();
    sync_seat_windows(&mut world, seat);
    assert_eq!(marks(&world, seat), [false; 4]);
}

/// 門の無い席（SHIORI へ結べずに起きたゴースト）は交代の相手でないので、入の間も隠さない。
/// 隠さなかったことは、`areka_session::ghost_swap::windows` を出所にして残る。
#[test]
fn seat_without_a_gate_is_never_hidden() {
    let (mut world, seat) = world_with(|board, _| board.enter_remembered());

    let (planned, events) = log_capture_kit::capture(|| plan(&world, seat));
    assert!(!planned.hidden);

    let ((), silent) = log_capture_kit::capture(|| sync_seat_windows(&mut world, seat));
    assert_eq!(marks(&world, seat), [false; 4]);
    assert!(
        silent
            .iter()
            .all(|e| e.field_str("event") != Some("ghost_swap_seat_kept_shown")),
        "その場で合わせる口は記録を残さない: {silent:?}"
    );
    let kept: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_swap_seat_kept_shown"))
        .collect();
    let [kept] = kept[..] else {
        panic!("記録は 1 件: {events:?}");
    };
    assert_eq!(kept.level, Level::DEBUG);
    assert_eq!(kept.target, "areka_session::ghost_swap::windows");
    assert_eq!(
        kept.message(),
        "[ghost_swap] 門の無い席は交代の相手でないので、窓を隠さない"
    );
    assert_eq!(kept.field_str("reason"), Some("no_gate"));
    assert_eq!(kept.field("seat"), Some(seat.to_string().as_str()));
    assert_eq!(kept.field_str("ghost"), Some(""));
}
