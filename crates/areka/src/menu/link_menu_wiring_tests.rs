//! 2 種の窓の離しの受け手が、コピーのメニューと右クリックメニューのどちらへ進むかの決定論テスト。

use std::sync::mpsc::Receiver;

use areka_input::link_press::press_link_for_test;
use areka_interface::layer_notice::tell;
use areka_kanade::KanadeMsg;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_placement::seat_windows::seat_window_entities;
use areka_placement::spawn::{BalloonWindowMarker, GhostWindowMarker};
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::WindowHandle;
use wintf::ecs::pointer::{Phase, PointerState};

use super::trigger::{MenuOrigin, ReadyMenu};
use super::wiring_tests::{press_right, right_release, shared_fixture, take_query};
use super::*;
use crate::session_tests::events_named;

const SCOPE: u32 = 1;

struct Fixture {
    world: World,
    character: Entity,
    balloon: Entity,
    kanade: Receiver<KanadeMsg>,
}

fn record_spawn(world: &mut World, ready: ReadyMenu) {
    world.non_send_mut::<Vec<ReadyMenu>>().push(ready);
}

fn fixture() -> Fixture {
    let (mut world, character, kanade) = shared_fixture();
    world.insert_non_send::<Vec<ReadyMenu>>(Vec::new());
    use_spawn_win32_for_test(&mut world, record_spawn);
    let balloon = world
        .spawn((
            BalloonWindowMarker { scope: 0 },
            GhostWindowMarker {
                seat: GhostSeatId::FIRST,
            },
            WindowHandle::from_raw(0x5678 as *mut std::ffi::c_void),
        ))
        .id();
    attach_release_handlers(&mut world, GhostSeatId::FIRST);
    Fixture {
        world,
        character,
        balloon,
        kanade,
    }
}

impl Fixture {
    fn deliver(&mut self, window: Entity, ev: &Phase<PointerState>) -> bool {
        let handler = self
            .world
            .get::<OnPointerReleased>(window)
            .expect("受け手が付いている")
            .0;
        handler(&mut self.world, window, window, ev)
    }

    fn route(&mut self, window: Entity, release: LinkRelease) -> bool {
        route_link_release(&mut self.world, window, window, &right_release(), release)
    }

    /// 開いたコピーのメニューの数（ほかのメニューが開いていれば落ちる）。
    fn copy_menus(&self) -> usize {
        let menus = self.world.non_send::<Vec<ReadyMenu>>();
        for menu in menus {
            assert!(matches!(menu.request.origin, MenuOrigin::Link));
        }
        menus.len()
    }

    /// 届いた照会の数（ほかの知らせが届いていれば落ちる）。
    fn queries(&self) -> usize {
        self.kanade
            .try_iter()
            .inspect(|msg| assert!(matches!(msg, KanadeMsg::ResourceQuery { .. })))
            .count()
    }
}

fn same() -> LinkRelease {
    LinkRelease::Same {
        seat: GhostSeatId::FIRST,
        scope: SCOPE,
        candidates: vec!["https://a.example/".to_owned()],
    }
}

#[test]
fn releasing_on_the_pressed_link_opens_one_copy_menu_and_asks_nothing() {
    for pick in [|f: &Fixture| f.character, |f: &Fixture| f.balloon] {
        let mut f = fixture();
        let window = pick(&f);

        assert!(f.route(window, same()));

        assert_eq!((f.copy_menus(), f.queries()), (1, 0));
        let menu = &f.world.non_send::<Vec<ReadyMenu>>()[0];
        assert_eq!(
            (menu.request.seat, menu.request.scope),
            (GhostSeatId::FIRST, SCOPE)
        );
        assert_eq!(menu.request.screen_pos, (1030, 2040));
        assert_eq!(menu.plan.item_count(), 1);
    }
}

#[test]
fn releasing_off_the_pressed_link_opens_no_menu_and_leaves_one_trace() {
    for pick in [|f: &Fixture| f.character, |f: &Fixture| f.balloon] {
        let mut f = fixture();
        let window = pick(&f);

        let (handled, events) = capture(|| f.route(window, LinkRelease::Left));

        assert!(!handled);
        assert_eq!((f.copy_menus(), f.queries()), (0, 0));
        let ignored = events_named(&events, "link_menu_ignored");
        assert_eq!(ignored.len(), 1, "{events:?}");
        assert_eq!(ignored[0].level, Level::TRACE);
        assert_eq!(ignored[0].field_str("reason"), Some("released_elsewhere"));
    }
}

#[test]
fn without_a_pressed_link_only_the_character_window_asks_for_its_menu() {
    let mut f = fixture();
    let (character, balloon) = (f.character, f.balloon);

    let (handled, events) = capture(|| f.route(balloon, LinkRelease::NoLink));
    assert!(!handled);
    assert_eq!((f.copy_menus(), f.queries()), (0, 0));
    assert!(events_named(&events, "menu_release_ignored").is_empty());
    assert!(events_named(&events, "link_menu_ignored").is_empty());

    assert!(f.route(character, LinkRelease::NoLink));
    assert_eq!((f.copy_menus(), f.queries()), (0, 1));
}

