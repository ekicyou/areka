use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_present::DisplayZoom;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::seat::{GhostSeatNames, forget_seat};
use areka_placement::seat_windows::put_seat_state;
use areka_reactor::{FoundationState, StartFailure, UnavailableReason};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::menu::reactor_show::FakeFoundation;

pub(super) fn fake_world(state: FoundationState) -> (World, Rc<RefCell<FakeFoundation>>) {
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

pub(super) fn seat(world: &mut World, name: &str, zoom: u16, balloon_sync: bool) -> GhostSeatId {
    let (id, _) = GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.to_owned(),
            sakura_name: String::new(),
        },
    );
    put_seat_state(
        world,
        id,
        DisplayScaling {
            shell: DisplayZoom::new(zoom).expect("範囲の中"),
            balloon_sync,
            ..DisplayScaling::default()
        },
    );
    id
}

pub(super) fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

fn subject_selected(description: &SettingsWindowDescription) -> Option<usize> {
    description.pages[0]
        .subject
        .as_ref()
        .map(|subject| subject.selected)
}

fn sent(fake: &Rc<RefCell<FakeFoundation>>) -> Vec<(SettingsWindowDescription, PageRequest)> {
    fake.borrow().settings.clone()
}

fn shown(world: &World) -> Option<GhostSeatId> {
    world.get_non_send::<SettingsDesk>().and_then(|d| d.shown)
}

fn this_ghost() -> PageRequest {
    PageRequest::Keep(model::page_id(PageKind::ThisGhost))
}

#[test]
fn the_menu_opens_this_ghost_with_the_owner_shown() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let _a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 100, true);

    let ((), events) = capture(|| open_from_menu(&mut world, b));

    let sent = sent(&fake);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, this_ghost());
    assert_eq!(subject_selected(&sent[0].0), Some(1));
    assert_eq!(shown(&world), Some(b));
    let requested = named(&events, "settings_window_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].level, Level::INFO);
    assert_eq!(requested[0].field("origin"), Some("menu"));
    assert_eq!(requested[0].field("seat"), Some("2"));
}

#[test]
fn the_menu_while_open_only_moves_the_owner_and_keeps_the_last_page() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 100, true);
    world.insert_non_send(SettingsDesk {
        open: true,
        shown: Some(a),
        last_page: Some(PageKind::Advanced),
        ..SettingsDesk::default()
    });

    open_from_menu(&mut world, b);

    let sent = sent(&fake);
    assert_eq!(
        sent[0].1,
        PageRequest::Keep(model::page_id(PageKind::Advanced))
    );
    assert_eq!(subject_selected(&sent[0].0), Some(1));
    assert_eq!(shown(&world), Some(b));
}

#[test]
fn a_script_id_selects_its_page_and_shows_the_script_seat() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let _b = seat(&mut world, "b", 100, true);

    open_from_script(&mut world, a, Some("developer"));
    open_from_script(&mut world, a, Some("ghost2"));
    open_from_script(&mut world, a, Some("talk"));
    open_from_script(&mut world, a, None);

    let pages: Vec<PageRequest> = sent(&fake).into_iter().map(|(_, page)| page).collect();
    assert_eq!(
        pages,
        [
            PageRequest::Select(model::page_id(PageKind::Advanced)),
            PageRequest::Select(model::page_id(PageKind::ThisGhost)),
            this_ghost(),
            this_ghost(),
        ]
    );
    assert_eq!(shown(&world), Some(a));
}

#[test]
fn starting_sends_as_is() {
    let (mut world, fake) = fake_world(FoundationState::Starting);
    let a = seat(&mut world, "a", 100, true);
    open_from_menu(&mut world, a);
    assert_eq!(sent(&fake).len(), 1);
}

#[test]
fn a_missing_runtime_guides_the_menu_but_only_records_for_the_script() {
    let (mut world, fake) = fake_world(FoundationState::Unavailable(
        UnavailableReason::RuntimeMissing,
    ));
    let a = seat(&mut world, "a", 100, true);

    let ((), menu) = capture(|| open_from_menu(&mut world, a));
    let ((), script) = capture(|| open_from_script(&mut world, a, None));

    assert!(sent(&fake).is_empty());
    assert!(
        named(&menu, "settings_window_unavailable").is_empty(),
        "{menu:?}"
    );
    let skipped = named(&script, "settings_window_unavailable");
    assert_eq!(skipped.len(), 1, "{script:?}");
    assert_eq!(skipped[0].level, Level::WARN);
    assert_eq!(skipped[0].field("origin"), Some("script"));
}

#[test]
fn a_failed_or_stopped_reactor_only_records() {
    for (state, level) in [
        (
            FoundationState::Unavailable(UnavailableReason::StartFailed(
                StartFailure::NotificationAreaMissing,
            )),
            Level::WARN,
        ),
        (FoundationState::Stopped, Level::DEBUG),
    ] {
        let (mut world, fake) = fake_world(state.clone());
        let a = seat(&mut world, "a", 100, true);
        let ((), events) = capture(|| open_from_menu(&mut world, a));
        assert!(sent(&fake).is_empty(), "{state:?}");
        let skipped = named(&events, "settings_window_unavailable");
        assert_eq!(skipped.len(), 1, "{state:?} {events:?}");
        assert_eq!(skipped[0].level, level, "{state:?}");
    }
}

