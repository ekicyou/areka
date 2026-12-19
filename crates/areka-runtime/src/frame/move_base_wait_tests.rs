//! 2 体の World で、基準の窓が最初の面を表示するまで `\![move]` を預かる檻。

use areka_emo_compose::ScaleRatio;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::{
    Anchored, MonitorDpiEntry, MonitorDpiTable, MonitorSnapshot, OffsetBase, OsuwariSeat,
};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::resolver::{Anchor, PointPx, RectPx, ScopePlacement, SizePx};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, put_in_seat_map};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::{GhostWindows, spawn_ghost_windows};
use areka_placement::test_support::fake_handle;
use bevy_ecs::change_detection::DetectChanges;
use wintf::ecs::Point;

use super::*;
use crate::frame::run_move_drain_seats_with;
use crate::frame::shared_test_support::wiring;
use crate::frame::test_support::pos_of;
use crate::move_cue::{AxisSpec, MoveDirective, PositionCue, RefPoint};

const A0: PointPx = PointPx { x: 1000, y: 300 };
const A1: PointPx = PointPx { x: 200, y: 500 };
const B1: PointPx = PointPx { x: 600, y: 200 };

fn seat(world: &mut World, sakura_name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: format!("{sakura_name}-ghost"),
        sakura_name: sakura_name.to_string(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn placement(scope: usize, pos: PointPx) -> ScopePlacement {
    ScopePlacement {
        scope,
        char_pos: pos,
        char_size: SizePx { w: 300, h: 400 },
        balloon_pos: PointPx {
            x: pos.x + 300,
            y: pos.y,
        },
        balloon_size: SizePx { w: 200, h: 150 },
        balloon_offset: PointPx { x: 300, y: 0 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 300, y: 0 }),
        balloon_limit: false,
        anchor: Anchor::Free,
        balloon_keyword_base: None,
    }
}

fn windows_for(world: &mut World, seat: GhostSeatId, at: [PointPx; 2], raw: usize) -> GhostWindows {
    let gw = spawn_ghost_windows(
        world,
        seat,
        &[placement(0, at[0]), placement(1, at[1])],
        &GhostTitles::from_scope_titles([(0, "0".to_string()), (1, "1".to_string())]),
    );
    for (i, scope) in [0, 1].into_iter().enumerate() {
        for (j, e) in [gw.char_window(scope), gw.balloon_window(scope)]
            .into_iter()
            .enumerate()
        {
            world
                .entity_mut(e.unwrap())
                .insert(fake_handle(raw + i * 2 + j));
        }
    }
    gw
}

/// あ（A）と べ（B）の席と窓。返すのは A の席・B の席・A の窓。
fn two_seats() -> (World, GhostSeatId, GhostSeatId, GhostWindows) {
    let mut world = World::new();
    let a = seat(&mut world, "あ");
    let b = seat(&mut world, "べ");
    let gwa = windows_for(&mut world, a, [A0, A1], 0x100);
    windows_for(&mut world, b, [PointPx { x: 1500, y: 100 }, B1], 0x200);
    (world, a, b, gwa)
}

fn move_to(scope: u32, base: &str, base_scope: u32) -> PositionCue {
    PositionCue::Move(MoveDirective {
        scope,
        x: AxisSpec::Px(10),
        y: AxisSpec::Px(20),
        duration_ms: 0,
        base: MoveBase::OtherGhost {
            sakura_name: base.to_string(),
            scope: base_scope,
        },
        base_offset: RefPoint::LEFT_TOP,
        move_offset: RefPoint::LEFT_TOP,
        ignore_sticky_window: false,
    })
}

fn at(world: &World, gw: &GhostWindows, scope: usize) -> Option<Point> {
    pos_of(world, gw.char_window(scope).unwrap())
}

fn all_own(_: u32) -> Option<ScaleRatio> {
    Some(ScaleRatio::ONE)
}

fn own_only(scope: u32) -> impl Fn(u32) -> Option<ScaleRatio> {
    move |s| (s == scope).then_some(ScaleRatio::ONE)
}

fn others_none(_: GhostSeatId, _: u32) -> Option<ScaleRatio> {
    None
}

fn others_all(_: GhostSeatId, _: u32) -> Option<ScaleRatio> {
    Some(ScaleRatio::ONE)
}

#[test]
fn a_move_based_on_another_seat_waits_for_that_window_then_applies() {
    let (mut world, a, _b, gwa) = two_seats();
    let (tx, wiring) = wiring();
    let before = at(&world, &gwa, 0);
    tx.send(move_to(0, "べ", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &all_own, &others_none, a, &mut world);
    let held = (at(&world, &gwa, 0), wiring.move_held.borrow().len());
    run_move_drain_seats_with(&wiring, &all_own, &others_all, a, &mut world);

    assert_eq!(held, (before, 1), "B の窓の表示の前は預かる");
    assert_eq!(
        at(&world, &gwa, 0),
        Some(Point::new(B1.x + 10, B1.y + 20)),
        "B の窓が表示したら B の scope1 を基準に当たる"
    );
}

#[test]
fn a_not_running_base_waits_for_the_own_scope0() {
    let (mut world, a, _b, gwa) = two_seats();
    let (tx, wiring) = wiring();
    let before = at(&world, &gwa, 1);
    tx.send(move_to(1, "い", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &own_only(1), &others_all, a, &mut world);
    let held = at(&world, &gwa, 1);
    run_move_drain_seats_with(&wiring, &all_own, &others_all, a, &mut world);

    assert_eq!(held, before, "倒れ先の自分の scope0 の表示の前は預かる");
    assert_eq!(at(&world, &gwa, 1), Some(Point::new(A0.x + 10, A0.y + 20)));
}

#[test]
fn the_own_sakura_name_with_an_id_waits_for_that_own_scope() {
    let (mut world, a, _b, gwa) = two_seats();
    let (tx, wiring) = wiring();
    let before = at(&world, &gwa, 0);
    tx.send(move_to(0, "あ", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &own_only(0), &others_all, a, &mut world);
    let held = at(&world, &gwa, 0);
    run_move_drain_seats_with(&wiring, &all_own, &others_all, a, &mut world);

    assert_eq!(held, before, "自分の scope1 の表示の前は預かる");
    assert_eq!(at(&world, &gwa, 0), Some(Point::new(A1.x + 10, A1.y + 20)));
}

/// 本番の読み口は席の表の結線の表示層を読む（B の結線はまだ何も表示していない）。
#[test]
fn the_wired_seats_reader_holds_while_the_other_presenter_has_not_shown() {
    let (mut world, a, b, gwa) = two_seats();
    let (_tx_b, wiring_b) = wiring();
    put_in_seat_map(&mut world, b, wiring_b);
    let (tx, wiring) = wiring();
    let before = at(&world, &gwa, 0);
    tx.send(move_to(0, "べ", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &all_own, &WiredSeats, a, &mut world);

    assert_eq!(
        (at(&world, &gwa, 0), wiring.move_held.borrow().len()),
        (before, 1)
    );
}

/// B の最初のトークが終わった後も面の指令を受けていない B の窓は、表示しないまま決まったとして待たない。
#[test]
fn the_wired_seats_reader_does_not_wait_once_the_other_talk_ended_without_a_surface() {
    let (mut world, a, b, gwa) = two_seats();
    let (_tx_b, mut wiring_b) = wiring();
    wiring_b.talk_ends = 1;
    wiring_b.attached = true;
    put_in_seat_map(&mut world, b, wiring_b);
    let (tx, wiring) = wiring();
    tx.send(move_to(0, "べ", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &all_own, &WiredSeats, a, &mut world);

    assert_eq!(
        (at(&world, &gwa, 0), wiring.move_held.borrow().len()),
        (Some(Point::new(B1.x + 10, B1.y + 20)), 0)
    );
}

/// B の最初のトークが B の装着より先に終わっても、装着の前の B の窓はまだ表示の前なので預かる。
#[test]
fn the_wired_seats_reader_holds_while_the_other_seat_is_not_attached_after_its_talk_ended() {
    let (mut world, a, b, gwa) = two_seats();
    let (_tx_b, mut wiring_b) = wiring();
    wiring_b.talk_ends = 1;
    wiring_b.attached = false;
    put_in_seat_map(&mut world, b, wiring_b);
    let (tx, wiring) = wiring();
    let before = at(&world, &gwa, 0);
    tx.send(move_to(0, "べ", 1)).expect("送出は成功する");

    run_move_drain_seats_with(&wiring, &all_own, &WiredSeats, a, &mut world);

    assert_eq!(
        (at(&world, &gwa, 0), wiring.move_held.borrow().len()),
        (before, 1)
    );
}

#[test]
fn a_seat_without_wiring_or_window_is_not_waited_for() {
    let (world, a, _b, _gwa) = two_seats();
    let base = MoveBase::OtherGhost {
        sakura_name: "べ".to_string(),
        scope: 1,
    };
    let missing_window = MoveBase::OtherGhost {
        sakura_name: "べ".to_string(),
        scope: 5,
    };
    assert!(matches!(
        base_at(&world, a, &WiredSeats, &base),
        BaseAt::Unwaited
    ));
    assert!(matches!(
        base_at(&world, a, &others_none, &missing_window),
        BaseAt::Unwaited
    ));
    assert!(matches!(
        base_at(&world, a, &others_none, &base),
        BaseAt::Other {
            scope: 1,
            settle: Settle::Pending,
            ..
        }
    ));
}

/// ほかの席の窓の表示を待つ間は、次のフレームを起こして見直す。
#[test]
fn a_move_waiting_on_another_seat_wakes_the_next_frame() {
    use wintf::ecs::world::tick_waker::testing;
    let _wake = crate::frame::test_support::tick_wake_lock();
    let (mut world, a, _b, _gwa) = two_seats();
    let (tx, wiring) = wiring();
    tx.send(move_to(0, "べ", 1)).expect("送出は成功する");
    testing::clear();

    run_move_drain_seats_with(&wiring, &all_own, &others_none, a, &mut world);

    assert_eq!(wiring.move_held.borrow().len(), 1, "前提: 預かる");
    assert!(
        testing::woken(),
        "ほかの席の窓を待つ間に次のフレームを起こしていない"
    );
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
    RectPx {
        left,
        top,
        right,
        bottom,
    }
}

fn three_halves(_: u32) -> Option<ScaleRatio> {
    ScaleRatio::new(3, 2)
}

fn shell_scale(world: &World, gw: &GhostWindows, scope: usize) -> Option<ShownShellScale> {
    world
        .get::<ShownShellScale>(gw.char_window(scope).unwrap())
        .copied()
}

#[test]
fn the_landing_pushes_the_shown_scale_into_the_char_windows() {
    let (mut world, a, _b, gwa) = two_seats();
    let (_tx, wiring) = wiring();

    run_move_drain_seats_with(&wiring, &three_halves, &others_none, a, &mut world);

    let k = ShownShellScale(ScaleRatio::new(3, 2).unwrap());
    assert_eq!(
        (shell_scale(&world, &gwa, 0), shell_scale(&world, &gwa, 1)),
        (Some(k), Some(k))
    );
}

#[test]
fn the_landing_does_not_rewrite_the_same_shown_scale() {
    let (mut world, a, _b, gwa) = two_seats();
    let (_tx, wiring) = wiring();
    let window = gwa.char_window(0).unwrap();
    world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::ONE));
    world.increment_change_tick();
    let before = world
        .entity(window)
        .get_ref::<ShownShellScale>()
        .unwrap()
        .last_changed();

    run_move_drain_seats_with(&wiring, &all_own, &others_none, a, &mut world);

    let after = world
        .entity(window)
        .get_ref::<ShownShellScale>()
        .unwrap()
        .last_changed();
    assert_eq!(after, before);
}

/// 主モニタ 1 枚の席 A の scope0 をお座り（ずれ (10, -20)・k = 1）にする。
fn osuwari_rig() -> (World, GhostSeatId, GhostWindows) {
    let (mut world, a, _b, gwa) = two_seats();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1040)],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: rect(0, 0, 1920, 1080),
            dpi: 96,
            handle: 1,
            is_primary: true,
        }],
    });
    world.entity_mut(gwa.char_window(0).unwrap()).insert((
        Anchored(Anchor::Osuwari),
        OsuwariSeat::new(OsuwariSpec {
            x: 10,
            y: -20,
            ..OsuwariSpec::default()
        }),
        ShownShellScale(ScaleRatio::ONE),
    ));
    (world, a, gwa)
}

