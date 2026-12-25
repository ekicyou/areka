use std::cell::RefCell;
use std::rc::Rc;

use areka_emo_present::DisplayZoom;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use areka_placement::seat::{GhostSeatNames, forget_seat};
use areka_placement::seat_windows::put_seat_state;
use areka_reactor::{FoundationState, StartFailure, UnavailableReason};
use areka_session::app_exit::{ExitOrigin, FirstExit};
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
    put_seat_state(world, id, RaiseOnTalkSetting::new(true));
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
    let _turn = log_keep::tests::take_turn();
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    put_seat_state(&mut world, b, RaiseOnTalkSetting::new(false));
    world.insert_resource(areka_session::readonly::ReadOnlyRun);

    open_from_menu(&mut world, b);

    let expected = model::build_description(&SettingsView {
        seats: vec![(a, "a".to_owned()), (b, "b".to_owned())],
        shown: b,
        zoom: DisplayZoom::new(200).expect("範囲の中"),
        balloon_sync: false,
        raise_on_talk: false,
        character_dpis: Vec::new(),
        limits: AnimationLimits::report(),
        keep_days: log_keep::shown(),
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
    let _turn = log_keep::tests::take_turn();
    let (mut world, fake) = fake_world(FoundationState::Usable);
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    put_seat_state(&mut world, b, RaiseOnTalkSetting::new(false));
    open_from_menu(&mut world, a);
    on_opened(&mut world);
    fake.borrow_mut().refreshed.clear();

    select_subject(&mut world, 1, 7);

    let expected = model::build_description(&SettingsView {
        seats: vec![(a, "a".to_owned()), (b, "b".to_owned())],
        shown: b,
        zoom: DisplayZoom::new(200).expect("範囲の中"),
        balloon_sync: false,
        raise_on_talk: false,
        character_dpis: Vec::new(),
        limits: AnimationLimits::report(),
        keep_days: log_keep::shown(),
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
    let _turn = log_keep::tests::take_turn();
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

fn registered_world() -> (World, Rc<RefCell<FakeFoundation>>) {
    let (mut world, fake) = fake_world(FoundationState::Usable);
    world.init_resource::<Schedules>();
    register(&mut world);
    (world, fake)
}

fn view(
    seats: &[(GhostSeatId, &str)],
    shown: GhostSeatId,
    zoom: u16,
    balloon_sync: bool,
) -> SettingsWindowDescription {
    model::build_description(&SettingsView {
        seats: seats
            .iter()
            .map(|&(seat, name)| (seat, name.to_owned()))
            .collect(),
        shown,
        zoom: DisplayZoom::new(zoom).expect("範囲の中"),
        balloon_sync,
        raise_on_talk: true,
        character_dpis: Vec::new(),
        limits: AnimationLimits::report(),
        keep_days: log_keep::shown(),
        readonly: false,
        acked: BTreeMap::new(),
        subject_acked: EditSerial(0),
    })
}

/// 席を据えた刻みを終えてから開く。
fn open_shown(world: &mut World, fake: &Rc<RefCell<FakeFoundation>>, seat: GhostSeatId) {
    drain_written(world);
    open_from_menu(world, seat);
    on_opened(world);
    fake.borrow_mut().refreshed.clear();
}

/// 切り替えは席の名前を書き直してから窓を作り直し、そこで新しいゴーストの表示倍率が席に入る。
#[test]
fn a_ghost_switch_sends_the_new_ghost_values_at_the_next_tick() {
    let _turn = log_keep::tests::take_turn();
    let (mut world, fake) = registered_world();
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    open_shown(&mut world, &fake, a);

    let entity = world.resource::<GhostSeatIndex>().entity(a).expect("席");
    world.entity_mut(entity).insert(GhostSeatNames {
        name: "a2".to_owned(),
        sakura_name: String::new(),
    });
    put_seat_state(
        &mut world,
        a,
        DisplayScaling {
            shell: DisplayZoom::new(150).expect("範囲の中"),
            balloon_sync: false,
            ..DisplayScaling::default()
        },
    );
    assert!(refreshed(&fake).is_empty(), "observer は仕事を積むだけ");

    drain_written(&mut world);

    assert_eq!(
        refreshed(&fake),
        [view(&[(a, "a2"), (b, "b")], a, 150, false)]
    );
    drain_written(&mut world);
    assert_eq!(refreshed(&fake).len(), 1, "積んだ仕事は 1 度だけ");
}

#[test]
fn an_added_seat_joins_the_list_once_its_scaling_is_in_place() {
    let _turn = log_keep::tests::take_turn();
    let (mut world, fake) = registered_world();
    let a = seat(&mut world, "a", 100, true);
    open_shown(&mut world, &fake, a);

    let (c, _) = GhostSeatIndex::allocate(
        &mut world,
        GhostSeatNames {
            name: "c".to_owned(),
            sakura_name: String::new(),
        },
    );
    drain_written(&mut world);
    assert!(refreshed(&fake).is_empty(), "表示倍率が入る前は送らない");

    put_seat_state(&mut world, c, RaiseOnTalkSetting::new(true));
    put_seat_state(
        &mut world,
        c,
        DisplayScaling {
            shell: DisplayZoom::new(300).expect("範囲の中"),
            balloon_sync: false,
            ..DisplayScaling::default()
        },
    );
    drain_written(&mut world);
    select_subject(&mut world, 1, 1);

    let mut picked = view(&[(a, "a"), (c, "c")], c, 300, false);
    picked.pages[0].subject.as_mut().expect("相手").acked = EditSerial(1);
    assert_eq!(
        refreshed(&fake),
        [view(&[(a, "a"), (c, "c")], a, 100, true), picked]
    );
}

#[test]
fn the_shown_seat_ending_moves_to_the_first_awake_seat() {
    let _turn = log_keep::tests::take_turn();
    let (mut world, fake) = registered_world();
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    let c = seat(&mut world, "c", 300, true);
    open_shown(&mut world, &fake, b);

    forget_seat(&mut world, b);
    assert!(refreshed(&fake).is_empty(), "observer は仕事を積むだけ");
    drain_written(&mut world);
    forget_seat(&mut world, c);
    drain_written(&mut world);

    assert_eq!(shown(&world), Some(a));
    assert_eq!(
        refreshed(&fake),
        [
            view(&[(a, "a"), (c, "c")], a, 100, true),
            view(&[(a, "a")], a, 100, true),
        ]
    );
}

#[test]
fn nothing_is_sent_after_areka_ends() {
    let (mut world, fake) = registered_world();
    let a = seat(&mut world, "a", 100, true);
    let b = seat(&mut world, "b", 200, false);
    open_shown(&mut world, &fake, a);

    world.insert_resource(FirstExit(ExitOrigin::Escape));
    let _c = seat(&mut world, "c", 300, true);
    forget_seat(&mut world, a);
    drain_written(&mut world);
    on_notice(&mut world, SettingsNotice::Opened);
    on_notice(
        &mut world,
        SettingsNotice::SubjectSelected {
            page: model::page_id(PageKind::ThisGhost),
            index: 0,
            serial: EditSerial(1),
        },
    );
    open_from_menu(&mut world, b);

    assert!(refreshed(&fake).is_empty());
    assert_eq!(sent(&fake).len(), 1, "開いた 1 回だけ");
}

fn bar_answered(world: &World, seat: GhostSeatId, before: u32, after: u32, serial: u64) {
    change_sender(world)
        .expect("窓口がある")
        .send(SettingsWritten {
            seat,
            item: model::ZOOM,
            serial: Some(EditSerial(serial)),
            before: Some(SettingValue::Slider(before)),
            value: SettingValue::Slider(after),
            outcome: Some(WriteOutcome::Written),
        })
        .expect("送れる");
}

fn zoom_lines(events: &[CapturedEvent]) -> Vec<(String, String, String)> {
    named(events, "setting_changed")
        .into_iter()
        .map(|e| {
            (
                e.field_str("ghost").unwrap_or_default().to_owned(),
                e.field("before").unwrap_or_default().to_owned(),
                e.field("after").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// バーを動かしている途中で出している席が終わっても、畳んだ 1 行にそのゴーストの名前が残る。
#[test]
fn the_shown_seat_ending_mid_drag_names_its_ghost_in_the_line() {
    for answered_before_end in [true, false] {
        let (mut world, fake) = registered_world();
        let a = seat(&mut world, "a", 100, true);
        let b = seat(&mut world, "b", 200, false);
        open_shown(&mut world, &fake, a);

        bar_answered(&world, a, 100, 150, 1);
        if answered_before_end {
            drain_written(&mut world);
        }
        forget_seat(&mut world, a);
        let ((), events) = capture(|| drain_written(&mut world));

        assert_eq!(
            zoom_lines(&events),
            [(
                "a".to_owned(),
                "Slider(100)".to_owned(),
                "Slider(150)".to_owned()
            )],
            "答えが終わりより先: {answered_before_end}"
        );
        assert_eq!(shown(&world), Some(b));
    }
}

/// 取り出した答えを片づける前に、同じ刻みで窓が閉じる・相手が替わる・areka が終わっても、1 行がその場で残る。
#[test]
fn an_answer_waiting_when_the_drag_is_cut_off_is_in_the_one_line() {
    type CutOff = fn(&mut World);
    let cut_offs: [(&str, CutOff); 3] = [
        ("閉じる", |world| {
            on_notice(world, SettingsNotice::Closed)
        }),
        ("選び替え", |world| select_subject(world, 1, 1)),
        ("終わり", |world| {
            world.insert_resource(FirstExit(ExitOrigin::Escape));
        }),
    ];
    for (name, cut_off) in cut_offs {
        let (mut world, fake) = registered_world();
        let a = seat(&mut world, "a", 100, true);
        seat(&mut world, "b", 200, false);
        open_shown(&mut world, &fake, a);
        bar_answered(&world, a, 100, 150, 1);
        drain_written(&mut world);
        bar_answered(&world, a, 150, 175, 2);
        collect_written(&mut world);

        let ((), at_once) = capture(|| cut_off(&mut world));
        let ((), later) = capture(|| answer_written(&mut world));

        assert_eq!(
            (zoom_lines(&at_once), zoom_lines(&later)),
            (
                vec![(
                    "a".to_owned(),
                    "Slider(100)".to_owned(),
                    "Slider(175)".to_owned()
                )],
                Vec::new()
            ),
            "{name}"
        );
    }
}

#[test]
fn areka_ending_mid_drag_records_the_last_bar_value_and_sends_nothing() {
    let (mut world, fake) = registered_world();
    let a = seat(&mut world, "a", 100, true);
    open_shown(&mut world, &fake, a);
    bar_answered(&world, a, 100, 150, 1);
    drain_written(&mut world);
    fake.borrow_mut().refreshed.clear();

    let ((), events) = capture(|| {
        world.insert_resource(FirstExit(ExitOrigin::Escape));
        drain_written(&mut world);
        on_notice(&mut world, SettingsNotice::Closed);
    });

    assert_eq!(
        zoom_lines(&events),
        [(
            "a".to_owned(),
            "Slider(100)".to_owned(),
            "Slider(150)".to_owned()
        )]
    );
    assert!(refreshed(&fake).is_empty());
}