#[test]
fn a_gone_owner_or_no_seat_sends_nothing_and_the_next_request_checks_again() {
    let (mut world, fake) = fake_world(FoundationState::Usable);

    let ((), none) = capture(|| open_from_menu(&mut world, GhostSeatId::FIRST));
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 100, true);
    forget_seat(&mut world, b);
    let ((), gone) = capture(|| open_from_script(&mut world, b, None));

    assert!(sent(&fake).is_empty());
    for (events, reason) in [(&none, "no_awake_seat"), (&gone, "owner_seat_gone")] {
        let skipped = named(events, "settings_window_unavailable");
        assert_eq!(skipped.len(), 1, "{events:?}");
        assert_eq!(skipped[0].level, Level::WARN);
        assert_eq!(skipped[0].field_str("reason"), Some(reason));
    }

    open_from_menu(&mut world, a);
    assert_eq!(sent(&fake).len(), 1);
}

/// 番人の居ない World で、席の今の値と上限の報告と読み取りだけの判定から記述が組める。
#[test]
fn the_description_comes_from_the_seat_without_asking_the_memory() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    world.insert_resource(areka_session::readonly::ReadOnlyRun);

    open_from_menu(&mut world, b);

    let expected = model::build_description(&SettingsView {
        seats: vec![(a, "a".to_owned()), (b, "b".to_owned())],
        shown: b,
        zoom: DisplayZoom::new(200).expect("範囲の中"),
        balloon_sync: false,
        character_dpis: Vec::new(),
        limits: AnimationLimits::report(),
        readonly: true,
        acked: BTreeMap::new(),
        subject_acked: EditSerial(0),
    });
    assert_eq!(sent(&fake)[0].0, expected);
}

pub(super) fn refreshed(fake: &Rc<RefCell<FakeFoundation>>) -> Vec<SettingsWindowDescription> {
    fake.borrow().refreshed.clone()
}

fn select_subject(world: &mut World, index: usize, serial: u64) {
    on_subject_selected(
        world,
        model::page_id(PageKind::ThisGhost),
        index,
        EditSerial(serial),
    );
}

#[test]
fn a_subject_change_sends_that_seat_values_and_names() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    open_from_menu(&mut world, a);
    on_opened(&mut world);
    fake.borrow_mut().refreshed.clear();

    select_subject(&mut world, 1, 7);

    let expected = model::build_description(&SettingsView {
        seats: vec![(a, "a".to_owned()), (b, "b".to_owned())],
        shown: b,
        zoom: DisplayZoom::new(200).expect("範囲の中"),
        balloon_sync: false,
        character_dpis: Vec::new(),
        limits: AnimationLimits::report(),
        readonly: false,
        acked: BTreeMap::new(),
        subject_acked: EditSerial(7),
    });
    assert_eq!(refreshed(&fake), [expected]);
    assert_eq!(shown(&world), Some(b));
    assert_eq!(sent(&fake).len(), 1, "中身だけを替える口で送る");
}

#[test]
fn opening_rebuilds_the_description() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    open_from_menu(&mut world, a);

    on_opened(&mut world);

    assert_eq!(refreshed(&fake), [sent(&fake)[0].0.clone()]);
}

#[test]
fn nothing_is_resent_while_closed() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let _b = seat(&mut world, "b", 200, false);
    open_from_menu(&mut world, a);

    select_subject(&mut world, 1, 1);
    on_opened(&mut world);
    on_closed(&mut world);
    fake.borrow_mut().refreshed.clear();
    select_subject(&mut world, 0, 2);

    assert!(refreshed(&fake).is_empty());
}

#[test]
fn an_unknown_subject_keeps_the_shown_seat_and_acks_the_serial() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    open_from_menu(&mut world, a);
    on_opened(&mut world);
    fake.borrow_mut().refreshed.clear();

    let ((), events) = capture(|| select_subject(&mut world, 5, 3));

    assert_eq!(shown(&world), Some(a));
    let refreshed = refreshed(&fake);
    assert_eq!(refreshed.len(), 1);
    let subject = refreshed[0].pages[0].subject.as_ref().expect("相手");
    assert_eq!(subject.acked, EditSerial(3));
    let unknown = named(&events, "settings_subject_unknown");
    assert_eq!(unknown.len(), 1, "{events:?}");
    assert_eq!(unknown[0].level, Level::WARN);
}

#[test]
fn the_selected_page_is_used_by_the_next_open() {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    open_from_menu(&mut world, a);
    on_opened(&mut world);

    on_page_selected(&mut world, model::page_id(PageKind::Advanced));
    on_closed(&mut world);
    open_from_menu(&mut world, a);
    open_from_script(&mut world, a, None);

    let pages: Vec<PageRequest> = sent(&fake).into_iter().map(|(_, page)| page).collect();
    let advanced = PageRequest::Keep(model::page_id(PageKind::Advanced));
    assert_eq!(pages, [this_ghost(), advanced, advanced]);
}

#[test]
fn register_installs_the_desk_once_with_its_drain() {
    let mut world = World::new();
    world.init_resource::<Schedules>();

    register(&mut world);

    assert!(world.get_non_send::<SettingsDesk>().is_some());
    assert!(change_sender(&world).is_some());
}
