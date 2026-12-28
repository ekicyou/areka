//! `cursor_answer.rs` の兄弟テスト。
//!
//! 当たり判定は `RegionSource::Mock`、シェルのカーソルの資源は手で組む（ファイルは読まない）。

use areka_placement::seat::SeatMapForTest;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::CursorHandle;
use wintf::ecs::cursor::{
    CursorAsk, CursorQuery, CursorReply, CursorTrigger, OwnedCursor, cursor_size_for_dpi,
    read_cur_directory, stock_cursor,
};
use wintf::ecs::pointer::PointerState;
use wintf::ecs::{PhysicalPoint, Window};

use super::super::super::MouseWiring;
use super::super::super::pointer_test_support::world_with_wiring;
use super::super::char_watch;
use super::{BUNDLED, CharCursors, register_char_cursor};
use crate::bindings::{IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP};
use crate::hover_region::cursor_pick::Spot;
use areka_placement::seat::{GhostSeatId, in_seat_map, put_in_seat_map};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use areka_placement::test_support::ensure_first_seat;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::shell_cursor_assets::ShellCursorAssets;
use areka_runtime::shell_cursor_table::{CursorScene, Shape, SystemCursor};

fn idc(id: windows_core::PCSTR) -> windows_core::PCWSTR {
    windows_core::PCWSTR(id.0.cast())
}

const TARGET: &str = "areka_input::char_watch::cursor_answer";

/// x < 50 → Bust、50 ≤ x < 100 → Head、それ以外 → 無し。
fn mock(scope: u32, x: i64, y: i64) -> HitRegion {
    let region = match x {
        ..50 => Some("Bust"),
        50..100 => Some("Head"),
        _ => None,
    };
    HitRegion {
        scope,
        region: region.map(str::to_owned),
        surface_point: (x, y),
    }
}

fn wired_world(assets: Option<ShellCursorAssets>) -> World {
    let (mut world, _rx) = world_with_wiring(mock, Box::new(|| 0));
    let seat = ensure_first_seat(&mut world);
    if let Some(a) = assets {
        put_in_seat_map(&mut world, seat, a);
    }
    register_char_cursor(&mut world);
    world
}

fn char_window(world: &mut World, scope: usize) -> Entity {
    let seat = ensure_first_seat(world);
    world
        .spawn((
            Window::default(),
            CharWindowMarker { scope },
            GhostWindowMarker { seat },
        ))
        .id()
}

fn first_seat_assets(world: &World) -> &ShellCursorAssets {
    in_seat_map::<ShellCursorAssets>(world, GhostSeatId::FIRST).expect("最初の席の資源")
}

fn ask(trigger: CursorTrigger, x: i32) -> CursorAsk {
    CursorAsk {
        trigger,
        client: (x, 5),
        see_through: false,
        buttons_down: false,
        dpi: 96,
    }
}

fn answer(world: &World, window: Entity, ask: &CursorAsk) -> Option<CursorReply> {
    (world.resource::<CursorQuery>().0)(world, window, ask)
}

fn show(world: &World, window: Entity, x: i32) -> CursorHandle {
    match answer(world, window, &ask(CursorTrigger::Move, x)) {
        Some(CursorReply::Show(h)) => h,
        other => panic!("Show でない: {other:?}"),
    }
}

fn debugs(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == TARGET && e.level == Level::DEBUG)
        .collect()
}

