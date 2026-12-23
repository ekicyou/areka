//! 右ボタンの解放から計画ができるまでの流れ（[`handle_release`]・[`poll_once`]）の決定論テスト。
//!
//! 合成した `PointerState` で解放ハンドラを直接呼び、運行（kanade）宛ての受信端と
//! [`MenuDesk`] の中身で結果を観測する。実窓も OS のメニューも使わない: 窓ハンドルは偽の値で、
//! 画面座標への写しはテスト用の関数を差し込む。時刻は引数で渡すので、どのテストも待たない。
//!
//! 期待値（名前の並び・項目名・座標・記録の綴り）はすべて書き下した値で、実装の表から導かない。

use areka_placement::seat::SeatMapForTest;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{KanadeMsg, MouseButton, MouseEventKind, MouseInput};
use log_capture_kit::{LineFormat, capture_lines};
use wintf::ecs::drag::{DragState, end_dragging, start_preparing, update_drag_state};
use wintf::ecs::pointer::ButtonReleased;
use wintf::ecs::{Point, WindowHandle};

use super::*;
use crate::menu::captions::QUERY_TIMEOUT;
use crate::menu::plan::PlanEntry;
use crate::menu::{ItemBody, MenuDesk, MenuWiring};
use areka_input::{MouseWiring, RegionSource};
use areka_runtime::hit_region::HitRegion;

/// 当たり判定の代役（このテストでは当たり判定を引かないので中身は使われない）。
fn no_region(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 画面座標への写しの代役。クライアント座標に (1000, 2000) を足す——恒等だと、クライアント
/// 座標をそのまま要求へ載せた実装と見分けが付かない。
fn shifted_to_screen(_hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    Some((x + 1000, y + 2000))
}

/// 写せなかったとき（窓が既に無い等）の代役。
fn failing_to_screen(_hwnd: HWND, _x: i32, _y: i32) -> Option<(i32, i32)> {
    None
}

/// 動作を持つ葉の項目を返す供給関数。
fn supplier(label: &'static str, resource: &'static str) -> crate::menu::Supplier {
    Rc::new(move |_, _| MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: Some(resource),
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(|_, _| {})),
    })
}

/// テスト用の World 一式。
struct Fixture {
    world: World,
    /// 運行（kanade）宛ての受信端。照会も右ダブルクリックもここへ届く。
    kanade: Receiver<KanadeMsg>,
    /// 本体側（スコープ 0）のキャラクター窓。
    window: Entity,
}

/// 説明書と終了が登記済みで、結線が 2 つとも済んでいる World を組む。
fn fixture_with(hwnd: HWND, to_screen: crate::menu::ToScreen) -> Fixture {
    let (tx, kanade) = channel::<KanadeMsg>();
    let mut world = World::new();
    world.put_first_seat_map(MouseWiring::new(tx.clone(), RegionSource::Mock(no_region)));
    let mut wiring = MenuWiring::new(tx);
    wiring
        .registry
        .register(Frame::Close, supplier("終了", "closebutton.caption"));
    wiring
        .registry
        .register(Frame::Info, supplier("説明書", "readmebutton.caption"));
    world.put_first_seat_map(wiring);
    crate::menu::use_to_screen_for_test(&mut world, to_screen);
    let window = world
        .spawn((
            areka_input::pointer_test_support::first_seat_char(0),
            WindowHandle::from_raw(hwnd as *mut std::ffi::c_void),
        ))
        .id();
    Fixture {
        world,
        kanade,
        window,
    }
}

/// 偽の窓ハンドル（OS へは渡らない。要求へそのまま載ることを確かめるための値）。
fn fake_hwnd() -> HWND {
    crate::handle_from_raw(0x1234 as *mut std::ffi::c_void)
}

fn fixture() -> Fixture {
    fixture_with(fake_hwnd(), shifted_to_screen)
}

/// クライアント座標 (30, 40) での解放。どのボタンが離されたかは呼び手が決める。
fn released(released: ButtonReleased) -> PointerState {
    PointerState {
        client_point: Point { x: 30, y: 40 },
        released,
        ..Default::default()
    }
}

fn right_released() -> PointerState {
    released(ButtonReleased {
        right: true,
        ..Default::default()
    })
}

/// 右ダブルクリックを窓 0 で 1 件預ける（押下ハンドラが置くのと同じ形）。
fn defer_double_click(world: &mut World) {
    defer_double_click_from(world, 0);
}

