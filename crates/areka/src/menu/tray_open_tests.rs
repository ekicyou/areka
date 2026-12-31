//! アイコンの右クリックからメニューを開く入口の決定論テスト（2 体の World・土台の代役）。

use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::sink::BootKey;
use areka_input::PendingDoubleClick;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::seat_closing::SeatClosing;
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::{forget_in_seat_map, in_seat_map_mut, put_in_seat_map};
use areka_placement::seat_windows::{advance_seat_windows_epoch, seat_windows};
use areka_reactor::{
    FoundationState, ItemId, MenuEntry, Outcome, PartDescription, PopupBounds, ScreenPoint,
};
use areka_session::ghost_seats_pair_input_test_support::{FakeInputEnds, put_fake_input_for_test};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::seat_closing::{is_closing, request_close};
use bevy_ecs::prelude::Resource;
use log_capture_kit::{LineFormat, capture_lines};
use wintf::ecs::WindowHandle;

use super::*;
use crate::menu::captions::CaptionMap;
use crate::menu::describe::describe;
use crate::menu::layout::layout_tests::full_snapshot;
use crate::menu::plan;
use crate::menu::reactor_show::{FakeFoundation, poll_menu_outcome};
use crate::menu::trigger::poll_menu_query;
use crate::menu::{Frame, ItemBody, MenuItem};

/// 選ばれた項目の働きを受けた席。
#[derive(Resource, Default)]
struct Acted(Vec<GhostSeatId>);

struct Seat {
    id: GhostSeatId,
    session_kanade: Receiver<KanadeMsg>,
    menu_kanade: Receiver<KanadeMsg>,
    input: FakeInputEnds,
    _notices: Sender<KanadeNotice>,
}

fn menu_wiring(label: &str) -> (MenuWiring, Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut wiring = MenuWiring::new(tx);
    let label = label.to_owned();
    wiring.registry.register(
        Frame::Info,
        Rc::new(move |_, _| MenuItem {
            icon: None,
            label: label.clone(),
            caption_resource: Some("readmebutton.caption"),
            enabled: true,
            checked: None,
            body: ItemBody::Action(Rc::new(|world: &mut World, ctx| {
                world.get_resource_or_init::<Acted>().0.push(ctx.seat);
            })),
        }),
    );
    (wiring, rx)
}

fn seat(world: &mut World, ghost: &str, scopes: Vec<usize>) -> Seat {
    let (kanade, session_kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: ghost.to_owned(),
            sakura_name: String::new(),
            ghost_dir: format!("ghost/{ghost}").into(),
            kanade,
            notices,
            scopes,
        },
    );
    let input = put_fake_input_for_test(world, id);
    let (wiring, menu_kanade) = menu_wiring(ghost);
    put_in_seat_map(world, id, wiring);
    Seat {
        id,
        session_kanade,
        menu_kanade,
        input,
        _notices: notice_tx,
    }
}

fn two_seats() -> (World, Seat, Seat, Rc<RefCell<FakeFoundation>>) {
    let mut world = World::new();
    let a = seat(&mut world, "A", vec![0, 1]);
    let b = seat(&mut world, "B", vec![0, 1]);
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state: FoundationState::Usable,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    world.insert_non_send(Rc::clone(&fake));
    (world, a, b, fake)
}

const AT: ScreenPoint = ScreenPoint { x: 1500, y: 1040 };

fn click(world: &mut World, seat: GhostSeatId) -> bool {
    open_from_tray(world, seat, AT, Instant::now())
}

/// 照会に答え（表示可否は 0）、問われた名前を返す。
fn answer(kanade: &Receiver<KanadeMsg>) -> Vec<ResourceId> {
    let KanadeMsg::ResourceQuery { ids, reply } = kanade.try_recv().expect("照会が 1 件届く")
    else {
        panic!("ResourceQuery を期待");
    };
    reply
        .send(vec![(
            ResourceId::Fixed("sakura.popupmenu.visible"),
            ResourceOutcome::Value("0".to_string()),
        )])
        .expect("受け口は生きている");
    ids
}

/// 開いたメニューの位置・範囲・先頭の項目名。
fn opened(fake: &Rc<RefCell<FakeFoundation>>) -> Vec<(ScreenPoint, PopupBounds, String)> {
    fake.borrow()
        .opened
        .iter()
        .map(|(at, part)| {
            let PartDescription::Menu(menu) = part else {
                panic!("メニューを期待: {part:?}");
            };
            let label = match &menu.entries[0] {
                MenuEntry::Item(item) => item.label.text.clone(),
                other => panic!("項目を期待: {other:?}"),
            };
            (*at, menu.bounds, label)
        })
        .collect()
}

fn ignored_lines(lines: &[String]) -> Vec<&String> {
    lines
        .iter()
        .filter(|l| l.contains("event=\"tray_icon_click_ignored\""))
        .collect()
}

