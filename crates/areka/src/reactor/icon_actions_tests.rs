//! 左クリックで手前へ出す窓の組の決定論テスト（HWND の無い偽の窓）。

use std::sync::mpsc::{self, Receiver};

use areka_kanade::KanadeMsg;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;

fn seat(world: &mut World, ghost: &str) -> (GhostSeatId, Receiver<KanadeMsg>) {
    let (kanade, shiori) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: ghost.to_owned(),
            sakura_name: String::new(),
            ghost_dir: format!("ghost/{ghost}").into(),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    (id, shiori)
}

fn windows_of(world: &World, seat: GhostSeatId) -> Vec<Entity> {
    let w = seat_windows(world, seat).expect("窓の正本");
    (0..2)
        .flat_map(|s| [w.char_window(s).unwrap(), w.balloon_window(s).unwrap()])
        .collect()
}

fn give_handles(world: &mut World, windows: &[Entity], base: usize) {
    for (i, &window) in windows.iter().enumerate() {
        world
            .entity_mut(window)
            .insert(WindowHandle::from_raw((base + i) as *mut c_void));
    }
}

fn all_shown(_: *mut c_void) -> bool {
    true
}

fn queue_text(ops: &[(BandOp, &[Entity])]) -> String {
    let mut queue = WindowBandQueue::default();
    for (op, windows) in ops {
        queue.push(*op, windows.to_vec());
    }
    format!("{queue:?}")
}

fn queued(world: &World) -> Option<String> {
    world
        .get_resource::<WindowBandQueue>()
        .map(|q| format!("{q:?}"))
}

#[test]
fn raises_only_the_clicked_seats_visible_windows() {
    let mut world = World::new();
    let (a, shiori_a) = seat(&mut world, "A");
    let (b, shiori_b) = seat(&mut world, "B");
    let wa = windows_of(&world, a);
    let wb = windows_of(&world, b);
    give_handles(&mut world, &wa, 0x100);
    give_handles(&mut world, &wb, 0x200);
    world.entity_mut(wa[1]).insert(WindowHidden);
    // wa[3] は OS の上で見えていない
    let off = 0x100 + 3;

    assert!(raise_where(&mut world, a, |raw| raw as usize != off));

    let expected = [wa[0], wa[2]];
    assert_eq!(
        queued(&world),
        Some(queue_text(&[(BandOp::Raise, &expected)]))
    );
    assert!(shiori_a.try_recv().is_err() && shiori_b.try_recv().is_err());
}

#[test]
fn raising_twice_gives_the_same_set() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);

    assert!(raise_where(&mut world, a, all_shown));
    assert!(raise_where(&mut world, a, all_shown));

    assert_eq!(
        queued(&world),
        Some(queue_text(&[(BandOp::Raise, &wa), (BandOp::Raise, &wa)]))
    );
}

#[test]
fn nothing_is_queued_when_no_window_is_visible() {
    let mut world = World::new();
    let (a, shiori) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);
    for &w in &wa {
        world.entity_mut(w).insert(WindowHidden);
    }

    let (raised, lines) = capture_lines(LineFormat::LevelFields, || {
        raise_where(&mut world, a, all_shown)
    });

    assert!(!raised);
    assert!(queued(&world).is_none());
    let ignored: Vec<_> = lines
        .iter()
        .filter(|l| l.contains("event=\"tray_icon_click_ignored\""))
        .collect();
    assert_eq!(ignored.len(), 1, "{lines:?}");
    assert!(ignored[0].contains("reason=\"no_visible_window\""));
    assert!(ignored[0].contains("action=\"raise\""));
    assert!(shiori.try_recv().is_err());
}

#[test]
fn windows_without_a_handle_are_not_visible() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");

    assert!(!raise_where(&mut world, a, all_shown));
    assert!(queued(&world).is_none());
}

