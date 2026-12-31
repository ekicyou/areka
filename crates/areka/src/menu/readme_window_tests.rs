use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use areka_reactor::{StartFailure, TabBody, TextTab, UnavailableReason};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::GhostSession;
use areka_talk::GhostPlace;
use log_capture_kit::capture;
use tracing::Level;

use super::*;
use crate::menu::reactor_show::FakeFoundation;
use crate::session_tests::events_named;

fn request(tag: &str, release: bool) -> Request {
    Request {
        serial: 1,
        seat: GhostSeatId::FIRST,
        tag: tag.to_owned(),
        release,
        runner: None,
    }
}

fn request_by(ghost: &str) -> Request {
    Request {
        runner: Some(TalkRunner {
            name: ghost.to_owned(),
            place: Some(GhostPlace {
                root: PathBuf::from(ghost),
                master: PathBuf::from(ghost).join("ghost").join("master"),
            }),
        }),
        ..request("script", false)
    }
}

/// テストの World には開くスレッドが無いので、開く処理へ届いた 1 件は `open_external_dropped` の 1 行になる。
fn handed_over(world: &World, url: &str) -> Vec<(String, String)> {
    let ((), events) = capture(|| open_link(world, url));
    assert!(
        events_named(&events, "readme_link_dropped").is_empty(),
        "{events:?}"
    );
    events_named(&events, "open_external_dropped")
        .into_iter()
        .map(|e| {
            assert_eq!(e.field_str("reason"), Some("no_opener"), "{e:?}");
            let ghost = e.field_str("ghost").expect("ghost");
            let destination = e.field("destination").expect("destination");
            (ghost.to_owned(), destination.to_owned())
        })
        .collect()
}

fn fake_world(state: FoundationState) -> (World, Rc<RefCell<FakeFoundation>>) {
    let mut world = World::new();
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state,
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
    (world, fake)
}

fn description() -> TextWindowDescription {
    TextWindowDescription {
        title: "t".to_owned(),
        tabs: vec![TextTab {
            heading: "ゴースト".to_owned(),
            body: TabBody::Plain("g".to_owned()),
            status: None,
            copy: None,
        }],
    }
}

#[test]
fn starting_and_usable_open_the_window() {
    assert_eq!(decide(Some(&FoundationState::Starting)), ReadmeStep::Window);
    assert_eq!(decide(Some(&FoundationState::Usable)), ReadmeStep::Window);
}

#[test]
fn unusable_reactor_or_missing_desk_hands_over_to_the_os() {
    for reason in [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: areka_reactor::RuntimeVersion([1, 5, 0, 0]),
        },
        UnavailableReason::StartFailed(StartFailure::NotificationAreaMissing),
        UnavailableReason::EndedWhileRunning,
    ] {
        assert_eq!(
            decide(Some(&FoundationState::Unavailable(reason.clone()))),
            ReadmeStep::Os,
            "{reason:?}"
        );
    }
    assert_eq!(decide(None), ReadmeStep::Os);
}

#[test]
fn stopping_reactor_only_records() {
    assert_eq!(decide(Some(&FoundationState::Stopped)), ReadmeStep::Skip);
}

#[test]
fn title_uses_the_ghost_name_or_else_the_folder_name() {
    let dir = Path::new(r"C:\ghosts\emo2");
    assert_eq!(title("えも", dir), "えも の説明書");
    assert_eq!(title("", dir), "emo2 の説明書");
}