/// 右ダブルクリックを指定の窓で 1 件預ける。
fn defer_double_click_from(world: &mut World, scope: u32) {
    world
        .first_seat_map_mut::<MouseWiring>()
        .expect("MouseWiring は挿入済み")
        .defer_right_double_click(PendingDoubleClick {
            scope,
            surface_pos: (7, 4),
            region: Some("Bust".to_string()),
        });
}

/// 預かりが残っているか（取り出すので、呼んだ後は必ず空になる）。
fn deferred_double_click_remains(world: &mut World) -> bool {
    world
        .first_seat_map_mut::<MouseWiring>()
        .expect("MouseWiring は挿入済み")
        .take_pending_right_double_click()
        .is_some()
}

fn menu_wiring(world: &World) -> &MenuDesk {
    world
        .get_non_send::<MenuDesk>()
        .expect("MenuDesk は挿入済み")
}

fn in_flight(world: &World) -> bool {
    menu_wiring(world).in_flight.get()
}

/// `[menu]` の記録のうち、指定のレベルの行だけを拾う。
fn menu_lines<'a>(lines: &'a [String], level: &str) -> Vec<&'a String> {
    let needle = format!("level={level}");
    lines
        .iter()
        .filter(|l| l.contains(&needle) && l.contains("[menu]"))
        .collect()
}

/// 解放を無視したときの `trace!` がちょうど 1 行で、理由が載っていることを確かめる。
fn assert_ignored(lines: &[String], reason: &str) {
    let traces = menu_lines(lines, "TRACE");
    assert_eq!(traces.len(), 1, "{lines:?}");
    assert!(traces[0].contains("ignored release"), "{:?}", traces[0]);
    assert!(
        traces[0].contains(&format!("reason=\"{reason}\"")),
        "{:?}",
        traces[0]
    );
}

/// 届いた照会を取り出し、問い合わせた名前と返信端を返す。
fn take_query(
    kanade: &Receiver<KanadeMsg>,
) -> (Vec<ResourceId>, areka_actor::ReplySender<QueryReply>) {
    match kanade.try_recv().expect("照会が 1 件届く") {
        KanadeMsg::ResourceQuery { ids, reply } => (ids, reply),
        _ => panic!("ResourceQuery を期待"),
    }
}

fn value(id: &'static str, body: &str) -> (ResourceId, ResourceOutcome) {
    (
        ResourceId::Fixed(id),
        ResourceOutcome::Value(body.to_string()),
    )
}

/// 既定名のままの計画（説明書・区切り線・終了）。
fn default_entries() -> Vec<PlanEntry> {
    vec![
        PlanEntry::Item {
            icon: None,
            id: 1,
            label: "説明書".to_string(),
            enabled: true,
            checked: false,
        },
        PlanEntry::Separator,
        PlanEntry::Item {
            icon: None,
            id: 2,
            label: "終了".to_string(),
            enabled: true,
            checked: false,
        },
    ]
}

/// 右ボタンの解放で、返事待ちがちょうど 1 件でき、照会が 1 件送られ、表示中の印が立つ。
#[test]
fn right_release_keeps_one_pending_query_and_sends_one_resource_query() {
    let mut f = fixture();
    let now = Instant::now();

    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));

    let (ids, _reply) = take_query(&f.kanade);
    assert_eq!(
        ids,
        [
            ResourceId::Fixed("sakura.popupmenu.visible"),
            ResourceId::Fixed("readmebutton.caption"),
            ResourceId::Fixed("closebutton.caption")
        ]
    );
    assert!(f.kanade.try_recv().is_err(), "照会はちょうど 1 件");

    assert!(in_flight(&f.world), "解放で表示中の印が立つ");
    let pending = menu_wiring(&f.world).pending.as_ref().expect("返事待ち");
    assert_eq!(pending.request.scope, 0);
    let (entity, hwnd) = (f.window, fake_hwnd());
    assert_eq!(pending.request.origin, MenuOrigin::Window { entity, hwnd });
    assert_eq!(pending.request.screen_pos, (1030, 2040));
    assert_eq!(pending.deadline, now + Duration::from_millis(1000));
    assert!(pending.rx.is_some(), "送れた照会は返事の受け口を持つ");
    let frames: Vec<Frame> = pending.snapshot.iter().map(|(frame, _)| *frame).collect();
    assert_eq!(frames, [Frame::Info, Frame::Close], "右クリック時点の写し");
}