/// 断られ、理由つきの記録 1 行と前面の戻し 1 回が出ることを確かめる。
fn assert_refused(
    world: &mut World,
    seat: GhostSeatId,
    fake: &Rc<RefCell<FakeFoundation>>,
    reason: &str,
) {
    let before = fake.borrow().releases;
    let (opened, lines) = capture_lines(LineFormat::LevelFields, || click(world, seat));
    assert!(!opened);
    let ignored = ignored_lines(&lines);
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(
        ignored[0].contains(&format!("reason=\"{reason}\"")),
        "{:?}",
        ignored[0]
    );
    assert!(ignored[0].contains("action=\"menu\""), "{:?}", ignored[0]);
    assert_eq!(fake.borrow().releases, before + 1);
}

#[test]
fn opens_with_only_the_clicked_seats_registry_at_the_notice_point_within_the_work_area() {
    let (mut world, a, b, fake) = two_seats();

    assert!(click(&mut world, b.id));
    answer(&b.menu_kanade);
    poll_menu_query(&mut world);

    assert!(a.menu_kanade.try_recv().is_err(), "ほかの席へは問わない");
    assert_eq!(opened(&fake), [(AT, PopupBounds::WorkArea, "B".to_owned())]);
    assert_eq!(fake.borrow().releases, 0);
}

#[test]
fn opens_while_the_ghost_has_no_window_to_show() {
    let (mut world, _a, _b, fake) = two_seats();
    let hidden = seat(&mut world, "C", Vec::new());

    assert!(click(&mut world, hidden.id));
    answer(&hidden.menu_kanade);
    poll_menu_query(&mut world);

    assert_eq!(opened(&fake).len(), 1);
}

#[test]
fn ignores_visibility_zero_and_sends_no_mouse_event() {
    let (mut world, a, b, fake) = two_seats();
    in_seat_map_mut::<areka_input::MouseWiring>(&mut world, b.id)
        .expect("入力の結線は在る")
        .defer_right_double_click(PendingDoubleClick {
            scope: 0,
            surface_pos: (7, 4),
            region: None,
        });

    assert!(click(&mut world, b.id));
    let ids = answer(&b.menu_kanade);
    let (_, lines) = capture_lines(LineFormat::LevelFields, || poll_menu_query(&mut world));

    assert_eq!(ids, [ResourceId::Fixed("readmebutton.caption")]);
    assert_eq!(opened(&fake).len(), 1, "表示可否 0 でも開く");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("menu_suppressed_by_visible")),
        "{lines:?}"
    );
    for seat in [&a, &b] {
        assert!(
            seat.input.kanade.try_recv().is_err(),
            "マウスのイベントは 0 件"
        );
        assert!(seat.session_kanade.try_recv().is_err());
    }
}

#[test]
fn refuses_while_a_menu_is_showing_or_being_asked() {
    let (mut world, a, b, fake) = two_seats();

    assert!(click(&mut world, a.id));
    assert_refused(&mut world, b.id, &fake, "menu_in_flight");
    assert!(b.menu_kanade.try_recv().is_err());

    answer(&a.menu_kanade);
    poll_menu_query(&mut world);
    assert_eq!(opened(&fake).len(), 1);
    assert_refused(&mut world, a.id, &fake, "menu_in_flight");
    assert_eq!(opened(&fake).len(), 1, "2 つめは開かない");
}

#[test]
fn refuses_while_the_ghost_is_absent() {
    let (mut world, _a, b, fake) = two_seats();
    let session = take_seat_session_for_test(&mut world, b.id).expect("席にゴーストが居る");

    assert_refused(&mut world, b.id, &fake, "no_ghost");

    drop(session);
    assert!(b.menu_kanade.try_recv().is_err());
}

#[test]
fn refuses_when_not_wired() {
    let (mut world, a, b, fake) = two_seats();
    forget_in_seat_map::<MenuWiring>(&mut world, b.id);
    forget_in_seat_map::<areka_input::MouseWiring>(&mut world, a.id);

    assert_refused(&mut world, b.id, &fake, "not_wired");
    assert_refused(&mut world, a.id, &fake, "not_wired");
}

#[test]
fn absent_ghost_is_reported_before_missing_wiring() {
    let (mut world, _a, b, fake) = two_seats();
    forget_in_seat_map::<MenuWiring>(&mut world, b.id);
    drop(take_seat_session_for_test(&mut world, b.id));

    assert_refused(&mut world, b.id, &fake, "no_ghost");
}

#[test]
fn opens_during_the_farewell_talk() {
    let (mut world, a, _b, fake) = two_seats();
    world.init_resource::<SeatClosing>();
    request_close(&mut world, a.id, 0);
    assert!(is_closing(&world, a.id), "別れの台詞の最中");

    assert!(click(&mut world, a.id));
    answer(&a.menu_kanade);
    poll_menu_query(&mut world);

    assert_eq!(opened(&fake).len(), 1);
}

