//! 席の窓を隠す・出す口のテスト（印・マウスの知らせ・バルーンの畳み・窓の増減と作り直し）。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_emo_text::scroll_marker::WheelLines;
use areka_ghost::TalkGate;
use areka_kanade::{KanadeMsg, KanadeNotice, MouseEventKind};
use areka_placement::scope_add::remove_scope_windows;
use areka_placement::seat_windows::{put_seat_state, seat_windows};
use areka_placement::test_support::give_fake_handles;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use dola::time::testing::at_ms;
use wintf::ecs::Point;
use wintf::ecs::WindowHidden;
use wintf::ecs::pointer::PointerState;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::world::tick_waker::testing;

use super::super::gate::{bind_pending, enroll};
use super::super::install;
use super::*;
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_pair_input_test_support::{FakeInputEnds, put_fake_input_for_test};
use crate::ghost_seats_pair_test_support::{
    SeatFixture, add_seat_for_test, spawn_seat_windows_for_test,
};
use crate::ghost_seats_pair_wiring_test_support::{FakeWiringEnds, put_fake_wiring_for_test};
use crate::ghost_session::{GhostSeatOrigin, commit_ghost_windows, prepare_ghost_windows};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::swap_board::board::{SwitchCause, Turn};
use areka_interface::swap_board::lock;

pub(in crate::ghost_swap) struct Seat {
    pub(in crate::ghost_swap) id: GhostSeatId,
    pub(in crate::ghost_swap) input: FakeInputEnds,
    pub(in crate::ghost_swap) gate: Box<dyn TalkGate>,
    _wiring: FakeWiringEnds,
    pub(in crate::ghost_swap) kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

/// 窓（HWND は偽）と入力の結線と門を持ち、起動を終えた席。
pub(in crate::ghost_swap) fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade, session_kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    let windows = seat_windows(world, id).expect("席の窓").clone();
    give_fake_handles(world, &windows);
    let wiring = put_fake_wiring_for_test(world, id);
    let input = put_fake_input_for_test(world, id);
    let gate = enroll(world).expect("置き場が在る");
    bind_pending(world, id);
    crate::ghost_swap::boot_ended(world, id);
    Seat {
        id,
        input,
        gate,
        _wiring: wiring,
        kanade: session_kanade,
        _notices: notice_tx,
    }
}

fn pair() -> (World, Seat, Seat) {
    let mut world = World::new();
    install(&mut world);
    world.insert_resource(crate::body_systems::NO_BODY);
    areka_input::seat_route::register_notice_receiver(&mut world);
    crate::session_notices::register_notice_receiver(&mut world);
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");
    (world, a, b)
}

/// `shown` を表示中にして交代モードに入れる（窓はまだ合わせない）。
fn enter(world: &World, shown: GhostSeatId) {
    let mut board = lock(&world.resource::<SwapBoard>().0);
    let key = board.key_at(shown).expect("結んだ鍵");
    board.enter(key);
}

/// 表示を `to` へ替え、両方の席の窓を合わせる。
fn switch(world: &mut World, from: GhostSeatId, to: GhostSeatId) {
    {
        let mut board = lock(&world.resource::<SwapBoard>().0);
        let key = board.key_at(to).expect("結んだ鍵");
        board
            .request_handover(key, SwitchCause::GhostSwitch)
            .expect("予約できる");
        assert!(matches!(board.take_turn(at_ms(0)), Turn::Switch { .. }));
    }
    sync_seat(world, from);
    sync_seat(world, to);
}

/// 席の窓（スコープの昇順・キャラクターとバルーン）に印が付いているか。
pub(in crate::ghost_swap) fn marks(world: &World, seat: GhostSeatId) -> Vec<bool> {
    let windows = seat_windows(world, seat).expect("席の窓");
    windows
        .scopes()
        .flat_map(|s| [windows.char_window(s), windows.balloon_window(s)])
        .map(|w| world.entity(w.expect("窓")).contains::<WindowHidden>())
        .collect()
}

fn folds(seat: &Seat) -> usize {
    seat.input
        .lifecycle
        .try_iter()
        .filter(|s| matches!(s, TalkLifecycleSignal::UserBreak { .. }))
        .count()
}

/// スコープの窓を増減した系と同じく、その場で窓の印を合わせてから知らせ、受け手まで回す。
fn windows_changed(world: &mut World, seat: GhostSeatId) {
    let _wakes = testing::lock();
    seat_hidden::sync_seat_windows(world, seat);
    tell(world, LayerNotice::SeatWindowsChanged { seat });
    drain_layer_notices(world);
}