#[test]
fn char_window_gets_the_expected_shapes() {
    let mut assets = ShellCursorAssets::default();
    // スコープ 1 の Head だけ乗る形を help にする（スコープ 0 は既定のまま）。
    assets.rows.rows.insert(
        (1, "Head".into(), CursorScene::Up),
        Shape::System(SystemCursor::Help),
    );
    let mut world = wired_world(Some(assets));
    let w0 = char_window(&mut world, 0);
    let w1 = char_window(&mut world, 1);
    let finger = stock_cursor(idc(IDC_HAND)).unwrap();

    assert_eq!(show(&world, w0, 60), finger, "Head の既定は指差し");
    assert_eq!(show(&world, w0, 200), stock_cursor(idc(IDC_ARROW)).unwrap());
    let hand = show(&world, w0, 10);
    let bundled_hand = world
        .get_non_send::<CharCursors>()
        .expect("結線済み")
        .bundled(0, BUNDLED[0].1, cursor_size_for_dpi(96));
    assert_eq!(Some(hand), bundled_hand, "Bust は同梱の手を開いた形");
    // 当たり判定から当たり判定へ直に移ったその場で替わる。
    assert_eq!(show(&world, w0, 60), finger);
    assert_eq!(show(&world, w1, 60), stock_cursor(idc(IDC_HELP)).unwrap());
    assert_eq!(show(&world, w0, 61), finger, "別の窓の形に引きずられない");
}

#[test]
fn only_the_cur_pictures_are_told_apart_from_the_stock_shapes() {
    let mut assets = ShellCursorAssets::default();
    let file = areka_runtime::shell_cursor_assets::CursorFile::Cur(BUNDLED[0].1.to_vec());
    assets.files.push(file);
    assets
        .rows
        .rows
        .insert((1, "Head".into(), CursorScene::Up), Shape::File(0));
    let mut world = wired_world(Some(assets));
    let w0 = char_window(&mut world, 0);
    let w1 = char_window(&mut world, 1);
    let cur = |w, x| {
        show(&world, w, x);
        super::shows_cur_picture(&world, w)
    };
    assert!(
        !super::shows_cur_picture(&world, w0),
        "まだ形を出していない"
    );
    assert!(!cur(w0, 60), "指差しは標準の形");
    assert!(cur(w0, 10), "手は同梱の絵");
    assert!(!cur(w0, 200), "矢印は標準の形");
    assert!(cur(w1, 60), "シェルのファイル");
}

#[test]
fn see_through_keeps_the_shape() {
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let w = char_window(&mut world, 0);
    let mut a = ask(CursorTrigger::Move, 60);
    a.see_through = true;
    assert_eq!(answer(&world, w, &a), Some(CursorReply::Keep));
}

#[test]
fn balloon_window_and_unwired_worlds_are_not_handled() {
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let balloon = world
        .spawn((Window::default(), BalloonWindowMarker { scope: 0 }))
        .id();
    assert_eq!(answer(&world, balloon, &ask(CursorTrigger::Move, 60)), None);

    // マウスの結線が無い世界。
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);
    put_in_seat_map(&mut world, seat, ShellCursorAssets::default());
    register_char_cursor(&mut world);
    let w = char_window(&mut world, 0);
    assert_eq!(answer(&world, w, &ask(CursorTrigger::Move, 60)), None);

    // シェルのカーソルの資源が無い世界。
    let mut world = wired_world(None);
    let w = char_window(&mut world, 0);
    assert_eq!(answer(&world, w, &ask(CursorTrigger::Move, 60)), None);
}

#[test]
fn debug_line_only_when_the_shape_changes() {
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let w = char_window(&mut world, 0);
    let (_, events) = capture(|| {
        show(&world, w, 60);
        // 同じ当たり判定の中で動いた: 形は変わらない。
        show(&world, w, 70);
        show(&world, w, 80);
        // 対照: 当たり判定の無い所へ出た。
        show(&world, w, 200);
    });
    let lines = debugs(&events);
    assert_eq!(lines.len(), 2, "{events:#?}");
    assert_eq!(lines[0].field_str("region"), Some("Head"));
    assert_eq!(lines[0].field_str("scene"), Some("Up"));
    assert_eq!(lines[0].field("origin"), Some("Some(Default)"));
    assert_eq!(lines[1].field_str("region"), None);
    assert_eq!(lines[1].field_str("scene"), Some("Arrow"));
}