#[test]
fn real_visibility_check_rejects_handles_that_are_not_windows() {
    let mut world = World::new();
    let (a, _s) = seat(&mut world, "A");
    let wa = windows_of(&world, a);
    give_handles(&mut world, &wa, 0x100);

    assert!(!raise_seat_windows(&mut world, a));
    assert!(queued(&world).is_none());
}

// ---- 届いた知らせの振り分け（土台の代役・2 体の World） ----

mod dispatching {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use areka_kanade::resources::{ResourceId, ResourceOutcome};
    use areka_kanade::{CloseReason, KanadeMsg};
    use areka_placement::seat::{forget_seat, put_in_seat_map};
    use areka_reactor::{
        FoundationState, HiddenWindow, Outcome, ScreenPoint, StartFailure, UnavailableReason,
    };
    use areka_session::app_exit::ExitOrigin;
    use areka_session::ghost_seats_pair_input_test_support::{
        FakeInputEnds, put_fake_input_for_test,
    };
    use areka_session::ghost_seats_pair_readme_test_support::put_fake_readme_for_test;
    use log_capture_kit::{LineFormat, capture_lines};
    use temp_path_kit::TempPath;

    use super::super::*;
    use super::{give_handles, queued, seat as bare_seat, windows_of};
    use crate::menu::reactor_show::{
        FakeFoundation, FallbackReason, Route, poll_menu_outcome, route,
    };
    use crate::menu::readme_window;
    use crate::menu::trigger::poll_menu_query;
    use crate::menu::{Frame, ItemBody, MenuItem, MenuWiring};

    struct Seat {
        id: GhostSeatId,
        menu: Receiver<KanadeMsg>,
        input: FakeInputEnds,
        _shiori: Receiver<KanadeMsg>,
    }

    fn seat(world: &mut World, ghost: &str) -> Seat {
        let (id, shiori) = bare_seat(world, ghost);
        let input = put_fake_input_for_test(world, id);
        let (tx, menu) = mpsc::channel();
        let mut wiring = MenuWiring::new(tx);
        let label = ghost.to_owned();
        wiring.registry.register(
            Frame::Info,
            Rc::new(move |_, _| MenuItem {
                icon: None,
                label: label.clone(),
                caption_resource: Some("readmebutton.caption"),
                enabled: true,
                checked: None,
                body: ItemBody::Action(Rc::new(|_, _| {})),
            }),
        );
        put_in_seat_map(world, id, wiring);
        Seat {
            id,
            menu,
            input,
            _shiori: shiori,
        }
    }