/// 返事を待つ間、期限の時刻に次の tick が起きるよう預ける（返事が来なくても打ち切れる）。
#[test]
fn a_pending_query_arms_a_wake_at_its_deadline() {
    use wintf::ecs::world::tick_waker::testing;
    let mut f = fixture();
    let _guard = testing::lock();
    testing::clear();

    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        Instant::now()
    ));

    let margin = dola::TimeSpan::try_from(Duration::from_millis(1_100)).unwrap();
    assert!(testing::due_by(dola::now() + margin));
}

/// 公開の入口は Bubble 相だけを処理する（Tunnel 相は伝播を続けるため常に `false`）。
#[test]
fn the_handler_only_acts_on_the_bubble_phase() {
    let mut f = fixture();
    let w = f.window;

    let tunnel = Phase::Tunnel(right_released());
    assert!(!on_char_pointer_released(&mut f.world, w, w, &tunnel));
    assert!(menu_wiring(&f.world).pending.is_none());

    let bubble = Phase::Bubble(right_released());
    assert!(on_char_pointer_released(&mut f.world, w, w, &bubble));
    assert!(menu_wiring(&f.world).pending.is_some());
}

/// 右以外のボタンの解放では何も起きない（預かりにも触れない）。
#[test]
fn a_release_of_another_button_does_nothing() {
    let mut f = fixture();
    defer_double_click(&mut f.world);
    let left = released(ButtonReleased {
        left: true,
        middle: true,
        ..Default::default()
    });

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &left, Instant::now())
    });

    assert!(!handled);
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world));
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
    assert!(menu_lines(&lines, "TRACE").is_empty(), "{lines:?}");
    assert!(
        deferred_double_click_remains(&mut f.world),
        "右ボタンでない解放は預かりに触れない"
    );
}

/// 入力の結線が済む前（`MouseWiring` が無い）の右解放は、記録して何もしない。
#[test]
fn a_release_before_the_mouse_wiring_is_ignored() {
    let mut f = fixture();
    f.world.take_first_seat_map::<MouseWiring>();

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &right_released(), Instant::now())
    });

    assert!(!handled);
    assert_ignored(&lines, "not wired");
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world));
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
}

/// メニューの結線が済む前（`MenuWiring` が無い）も同じ扱い。
#[test]
fn a_release_before_the_menu_wiring_is_ignored() {
    let mut f = fixture();
    f.world.take_first_seat_map::<MenuWiring>();

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &right_released(), Instant::now())
    });

    assert!(!handled);
    assert_ignored(&lines, "not wired");
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
}

/// ドラッグの状態を待機へ戻す（テストが途中で落ちても必ず戻す）。
///
/// ドラッグの状態はスレッドごとの値で、テストの実行スレッドは使い回されることがある。
struct ResetDragState;

impl Drop for ResetDragState {
    fn drop(&mut self) {
        // 捕捉の持ち主は借用の外で手放す（wintf の `end_dragging` の規律）。
        end_dragging(Point { x: 0, y: 0 }, true);
        update_drag_state(|state| *state = DragState::Idle);
    }
}

/// 左ボタンを 1 度押して離した後（ドラッグの状態は `JustEnded` で休む）の右解放はメニューへ進む。
///
/// 製品には状態を待機へ戻す呼び手が無いので、`JustEnded` を「ドラッグ中」と読むと、最初の
/// 左クリック以降メニューが二度と出なくなる。押下→解放は製品と同じ関数で踏む。
#[test]
fn a_release_after_a_finished_left_click_still_opens_the_menu() {
    let mut f = fixture();
    let _reset = ResetDragState;
    start_preparing(
        f.window,
        Point { x: 0, y: 0 },
        WindowHandle::from_raw(std::ptr::null_mut()),
    );
    end_dragging(Point { x: 0, y: 0 }, false);

    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        Instant::now()
    ));
    assert!(menu_wiring(&f.world).pending.is_some());
}

/// ドラッグの途中（左ボタンを押したまま）の右解放は、預かりを捨てて記録し何もしない。
#[test]
fn a_release_while_dragging_is_ignored_and_drops_the_deferred_double_click() {
    let mut f = fixture();
    defer_double_click(&mut f.world);
    let _reset = ResetDragState;
    start_preparing(
        f.window,
        Point { x: 0, y: 0 },
        WindowHandle::from_raw(std::ptr::null_mut()),
    );

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &right_released(), Instant::now())
    });

    assert!(!handled);
    assert_ignored(&lines, "dragging");
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world));
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
    assert!(
        !deferred_double_click_remains(&mut f.world),
        "預かりは捨てられている"
    );
}