#[test]
fn vanished_windows_are_pruned_on_every_answer() {
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let gone = char_window(&mut world, 0);
    let stay = char_window(&mut world, 1);
    show(&world, gone, 60);
    world.despawn(gone);
    show(&world, stay, 60);
    let cursors = world.non_send::<CharCursors>();
    let windows = cursors.windows.borrow();
    assert!(!windows.contains_key(&gone));
    assert!(windows.contains_key(&stay));
}

#[test]
fn forgetting_dead_windows_drops_only_the_vanished_window() {
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let gone = char_window(&mut world, 0);
    let stay = char_window(&mut world, 1);
    show(&world, gone, 60);
    show(&world, stay, 60);
    world.despawn(gone);
    super::forget_dead_windows(&world);
    let cursors = world.non_send::<CharCursors>();
    let windows = cursors.windows.borrow();
    assert!(!windows.contains_key(&gone));
    assert!(windows.contains_key(&stay));
}

#[test]
fn watcher_and_answer_resolve_the_same_region_at_the_same_point() {
    let _serial = wintf::ecs::world::tick_waker::testing::lock();
    let mut world = wired_world(Some(ShellCursorAssets::default()));
    let w = char_window(&mut world, 0);
    let child = world.spawn(ChildOf(w)).id();
    for x in [10, 60, 200] {
        world.entity_mut(child).insert(PointerState {
            client_point: PhysicalPoint::new(x, 5),
            ..Default::default()
        });
        char_watch(&mut world);
        let watched = world
            .first_seat_map::<MouseWiring>()
            .expect("最初の席の結線")
            .hover
            .get(&w)
            .and_then(|h| h.region.clone());
        answer(&world, w, &ask(CursorTrigger::Move, x));
        let answered = match &world.non_send::<CharCursors>().windows.borrow()[&w].0.spot {
            Spot::Region(r) => Some(r.clone()),
            _ => None,
        };
        assert_eq!(watched, answered, "x = {x}");
    }
}

#[test]
fn bundled_art_that_cannot_be_made_falls_back_to_finger_once_per_size() {
    let world = wired_world(Some(ShellCursorAssets::default()));
    let cursors = world.non_send::<CharCursors>();
    let (got, events) = capture(|| {
        (
            cursors.bundled(0, b"broken", 32),
            cursors.bundled(0, b"broken", 32),
            cursors.bundled(0, b"broken", 64),
        )
    });
    let finger = Some(stock_cursor(idc(IDC_HAND)).unwrap());
    assert_eq!(got, (finger, finger, finger));
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.target == TARGET && e.level == Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 2, "寸法ごとに 1 度だけ");
}

#[test]
fn bundled_cur_files_have_ten_sizes_with_hotspots_inside() {
    for (shape, bytes) in BUNDLED {
        let entries = read_cur_directory(bytes).unwrap();
        let sizes: Vec<u32> = entries.iter().map(|e| e.width).collect();
        assert_eq!(
            sizes,
            [32, 40, 48, 56, 64, 72, 80, 88, 96, 128],
            "{shape:?}"
        );
        for e in &entries {
            assert_eq!(e.width, e.height);
            assert!(u32::from(e.hotspot.0) < e.width && u32::from(e.hotspot.1) < e.height);
        }
        for size in [32, 64] {
            OwnedCursor::from_cur_bytes(bytes, size).unwrap();
        }
    }
}

#[test]
fn shell_file_that_cannot_be_made_falls_back_to_the_scene_default() {
    use areka_runtime::shell_cursor_assets::CursorFile;
    let mut assets = ShellCursorAssets::default();
    assets.files.push(CursorFile::Cur(b"broken".to_vec()));
    assets
        .rows
        .rows
        .insert((0, "Head".into(), CursorScene::Up), Shape::File(0));
    let mut world = wired_world(Some(assets));
    let w = char_window(&mut world, 0);
    assert_eq!(show(&world, w, 60), stock_cursor(idc(IDC_HAND)).unwrap());
}

