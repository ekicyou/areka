use std::sync::mpsc;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::{CloseReason, KanadeMsg};
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, SeatMapForTest, forget_seat, put_in_seat_map,
};
use areka_runtime::hit_region::HitRegion;
use log_capture_kit::capture;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_closing::seat_leaving;

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

fn wiring(world: &mut World, seat: GhostSeatId) -> mpsc::Receiver<KanadeMsg> {
    let (tx, rx) = mpsc::channel();
    put_in_seat_map(
        world,
        seat,
        MouseWiring::new(tx, RegionSource::Mock(no_hit)),
    );
    rx
}

fn bare_seat(world: &mut World, name: &str) -> GhostSeatId {
    world.init_resource::<SeatClosing>();
    GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.into(),
            sakura_name: name.into(),
        },
    )
    .0
}

fn seat(world: &mut World, name: &str) -> (GhostSeatId, mpsc::Receiver<KanadeMsg>) {
    let seat = bare_seat(world, name);
    (seat, wiring(world, seat))
}

fn closes(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|m| match m {
            KanadeMsg::CloseRequest { reason } => Some(format!("{reason:?}")),
            _ => None,
        })
        .collect()
}

fn user(scope: u32) -> [String; 1] {
    [format!("{:?}", CloseReason::User { scope })]
}

fn user_all(scope: u32) -> [String; 1] {
    [format!("{:?}", CloseReason::UserAll { scope })]
}

#[test]
fn a_forgotten_seat_is_no_longer_closing() {
    let mut world = World::new();
    crate::ghost_session::ghost_seats::install(&mut world);
    let (a, _a_rx) = seat(&mut world, "a");
    let (_b, _b_rx) = seat(&mut world, "b");

    request_close(&mut world, a, 0);
    assert!(is_closing(&world, a));
    forget_seat(&mut world, a);

    assert!(!is_closing(&world, a), "忘れた席は止まりかけに残らない");
}

#[test]
fn the_first_of_two_seats_gets_one_and_the_last_gets_all() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (b, b_rx) = seat(&mut world, "b");

    request_close(&mut world, a, 1);
    assert_eq!(closes(&a_rx), user(1));
    assert!(is_closing(&world, a));
    assert!(!is_closing(&world, b));

    request_close(&mut world, b, 2);
    assert_eq!(closes(&b_rx), user_all(2));
    assert!(is_closing(&world, b));
}

#[test]
fn two_near_simultaneous_closes_send_exactly_one_all_to_the_later_in_either_order() {
    for first_is_a in [true, false] {
        let mut world = World::new();
        let (a, a_rx) = seat(&mut world, "a");
        let (b, b_rx) = seat(&mut world, "b");
        let (first, second) = if first_is_a { (a, b) } else { (b, a) };

        request_close(&mut world, first, 0);
        request_close(&mut world, second, 0);

        let (first_rx, second_rx) = if first_is_a {
            (a_rx, b_rx)
        } else {
            (b_rx, a_rx)
        };
        assert_eq!(closes(&first_rx), user(0));
        assert_eq!(closes(&second_rx), user_all(0));
    }
}

#[test]
fn a_second_close_to_the_same_seat_is_logged_and_dropped() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (_b, b_rx) = seat(&mut world, "b");

    request_close(&mut world, a, 0);
    let (_, events) = capture(|| request_close(&mut world, a, 0));

    assert_eq!(closes(&a_rx), user(0));
    assert!(closes(&b_rx).is_empty());
    let dup = events_named(&events, "close_request_duplicate");
    assert_eq!(dup.len(), 1, "{events:?}");
    assert_eq!(dup[0].field("ghost"), Some("a"));
}

