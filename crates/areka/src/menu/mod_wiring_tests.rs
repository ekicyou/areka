//! メニューの結線（[`wire_menu`]）と組込 2 項目の決定論テスト。
//!
//! 確かめること: 結線の後に「情報」「終了」が写しへ現れること・「説明書」の有効／無効が
//! 写しを取った時点のファイルの在否で決まること・「終了」の動作が終了指示をちょうど 1 件送る
//! こと（受信側で数える）・解放ハンドラがキャラクター窓にだけ付き枚数が記録されること・結線
//! そのものは窓に触れないこと・毎 tick の取り出しが登録関数で入力の段へ載ること・
//! 登記の口が結線の有無で振る舞いを変えること。
//!
//! 本番では結線（`wire_menu`）が先で、窓はその後に作られて解放ハンドラが付く。窓を使うテストは
//! この順に組む。
//!
//! 「説明書」の動作は、説明書の結線が無い World でだけ呼ぶ。結線があると既定のアプリが実際に
//! 起動してしまうからである（ファイルが無くても OS の関数までは届く）。
//!
//! 期待値（項目名・リソース名・記録の綴り）はすべて書き下した値で、実装の表から導かない。

use areka_placement::seat::SeatMapForTest;
use std::sync::mpsc::{Receiver, channel};

use areka_kanade::resources::ResourceId;
use areka_kanade::{ClickButton, CloseReason, MouseButton, MouseEventKind, MouseInput};
use bevy_ecs::schedule::Schedules;
use log_capture_kit::{LineFormat, capture_lines};
use temp_path_kit::TempPath;
use wintf::ecs::pointer::{ButtonReleased, OnPointerReleased, Phase, PointerState};
use wintf::ecs::{Input, Point, WindowHandle};

use super::*;
use areka_input::{MouseWiring, RegionSource};
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::hit_region::HitRegion;

/// 当たり判定の代役（このテストでは当たり判定を引かないので中身は使われない）。
fn no_region(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 画面座標への写しの代役（実窓が無いので OS には聞けない）。
fn shifted_to_screen(_hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    Some((x + 1000, y + 2000))
}

/// スケジュールの入れ物だけを持つ World（登録関数は入力の段へ載せる）。
fn empty_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world
}

/// メニューを結線した World と、運行（kanade）宛ての受信端。
fn wired_world() -> (World, Receiver<KanadeMsg>) {
    let (tx, rx) = channel::<KanadeMsg>();
    let mut world = empty_world();
    wire_menu(&mut world, tx);
    (world, rx)
}

/// 指定のスコープで写しを取る。
fn snapshot(world: &World, scope: u32) -> Vec<(Frame, MenuItem)> {
    staged_menu(world).registry.snapshot(
        world,
        &MenuContext {
            seat: areka_placement::seat::GhostSeatId::FIRST,
            scope,
        },
    )
}

/// 写しから指定の枠の項目を取り出す。
fn item_of(world: &World, frame: Frame) -> MenuItem {
    snapshot(world, 0)
        .into_iter()
        .find_map(|(f, item)| (f == frame).then_some(item))
        .expect("枠は登記済み")
}

/// 指定の枠の項目の動作を取り出す。
fn action_of(world: &World, frame: Frame) -> MenuAction {
    match item_of(world, frame).body {
        ItemBody::Action(action) => action,
        ItemBody::Submenu(_) | ItemBody::Choice { .. } => panic!("組込の項目は動作を持つ葉"),
    }
}

/// 「情報」の子の「説明書」を取り出す。
fn readme_child(world: &World) -> MenuItem {
    match item_of(world, Frame::Info).body {
        ItemBody::Submenu(mut children) => children.remove(0),
        ItemBody::Action(_) | ItemBody::Choice { .. } => panic!("「情報」はサブメニュー"),
    }
}

/// 入力の結線を World へ入れ、その送り先の受信端を返す。
fn insert_mouse_wiring(world: &mut World) -> Receiver<KanadeMsg> {
    let (tx, rx) = channel::<KanadeMsg>();
    areka_placement::test_support::ensure_first_seat(world);
    world.put_first_seat_map(MouseWiring::new(tx, RegionSource::Mock(no_region)));
    rx
}