/// 返事待ち・表示中の右解放は記録するだけで、先の返事待ちにも預かりにも触れない。
#[test]
fn a_release_while_a_menu_is_in_flight_is_ignored_and_keeps_the_query_and_the_double_click() {
    let mut f = fixture();
    let first = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        first
    ));
    let (_ids, _reply) = take_query(&f.kanade);
    defer_double_click(&mut f.world);

    let later = first + Duration::from_millis(300);
    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &right_released(), later)
    });

    assert!(!handled);
    assert_ignored(&lines, "menu in flight");
    assert!(
        menu_lines(&lines, "TRACE")[0].contains("dropped_double_click=false"),
        "{lines:?}"
    );
    assert!(f.kanade.try_recv().is_err(), "2 件目の照会は送らない");
    assert!(in_flight(&f.world), "先の要求の印は立ったまま");
    let pending = menu_wiring(&f.world)
        .pending
        .as_ref()
        .expect("先の返事待ち");
    assert_eq!(
        pending.deadline,
        first + QUERY_TIMEOUT,
        "期限は先の要求のまま"
    );
    assert!(
        deferred_double_click_remains(&mut f.world),
        "預かりは先の照会の決着のために残っている"
    );
}

/// 返事がダブルクリックの間隔より遅いときの一連: 解放 1（照会）→ 返事はまだ → 2 度目の押下で
/// 預かる → 解放 2（旗が立っているので無視）→ 指定の表示可否が返る → その tick の結果を返す。
fn right_double_click_answered_late(visible: &str) -> (Fixture, Option<ReadyMenu>) {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    assert!(
        poll_once(&mut f.world, now + Duration::from_millis(16)).is_none(),
        "返事はまだ来ていない"
    );

    defer_double_click(&mut f.world);
    let second_release = now + Duration::from_millis(200);
    assert!(!handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        second_release
    ));
    assert!(f.kanade.try_recv().is_err(), "解放 2 は何も送らない");

    reply
        .send(vec![value("sakura.popupmenu.visible", visible)])
        .expect("受け口は生きている");
    let ready = poll_once(&mut f.world, now + Duration::from_millis(400));
    (f, ready)
}

/// 返事が遅くても、メニューを抑止するゴーストへ右ダブルクリックがちょうど 1 件届く。
#[test]
fn a_late_suppressing_reply_still_delivers_the_right_double_click() {
    let (mut f, ready) = right_double_click_answered_late("0");

    assert!(ready.is_none(), "抑止なので計画はできない");
    match f.kanade.try_recv().expect("右ダブルクリックが 1 件届く") {
        KanadeMsg::Mouse(m) => assert_eq!(
            m,
            MouseInput {
                scope: 0,
                x: 7,
                y: 4,
                region: Some("Bust".to_string()),
                kind: MouseEventKind::DoubleClick {
                    button: MouseButton::Right
                },
            }
        ),
        _ => panic!("Mouse(DoubleClick) を期待"),
    }
    assert!(f.kanade.try_recv().is_err(), "ちょうど 1 件");
    assert!(!in_flight(&f.world));
    assert!(!deferred_double_click_remains(&mut f.world));
}

/// 同じ一連でメニューを出すなら、右ダブルクリックは送らずに捨て、計画を作る。
#[test]
fn a_late_showing_reply_drops_the_right_double_click_and_builds_the_plan() {
    let (mut f, ready) = right_double_click_answered_late("1");

    let ready = ready.expect("計画ができる");
    assert_eq!(ready.plan.entries, default_entries());
    assert!(f.kanade.try_recv().is_err(), "右ダブルクリックは送らない");
    assert!(
        !deferred_double_click_remains(&mut f.world),
        "預かりは残らない"
    );
}

/// 画面座標へ写せなければ要求を捨てて記録する（預かりも捨てる）。
#[test]
fn a_release_whose_position_cannot_be_mapped_is_ignored() {
    let mut f = fixture_with(fake_hwnd(), failing_to_screen);
    defer_double_click(&mut f.world);

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut f.world, f.window, &right_released(), Instant::now())
    });

    assert!(!handled);
    assert_ignored(&lines, "client_to_screen failed");
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world));
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
    assert!(!deferred_double_click_remains(&mut f.world));
}

