use std::cell::RefCell;
use std::rc::Rc;

use areka_reactor::{StartFailure, TabBody, TextTab, UnavailableReason};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::menu::reactor_show::FakeFoundation;

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

fn request(tag: &str, release: bool) -> Request {
    Request {
        seat: GhostSeatId::FIRST,
        tag: tag.to_owned(),
        release,
    }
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

    let requested = named(&events, "readme_window_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].level, Level::INFO);
    assert_eq!(requested[0].field_str("tag"), Some("menu:readme"));
    assert_eq!(
        named(&events, "readme_window_os_fallback").len(),
        1,
        "{events:?}"
    );
    assert_eq!(
        named(&events, "readme_open_no_wiring").len(),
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

    let fallback = named(&events, "readme_window_os_fallback");
    assert_eq!(fallback.len(), 1, "{events:?}");
    assert_eq!(
        named(&events, "readme_open_no_wiring").len(),
        1,
        "{events:?}"
    );
    let ((), again) = capture(|| drain_readme_loads(&mut world));
    assert!(
        named(&again, "readme_window_os_fallback").is_empty(),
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