/// 居る窓をそのままに、HWND のまだ無い 1 スコープの窓を席へ足す。
fn add_scope(world: &mut World, seat: GhostSeatId, scope: usize) {
    let mut windows = seat_windows(world, seat).expect("席の窓").clone();
    spawn_seat_windows_for_test(world, seat, &[scope], "足した窓");
    let mut born = seat_windows(world, seat).expect("足した窓").clone();
    let window = born.char_window(scope).expect("足したキャラ窓");
    let (_, pair) = born.remove_entry_of(window).expect("足した窓の組");
    windows.add_scope(scope, pair);
    put_seat_state(world, seat, windows);
}

/// カーソルを席のキャラクターの窓へ載せる。
fn put_pointer(world: &mut World, seat: GhostSeatId) -> Entity {
    let window = seat_windows(world, seat)
        .and_then(|w| w.char_window(0))
        .expect("キャラ窓");
    let pointer = PointerState {
        client_point: Point { x: 10, y: 10 },
        ..Default::default()
    };
    world.spawn((ChildOf(window), pointer)).id()
}

fn watch(world: &mut World) {
    areka_input::char_watch::char_watch_with(world, || WheelLines::Lines(3));
}

fn hovers(seat: &Seat) -> usize {
    seat.input
        .kanade
        .try_iter()
        .map(|m| match m {
            KanadeMsg::Mouse(input) => assert!(matches!(input.kind, MouseEventKind::Hover(_))),
            _ => panic!("マウスのほかの知らせが SHIORI の側へ流れた"),
        })
        .count()
}

/// 隠すと席の窓の全部に印が付き、バルーンが 1 度だけ畳まれ、隠したことの知らせは SHIORI の側へ
/// 1 件も流れない。出すと印が外れ、マウスの知らせがまた届く。
#[test]
fn hiding_marks_every_window_folds_once_and_tells_the_ghost_nothing() {
    let (mut world, a, b) = pair();
    let pointer = put_pointer(&mut world, b.id);
    watch(&mut world);
    assert!(hovers(&b) > 0, "隠す前は出入りが届く");

    enter(&world, a.id);
    sync_seat(&mut world, a.id);
    sync_seat(&mut world, b.id);
    sync_seat(&mut world, b.id);
    world.despawn(pointer);
    watch(&mut world);

    assert_eq!(marks(&world, a.id), [false; 4]);
    assert_eq!(marks(&world, b.id), [true; 4]);
    assert_eq!((folds(&a), folds(&b)), (0, 1));
    assert_eq!(
        (hovers(&a), b.input.kanade.try_iter().count()),
        (0, 0),
        "出た知らせも、畳んだ知らせも流れない"
    );

    switch(&mut world, a.id, b.id);
    put_pointer(&mut world, a.id);
    put_pointer(&mut world, b.id);
    watch(&mut world);

    assert_eq!(marks(&world, a.id), [true; 4]);
    assert_eq!(marks(&world, b.id), [false; 4]);
    assert_eq!((folds(&a), folds(&b)), (1, 0));
    assert_eq!(hovers(&a), 0, "隠れた側へは届かない");
    assert!(hovers(&b) > 0, "出した側へは届く");
}

/// 隠れている席に窓が増減しても、足した窓は OS の窓になる前に印を持ち、席は隠れたまま。
#[test]
fn windows_added_to_a_hidden_seat_are_born_hidden() {
    let (mut world, a, b) = pair();
    enter(&world, a.id);
    sync_seat(&mut world, b.id);
    assert_eq!(folds(&b), 1);

    for seat in [&a, &b] {
        add_scope(&mut world, seat.id, 2);
        windows_changed(&mut world, seat.id);
    }
    assert_eq!(marks(&world, a.id), [false; 6]);
    assert_eq!(marks(&world, b.id), [true; 6]);
    assert_eq!(folds(&b), 0, "もう隠れている席は畳み直さない");

    assert!(remove_scope_windows(&mut world, b.id, 2));
    windows_changed(&mut world, b.id);
    assert_eq!(marks(&world, b.id), [true; 4]);
}