/// キャラクター窓の印や窓ハンドルを持たない entity での右解放も、記録して何もしない。
/// 預かりは席のものなので、席の無い entity での解放はほかの窓の席の預かりに触れない。
#[test]
fn a_release_on_an_entity_that_is_not_a_live_character_window_is_ignored() {
    let mut f = fixture();
    let unmarked = f.world.spawn_empty().id();
    let not_created_yet = f
        .world
        .spawn(areka_input::pointer_test_support::first_seat_char(1))
        .id();

    for (entity, reason, keeps_deferred) in [
        (unmarked, "not a character window", true),
        (not_created_yet, "no window handle", false),
    ] {
        defer_double_click(&mut f.world);
        let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
            handle_release(&mut f.world, entity, &right_released(), Instant::now())
        });

        assert!(!handled, "{reason}");
        assert_ignored(&lines, reason);
        assert!(menu_wiring(&f.world).pending.is_none(), "{reason}");
        assert!(!in_flight(&f.world), "{reason}");
        assert!(f.kanade.try_recv().is_err(), "何も送らない: {reason}");
        assert_eq!(
            deferred_double_click_remains(&mut f.world),
            keeps_deferred,
            "{reason}"
        );
    }
}

/// 返事待ちが無い tick は何もしない。
#[test]
fn polling_without_a_pending_query_does_nothing() {
    let mut f = fixture();
    let (ready, lines) = capture_lines(LineFormat::LevelFields, || {
        poll_once(&mut f.world, Instant::now())
    });
    assert!(ready.is_none());
    assert!(lines.iter().all(|l| !l.contains("[menu]")), "{lines:?}");
    assert!(!in_flight(&f.world));
}

/// 返事が届いた tick で、項目名を写した計画ができる。表示中の印は計画を手放すまで立っている。
#[test]
fn the_tick_that_sees_the_reply_builds_the_plan_with_the_captions() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    reply
        .send(vec![
            value("sakura.popupmenu.visible", "1"),
            value("readmebutton.caption", "よんでね(&R)"),
            (
                ResourceId::Fixed("closebutton.caption"),
                ResourceOutcome::Value("おわる".to_string()),
            ),
        ])
        .expect("受け口は生きている");

    let ready = poll_once(&mut f.world, now + Duration::from_millis(16)).expect("計画ができる");

    assert_eq!(
        ready.plan.entries,
        [
            PlanEntry::Item {
                icon: None,
                id: 1,
                label: "よんでね(&R)".to_string(),
                enabled: true,
                checked: false,
            },
            PlanEntry::Separator,
            PlanEntry::Item {
                icon: None,
                id: 2,
                label: "おわる".to_string(),
                enabled: true,
                checked: false,
            },
        ]
    );
    assert_eq!(ready.request.screen_pos, (1030, 2040));
    assert_eq!(ready.request.window_entity(), Some(f.window));
    assert!(menu_wiring(&f.world).pending.is_none(), "返事待ちは片付く");
    assert!(in_flight(&f.world), "計画を持っている間は印が立っている");
    drop(ready);
    assert!(!in_flight(&f.world), "計画を手放すと印が降りる");
}

/// 表示可否が `0` の tick では計画を作らず、預かっていた右ダブルクリックをちょうど 1 件送る。
#[test]
fn a_suppressed_tick_builds_no_plan_and_sends_the_deferred_double_click() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    defer_double_click(&mut f.world);
    reply
        .send(vec![
            value("sakura.popupmenu.visible", "0"),
            value("closebutton.caption", "おわる"),
        ])
        .expect("受け口は生きている");

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || poll_once(&mut f.world, now));

    assert!(ready.is_none(), "抑止の tick では計画ができない");
    assert_eq!(
        menu_lines(&lines, "INFO").len(),
        1,
        "抑止の記録は 1 行: {lines:?}"
    );
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world), "抑止で終わったら印が降りる");
    match f.kanade.try_recv().expect("右ダブルクリックが 1 件届く") {
        KanadeMsg::Mouse(m) => assert_eq!(
            m,
            MouseInput {
                scope: 0,
                x: 7,
                y: 4,
                region: Some("Bust".to_string()),
                kind: MouseEventKind::DoubleClick {
                    button: MouseButton::Right
                },
            }
        ),
        _ => panic!("Mouse(DoubleClick) を期待"),
    }
    assert!(f.kanade.try_recv().is_err(), "ちょうど 1 件");
    assert!(!deferred_double_click_remains(&mut f.world));
}