#[test]
fn after_a_switch_opens_with_the_new_ghosts_registry() {
    let (mut world, _a, b, fake) = two_seats();
    let session = take_seat_session_for_test(&mut world, b.id).expect("居る");
    forget_in_seat_map::<MenuWiring>(&mut world, b.id);
    advance_seat_windows_epoch(&mut world, b.id);
    let (wiring, new_kanade) = menu_wiring("B2");
    put_in_seat_map(&mut world, b.id, wiring);
    store_session_for_test(&mut world, b.id, session);

    assert!(click(&mut world, b.id));
    assert!(
        b.menu_kanade.try_recv().is_err(),
        "前のゴーストへは問わない"
    );
    answer(&new_kanade);
    poll_menu_query(&mut world);

    assert_eq!(opened(&fake)[0].2, "B2");
}

/// 席を据え直した後、取り出しの段より前に開いても、据え直した席の新しい結線で聞く。
#[test]
fn a_seat_rebound_before_the_drain_is_asked_through_its_new_wiring() {
    let (mut world, _a, b, fake) = two_seats();
    crate::menu::register_notices(&mut world);
    let (kanade, new_kanade) = mpsc::channel();
    let boot = BootKey(2);
    tell(&world, LayerNotice::RuntimeWired { boot, kanade });
    tell(
        &world,
        LayerNotice::SeatBound {
            seat: b.id,
            boot: Some(boot),
        },
    );

    assert!(click(&mut world, b.id));

    assert!(
        b.menu_kanade.try_recv().is_err(),
        "前のゴーストへは問わない"
    );
    assert!(!answer(&new_kanade).is_empty());
    poll_menu_query(&mut world);
    assert_eq!(fake.borrow().opened.len(), 1);
}

/// B のアイコンから開いたメニューを開いたままにする。
fn open_b(world: &mut World, b: &Seat, fake: &Rc<RefCell<FakeFoundation>>) {
    assert!(click(world, b.id));
    answer(&b.menu_kanade);
    poll_menu_query(world);
    assert_eq!(opened(fake).len(), 1);
}

#[test]
fn closes_without_acting_when_the_windows_epoch_advances() {
    let (mut world, _a, b, fake) = two_seats();
    open_b(&mut world, &b, &fake);

    advance_seat_windows_epoch(&mut world, b.id);
    poll_menu_outcome(&mut world);
    assert_eq!(fake.borrow().closes, 1);

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    poll_menu_outcome(&mut world);

    assert!(world.get_resource::<Acted>().is_none(), "働きをしない");
}

#[test]
fn stays_open_and_acts_when_only_the_windows_visibility_changes() {
    let (mut world, _a, b, fake) = two_seats();
    let window = seat_windows(&world, b.id)
        .expect("窓の正本")
        .char_window(0)
        .expect("スコープ 0 のキャラ窓");
    world
        .entity_mut(window)
        .insert(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void));
    open_b(&mut world, &b, &fake);

    world.entity_mut(window).remove::<WindowHandle>();
    poll_menu_outcome(&mut world);
    assert_eq!(fake.borrow().closes, 0);

    fake.borrow_mut().outcome = Some(Outcome::Selected(ItemId(1)));
    poll_menu_outcome(&mut world);

    assert_eq!(world.resource::<Acted>().0, [b.id]);
}

/// 全部の枠が在る席を、アイコンとキャラクターの窓のどちらから開いても、同じ並びのメニューが出る。
#[test]
fn opens_the_same_full_menu_from_the_icon_and_from_the_character() {
    let entries_from = |from_icon: bool| {
        let (mut world, _a, b, fake) = two_seats();
        let (tx, _kanade) = mpsc::channel();
        let mut wiring = MenuWiring::new(tx);
        for (frame, _) in full_snapshot() {
            wiring.registry.register(
                frame,
                Rc::new(move |_, _| {
                    let item = full_snapshot().into_iter().find(|(f, _)| *f == frame);
                    item.expect("全部の枠が在る").1
                }),
            );
        }
        put_in_seat_map(&mut world, b.id, wiring);
        // 返事を待たずに期限切れの既定名で開かせる。
        let asked = Instant::now() - crate::menu::captions::QUERY_TIMEOUT;
        if from_icon {
            assert!(open_from_tray(&mut world, b.id, AT, asked));
        } else {
            let hwnd = crate::handle_from_raw(0x1234 as *mut std::ffi::c_void);
            let entity = world
                .spawn(WindowHandle::from_raw(0x1234 as *mut std::ffi::c_void))
                .id();
            let request = MenuRequest {
                scope: 1,
                seat: b.id,
                origin: MenuOrigin::Window { entity, hwnd },
                screen_pos: (30, 40),
            };
            assert!(trigger::ask(&mut world, request, asked));
        }
        poll_menu_query(&mut world);
        let fake = fake.borrow();
        let [(_, PartDescription::Menu(menu))] = &fake.opened[..] else {
            panic!("メニューが 1 つ開く: {:?}", fake.opened);
        };
        menu.entries.clone()
    };
    let expected = describe(
        &plan::build(full_snapshot(), &CaptionMap::default()).entries,
        PopupBounds::WorkArea,
    )
    .entries;

    assert_eq!(entries_from(true), expected);
    assert_eq!(entries_from(false), expected);
}