/// 門の無い席の窓が増減したとき、隠さなかった記録は 1 回の増減につき 1 行だけ残る。
#[test]
fn window_change_on_a_seat_without_a_gate_logs_once() {
    let (mut world, a, _b) = pair();
    let (kanade, _session_kanade) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel();
    let ungated = add_seat_for_test(
        &mut world,
        SeatFixture {
            name: "Gamma".to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/Gamma"),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    enter(&world, a.id);

    let ((), events) = log_capture_kit::capture(|| windows_changed(&mut world, ungated));

    assert_eq!(marks(&world, ungated), [false; 4]);
    let kept = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_swap_seat_kept_shown"))
        .count();
    assert_eq!(kept, 1, "{events:?}");
}

/// 実行系を組み直した隠れている席は、新しいマウスの結線も閉じたままになる。
#[test]
fn rewired_hidden_seat_keeps_the_mouse_closed() {
    let (mut world, a, mut b) = pair();
    enter(&world, a.id);
    sync_seat(&mut world, b.id);

    b.input = put_fake_input_for_test(&mut world, b.id);
    let _gate = enroll(&mut world).expect("置き場が在る");
    bind_pending(&mut world, b.id);
    put_pointer(&mut world, b.id);
    watch(&mut world);

    assert_eq!(b.input.kanade.try_iter().count(), 0);
    assert_eq!(marks(&world, b.id), [true; 4]);
}

/// 交代モードが切なら、印は 1 つも付かず、畳まず、マウスの知らせも閉じない。
#[test]
fn off_mode_touches_nothing() {
    let (mut world, a, b) = pair();
    for seat in [&a, &b] {
        sync_seat(&mut world, seat.id);
        put_pointer(&mut world, seat.id);
    }
    watch(&mut world);
    for seat in [&a, &b] {
        assert_eq!(marks(&world, seat.id), [false; 4]);
        assert_eq!(folds(seat), 0);
        assert!(hovers(seat) > 0);
    }
}

/// 投函した窓の閉包が着くのを待って走らせる。
fn apply_window_commands(rig: &mut SwitchRig) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pending = Vec::new();
    while pending.is_empty() && Instant::now() < deadline {
        pending.extend(rig.world.resource::<WintfTaskPool>().drain_commands());
        std::thread::yield_now();
    }
    for command in pending {
        command(&mut rig.world);
    }
}

/// 覚えていた交代モードで起こすと、本物の起動の道で作る窓は、1 体目が印なし・2 体目が生まれた時から
/// 印つきになる。
#[test]
fn booted_windows_are_born_in_the_state_of_their_seat() {
    let script = || FakeShiori::Scripted(Box::new(|| standard_script("")));
    let mut rig = SwitchRig::new(vec![("A", script()), ("B", script())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    lock(&rig.world.resource::<SwapBoard>().0).enter_remembered();
    let cfg = rig.cfg("A");
    let prepared = prepare_ghost_windows(&mut rig.world, &cfg).expect("配置の準備は通る");
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    commit_ghost_windows(&mut rig.world, prepared, a);
    apply_window_commands(&mut rig);

    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B");
    apply_window_commands(&mut rig);

    let seen = (marks(&rig.world, a), marks(&rig.world, b));
    let b_session = take_seat_session_for_test(&mut rig.world, b);
    let b_down = b_session.is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok());
    let down = (b_down, rig.shutdown());

    assert_eq!(seen, (vec![false; 4], vec![true; 4]), "(1 体目, 2 体目)");
    assert_eq!(down, (true, true));
}

/// 本物の起動の道でも、門の無い席の窓を作ったとき、隠さなかった記録は 1 行だけ残る。
#[test]
fn booted_windows_of_a_seat_without_a_gate_log_once() {
    let mut rig = SwitchRig::new(vec![("A", FakeShiori::WiringFail)]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    lock(&rig.world.resource::<SwapBoard>().0).enter_remembered();
    let cfg = rig.cfg("A");
    let prepared = prepare_ghost_windows(&mut rig.world, &cfg).expect("配置の準備は通る");
    rig.boot("A");
    commit_ghost_windows(&mut rig.world, prepared, GhostSeatId::FIRST);

    let ((), events) = log_capture_kit::capture(|| {
        apply_window_commands(&mut rig);
        drain_layer_notices(&mut rig.world);
    });
    let marks = marks(&rig.world, GhostSeatId::FIRST);
    assert!(rig.shutdown());

    let kept = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_swap_seat_kept_shown"))
        .count();
    assert_eq!((marks, kept), (vec![false; 4], 1), "{events:?}");
}