/// 抑止されても、預かりが無ければ何も送らない。
#[test]
fn a_suppressed_tick_without_a_deferred_double_click_sends_nothing() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    reply
        .send(vec![value("sakura.popupmenu.visible", "0")])
        .expect("受け口は生きている");

    assert!(poll_once(&mut f.world, now).is_none());

    assert!(f.kanade.try_recv().is_err(), "何も送らない");
    assert!(!in_flight(&f.world));
}

/// 窓 1 の預かりは、窓 0 の要求が抑止に決着しても送らずに捨て、両方の窓番号を記録する。
#[test]
fn a_suppressed_tick_drops_a_deferred_double_click_of_another_window() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    defer_double_click_from(&mut f.world, 1);
    reply
        .send(vec![value("sakura.popupmenu.visible", "0")])
        .expect("受け口は生きている");

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || poll_once(&mut f.world, now));

    assert!(ready.is_none(), "抑止の tick では計画ができない");
    assert!(f.kanade.try_recv().is_err(), "別の窓の預かりは送らない");
    assert!(
        !deferred_double_click_remains(&mut f.world),
        "預かりは残らない"
    );
    assert!(!in_flight(&f.world));
    let traces = menu_lines(&lines, "TRACE");
    assert_eq!(traces.len(), 1, "{lines:?}");
    assert!(
        traces[0].contains("menu_deferred_double_click_scope_mismatch")
            && traces[0].contains("request_scope=0")
            && traces[0].contains("deferred_scope=1"),
        "{:?}",
        traces[0]
    );
}

/// メニューを出すなら、預かっていた右ダブルクリックは送らずに捨てる。
#[test]
fn a_shown_menu_drops_the_deferred_double_click_without_sending_it() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    defer_double_click(&mut f.world);
    reply
        .send(vec![value("sakura.popupmenu.visible", "1")])
        .expect("受け口は生きている");

    let ready = poll_once(&mut f.world, now);

    assert!(ready.is_some());
    assert!(f.kanade.try_recv().is_err(), "右ダブルクリックは送らない");
    assert!(
        !deferred_double_click_remains(&mut f.world),
        "預かりは残らない"
    );
}

/// 返事が来ないまま期限内なら待ち続け、期限を過ぎたら全件を既定名にして計画を作る。
#[test]
fn an_unanswered_query_waits_until_the_deadline_then_falls_back_to_the_default_labels() {
    let mut f = fixture();
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, _reply) = take_query(&f.kanade);

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || {
        poll_once(&mut f.world, now + Duration::from_millis(999))
    });
    assert!(ready.is_none(), "期限内は待つ");
    assert!(menu_wiring(&f.world).pending.is_some(), "返事待ちは残る");
    assert!(in_flight(&f.world), "印は立ったまま");
    assert!(lines.iter().all(|l| !l.contains("[menu]")), "{lines:?}");

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || {
        poll_once(&mut f.world, now + Duration::from_millis(1001))
    });
    let ready = ready.expect("期限を過ぎたら計画ができる");
    assert_eq!(ready.plan.entries, default_entries());
    let warns = menu_lines(&lines, "WARN");
    assert_eq!(warns.len(), 1, "警告は 1 行: {lines:?}");
    assert!(warns[0].contains("timeout"), "{:?}", warns[0]);
    assert!(menu_wiring(&f.world).pending.is_none());
}

/// 照会を送れなかったら返事の受け口を持たない返事待ちを置き、次の tick で全件を既定名にする。
#[test]
fn a_query_that_cannot_be_sent_falls_back_on_the_next_tick() {
    let Fixture {
        mut world,
        kanade,
        window,
    } = fixture();
    drop(kanade);
    let now = Instant::now();

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handle_release(&mut world, window, &right_released(), now)
    });
    assert!(handled, "送れなくても要求は預かる");
    assert!(
        menu_lines(&lines, "WARN").is_empty(),
        "警告は次の tick の 1 行だけ: {lines:?}"
    );
    assert!(in_flight(&world));
    let pending = menu_wiring(&world).pending.as_ref().expect("返事待ち");
    assert!(pending.rx.is_none(), "送れなかった照会は受け口を持たない");

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || poll_once(&mut world, now));
    let ready = ready.expect("次の tick で計画ができる");
    assert_eq!(ready.plan.entries, default_entries());
    let warns = menu_lines(&lines, "WARN");
    assert_eq!(warns.len(), 1, "警告は 1 行: {lines:?}");
    assert!(warns[0].contains("send_failed"), "{:?}", warns[0]);
}