#[test]
fn without_the_reactor_desk_the_request_goes_to_the_os_association() {
    let mut world = World::new();

    let ((), events) = capture(|| show_readme(&mut world, GhostSeatId::FIRST, "menu:readme"));

    let requested = events_named(&events, "readme_window_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].level, Level::INFO);
    assert_eq!(requested[0].field_str("tag"), Some("menu:readme"));
    assert_eq!(
        events_named(&events, "readme_window_os_fallback").len(),
        1,
        "{events:?}"
    );
    assert_eq!(
        events_named(&events, "readme_open_no_wiring").len(),
        1,
        "{events:?}"
    );
}

#[test]
fn a_loaded_description_is_routed_again_by_the_state_at_arrival() {
    let mut world = World::new();
    let tx = loads_sender(&mut world);
    tx.send((request("script", false), description()))
        .expect("receiver alive");

    let ((), events) = capture(|| drain_readme_loads(&mut world));

    let fallback = events_named(&events, "readme_window_os_fallback");
    assert_eq!(fallback.len(), 1, "{events:?}");
    assert_eq!(
        events_named(&events, "readme_open_no_wiring").len(),
        1,
        "{events:?}"
    );
    let ((), again) = capture(|| drain_readme_loads(&mut world));
    assert!(
        events_named(&again, "readme_window_os_fallback").is_empty(),
        "{again:?}"
    );
}

#[test]
fn draining_without_any_request_does_nothing() {
    let mut world = World::new();
    let ((), events) = capture(|| drain_readme_loads(&mut world));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn a_menu_load_opens_the_readme_window_and_then_releases_the_foreground_once() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let tx = loads_sender(&mut world);
    tx.send((request(readme::MENU_TAG, true), description()))
        .expect("receiver alive");

    drain_readme_loads(&mut world);

    assert_eq!(
        fake.borrow().shown,
        vec![(README_WINDOW, 0)],
        "窓を頼んでから戻す"
    );
    assert_eq!(fake.borrow().releases, 1);
}

#[test]
fn a_script_load_opens_the_readme_window_without_a_release() {
    let (mut world, fake) = fake_world(FoundationState::Starting);
    let tx = loads_sender(&mut world);
    tx.send((request("script", false), description()))
        .expect("receiver alive");

    drain_readme_loads(&mut world);

    assert_eq!(fake.borrow().shown, vec![(README_WINDOW, 0)]);
    assert_eq!(fake.borrow().releases, 0);
}

#[test]
fn a_menu_load_that_cannot_open_the_window_still_releases_once() {
    for state in [
        FoundationState::Stopped,
        FoundationState::Unavailable(UnavailableReason::EndedWhileRunning),
    ] {
        let (mut world, fake) = fake_world(state.clone());
        let tx = loads_sender(&mut world);
        tx.send((request(readme::MENU_TAG, true), description()))
            .expect("receiver alive");

        drain_readme_loads(&mut world);

        assert!(fake.borrow().shown.is_empty(), "{state:?}");
        assert_eq!(fake.borrow().releases, 1, "{state:?}");
    }
}

#[test]
fn only_a_started_menu_load_takes_over_the_release() {
    let mut world = World::new();
    let sources = || ReadmeSources {
        title: "t".to_owned(),
        ghost: PathBuf::from("missing-readme.txt"),
        ghost_descript: PathBuf::from("missing-descript.txt"),
        shell_dir: None,
        balloon_dir: None,
    };
    assert_eq!(deferred_releases(&world), 0);

    request_load(&mut world, GhostSeatId::FIRST, "script", sources()).expect("thread starts");
    assert_eq!(deferred_releases(&world), 0);

    request_load(&mut world, GhostSeatId::FIRST, readme::MENU_TAG, sources())
        .expect("thread starts");
    assert_eq!(deferred_releases(&world), 1);
}

#[test]
fn a_link_is_opened_as_the_ghost_that_was_there_when_the_readme_was_requested() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let (kanade, _kanade_rx) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel();
    let seat = add_seat_for_test(
        &mut world,
        SeatFixture {
            name: "A".to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/A"),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    let sources = ReadmeSources {
        title: "t".to_owned(),
        ghost: PathBuf::from("missing-readme.txt"),
        ghost_descript: PathBuf::from("missing-descript.txt"),
        shell_dir: None,
        balloon_dir: None,
    };
    let name_now = |world: &World| readme::runner_of(world, seat).map(|r| r.name);
    let requested_by = name_now(&world).expect("席にゴーストが居る");
    request_load(&mut world, seat, "script", sources).expect("thread starts");
    let switched = GhostSession::for_test(None, PathBuf::from("ghost/B"));
    store_session_for_test(&mut world, seat, switched);
    assert_ne!(name_now(&world).as_ref(), Some(&requested_by));

    let loads = world.non_send::<ReadmeLoads>();
    let loaded = loads
        .rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the loader answers");
    loads.tx.send(loaded).expect("receiver alive");
    drain_readme_loads(&mut world);
    assert_eq!(fake.borrow().shown.len(), 1);

    let url = "https://example.invalid/a";
    let once = vec![(requested_by, url.to_owned())];
    assert_eq!(handed_over(&world, url), once, "切り替わった後");
    drop(take_seat_session_for_test(&mut world, seat));
    assert_eq!(handed_over(&world, url), once, "終わった後");
}

#[test]
fn the_kept_ghost_follows_the_window_and_not_the_last_request() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let tx = loads_sender(&mut world);
    let url = "mailto:a@example.invalid";
    let opened_as = |world: &World, ghost: &str, when: &str| {
        assert_eq!(
            handed_over(world, url),
            vec![(ghost.to_owned(), url.to_owned())],
            "{when}"
        );
    };
    tx.send((request_by("A"), description())).expect("alive");
    drain_readme_loads(&mut world);
    opened_as(&world, "A", "A の窓");

    tx.send((request_by("B"), description())).expect("alive");
    opened_as(&world, "A", "B はまだ読み込み中");

    for state in [
        FoundationState::Unavailable(UnavailableReason::EndedWhileRunning),
        FoundationState::Stopped,
    ] {
        fake.borrow_mut().state = state.clone();
        drain_readme_loads(&mut world);
        opened_as(&world, "A", &format!("窓を頼まなかった: {state:?}"));
        tx.send((request_by("B"), description())).expect("alive");
    }

    fake.borrow_mut().state = FoundationState::Usable;
    drain_readme_loads(&mut world);
    opened_as(&world, "B", "B の窓");

    let empty = TextWindowDescription {
        title: "t".to_owned(),
        tabs: Vec::new(),
    };
    tx.send((request_by("C"), empty)).expect("alive");
    drain_readme_loads(&mut world);
    opened_as(&world, "B", "空の記述は土台が断り、B の窓が残る");
}