/// 偽の窓ハンドルを持つ本体側のキャラクター窓を作る（OS へは渡らない）。
fn spawn_char_window(world: &mut World) -> Entity {
    world
        .spawn((
            CharWindowMarker { scope: 0 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void),
        ))
        .id()
}

/// クライアント座標 (30, 40) での右ボタンの解放（Bubble 相）。
pub(super) fn right_release() -> Phase<PointerState> {
    Phase::Bubble(PointerState {
        client_point: Point { x: 30, y: 40 },
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    })
}

/// 指定の出来事の行だけを拾う。
fn lines_of<'a>(lines: &'a [String], event: &str) -> Vec<&'a String> {
    lines.iter().filter(|l| l.contains(event)).collect()
}

/// 結線の後、写しには「情報」と「終了」がこの順で現れる。
#[test]
fn wiring_registers_the_readme_and_close_items() {
    let (world, _rx) = wired_world();

    let items: Vec<(Frame, String, Option<&'static str>)> = snapshot(&world, 0)
        .into_iter()
        .map(|(frame, item)| (frame, item.label, item.caption_resource))
        .collect();
    assert_eq!(
        items,
        [
            (
                Frame::Settings,
                "設定…".to_string(),
                Some("configurationbutton.caption")
            ),
            (
                Frame::Info,
                "情報".to_string(),
                Some("inforootbutton.caption")
            ),
            (
                Frame::Close,
                "終了".to_string(),
                Some("closebutton.caption")
            ),
        ]
    );

    let close = item_of(&world, Frame::Close);
    assert!(close.enabled, "終了は常に選べる");
    assert_eq!(close.checked, None);
    assert_eq!(item_of(&world, Frame::Info).checked, None);
}

/// 「情報」の子の「説明書」の有効／無効は、写しを取った時点のファイルの在否で決まる。
/// 結線し直さなくても、ファイルを置けば次の写しから有効になる。
#[test]
fn the_readme_item_follows_the_file_at_snapshot_time() {
    let (mut world, _rx) = wired_world();
    assert!(!readme_child(&world).enabled, "説明書の結線が無ければ無効");

    let dir = TempPath::new("menu-readme-item");
    let path = dir.child("readme.txt");
    let (_tx, requests) = channel::<areka_session::readme::ReadmeRequest>();
    areka_session::readme::wire_readme(&mut world, vec![path.clone()], requests);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    assert!(!readme_child(&world).enabled, "ファイルが無ければ無効");

    std::fs::write(&path, "readme").expect("説明書を置く");
    assert!(
        readme_child(&world).enabled,
        "ファイルを置いた後の写しは有効"
    );
}

/// 1 体のときの「終了」の動作は、メニューを出した窓のスコープを載せた全体の終了指示をちょうど 1 件送る。
#[test]
fn the_close_action_sends_exactly_one_close_request_with_the_window_scope() {
    for scope in [1, 0] {
        let (mut world, menu_rx) = wired_world();
        world.init_resource::<areka_interface::seat_closing::SeatClosing>();
        let mouse_rx = insert_mouse_wiring(&mut world);

        let action = action_of(&world, Frame::Close);
        action(
            &mut world,
            &MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope,
            },
        );

        match mouse_rx.try_recv().expect("終了指示が 1 件届く") {
            KanadeMsg::CloseRequest {
                reason: CloseReason::UserAll { scope: sent },
            } => assert_eq!(sent, scope),
            _ => panic!("CloseRequest{{UserAll}} を期待"),
        }
        assert!(mouse_rx.try_recv().is_err(), "終了指示はちょうど 1 件");
        assert!(
            menu_rx.try_recv().is_err(),
            "メニュー自身の送り口からは何も送らない"
        );
    }
}

/// 入力の結線が無いときの「終了」は、記録して何もしない。
#[test]
fn the_close_action_without_the_mouse_wiring_warns_and_sends_nothing() {
    let (mut world, menu_rx) = wired_world();
    let action = action_of(&world, Frame::Close);

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        action(
            &mut world,
            &MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        );
    });

    let warns = lines_of(&lines, "close_no_mouse_wiring");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(warns[0].contains("level=WARN"), "{:?}", warns[0]);
    assert!(menu_rx.try_recv().is_err(), "何も送らない");
}