/// 足元の中央を作業領域の中央（960, 520）に重ね、ずれ (10, -20) を k = 3/2 で物理 px にした位置。
fn seated_at_three_halves() -> Point {
    Point::new(810 + 15, 120 - 30)
}

#[test]
fn an_osuwari_window_resits_with_the_new_shown_scale() {
    let (mut world, a, gwa) = osuwari_rig();
    let (_tx, wiring) = wiring();

    run_move_drain_seats_with(&wiring, &three_halves, &others_none, a, &mut world);

    assert_eq!(at(&world, &gwa, 0), Some(seated_at_three_halves()));
}

#[test]
fn a_held_osuwari_window_waits_for_the_hold_before_taking_the_new_shown_scale() {
    let (mut world, a, gwa) = osuwari_rig();
    let window = gwa.char_window(0).unwrap();
    world
        .entity_mut(window)
        .insert(DpiSyncHold { since_frame: 0 });
    let before = at(&world, &gwa, 0);
    let (_tx, wiring) = wiring();

    run_move_drain_seats_with(&wiring, &three_halves, &others_none, a, &mut world);
    let held = (at(&world, &gwa, 0), shell_scale(&world, &gwa, 0));
    world.entity_mut(window).remove::<DpiSyncHold>();
    run_move_drain_seats_with(&wiring, &three_halves, &others_none, a, &mut world);

    assert_eq!(held, (before, Some(ShownShellScale(ScaleRatio::ONE))));
    assert_eq!(
        (at(&world, &gwa, 0), shell_scale(&world, &gwa, 0)),
        (
            Some(seated_at_three_halves()),
            Some(ShownShellScale(ScaleRatio::new(3, 2).unwrap()))
        )
    );
}