fn menu_request(serial: u64, ghost: &str) -> Request {
    Request {
        serial,
        tag: readme::MENU_TAG.to_owned(),
        release: true,
        ..request_by(ghost)
    }
}

fn titled(title: &str) -> TextWindowDescription {
    TextWindowDescription {
        title: title.to_owned(),
        ..description()
    }
}

#[test]
fn requests_are_numbered_in_the_order_they_were_made() {
    let mut world = World::new();
    for expected in 1..=3 {
        let sources = ReadmeSources {
            title: "t".to_owned(),
            ghost: PathBuf::from("missing-readme.txt"),
            ghost_descript: PathBuf::from("missing-descript.txt"),
            shell_dir: None,
            balloon_dir: None,
        };
        request_load(&mut world, GhostSeatId::FIRST, "script", sources).expect("thread starts");
        let (request, _) = world
            .non_send::<ReadmeLoads>()
            .rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the loader answers");
        assert_eq!(request.serial, expected);
    }
}

#[test]
fn an_older_request_that_finishes_later_is_not_shown() {
    // 1 回の取り出しにまとめて届く場合と、別々に届く場合。
    for together in [true, false] {
        let (mut world, fake) = fake_world(FoundationState::Usable);
        let tx = loads_sender(&mut world);
        let ((), events) = capture(|| {
            tx.send((menu_request(2, "B"), titled("B"))).expect("alive");
            if !together {
                drain_readme_loads(&mut world);
            }
            tx.send((menu_request(1, "A"), titled("A"))).expect("alive");
            drain_readme_loads(&mut world);
        });

        assert_eq!(fake.borrow().shown.len(), 1, "後に頼んだ B だけ");
        assert_eq!(fake.borrow().releases, 2, "前面はどちらの頼みも戻す");
        let outdated = events_named(&events, "readme_window_outdated");
        assert_eq!(outdated.len(), 1, "{events:?}");
        assert_eq!(outdated[0].level, Level::DEBUG);
        let url = "https://example.invalid/";
        assert_eq!(
            handed_over(&world, url),
            vec![("B".to_owned(), url.to_owned())]
        );
    }
}