/// 下りの相では控えに触れず、上りの相で 1 度だけ使う。
#[test]
fn a_link_pressed_elsewhere_silences_one_release_on_either_window() {
    for pick in [|f: &Fixture| f.character, |f: &Fixture| f.balloon] {
        let mut f = fixture();
        let window = pick(&f);
        press_link_for_test(&mut f.world);
        let tunnel = Phase::Tunnel(right_release().value().clone());

        let (handled, events) = capture(|| f.deliver(window, &tunnel));
        assert!(!handled);
        assert!(events_named(&events, "link_menu_ignored").is_empty());

        let (handled, events) = capture(|| f.deliver(window, &right_release()));
        assert!(!handled);
        assert_eq!((f.copy_menus(), f.queries()), (0, 0));
        assert_eq!(events_named(&events, "link_menu_ignored").len(), 1);

        let ((), events) = capture(|| {
            f.deliver(window, &right_release());
        });
        assert!(events_named(&events, "link_menu_ignored").is_empty());
        assert_eq!(f.queries(), usize::from(window == f.character));
    }
}

/// リンクの判定を挟んでも、キャラクターの右クリックは、離しの知らせ → 照会の順に 1 件ずつ届く。
#[test]
fn a_right_click_without_a_link_sends_the_click_and_then_the_query() {
    let mut f = fixture();
    let character = f.character;
    press_right(&mut f.world, character);

    assert!(f.deliver(character, &right_release()));

    assert!(matches!(f.kanade.try_recv(), Ok(KanadeMsg::Mouse(_))));
    drop(take_query(&f.kanade));
    assert!(f.kanade.try_recv().is_err());
    assert_eq!(f.copy_menus(), 0);
}

#[test]
fn a_swallowed_release_on_either_window_does_nothing_and_clears_the_mark() {
    for pick in [|f: &Fixture| f.character, |f: &Fixture| f.balloon] {
        let mut f = fixture();
        let window = pick(&f);
        press_link_for_test(&mut f.world);
        let gate = areka_runtime::hold::engage();
        areka_runtime::hold::note_press(&PointerState {
            right_down: true,
            ..Default::default()
        });
        drop(gate);

        let (handled, events) = capture(|| f.deliver(window, &right_release()));

        assert!(!handled);
        assert_eq!((f.copy_menus(), f.queries()), (0, 0));
        assert!(events_named(&events, "link_menu_ignored").is_empty());
        let ignored = events_named(&events, "menu_release_ignored");
        assert_eq!(ignored.len(), 1, "{events:?}");
        assert_eq!(ignored[0].field_str("reason"), Some("swallowed_by_menu"));
        assert!(!areka_runtime::hold::take_swallowed_release(
            right_release().value()
        ));
    }
}

/// 窓を作り直した後と足した後の知らせでも、全部のバルーンの窓に付く。枚数はキャラクターの窓だけを数える。
#[test]
fn every_windows_notice_attaches_to_the_balloon_windows_and_counts_only_characters() {
    let mut world = World::new();
    register_notices(&mut world);
    let names = GhostSeatNames {
        name: "A".to_owned(),
        sakura_name: String::new(),
    };
    let seat = GhostSeatIndex::allocate(&mut world, names).0;

    for scopes in [&[0][..], &[0, 1]] {
        for window in seat_window_entities::<GhostWindowMarker>(&mut world, seat) {
            world.despawn(window);
        }
        spawn_seat_windows_for_test(&mut world, seat, scopes, "A");
        let ((), events) = capture(|| {
            tell(&world, LayerNotice::SeatWindowsChanged { seat });
            drain_layer_notices(&mut world);
        });

        let balloons = seat_window_entities::<BalloonWindowMarker>(&mut world, seat);
        assert_eq!(balloons.len(), scopes.len());
        for balloon in balloons {
            assert!(world.get::<OnPointerReleased>(balloon).is_some());
        }
        let attached = events_named(&events, "menu_release_handlers_attached");
        assert_eq!(attached.len(), 1);
        assert_eq!(
            attached[0].field("count"),
            Some(scopes.len().to_string().as_str())
        );
    }
}

#[test]
fn a_seat_with_only_balloon_windows_still_warns_about_zero_character_windows() {
    let mut f = fixture();
    f.world.despawn(f.character);

    let ((), events) = capture(|| attach_release_handlers(&mut f.world, GhostSeatId::FIRST));

    let attached = events_named(&events, "menu_release_handlers_attached");
    assert_eq!(attached.len(), 1);
    assert_eq!(attached[0].level, Level::WARN);
    assert_eq!(attached[0].field("count"), Some("0"));
}