    fn two_seats() -> (World, Seat, Seat, Rc<RefCell<FakeFoundation>>) {
        let mut world = World::new();
        let a = seat(&mut world, "A");
        let b = seat(&mut world, "B");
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

    fn menu_notice(seat: GhostSeatId) -> Notice {
        Notice::IconMenu {
            id: IconId(seat.get()),
            at: AT,
        }
    }

    fn deliver(world: &mut World, notice: Notice) -> Vec<String> {
        capture_lines(LineFormat::LevelFields, || {
            dispatch(world, notice, Instant::now())
        })
        .1
    }

    fn answer(kanade: &Receiver<KanadeMsg>) {
        let KanadeMsg::ResourceQuery { reply, .. } = kanade.try_recv().expect("照会が 1 件届く")
        else {
            panic!("ResourceQuery を期待");
        };
        reply
            .send(vec![(
                ResourceId::Fixed("readmebutton.caption"),
                ResourceOutcome::Value(String::new()),
            )])
            .expect("受け口は生きている");
    }

    fn lines_of<'a>(lines: &'a [String], event: &str) -> Vec<&'a String> {
        let key = format!("event=\"{event}\"");
        lines.iter().filter(|l| l.contains(&key)).collect()
    }

    fn opened(fake: &Rc<RefCell<FakeFoundation>>) -> usize {
        fake.borrow().opened.len()
    }

    #[test]
    fn only_the_clicked_icons_seat_acts() {
        let (mut world, a, b, fake) = two_seats();

        let lines = deliver(&mut world, menu_notice(b.id));
        answer(&b.menu);
        poll_menu_query(&mut world);

        assert!(a.menu.try_recv().is_err(), "ほかの席へは問わない");
        assert_eq!(opened(&fake), 1);
        let clicks = lines_of(&lines, "tray_icon_click");
        assert_eq!(clicks.len(), 1, "{lines:?}");
        assert!(
            clicks[0].contains(&format!("seat={}", b.id)),
            "{:?}",
            clicks[0]
        );
        assert!(clicks[0].contains("ghost=\"B\""), "{:?}", clicks[0]);
        assert!(clicks[0].contains("action=\"menu\""), "{:?}", clicks[0]);

        let lines = deliver(
            &mut world,
            Notice::IconActivated {
                id: IconId(a.id.get()),
            },
        );
        let ignored = lines_of(&lines, "tray_icon_click_ignored");
        assert_eq!(ignored.len(), 1, "{lines:?}");
        assert!(ignored[0].contains(&format!("seat={}", a.id)));
        assert!(ignored[0].contains("action=\"raise\""));
        assert!(queued(&world).is_none());
        assert!(b.menu.try_recv().is_err());
    }

    #[test]
    fn a_notice_from_an_ended_ghost_opens_no_other_seats_menu() {
        let (mut world, a, b, fake) = two_seats();
        forget_seat(&mut world, b.id);

        let lines = deliver(&mut world, menu_notice(b.id));

        assert!(a.menu.try_recv().is_err() && b.menu.try_recv().is_err());
        assert_eq!(opened(&fake), 0);
        let gone = lines_of(&lines, "tray_icon_click_ignored");
        assert_eq!(gone.len(), 1, "{lines:?}");
        assert!(gone[0].contains("reason=\"ghost_gone\""));
        assert!(gone[0].contains("action=\"menu\""));
        assert!(gone[0].contains(&format!("seat={}", b.id)));
        assert!(lines_of(&lines, "tray_icon_click").is_empty());
        assert_eq!(fake.borrow().releases, 1, "前面を戻す");

        let lines = deliver(
            &mut world,
            Notice::IconActivated {
                id: IconId(b.id.get()),
            },
        );
        let gone = lines_of(&lines, "tray_icon_click_ignored");
        assert_eq!(gone.len(), 1, "{lines:?}");
        assert!(gone[0].contains("reason=\"ghost_gone\"") && gone[0].contains("action=\"raise\""));
        assert_eq!(fake.borrow().releases, 1, "左クリックは前面を取っていない");
        assert!(queued(&world).is_none());
    }

    fn open_a(world: &mut World, a: &Seat, fake: &Rc<RefCell<FakeFoundation>>) {
        deliver(world, menu_notice(a.id));
        answer(&a.menu);
        poll_menu_query(world);
        assert_eq!(opened(fake), 1);
    }

    #[test]
    fn a_right_click_in_the_same_tick_as_the_close_opens_a_new_menu() {
        let (mut world, a, _b, fake) = two_seats();
        open_a(&mut world, &a, &fake);
        fake.borrow_mut().outcome = Some(Outcome::Dismissed);

        poll_menu_outcome(&mut world);
        let lines = deliver(&mut world, menu_notice(a.id));
        answer(&a.menu);
        poll_menu_query(&mut world);

        assert_eq!(opened(&fake), 2, "{lines:?}");
        assert_eq!(lines_of(&lines, "tray_icon_click").len(), 1, "{lines:?}");
        assert_eq!(fake.borrow().releases, 0);
    }

    #[test]
    fn a_right_click_before_the_close_is_received_does_not_open_and_is_logged() {
        let (mut world, a, _b, fake) = two_seats();
        open_a(&mut world, &a, &fake);
        fake.borrow_mut().outcome = Some(Outcome::Dismissed);

        let lines = deliver(&mut world, menu_notice(a.id));
        poll_menu_outcome(&mut world);

        assert!(a.menu.try_recv().is_err());
        assert_eq!(opened(&fake), 1);
        let ignored = lines_of(&lines, "tray_icon_click_ignored");
        assert_eq!(ignored.len(), 1, "{lines:?}");
        assert!(ignored[0].contains("reason=\"menu_in_flight\""));
        assert!(lines_of(&lines, "tray_icon_click").is_empty());
        assert_eq!(fake.borrow().releases, 1);
    }

    fn close_requests(seat: &Seat) -> Vec<String> {
        seat.input
            .kanade
            .try_iter()
            .filter_map(|m| match m {
                KanadeMsg::CloseRequest { reason } => Some(format!("{reason:?}")),
                _ => None,
            })
            .collect()
    }

    fn close_notice(window: HiddenWindow) -> Notice {
        Notice::CloseRequested { window }
    }

    #[test]
    fn a_close_request_closes_every_seat_whichever_windows_are_visible() {
        let mut results = Vec::new();
        for (window, word) in [
            (HiddenWindow::Host, "host"),
            (HiddenWindow::IconReceiver, "icon_receiver"),
        ] {
            for hidden in [0, 2, 4] {
                let (mut world, a, b, fake) = two_seats();
                let wa = windows_of(&world, a.id);
                give_handles(&mut world, &wa, 0x100);
                for &w in &wa[..hidden] {
                    world.entity_mut(w).insert(WindowHidden);
                }

                let lines = deliver(&mut world, close_notice(window));

                let requested = lines_of(&lines, "reactor_close_requested");
                assert_eq!(requested.len(), 1, "{lines:?}");
                assert!(
                    requested[0].contains(&format!("window=\"{word}\"")),
                    "{:?}",
                    requested[0]
                );
                assert_eq!((opened(&fake), fake.borrow().releases), (0, 0));
                assert!(queued(&world).is_none());
                results.push((
                    close_requests(&a),
                    close_requests(&b),
                    world.contains_resource::<FirstExit>(),
                ));
            }
        }
        let all = format!("{:?}", CloseReason::UserAll { scope: 0 });
        assert!(
            results
                .iter()
                .all(|r| *r == (vec![all.clone()], vec![all.clone()], false)),
            "{results:?}"
        );
    }

    #[test]
    fn a_close_request_during_the_exit_does_not_resend() {
        let (mut world, a, b, _fake) = two_seats();
        deliver(&mut world, close_notice(HiddenWindow::IconReceiver));
        assert_eq!((close_requests(&a).len(), close_requests(&b).len()), (1, 1));

        let lines = deliver(&mut world, close_notice(HiddenWindow::Host));

        assert_eq!((close_requests(&a).len(), close_requests(&b).len()), (0, 0));
        assert_eq!(
            lines_of(&lines, "close_all_duplicate").len(),
            1,
            "{lines:?}"
        );
    }

    #[test]
    fn a_close_request_with_no_seat_ends_at_once() {
        let mut world = World::new();

        let lines = deliver(&mut world, close_notice(HiddenWindow::Host));

        assert_eq!(lines_of(&lines, "reactor_close_requested").len(), 1);
        assert!(matches!(
            world.get_resource::<FirstExit>().map(|f| &f.0),
            Some(ExitOrigin::OsClose)
        ));
    }

    fn watch_through(world: &World, states: &[FoundationState]) -> Vec<String> {
        capture_lines(LineFormat::LevelFields, || {
            let mut was_usable = false;
            for state in states {
                watch_foundation(world, &mut was_usable, state);
            }
        })
        .1
    }

    #[test]
    fn the_reactor_ending_midway_is_logged_once_and_the_character_menu_still_works() {
        let (world, _a, _b, _fake) = two_seats();
        let ended = FoundationState::Unavailable(UnavailableReason::EndedWhileRunning);

        let lines = watch_through(
            &world,
            &[
                FoundationState::Starting,
                FoundationState::Usable,
                ended.clone(),
                ended.clone(),
            ],
        );

        let lost = lines_of(&lines, "tray_icons_lost");
        assert_eq!(lost.len(), 1, "{lines:?}");
        assert!(lost[0].contains("ERROR"), "{:?}", lost[0]);
        assert!(lost[0].contains("icons=2"), "{:?}", lost[0]);
        assert_eq!(
            route(Some(&ended)),
            Route::Win32(FallbackReason::Unavailable(
                UnavailableReason::EndedWhileRunning
            ))
        );
    }

    #[test]
    fn stopping_or_failing_to_start_is_not_a_loss() {
        let (world, _a, _b, _fake) = two_seats();
        let failed =
            FoundationState::Unavailable(UnavailableReason::StartFailed(StartFailure::TimedOut));

        let lines = watch_through(
            &world,
            &[
                FoundationState::Starting,
                failed,
                FoundationState::Usable,
                FoundationState::Stopped,
            ],
        );

        assert!(lines_of(&lines, "tray_icons_lost").is_empty(), "{lines:?}");
    }

    #[test]
    fn a_settings_notice_reaches_the_settings_desk() {
        let (mut world, a, _b, fake) = two_seats();
        crate::settings::open_from_menu(&mut world, a.id);
        assert_eq!(fake.borrow().settings.len(), 1);

        deliver(
            &mut world,
            Notice::Settings(areka_reactor::SettingsNotice::Opened),
        );

        assert_eq!(
            fake.borrow().refreshed.len(),
            1,
            "開いた知らせで中身を送り直す"
        );
    }

    fn link_notice() -> Notice {
        Notice::LinkPressed {
            url: "https://example.invalid/a".to_owned(),
        }
    }

    #[test]
    fn a_pressed_link_reaches_the_opening_side_once_as_the_ghost_of_the_readme() {
        let (mut world, a, _b, fake) = two_seats();
        let dir = TempPath::new("icon-actions-link");
        std::fs::create_dir_all(dir.path()).expect("一時フォルダを作れる");
        let path = dir.path().join("readme.txt");
        std::fs::write(&path, "説明").expect("一時フォルダへ書ける");
        let _script = put_fake_readme_for_test(&mut world, a.id, path);
        let ghost = areka_session::readme::runner_of(&world, a.id)
            .expect("席にゴーストが居る")
            .name;
        readme_window::show_readme(&mut world, a.id, "script");
        let limit = Instant::now() + Duration::from_secs(10);
        while fake.borrow().shown.is_empty() {
            assert!(Instant::now() < limit, "読み込みが終わらない");
            std::thread::sleep(Duration::from_millis(5));
            readme_window::drain_readme_loads(&mut world);
        }
        forget_seat(&mut world, a.id);

        let lines = deliver(&mut world, link_notice());

        // テストの World には開くスレッドが無いので、届いた 1 件はこの 1 行になる。
        let handed = lines_of(&lines, "open_external_dropped");
        assert_eq!(handed.len(), 1, "{lines:?}");
        assert!(handed[0].contains("reason=\"no_opener\""), "{lines:?}");
        assert!(handed[0].contains(&format!("ghost={ghost:?}")), "{lines:?}");
        assert!(
            handed[0].contains("destination=https://example.invalid/a"),
            "{lines:?}"
        );
        assert!(
            lines_of(&lines, "readme_link_dropped").is_empty(),
            "{lines:?}"
        );
    }

    #[test]
    fn a_pressed_link_without_a_readme_window_is_only_recorded() {
        let (mut world, _a, _b, _fake) = two_seats();

        let lines = deliver(&mut world, link_notice());

        assert_eq!(lines_of(&lines, "readme_link_dropped").len(), 1);
        assert!(
            lines_of(&lines, "open_external_dropped").is_empty(),
            "{lines:?}"
        );
    }
}
