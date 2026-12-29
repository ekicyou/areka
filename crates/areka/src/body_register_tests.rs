//! 本体の各機能の知らせの受け手と、刻みの外の手続きの取り出しのテスト。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use areka_ghost::sink::BootKey;
use areka_interface::layer_notice::{LayerNotice, tell, unsettled};
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::scope_add::remove_scope_windows;
use areka_placement::seat::{GhostSeatForgetters, GhostSeatId, GhostSeatIndex, in_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::app_exit::close_windows_for_restart;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::ghost_seats::unseat;
use areka_session::ghost_session::register_systems;
use bevy_ecs::prelude::Entity;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use wintf::AppExit;
use wintf::ecs::pointer::OnPointerReleased;
use wintf::ecs::window::{KeyDown, OnFilesDropped, OnKeyDown};

use crate::body_register::register_body;
use crate::menu::{self, Frame, MenuWiring, PendingSeatMenu};
use crate::session_tests::events_named;
use crate::{file_drop, menu::shortcut};

type Ends = (Receiver<KanadeMsg>, Sender<KanadeNotice>);

fn seat(world: &mut World, scopes: &[usize]) -> (GhostSeatId, Ends) {
    let (kanade, session_kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: "Alpha".to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/Alpha"),
            kanade,
            notices,
            scopes: scopes.to_vec(),
        },
    );
    (id, (session_kanade, notice_tx))
}

fn body_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, crate::BODY_SYSTEMS);
    register_body(&mut world);
    world
}

fn char_window(world: &World, seat: GhostSeatId, scope: usize) -> Entity {
    seat_windows(world, seat)
        .and_then(|windows| windows.char_window(scope))
        .expect("キャラ窓")
}

/// (メニューの解放, 投げ込み, 近道) の受け手が窓に付いているか。
fn attached(world: &World, window: Entity) -> [bool; 3] {
    [
        world.get::<OnPointerReleased>(window).is_some(),
        world.get::<OnFilesDropped>(window).is_some(),
        world.get::<OnKeyDown>(window).is_some(),
    ]
}

fn wired(kanade: Sender<KanadeMsg>) -> LayerNotice {
    LayerNotice::RuntimeWired {
        boot: BootKey(1),
        kanade,
    }
}

fn bound(seat: GhostSeatId) -> LayerNotice {
    LayerNotice::SeatBound {
        seat,
        boot: Some(BootKey(1)),
    }
}

/// 各機能の登録だけを呼んだ World では、その機能の受け手だけが、窓の増減 1 件につき 1 回走る。
#[test]
fn each_registration_runs_only_its_own_receiver_once_per_notice() {
    type Feature = (fn(&mut World), [bool; 3]);
    let features: [Feature; 3] = [
        (menu::register_notices, [true, false, false]),
        (file_drop::register_notices, [false, true, false]),
        (shortcut::register_notices, [false, false, true]),
    ];
    for (register, expected) in features {
        let mut world = World::new();
        register(&mut world);
        let (id, _ends) = seat(&mut world, &[0]);
        let window = char_window(&world, id, 0);

        tell(&world, LayerNotice::SeatWindowsChanged { seat: id });
        drain_layer_notices(&mut world);
        assert_eq!(attached(&world, window), expected);

        world
            .entity_mut(window)
            .remove::<(OnPointerReleased, OnFilesDropped, OnKeyDown)>();
        tell(&world, LayerNotice::SeatSteady { seat: id });
        drain_layer_notices(&mut world);
        assert_eq!(
            attached(&world, window),
            [false; 3],
            "取り出し済みの知らせで付け直さない"
        );
    }
}

/// 本番の登録では、窓が増えるたびに 3 つの受け手が付き、足した窓にも付く。解放の受け手を付ける処理は知らせ 1 件に 1 回。
#[test]
fn register_body_attaches_the_three_receivers_to_the_seat_windows() {
    let mut world = body_world();
    let (id, _ends) = seat(&mut world, &[0, 1, 2]);

    let ((), events) = capture(|| {
        tell(&world, LayerNotice::SeatWindowsChanged { seat: id });
        drain_layer_notices(&mut world);
    });

    assert_eq!(
        [0, 1, 2].map(|scope| attached(&world, char_window(&world, id, scope))),
        [[true; 3]; 3]
    );
    let logged = events_named(&events, "menu_release_handlers_attached");
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].field("count"), Some("3"));

    assert!(remove_scope_windows(&mut world, id, 2));
    let ((), events) = capture(|| {
        tell(&world, LayerNotice::SeatWindowsChanged { seat: id });
        drain_layer_notices(&mut world);
    });
    let logged = events_named(&events, "menu_release_handlers_attached");
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].field("count"), Some("2"));
}