#[test]
fn close_all_sends_the_same_scope_to_every_open_seat_but_not_to_closing_ones() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (b, b_rx) = seat(&mut world, "b");
    let (c, c_rx) = seat(&mut world, "c");
    request_close(&mut world, a, 0);
    let _ = closes(&a_rx);

    request_close_all(&mut world, b, 3);

    assert!(closes(&a_rx).is_empty(), "止まりかけの席へは送らない");
    assert_eq!(closes(&b_rx), user_all(3));
    assert_eq!(closes(&c_rx), user_all(3));
    assert!([a, b, c].iter().all(|&s| is_closing(&world, s)));
}

#[test]
fn close_all_takes_down_an_unwired_seat_at_once_and_still_sends_to_the_rest() {
    let mut world = World::new();
    world.insert_non_send(wintf::AppExit::new());
    let _bare = bare_seat(&mut world, "bare");
    let (b, b_rx) = seat(&mut world, "b");

    let (_, events) = capture(|| request_close_all(&mut world, b, 0));

    assert_eq!(closes(&b_rx), user_all(0));
    let left: Vec<_> = world.resource::<GhostSeatIndex>().in_boot_order().collect();
    assert_eq!(left, vec![b], "結線の無い席は直ちに降ろす");
    let unseated = events_named(&events, "seat_unseated");
    assert_eq!(unseated.len(), 1, "{events:?}");
    assert_eq!(unseated[0].field("ghost"), Some("bare"));
    assert!(!world.non_send::<wintf::AppExit>().is_requested());
}

#[test]
fn close_all_with_only_unwired_seats_ends_the_app() {
    let mut world = World::new();
    world.insert_non_send(wintf::AppExit::new());
    let first = bare_seat(&mut world, "first");
    let _last = bare_seat(&mut world, "last");

    request_close_all(&mut world, first, 0);

    assert!(world.non_send::<wintf::AppExit>().is_requested());
    assert_eq!(
        world.get_resource::<FirstExit>().map(|f| f.0.clone()),
        Some(ExitOrigin::OsClose)
    );
}

#[test]
fn overlapping_closes_during_close_all_or_app_ending_are_dropped() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    let (b, b_rx) = seat(&mut world, "b");
    request_close_all(&mut world, a, 0);
    let _ = (closes(&a_rx), closes(&b_rx));

    let (_, events) = capture(|| {
        request_close_all(&mut world, b, 0);
        request_close(&mut world, b, 0);
    });

    assert!(closes(&a_rx).is_empty() && closes(&b_rx).is_empty());
    assert_eq!(events_named(&events, "close_all_duplicate").len(), 1);
    assert_eq!(events_named(&events, "close_request_duplicate").len(), 1);

    let mut ending = World::new();
    let (c, c_rx) = seat(&mut ending, "c");
    begin_app_ending(&mut ending);
    request_close(&mut ending, c, 0);
    request_close_all(&mut ending, c, 0);
    assert!(closes(&c_rx).is_empty(), "アプリの終わりの最中は送らない");
    assert!(!is_closing(&ending, c));
}

#[test]
fn closes_after_quit_app_are_dropped() {
    let mut world = World::new();
    let (a, a_rx) = seat(&mut world, "a");
    world.insert_resource(FirstExit(ExitOrigin::Escape));

    request_close(&mut world, a, 0);
    request_close_all(&mut world, a, 0);

    assert!(closes(&a_rx).is_empty());
}

#[test]
fn a_world_without_the_seat_table_sends_one_user_close() {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    world.put_first_seat_map(MouseWiring::new(tx, RegionSource::Mock(no_hit)));

    request_close(&mut world, GhostSeatId::FIRST, 4);

    assert_eq!(closes(&rx), user(4));
}

#[test]
fn a_world_without_the_close_judge_sends_one_user_close_to_its_only_seat() {
    let mut world = World::new();
    GhostSeatIndex::allocate(
        &mut world,
        GhostSeatNames {
            name: "a".into(),
            sakura_name: "a".into(),
        },
    );
    let rx = wiring(&mut world, GhostSeatId::FIRST);

    request_close(&mut world, GhostSeatId::FIRST, 1);

    assert_eq!(closes(&rx), user(1));
    assert!(!is_closing(&world, GhostSeatId::FIRST));
}