/// 「情報」の子の「説明書」の動作は説明書を開く関数へ届く。説明書の結線が無い World では、その関数が
/// 「結線が無い」を記録して終える（アプリは起動しない）。
#[test]
fn the_readme_action_routes_to_the_readme_opener() {
    let (mut world, _rx) = wired_world();
    let ItemBody::Action(action) = readme_child(&world).body else {
        panic!("「説明書」は動作を持つ葉");
    };

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        action(
            &mut world,
            &MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        );
    });

    let warns = lines_of(&lines, "readme_open_no_wiring");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(warns[0].contains("level=WARN"), "{:?}", warns[0]);
}

/// 解放ハンドラはキャラクター窓にだけ付き、付けた枚数が記録される。2 度呼んでも変わらない。
#[test]
fn release_handlers_attach_to_character_windows_only() {
    let mut world = World::new();
    let sakura = world
        .spawn((
            CharWindowMarker { scope: 0 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    let kero = world
        .spawn((
            CharWindowMarker { scope: 1 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    let other = world.spawn_empty().id();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    });
    attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    assert!(world.get::<OnPointerReleased>(sakura).is_some());
    assert!(world.get::<OnPointerReleased>(kero).is_some());
    assert!(world.get::<OnPointerReleased>(other).is_none());
    let attached = lines_of(&lines, "menu_release_handlers_attached");
    assert_eq!(attached.len(), 1, "{lines:?}");
    assert!(attached[0].contains("level=DEBUG"), "{:?}", attached[0]);
    assert!(attached[0].contains("count=2"), "{:?}", attached[0]);
}

/// キャラクター窓が 1 枚も無いときに呼ぶと警告する（窓より先に呼んだ＝メニューが出ない）。
#[test]
fn attaching_to_zero_windows_warns() {
    let mut world = World::new();
    world.spawn_empty();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    });

    let attached = lines_of(&lines, "menu_release_handlers_attached");
    assert_eq!(attached.len(), 1, "{lines:?}");
    assert!(attached[0].contains("level=WARN"), "{:?}", attached[0]);
    assert!(attached[0].contains("count=0"), "{:?}", attached[0]);
}

/// 結線そのものは窓に触れない。本番では結線の時点でキャラクター窓がまだ無く、窓は後から
/// 作られる——解放ハンドラを付けるのは、窓の増減の知らせを受けて呼ぶ [`attach_release_handlers`] だけである。
#[test]
fn wiring_alone_attaches_nothing_to_windows_spawned_before_or_after() {
    let (tx, _rx) = channel::<KanadeMsg>();
    let mut world = empty_world();
    let before = world
        .spawn((
            CharWindowMarker { scope: 0 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
        ))
        .id();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || wire_menu(&mut world, tx));
    let after = world
        .spawn((
            CharWindowMarker { scope: 1 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
        ))
        .id();

    assert!(world.contains_non_send::<PendingSeatMenu>());
    assert!(world.get::<OnPointerReleased>(before).is_none());
    assert!(world.get::<OnPointerReleased>(after).is_none());
    assert!(
        lines_of(&lines, "menu_release_handlers_attached").is_empty(),
        "結線は解放ハンドラの装着を呼ばない: {lines:?}"
    );
}

/// 結線の無い World（boot に失敗した起動）で付いた解放ハンドラは、右解放を記録して無視する。
#[test]
fn an_attached_handler_without_any_wiring_ignores_the_release() {
    let mut world = World::new();
    let window = spawn_char_window(&mut world);
    attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let handler = world.get::<OnPointerReleased>(window).expect("装着済み").0;

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handler(&mut world, window, window, &right_release())
    });

    assert!(!handled);
    let ignored = lines_of(&lines, "menu_release_ignored");
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(
        ignored[0].contains("reason=\"not wired\""),
        "{:?}",
        ignored[0]
    );
}

/// 結線は系を登録せず、続けて登録関数を呼ぶと（本番は `ghost_session::register_systems`）
/// 入力の段へ system がちょうど 5 つ（返事の取り出し・「シェル位置初期化」の答えの見張り・
/// WinUI3 のメニューの結果の読み・アイコンの知らせの振り分け・サムネイル）載る。
#[test]
fn wiring_then_registering_puts_five_systems_into_the_input_schedule() {
    let (mut world, _rx) = wired_world();
    assert!(
        !world.resource::<Schedules>().contains(Input),
        "結線は系を登録しない"
    );

    register_menu_poll(&mut world);

    let schedules = world.resource::<Schedules>();
    let input = schedules.get(Input).expect("入力の段がある");
    assert_eq!(input.systems_len(), 5);
}

/// 登録された system は返事待ちを覗くものである。順序は本番と同じ: 結線と登録（窓はまだ無い）→ 窓を
/// 作る → 解放ハンドラを付ける → 右解放。付いたハンドラで返事待ちを作り、返信端を捨ててから
/// 入力の段を 1 回回すと、返事待ちが片付いて表示中の印が降りる。この World には外側の World への
/// 参照が無いので、表示のタスクは起こされず、その旨が 1 行記録される。
#[test]
fn the_registered_system_polls_the_pending_query() {
    let (tx, rx) = channel::<KanadeMsg>();
    let mut world = empty_world();
    let _mouse_rx = insert_mouse_wiring(&mut world);
    wire_first_seat_menu(&mut world, tx, shifted_to_screen);
    register_menu_poll(&mut world);
    let window = spawn_char_window(&mut world);
    attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    let handler = world
        .get::<OnPointerReleased>(window)
        .expect("窓を作った後の装着で付く")
        .0;
    assert!(handler(&mut world, window, window, &right_release()));
    assert!(world.get_non_send::<MenuDesk>().unwrap().in_flight.get());
    // 照会を取り出して返信端ごと捨てる（返事は来ないと次の tick で分かる）。
    drop(rx.try_recv().expect("照会が 1 件届く"));

    let ((), lines) = capture_lines(LineFormat::LevelFields, || world.run_schedule(Input));

    let desk = world.get_non_send::<MenuDesk>().unwrap();
    assert!(desk.pending.is_none(), "返事待ちは片付いている");
    assert!(!desk.in_flight.get(), "表示中の印は降りている");
    assert_eq!(
        lines_of(&lines, "menu_outer_world_ref_missing").len(),
        1,
        "{lines:?}"
    );
}

/// サブメニューの見出しを返す供給関数。
fn shell_supplier() -> Supplier {
    Rc::new(|_, _| MenuItem {
        icon: None,
        label: "シェル".to_string(),
        caption_resource: None,
        enabled: true,
        checked: None,
        body: ItemBody::Submenu(Vec::new()),
    })
}

/// 登記の口は、結線の前なら記録して何もしない。
#[test]
fn registering_before_the_wiring_warns_and_does_nothing() {
    let mut world = World::new();

    let ((), lines) = capture_lines(LineFormat::LevelFields, || {
        register(&mut world, Frame::Shell, shell_supplier());
    });

    let warns = lines_of(&lines, "menu_register_no_wiring");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(warns[0].contains("level=WARN"), "{:?}", warns[0]);
    assert!(!world.contains_non_send::<PendingSeatMenu>());
}

/// 結線の後に登記した枠は、枠の判別値の順の位置で写しに現れる。
#[test]
fn registering_after_the_wiring_places_the_frame_in_order() {
    let (mut world, _rx) = wired_world();

    register(&mut world, Frame::Shell, shell_supplier());

    let frames: Vec<Frame> = snapshot(&world, 0).into_iter().map(|(f, _)| f).collect();
    assert_eq!(
        frames,
        [Frame::Shell, Frame::Settings, Frame::Info, Frame::Close]
    );
}

// ---------------------------------------------------------------- 登録と登記の一覧

/// 登録専用の関数は単独で呼べ、入力の段へ返事の取り出し・答えの見張り・結果の読み・アイコンの知らせの振り分け・サムネイルの 5 つを足し、
/// 持ち物は置かない。
#[test]
fn register_menu_poll_alone_adds_five_systems_without_wiring() {
    let mut world = empty_world();

    register_menu_poll(&mut world);

    let input = world
        .resource::<Schedules>()
        .get(Input)
        .map_or(0, |s| s.systems_len());
    assert_eq!(
        input, 5,
        "返事の取り出し・「シェル位置初期化」の答えの見張り・結果の読み・アイコンの知らせの振り分け・サムネイルの 5 本が載る"
    );
    assert!(
        !world.contains_non_send::<PendingSeatMenu>() && !world.contains_non_send::<MenuDesk>(),
        "登録は持ち物を置かない"
    );
}

/// 結線した直後の登記の一覧は組込の 2 項目（情報・終了）だけで、枠の判別値の順に並ぶ。
/// 余分な登記を足すと一覧に現れる（2 周テストが「前のゴーストの登記が残った」を見分ける前提）。
#[test]
fn registered_frames_after_wiring_are_the_two_builtin_items() {
    let (mut world, _rx) = wired_world();
    let frames_of = |world: &World| staged_menu(world).registry.registered_frames();

    let builtin = frames_of(&world);
    register(&mut world, Frame::Shell, shell_supplier());

    assert_eq!(
        (builtin, frames_of(&world)),
        (
            vec![Frame::Settings, Frame::Info, Frame::Close],
            vec![Frame::Shell, Frame::Settings, Frame::Info, Frame::Close]
        )
    );
}

// ---- クリック → メニューの順の包み ----

/// 入力とメニューの結線に同じ受信端を渡し、窓を作って解放ハンドラ（包み）を付けた World。
/// 順序は本番と同じ: 結線と登録 → 窓 → 装着。
pub(super) fn shared_fixture() -> (World, Entity, Receiver<KanadeMsg>) {
    let (tx, rx) = channel::<KanadeMsg>();
    let mut world = empty_world();
    world.put_first_seat_map(MouseWiring::new(tx.clone(), RegionSource::Mock(no_region)));
    wire_first_seat_menu(&mut world, tx, shifted_to_screen);
    register_menu_poll(&mut world);
    let window = spawn_char_window(&mut world);
    attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    (world, window, rx)
}

/// 窓へ付いた解放ハンドラで右の解放を 1 回配る。
fn release_right(world: &mut World, window: Entity) -> bool {
    let handler = world.get::<OnPointerReleased>(window).expect("装着済み").0;
    handler(world, window, window, &right_release())
}

/// キャラ窓の押下の受け手へ右の押下を 1 回配る（控えが書かれる）。
pub(super) fn press_right(world: &mut World, window: Entity) {
    let state = PointerState {
        client_point: Point { x: 30, y: 40 },
        right_down: true,
        ..Default::default()
    };
    areka_input::on_char_pointer_pressed(world, window, window, &Phase::Bubble(state));
}

/// 届いた照会を取り出して返信端を返す。
pub(super) fn take_query(
    rx: &Receiver<KanadeMsg>,
) -> areka_actor::ReplySender<captions::QueryReply> {
    match rx.try_recv().expect("照会が届く") {
        KanadeMsg::ResourceQuery { reply, .. } => reply,
        _ => panic!("ResourceQuery を期待"),
    }
}

/// 右の押下 → 解放で、右の解放の知らせ（放した点・2 回目でない）がメニューの照会より先に届く。
#[test]
fn a_right_click_sends_the_button_up_before_the_menu_query() {
    let (mut world, window, rx) = shared_fixture();
    press_right(&mut world, window);
    assert!(rx.try_recv().is_err(), "押下だけでは何も送らない");

    assert!(
        release_right(&mut world, window),
        "返り値はメニューの側のもの"
    );

    match rx.try_recv().expect("1 件目が届く") {
        KanadeMsg::Mouse(m) => assert_eq!(
            m,
            MouseInput {
                scope: 0,
                x: 30,
                y: 40,
                region: None,
                kind: MouseEventKind::ButtonUp {
                    button: ClickButton::Right,
                    second_of_double: false,
                },
            }
        ),
        _ => panic!("1 件目は Mouse(ButtonUp) を期待"),
    }
    drop(take_query(&rx));
    assert!(rx.try_recv().is_err(), "ちょうど 2 件");
}

/// 押下の無い解放ではクリックを送らず、照会は今のとおり 1 件。
#[test]
fn a_release_without_a_press_sends_no_click_and_one_query() {
    let (mut world, window, rx) = shared_fixture();

    assert!(release_right(&mut world, window));

    drop(take_query(&rx));
    assert!(rx.try_recv().is_err(), "クリックは送らない・照会は 1 件");
}

/// 包みの受け手で作った返事待ちに、右ダブルクリックを 1 件預けてから `popupmenu.visible` を返し、
/// 入力の段を 1 回回す。返り値は回したときの記録。
fn answer_visible(visible: &str) -> (World, Receiver<KanadeMsg>, Vec<String>) {
    let (mut world, window, rx) = shared_fixture();
    press_right(&mut world, window);
    assert!(release_right(&mut world, window));
    assert!(
        matches!(rx.try_recv(), Ok(KanadeMsg::Mouse(_))),
        "先にクリック"
    );
    let reply = take_query(&rx);
    world
        .first_seat_map_mut::<MouseWiring>()
        .expect("結線済み")
        .defer_right_double_click(areka_input::PendingDoubleClick {
            scope: 0,
            surface_pos: (7, 4),
            region: Some("Bust".to_string()),
        });
    reply
        .send(vec![(
            ResourceId::Fixed("sakura.popupmenu.visible"),
            areka_kanade::resources::ResourceOutcome::Value(visible.to_string()),
        )])
        .expect("受け口は生きている");

    let ((), lines) = capture_lines(LineFormat::LevelFields, || world.run_schedule(Input));
    (world, rx, lines)
}

/// `1` ならメニューを出す側へ進み（この World には外側の参照が無いので表示の手前で 1 行残る）、
/// 預かりの右ダブルクリックは送らない＝今の引き金の檻と同じ。
#[test]
fn a_showing_reply_through_the_wrapper_opens_the_menu_like_the_trigger() {
    let (world, rx, lines) = answer_visible("1");

    assert_eq!(
        lines_of(&lines, "menu_outer_world_ref_missing").len(),
        1,
        "{lines:?}"
    );
    assert!(rx.try_recv().is_err(), "右ダブルクリックは送らない");
    assert!(world.get_non_send::<MenuDesk>().unwrap().pending.is_none());
}

/// `0` なら抑えて預かりの右ダブルクリックをちょうど 1 件送る＝今の引き金の檻と同じ。
#[test]
fn a_suppressing_reply_through_the_wrapper_sends_the_deferred_double_click() {
    let (world, rx, lines) = answer_visible("0");

    assert!(lines_of(&lines, "menu_outer_world_ref_missing").is_empty());
    match rx.try_recv().expect("右ダブルクリックが届く") {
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
    assert!(rx.try_recv().is_err(), "ちょうど 1 件");
    let desk = world.get_non_send::<MenuDesk>().unwrap();
    assert!(desk.pending.is_none());
    assert!(!desk.in_flight.get());
}

/// メニューが開いている間に押された右ボタンの離しは、門が開いた後でも飲まれる。
/// 引き金へは届かず、飲む印は 1 回で消えるので、次の離しは通常どおり引き金へ進む。
#[test]
fn a_release_swallowed_by_the_menu_never_reaches_the_trigger() {
    let (mut world, rx) = wired_world();
    let window = spawn_char_window(&mut world);
    attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let handler = world.get::<OnPointerReleased>(window).unwrap().0;

    let gate = areka_runtime::hold::engage();
    assert!(areka_runtime::hold::note_press(&PointerState {
        right_down: true,
        ..Default::default()
    }));
    drop(gate);

    let (handled, lines) = capture_lines(LineFormat::LevelFields, || {
        handler(&mut world, window, window, &right_release())
    });
    assert!(!handled);
    let ignored = lines_of(&lines, "menu_release_ignored");
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(
        ignored[0].contains("reason=\"swallowed_by_menu\""),
        "{:?}",
        ignored[0]
    );
    assert!(rx.try_recv().is_err(), "照会は送られない");

    let (_, lines) = capture_lines(LineFormat::LevelFields, || {
        handler(&mut world, window, window, &right_release())
    });
    let ignored = lines_of(&lines, "menu_release_ignored");
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(
        !ignored[0].contains("swallowed_by_menu"),
        "印は 1 回で消える: {:?}",
        ignored[0]
    );
}