/// 結線の知らせと席を据えた知らせで、枠の登記の揃ったメニューの結線が席へ移り、席を降ろすと消える。
#[test]
fn register_body_seats_the_menu_and_forgets_it_with_the_seat() {
    let mut world = body_world();
    let (id, _ends) = seat(&mut world, &[0]);
    let (kanade, queries) = mpsc::channel();

    tell(&world, wired(kanade));
    tell(&world, bound(id));
    drain_layer_notices(&mut world);

    let frames = in_seat_map::<MenuWiring>(&world, id).map(|w| w.registry.registered_frames());
    assert_eq!(frames.map(|frames| frames.len()), Some(Frame::ALL.len()));
    assert!(!world.contains_non_send::<PendingSeatMenu>());

    drop(unseat(&mut world, id));
    assert!(in_seat_map::<MenuWiring>(&world, id).is_none());
    assert_eq!(queries.try_recv().err(), Some(TryRecvError::Disconnected));
}

/// 本体が登録する席の消し方の数（areka-session の分はその中のテストが数える）。
#[test]
fn register_body_registers_one_seat_forgetter_per_feature() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    register_body(&mut world);

    assert_eq!(
        world.resource::<GhostSeatForgetters>().len(),
        4,
        "メニュー・台本の要求の席・インストール・更新の消し方の登録の数が違う"
    );
}

/// 取り出す前に席が消えていれば、作った結線を席へ移さずに捨てる（送り口を残さない）。
#[test]
fn a_seat_gone_before_the_drain_leaves_no_menu_wiring() {
    let mut world = body_world();
    let (id, _ends) = seat(&mut world, &[0]);
    let (kanade, queries) = mpsc::channel();

    tell(&world, wired(kanade));
    tell(&world, bound(id));
    drop(unseat(&mut world, id));
    assert!(world.resource::<GhostSeatIndex>().entity(id).is_none());
    drain_layer_notices(&mut world);

    assert!(in_seat_map::<MenuWiring>(&world, id).is_none());
    assert_eq!(queries.try_recv().err(), Some(TryRecvError::Disconnected));
}

/// 取り出す前に席の窓を閉じていれば、付ける窓が無いという警告を出さない。
#[test]
fn windows_closed_before_the_drain_are_not_reported_as_missing() {
    let mut world = body_world();
    let (id, _ends) = seat(&mut world, &[0]);
    tell(&world, LayerNotice::SeatWindowsChanged { seat: id });
    let _closed = close_windows_for_restart(&mut world, id);

    let ((), events) = capture(|| drain_layer_notices(&mut world));

    assert!(events_named(&events, "menu_release_handlers_attached").is_empty());
}

/// 投げ込みとキーの受け手は、途中で戻る道でも、送った知らせを受け手へ渡してから戻る。
#[test]
fn window_procedure_receivers_drain_the_notices_before_returning() {
    type Procedure = (&'static str, fn(&mut World, Entity));
    let procedures: [Procedure; 2] = [
        ("files_dropped", |world, window| {
            file_drop::on_ghost_files_dropped(world, window, Vec::new());
        }),
        ("key_down", |world, window| {
            let key = KeyDown {
                vk: 0x7B,
                ctrl: true,
                shift: true,
                alt: false,
                repeat: false,
            };
            assert!(shortcut::on_ghost_key_down(world, window, key));
        }),
    ];
    for (name, run) in procedures {
        let mut world = World::new();
        menu::register_notices(&mut world);
        let bare = world.spawn_empty().id();
        tell(&world, wired(mpsc::channel().0));

        run(&mut world, bare);

        assert_eq!(unsettled(&world), None, "{name}");
        assert!(world.contains_non_send::<PendingSeatMenu>(), "{name}");
    }
}