/// ブレスのファイルが作れず descript の指差しのファイルが作れるなら、その場面は descript の
/// ファイルの形（既定の指差しではない）。
#[test]
fn shell_file_that_cannot_be_made_falls_back_to_the_descript_file() {
    use areka_runtime::shell_cursor_assets::CursorFile;
    let mut assets = ShellCursorAssets::default();
    assets.files.push(CursorFile::Cur(b"broken".to_vec()));
    assets.files.push(CursorFile::Cur(BUNDLED[0].1.to_vec()));
    assets
        .rows
        .rows
        .insert((0, "Head".into(), CursorScene::Up), Shape::File(0));
    assets.ghost.finger = Some(Shape::File(1));
    let mut world = wired_world(Some(assets));
    let w = char_window(&mut world, 0);
    let shown = show(&world, w, 60);
    let descript = first_seat_assets(&world).cursor_for(1, cursor_size_for_dpi(96));
    assert_eq!(Some(shown), descript);
}

/// 窓の形はその窓の席のシェルのカーソルから選ぶ（ほかの席の同じスコープの行を使わない）。
#[test]
fn each_seats_window_takes_its_own_seats_cursor_table() {
    use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
    let head = |shape| {
        let mut assets = ShellCursorAssets::default();
        assets
            .rows
            .rows
            .insert((0, "Head".into(), CursorScene::Up), Shape::System(shape));
        assets
    };
    let mut world = wired_world(Some(head(SystemCursor::Help)));
    let names = GhostSeatNames {
        name: "B".to_owned(),
        sakura_name: String::new(),
    };
    let b = GhostSeatIndex::allocate(&mut world, names).0;
    put_in_seat_map(&mut world, b, head(SystemCursor::Cross));
    let (b_tx, _b_rx) = std::sync::mpsc::channel();
    put_in_seat_map(
        &mut world,
        b,
        crate::MouseWiring::with_clock(b_tx, crate::RegionSource::Mock(mock), Box::new(|| 0)),
    );
    let w_a = char_window(&mut world, 0);
    let w_b = world
        .spawn((
            Window::default(),
            CharWindowMarker { scope: 0 },
            GhostWindowMarker { seat: b },
        ))
        .id();

    assert_eq!(
        (show(&world, w_a, 60), show(&world, w_b, 60)),
        (
            stock_cursor(idc(IDC_HELP)).unwrap(),
            stock_cursor(idc(IDC_CROSS)).unwrap()
        ),
        "(席 A の窓, 席 B の窓)"
    );
}

fn bare(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 止まったまま面が替わって当たり判定が現れたら、「止まった」の問いは今の面の当たりで
/// `mousehover` の形を選ぶ。移動の問いは控えの当たりのまま。
#[test]
fn hover_resolves_the_hit_on_the_current_surface() {
    let mut assets = ShellCursorAssets::default();
    assets.rows.rows.insert(
        (0, "Head".into(), CursorScene::Hover),
        Shape::System(SystemCursor::Help),
    );
    let (mut world, _rx) = world_with_wiring(bare, Box::new(|| 0));
    let seat = ensure_first_seat(&mut world);
    put_in_seat_map(&mut world, seat, assets);
    register_char_cursor(&mut world);
    let w = char_window(&mut world, 0);
    let arrow = stock_cursor(idc(IDC_ARROW)).unwrap();
    assert_eq!(show(&world, w, 60), arrow);

    let (tx, _rx2) = std::sync::mpsc::channel();
    world.put_first_seat_map(crate::MouseWiring::with_clock(
        tx,
        crate::RegionSource::Mock(mock),
        Box::new(|| 0),
    ));
    assert_eq!(show(&world, w, 60), arrow, "移動の問いは控えの当たり");
    assert_eq!(
        answer(&world, w, &ask(CursorTrigger::Hover, 60)),
        Some(CursorReply::Show(stock_cursor(idc(IDC_HELP)).unwrap()))
    );
}