/// 返事を待っている間に窓が消えていたら、記録して捨てる（計画を作らない・預かりも捨てる）。
#[test]
fn a_window_that_disappeared_while_waiting_drops_the_request() {
    // この窓は途中で消す。ハンドルが外れても wintf は窓へ何も投函しない（OS の窓の破棄は
    // 登録簿の掃除 `reconcile_window_registry` が行う）。実在の窓は要らないので、空の
    // ハンドルにしておく。
    let mut f = fixture_with(std::ptr::null_mut(), shifted_to_screen);
    let now = Instant::now();
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    reply
        .send(vec![value("sakura.popupmenu.visible", "1")])
        .expect("受け口は生きている");
    defer_double_click(&mut f.world);
    f.world.despawn(f.window);

    let (ready, lines) = capture_lines(LineFormat::LevelFields, || poll_once(&mut f.world, now));

    assert!(ready.is_none(), "窓が無ければ計画を作らない");
    let debugs = menu_lines(&lines, "DEBUG");
    assert_eq!(debugs.len(), 1, "{lines:?}");
    assert!(debugs[0].contains("window gone"), "{:?}", debugs[0]);
    assert!(menu_wiring(&f.world).pending.is_none());
    assert!(!in_flight(&f.world), "捨てたら印が降りる");
    assert!(f.kanade.try_recv().is_err(), "何も送らない");
    assert!(!deferred_double_click_remains(&mut f.world));
}

/// 返事が速いとき（ふつうの場合）の右ダブルクリック: 解放 1 の照会は 2 度目の押下より前に
/// 決着し（預かりはまだ無いので何も送らない）、2 度目の押下で預かり、解放 2 が 2 件目の要求として
/// 受け付けられ、その照会の決着が預かりを送る。
///
/// 受け付けた解放が預かりに触れると、2 件目の決着の時点で送る材料が無くなり、最後の表明が落ちる。
#[test]
fn a_fast_suppressing_reply_still_delivers_the_right_double_click_through_the_second_request() {
    let mut f = fixture();
    let now = Instant::now();

    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now
    ));
    let (_ids, reply) = take_query(&f.kanade);
    reply
        .send(vec![value("sakura.popupmenu.visible", "0")])
        .expect("受け口は生きている");
    assert!(poll_once(&mut f.world, now + Duration::from_millis(16)).is_none());
    assert!(f.kanade.try_recv().is_err(), "預かりが無いので何も送らない");
    assert!(!in_flight(&f.world), "1 件目が終わって印が降りている");

    defer_double_click(&mut f.world);
    assert!(handle_release(
        &mut f.world,
        f.window,
        &right_released(),
        now + Duration::from_millis(200)
    ));
    let (_ids, reply) = take_query(&f.kanade);
    assert!(f.kanade.try_recv().is_err(), "2 件目の照会もちょうど 1 件");
    let deferred = f
        .world
        .first_seat_map_mut::<MouseWiring>()
        .expect("MouseWiring は挿入済み")
        .take_pending_right_double_click()
        .expect("受け付けた解放は預かりに触れない");
    // 確かめるために取り出したので、同じものを戻す。
    f.world
        .first_seat_map_mut::<MouseWiring>()
        .expect("MouseWiring は挿入済み")
        .defer_right_double_click(deferred);

    reply
        .send(vec![value("sakura.popupmenu.visible", "0")])
        .expect("受け口は生きている");
    assert!(poll_once(&mut f.world, now + Duration::from_millis(216)).is_none());
    match f.kanade.try_recv().expect("右ダブルクリックが 1 件届く") {
        KanadeMsg::Mouse(m) => assert_eq!(
            m,
            MouseInput {
                scope: 0,
                x: 7,
                y: 4,
                region: Some("Bust".to_string()),
                kind: MouseEventKind::DoubleClick {
                    button: MouseButton::Right
                },
            }
        ),
        _ => panic!("Mouse(DoubleClick) を期待"),
    }
    assert!(f.kanade.try_recv().is_err(), "ちょうど 1 件");
    assert!(!in_flight(&f.world));
    assert!(!deferred_double_click_remains(&mut f.world));
}