#[test]
fn requests_that_finish_in_order_are_both_shown() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let tx = loads_sender(&mut world);
    tx.send((menu_request(1, "A"), titled("A"))).expect("alive");
    tx.send((menu_request(2, "B"), titled("B"))).expect("alive");

    let ((), events) = capture(|| drain_readme_loads(&mut world));

    assert_eq!(fake.borrow().shown.len(), 2);
    assert_eq!(fake.borrow().releases, 2);
    assert!(
        events_named(&events, "readme_window_outdated").is_empty(),
        "{events:?}"
    );
}

#[test]
fn a_newer_request_without_tabs_does_not_hold_back_an_older_one() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let tx = loads_sender(&mut world);
    let empty = TextWindowDescription {
        title: "B".to_owned(),
        tabs: Vec::new(),
    };
    tx.send((menu_request(2, "B"), empty)).expect("alive");
    tx.send((menu_request(1, "A"), titled("A"))).expect("alive");

    let ((), events) = capture(|| drain_readme_loads(&mut world));

    assert_eq!(fake.borrow().releases, 2);
    assert!(
        events_named(&events, "readme_window_outdated").is_empty(),
        "{events:?}"
    );
    let url = "https://example.invalid/";
    assert_eq!(
        handed_over(&world, url),
        vec![("A".to_owned(), url.to_owned())]
    );
}

#[test]
fn an_older_request_is_not_handed_to_the_os_either() {
    let unavailable = FoundationState::Unavailable(UnavailableReason::EndedWhileRunning);
    // 新しい方を窓で出した後に土台が使えなくなった場合と、両方が OS へ渡る場合。
    for (first, by_os) in [(FoundationState::Usable, 0), (unavailable.clone(), 1)] {
        let (mut world, fake) = fake_world(first);
        let tx = loads_sender(&mut world);
        let ((), events) = capture(|| {
            tx.send((menu_request(2, "B"), titled("B"))).expect("alive");
            drain_readme_loads(&mut world);
            fake.borrow_mut().state = unavailable.clone();
            tx.send((menu_request(1, "A"), titled("A"))).expect("alive");
            drain_readme_loads(&mut world);
        });

        assert_eq!(
            events_named(&events, "readme_window_os_fallback").len(),
            by_os,
            "{events:?}"
        );
        assert_eq!(events_named(&events, "readme_window_outdated").len(), 1);
        assert_eq!(fake.borrow().releases, 2);
    }
}

#[test]
fn a_readme_handed_to_the_os_without_loading_also_holds_back_older_ones() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let tx = loads_sender(&mut world);
    world.non_send_mut::<ReadmeLoads>().last_serial = 1;

    open_now_by_os(&mut world, GhostSeatId::FIRST, "script", None);
    tx.send((menu_request(1, "A"), titled("A"))).expect("alive");
    let ((), events) = capture(|| drain_readme_loads(&mut world));

    assert_eq!(events_named(&events, "readme_window_outdated").len(), 1);
    assert_eq!(fake.borrow().releases, 1);
}

#[test]
fn a_newer_request_without_tabs_handed_to_the_os_holds_back_an_older_one() {
    let unavailable = FoundationState::Unavailable(UnavailableReason::EndedWhileRunning);
    let (mut world, _fake) = fake_world(unavailable);
    let tx = loads_sender(&mut world);
    let empty = TextWindowDescription {
        title: "B".to_owned(),
        tabs: Vec::new(),
    };
    tx.send((menu_request(2, "B"), empty)).expect("alive");
    tx.send((menu_request(1, "A"), titled("A"))).expect("alive");

    let ((), events) = capture(|| drain_readme_loads(&mut world));

    assert_eq!(events_named(&events, "readme_window_os_fallback").len(), 1);
    assert_eq!(events_named(&events, "readme_window_outdated").len(), 1);
}

#[test]
fn a_link_without_a_kept_ghost_is_only_recorded() {
    let mut world = World::new();
    for loads in [false, true] {
        if loads {
            loads_sender(&mut world);
        }

        let ((), events) = capture(|| open_link(&world, "https://example.invalid/"));

        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].level, Level::ERROR);
        assert_eq!(events[0].field_str("event"), Some("readme_link_dropped"));
        assert_eq!(
            events[0].field_str("destination"),
            Some("https://example.invalid/")
        );
    }
}
