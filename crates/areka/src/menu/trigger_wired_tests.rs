//! 本番の結線（`wire_menu`）を通した一気通貫の決定論テスト。
//!
//! 結線 → 窓を作る → 解放ハンドラを付ける（本番と同じ順）→ 右ボタンの解放 → 照会への返事 → 返事の取り出し → 計画 → 「終了」の動作、までを
//! 組込の 2 項目そのもので通す。OS のメニューは出さず、表示のタスクも起こさない。画面座標への
//! 写しだけは実窓が要るので、テスト用の関数を差し込んだ結線状態を渡す。
//!
//! 期待値（項目名・識別子・有効／無効）はすべて書き下した値で、実装の表から導かない。

use areka_placement::seat::SeatMapForTest;
use std::sync::mpsc::channel;
use std::time::Duration;

use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{CloseReason, KanadeMsg};
use bevy_ecs::schedule::Schedules;
use temp_path_kit::TempPath;
use wintf::ecs::Point;
use wintf::ecs::pointer::{ButtonReleased, OnPointerReleased};

use super::*;
use crate::menu::icons;
use crate::menu::plan::PlanEntry;
use areka_input::RegionSource;
use areka_placement::spawn::CharWindowMarker;
use areka_reactor::MenuIcon;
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

/// 相方側の窓で右クリック → ゴーストが「情報」と「説明書」の名前だけを返す → 計画は
/// 「情報（説明書（無効）・バージョン情報）・区切り線・終了」になり、「終了」を選ぶと相方側の
/// スコープの終了指示がちょうど 1 件送られる。
#[test]
fn a_right_click_on_the_wired_menu_ends_in_one_close_request() {
    let (menu_tx, menu_rx) = channel::<KanadeMsg>();
    let (mouse_tx, mouse_rx) = channel::<KanadeMsg>();
    let mut world = World::new();
    world.init_resource::<Schedules>();
    areka_placement::test_support::ensure_first_seat(&mut world);
    world.put_first_seat_map(MouseWiring::new(mouse_tx, RegionSource::Mock(no_region)));
    // 説明書のファイルは置かない（「説明書」は無効で出る）。
    let dir = TempPath::new("menu-wired-flow");
    let (_readme_tx, readme_rx) = channel::<areka_session::readme::ReadmeRequest>();
    areka_session::readme::wire_readme(&mut world, vec![dir.child("readme.txt")], readme_rx);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    // 本番と同じ順: 結線の時点で窓はまだ無く、窓を作った直後に解放ハンドラを付ける。
    crate::menu::wire_first_seat_menu(&mut world, menu_tx, shifted_to_screen);
    let kero = world
        .spawn((
            CharWindowMarker { scope: 1 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void),
        ))
        .id();
    crate::menu::attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    assert!(
        world.get::<OnPointerReleased>(kero).is_some(),
        "窓を作った後の装着で付く"
    );

    let now = Instant::now();
    let release = PointerState {
        client_point: Point { x: 30, y: 40 },
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(handle_release(&mut world, kero, &release, now));

    let reply = match menu_rx.try_recv().expect("照会が 1 件届く") {
        KanadeMsg::ResourceQuery { ids, reply } => {
            assert_eq!(
                ids,
                [
                    ResourceId::Fixed("kero.popupmenu.visible"),
                    ResourceId::Fixed("configurationbutton.caption"),
                    ResourceId::Fixed("inforootbutton.caption"),
                    ResourceId::Fixed("readmebutton.caption"),
                    ResourceId::Fixed("firststaffbutton.caption"),
                    ResourceId::Fixed("closebutton.caption")
                ]
            );
            reply
        }
        _ => panic!("ResourceQuery を期待"),
    };
    reply
        .send(vec![
            (
                ResourceId::Fixed("kero.popupmenu.visible"),
                ResourceOutcome::NoContent,
            ),
            (
                ResourceId::Fixed("inforootbutton.caption"),
                ResourceOutcome::Value("情報(&I)".to_string()),
            ),
            (
                ResourceId::Fixed("readmebutton.caption"),
                ResourceOutcome::Value("取扱説明書(&R)".to_string()),
            ),
            (
                ResourceId::Fixed("firststaffbutton.caption"),
                ResourceOutcome::NoContent,
            ),
            (
                ResourceId::Fixed("closebutton.caption"),
                ResourceOutcome::Value(String::new()),
            ),
        ])
        .expect("受け口は生きている");

    let ready = poll_once(&mut world, now + Duration::from_millis(16)).expect("計画ができる");
    assert_eq!(ready.request.scope, 1);
    assert_eq!(ready.request.screen_pos, (1030, 2040));
    assert_eq!(
        ready.plan.entries,
        [
            PlanEntry::Item {
                icon: Some(icons::of_frame(Frame::Settings)),
                id: 1,
                label: "設定…".to_string(),
                enabled: true,
                checked: false,
            },
            PlanEntry::Submenu {
                icon: Some(icons::of_frame(Frame::Info)),
                label: "情報(&I)".to_string(),
                enabled: true,
                children: vec![
                    PlanEntry::Item {
                        icon: Some(MenuIcon::Glyph(icons::README)),
                        id: 2,
                        label: "取扱説明書(&R)".to_string(),
                        enabled: false,
                        checked: false,
                    },
                    PlanEntry::Item {
                        icon: Some(MenuIcon::Glyph(icons::VERSION_INFO)),
                        id: 3,
                        label: "バージョン情報".to_string(),
                        enabled: true,
                        checked: false,
                    },
                ],
            },
            PlanEntry::Separator,
            PlanEntry::Item {
                icon: Some(icons::of_frame(Frame::Close)),
                id: 4,
                label: "終了".to_string(),
                enabled: true,
                checked: false,
            },
        ]
    );

    let (frame, action) = ready.plan.action(4).expect("識別子 4 は終了");
    assert_eq!(frame, Some(Frame::Close));
    action(
        &mut world,
        &MenuContext {
            seat: ready.request.seat,
            scope: ready.request.scope,
        },
    );

    assert!(
        matches!(
            mouse_rx.try_recv().expect("終了指示が 1 件届く"),
            KanadeMsg::CloseRequest {
                reason: CloseReason::User { scope: 1 }
            }
        ),
        "メニューを出した窓（相方側）のスコープが載る"
    );
    assert!(mouse_rx.try_recv().is_err(), "終了指示はちょうど 1 件");
    assert!(
        menu_rx.try_recv().is_err(),
        "メニューの送り口には照会のほか何も流れない"
    );
}

/// えみりの形の固定入力から組んだ配置の全 scope の窓で、右クリックの道（押して離す →
/// 照会への返事 → メニューの組み立て）を通ると、どの窓でもその scope のメニューが組まれる。窓の scope は
/// 手で書かず、配置の設定が返した scope の全部で作る。
#[test]
fn a_right_click_on_every_emily_shaped_window_builds_its_scope_menu() {
    let (menu_tx, menu_rx) = channel::<KanadeMsg>();
    let (mouse_tx, _mouse_rx) = channel::<KanadeMsg>();
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.put_first_seat_map(MouseWiring::new(mouse_tx, RegionSource::Mock(no_region)));
    let dir = TempPath::new("menu-wired-emily-shaped");
    let (_readme_tx, readme_rx) = channel::<areka_session::readme::ReadmeRequest>();
    areka_session::readme::wire_readme(&mut world, vec![dir.child("readme.txt")], readme_rx);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    crate::menu::wire_first_seat_menu(&mut world, menu_tx, shifted_to_screen);
    let windows: Vec<Entity> = areka_placement::test_support::emily_shaped_scopes()
        .into_iter()
        .map(|scope| {
            world
                .spawn((
                    CharWindowMarker { scope },
                    areka_placement::spawn::GhostWindowMarker {
                        seat: areka_placement::seat::GhostSeatId::FIRST,
                    },
                    WindowHandle::from_raw((0x1000 + scope) as *mut std::ffi::c_void),
                ))
                .id()
        })
        .collect();
    crate::menu::attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    let mut built = Vec::new();
    for e in windows {
        let now = Instant::now();
        let press = Phase::Bubble(PointerState {
            client_point: Point { x: 30, y: 40 },
            double_click: wintf::ecs::pointer::DoubleClick::Right,
            ..Default::default()
        });
        assert!(areka_input::on_char_pointer_pressed(
            &mut world, e, e, &press
        ));
        let release = PointerState {
            client_point: Point { x: 30, y: 40 },
            released: ButtonReleased {
                right: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(handle_release(&mut world, e, &release, now));
        let KanadeMsg::ResourceQuery { ids, reply } = menu_rx.try_recv().expect("照会が 1 件届く")
        else {
            panic!("ResourceQuery を期待");
        };
        reply
            .send(
                ids.iter()
                    .map(|id| (id.clone(), ResourceOutcome::NoContent))
                    .collect(),
            )
            .expect("受け口は生きている");
        let ready = poll_once(&mut world, now + Duration::from_millis(16)).expect("計画ができる");
        built.push(ready.request.scope);
    }
    assert_eq!(
        built,
        vec![0, 1, 2, 3, 4],
        "メニューは窓ごとにその scope で組まれる"
    );
}

/// スコープ 2 の窓を 1 枚作って右クリックし、照会の名前を取り出す。`reply` が `Some` ならそれを返事にし、
/// 受け取るまでの tick（`None` は返事なしで上限時間を過ぎた tick）の結果を返す。
fn right_click_on_scope_two(reply: Option<ResourceOutcome>) -> (Vec<ResourceId>, bool) {
    let (menu_tx, menu_rx) = channel::<KanadeMsg>();
    let (mouse_tx, _mouse_rx) = channel::<KanadeMsg>();
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.put_first_seat_map(MouseWiring::new(mouse_tx, RegionSource::Mock(no_region)));
    let dir = TempPath::new("menu-wired-scope-two");
    let (_readme_tx, readme_rx) = channel::<areka_session::readme::ReadmeRequest>();
    areka_session::readme::wire_readme(&mut world, vec![dir.child("readme.txt")], readme_rx);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    crate::menu::wire_first_seat_menu(&mut world, menu_tx, shifted_to_screen);
    let window = world
        .spawn((
            CharWindowMarker { scope: 2 },
            areka_placement::spawn::GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            WindowHandle::from_raw(0x1002 as *mut std::ffi::c_void),
        ))
        .id();
    crate::menu::attach_release_handlers(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    let now = Instant::now();
    let press = Phase::Bubble(PointerState {
        client_point: Point { x: 30, y: 40 },
        double_click: wintf::ecs::pointer::DoubleClick::Right,
        ..Default::default()
    });
    assert!(areka_input::on_char_pointer_pressed(
        &mut world, window, window, &press
    ));
    let release = PointerState {
        client_point: Point { x: 30, y: 40 },
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(handle_release(&mut world, window, &release, now));
    let KanadeMsg::ResourceQuery { ids, reply: tx } = menu_rx.try_recv().expect("照会が 1 件届く")
    else {
        panic!("ResourceQuery を期待");
    };
    assert!(menu_rx.try_recv().is_err(), "照会はちょうど 1 件");
    let tick = match reply {
        Some(outcome) => {
            tx.send(
                ids.iter()
                    .map(|id| {
                        let o = if id.as_str() == "char2.popupmenu.visible" {
                            outcome.clone()
                        } else {
                            ResourceOutcome::NoContent
                        };
                        (id.clone(), o)
                    })
                    .collect(),
            )
            .expect("受け口は生きている");
            now + Duration::from_millis(16)
        }
        None => now + QUERY_TIMEOUT + Duration::from_millis(16),
    };
    let ready = poll_once(&mut world, tick);
    if let Some(ready) = &ready {
        assert_eq!(ready.request.scope, 2);
    }
    (ids, ready.is_some())
}

/// スコープ 2 の窓の右クリックは `char2.popupmenu.visible` を 1 件だけ尋ね、値 `0` だけがメニューを止める。
#[test]
fn a_right_click_on_a_scope_two_window_asks_char2_visible_and_only_zero_suppresses() {
    let cases = [
        (Some(ResourceOutcome::Value("0".to_string())), false),
        (Some(ResourceOutcome::Value("1".to_string())), true),
        (Some(ResourceOutcome::Value("".to_string())), true),
        (Some(ResourceOutcome::NoContent), true),
        (Some(ResourceOutcome::Failed("boom".to_string())), true),
        (None, true),
    ];
    for (reply, shown) in cases {
        let (ids, built) = right_click_on_scope_two(reply.clone());
        let visible = ids
            .iter()
            .filter(|id| id.as_str() == "char2.popupmenu.visible")
            .count();
        assert_eq!(visible, 1, "{reply:?}: {ids:?}");
        assert_eq!(built, shown, "{reply:?}");
    }
}