#[test]
fn an_unwired_seat_is_not_counted_as_closing() {
    let mut world = World::new();
    let bare = bare_seat(&mut world, "bare");
    let (b, b_rx) = seat(&mut world, "b");

    request_close(&mut world, bare, 0);
    assert!(!is_closing(&world, bare));

    request_close(&mut world, b, 0);
    assert_eq!(
        closes(&b_rx),
        user(0),
        "送れなかった席はまだ止まりかけでない"
    );
}

/// 入力の層が読む席の終わりは、1 体の終了では閉じた席だけ、全体の終了とアプリの終わりではどの席も真。
#[test]
fn seat_leaving_is_true_for_each_of_the_three_endings() {
    let leaving = |end: fn(&mut World, GhostSeatId)| {
        let mut world = World::new();
        let (a, _a_rx) = seat(&mut world, "a");
        let (b, _b_rx) = seat(&mut world, "b");
        end(&mut world, a);
        (seat_leaving(&world, a), seat_leaving(&world, b))
    };
    assert_eq!(
        [
            leaving(|_, _| {}),
            leaving(|world, a| request_close(world, a, 0)),
            leaving(|world, a| request_close_all(world, a, 0)),
            leaving(|world, _| begin_app_ending(world)),
        ],
        [(false, false), (true, false), (true, true), (true, true)],
        "(閉じた席, もう 1 つの席) が 何も無し・1 体・全体・アプリの終わり の順で違う"
    );
}

#[test]
fn the_app_is_not_closing_before_anything_starts_even_with_one_seat_closing() {
    let mut world = World::new();
    assert!(!is_app_closing(&world));
    let (a, _a_rx) = seat(&mut world, "a");
    let (_b, _b_rx) = seat(&mut world, "b");

    request_close(&mut world, a, 0);

    assert!(!is_app_closing(&world), "1 体だけの終了は含めない");
}

#[test]
fn the_app_is_closing_once_app_exit_is_requested() {
    let mut world = World::new();

    quit_app(&mut world, ExitOrigin::Escape);

    assert!(is_app_closing(&world));
}

#[test]
fn the_app_is_closing_while_close_all_is_in_progress() {
    let mut world = World::new();
    let (a, _a_rx) = seat(&mut world, "a");
    let (_b, _b_rx) = seat(&mut world, "b");

    request_close_all(&mut world, a, 0);

    assert!(is_app_closing(&world));
    assert!(!world.contains_resource::<FirstExit>());
}

#[test]
fn the_cut_answer_is_true_only_after_a_seat_wait_was_cut() {
    let budget = |limit| areka_kanade::WaitBudget {
        started: std::time::Instant::now(),
        limit,
    };
    let roomy = std::time::Duration::from_secs(3600);
    let mut world = World::new();
    let gone = bare_seat(&mut world, "a");

    wait_reaping(&mut world, budget(roomy));
    assert!(!reaping_cut(&world), "待つ席が無い");

    let mut reaper = SeatReaper::default();
    reaper.reap_with(gone, "a".to_owned(), || Ok(()));
    world.insert_non_send(reaper);
    wait_reaping(&mut world, budget(roomy));
    assert!(!reaping_cut(&world), "期限のうちに降ろし終えた");

    let (release, blocked) = mpsc::channel::<()>();
    let mut reaper = SeatReaper::default();
    reaper.reap_with(gone, "a".to_owned(), move || {
        let _ = blocked.recv();
        Ok(())
    });
    world.insert_non_send(reaper);
    wait_reaping(&mut world, budget(std::time::Duration::ZERO));
    let _ = release.send(());
    assert!(reaping_cut(&world), "打ち切った");

    wait_reaping(&mut world, budget(roomy));
    assert!(reaping_cut(&world), "後の空の待ちで忘れない");
}
