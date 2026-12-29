//! `reactor::trial` の決定論テスト。土台は起こさず、筋書きの状態機械だけを回す。

use super::*;
use areka_reactor::{ItemId, SubmenuDescription, UnavailableReason};
use log_capture_kit::capture;
use tracing::Level;

fn script(scenario: TrialScenario) -> TrialScript {
    TrialScript::new(scenario)
}

#[test]
fn cycle_waits_while_the_foundation_is_starting() {
    let mut s = script(TrialScenario::Cycle);
    let step = s.advance(&FoundationState::Starting, None, Instant::now());
    assert_eq!(step.acts, vec![]);
    assert_eq!(step.wake_at, None);
    assert!(!s.finished());
}

/// 開く → 開いたと伝わる → 200 ms 後に閉じる → 答えを受ける、を終わるまで回し、出た仕事と受けた回数を返す。
fn drive_until_finished(s: &mut TrialScript, answer: Outcome) -> (Vec<Act>, usize) {
    let now = Instant::now();
    let mut acts = Vec::new();
    let state = FoundationState::Usable;
    for rounds in 0..1000 {
        if s.finished() {
            return (acts, rounds);
        }
        let first = s.advance(&state, None, now);
        acts.extend(first.acts.iter().copied());
        s.on_opened(now);
        let later = now + CYCLE_CLOSE_AFTER;
        let close = s.advance(&state, None, later);
        acts.extend(close.acts.iter().copied());
        let after = s.advance(&state, Some(&answer), later);
        acts.extend(after.acts.iter().copied());
    }
    panic!("did not finish: {acts:?}");
}

#[test]
fn cycle_opens_closes_and_receives_twenty_times_then_ends() {
    for answer in [Outcome::Dismissed, Outcome::Selected(TRIAL_ITEM)] {
        let mut s = script(TrialScenario::Cycle);
        let (acts, rounds) = drive_until_finished(&mut s, answer.clone());
        assert_eq!(rounds, 20, "{answer:?}");
        assert_eq!(acts.iter().filter(|a| **a == Act::Open).count(), 20);
        assert_eq!(acts.iter().filter(|a| **a == Act::Close).count(), 20);
    }
}

#[test]
fn cycle_closes_two_hundred_milliseconds_after_opening() {
    let mut s = script(TrialScenario::Cycle);
    let state = FoundationState::Usable;
    let now = Instant::now();
    let limit = now + Duration::from_secs(10);
    let open = s.advance(&state, None, now);
    assert_eq!(open.acts, [Act::Open]);
    assert_eq!(open.wake_at, Some(limit));
    for waited in [200, 9_999] {
        let step = s.advance(&state, None, now + Duration::from_millis(waited));
        assert_eq!(step.acts, [], "{waited} ms");
        assert_eq!(step.wake_at, Some(limit), "{waited} ms");
    }
    let opened = now + Duration::from_millis(9_999);
    let close_at = opened + Duration::from_millis(200);
    s.on_opened(opened);
    let early = s.advance(&state, None, opened + Duration::from_millis(199));
    assert_eq!(early.acts, []);
    assert_eq!(early.wake_at, Some(close_at));
    let late = s.advance(&state, None, close_at);
    assert_eq!(late.acts, [Act::Close]);
    assert_eq!(late.wake_at, None);
}

#[test]
fn cycle_records_and_closes_when_the_menu_never_opens() {
    let mut s = script(TrialScenario::Cycle);
    let state = FoundationState::Usable;
    let now = Instant::now();
    let limit = now + Duration::from_secs(10);
    s.advance(&state, None, now);
    let (step, events) = capture(|| s.advance(&state, None, limit));
    assert_eq!(step.acts, [Act::Close]);
    assert_eq!(step.wake_at, None);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, Level::WARN);
    assert_eq!(
        events[0].field_str("event"),
        Some("reactor_trial_not_opened")
    );
    assert_eq!(events[0].field("round"), Some("1"));
    assert_eq!(events[0].field("limit_ms"), Some("10000"));

    let (late, events) = capture(|| s.poll(&state, true, None, limit + Duration::from_secs(1)));
    assert_eq!(late, Step::default());
    assert_eq!(events.len(), 0);
    let next = s.advance(&state, Some(&Outcome::Dismissed), limit);
    assert_eq!(next.acts, [Act::Open]);
}

#[test]
fn an_outcome_before_the_opening_moves_on_without_closing() {
    let state = FoundationState::Usable;
    let now = Instant::now();
    for opened in [false, true] {
        let mut s = script(TrialScenario::Cycle);
        s.poll(&state, false, None, now);
        let next = s.poll(&state, opened, Some(&Outcome::Dismissed), now);
        assert_eq!(next.acts, [Act::Open], "opened={opened}");
        let waiting = s.poll(&state, false, None, now + Duration::from_millis(200));
        assert_eq!(waiting.acts, [], "opened={opened}");
    }
}

#[test]
fn a_new_round_waits_for_its_own_opening() {
    let mut s = script(TrialScenario::Cycle);
    let state = FoundationState::Usable;
    let now = Instant::now();
    s.advance(&state, None, now);
    s.on_opened(now);
    let closed = now + Duration::from_millis(200);
    assert_eq!(s.advance(&state, None, closed).acts, [Act::Close]);
    let second = s.advance(&state, Some(&Outcome::Dismissed), closed);
    assert_eq!(second.acts, [Act::Open]);
    let waiting = s.advance(&state, None, closed + Duration::from_millis(200));
    assert_eq!(waiting.acts, []);
}

#[test]
fn an_opening_does_not_change_the_other_scenarios() {
    let state = FoundationState::Usable;
    let now = Instant::now();
    for scenario in [
        TrialScenario::Pick,
        TrialScenario::Probe,
        TrialScenario::Block,
    ] {
        let mut told = script(scenario);
        let mut untold = script(scenario);
        assert_eq!(
            told.advance(&state, None, now),
            untold.advance(&state, None, now),
            "{scenario:?}"
        );
        told.on_opened(now + Duration::from_secs(1));
        for waited in [1, 2, 29, 30] {
            let at = now + Duration::from_secs(waited);
            assert_eq!(
                told.advance(&state, None, at),
                untold.advance(&state, None, at),
                "{scenario:?} {waited} s"
            );
        }
    }
}

#[test]
fn unavailable_ends_every_scenario_after_one_open() {
    let reason = UnavailableReason::RuntimeMissing;
    let state = FoundationState::Unavailable(reason.clone());
    for scenario in [
        TrialScenario::Cycle,
        TrialScenario::Block,
        TrialScenario::Pick,
        TrialScenario::Probe,
    ] {
        let mut s = script(scenario);
        let now = Instant::now();
        let first = s.advance(&state, None, now);
        assert_eq!(
            first.acts.iter().filter(|a| **a == Act::Open).count(),
            1,
            "{scenario:?}"
        );
        let after = s.advance(&state, Some(&Outcome::Unavailable(reason.clone())), now);
        assert_eq!(after.acts, [], "{scenario:?}");
        assert_eq!(after.wake_at, None, "{scenario:?}");
        assert!(s.finished(), "{scenario:?}");
    }
}

#[test]
fn stopped_ends_the_cycle_at_once() {
    let mut s = script(TrialScenario::Cycle);
    let now = Instant::now();
    assert_eq!(
        s.advance(&FoundationState::Usable, None, now).acts,
        [Act::Open]
    );
    let after = s.advance(&FoundationState::Stopped, Some(&Outcome::Stopped), now);
    assert_eq!(after.acts, []);
    assert!(s.finished());
}

#[test]
fn block_opens_blocks_closes_blocks_in_order_between_the_marks() {
    let mut s = script(TrialScenario::Block);
    let now = Instant::now();
    let step = s.advance(&FoundationState::Usable, None, now);
    assert_eq!(
        step.acts,
        [
            Act::BlockBegin,
            Act::Open,
            Act::Block(BLOCK_FOR),
            Act::Close,
            Act::Block(BLOCK_FOR),
            Act::BlockEnd,
        ]
    );
    assert_eq!(BLOCK_FOR, Duration::from_millis(700));
    assert!(!s.finished());
    assert_eq!(s.advance(&FoundationState::Usable, None, now).acts, []);
    let after = s.advance(&FoundationState::Usable, Some(&Outcome::Dismissed), now);
    assert_eq!(after.acts, []);
    assert!(s.finished());
}

#[test]
fn pick_waits_for_the_answer_and_closes_after_thirty_seconds() {
    let mut s = script(TrialScenario::Pick);
    let now = Instant::now();
    let open = s.advance(&FoundationState::Usable, None, now);
    assert_eq!(open.acts, [Act::Open]);
    assert_eq!(open.wake_at, Some(now + Duration::from_secs(30)));
    let early = s.advance(
        &FoundationState::Usable,
        None,
        now + Duration::from_secs(29),
    );
    assert_eq!(early.acts, []);
    assert_eq!(early.wake_at, Some(now + Duration::from_secs(30)));
    let late = s.advance(
        &FoundationState::Usable,
        None,
        now + Duration::from_secs(30),
    );
    assert_eq!(late.acts, [Act::Close]);
    let after = s.advance(
        &FoundationState::Usable,
        Some(&Outcome::Selected(ItemId(1))),
        now + Duration::from_secs(30),
    );
    assert_eq!(after.acts, []);
    assert!(s.finished());
}

#[test]
fn the_description_has_one_item_with_a_fixed_id_and_label() {
    let PartDescription::Menu(menu) =
        description(TrialScenario::Pick, ScreenPoint { x: 0, y: 0 }, 0)
    else {
        panic!("expected Menu");
    };
    assert_eq!(menu.entries.len(), 1);
    let MenuEntry::Item(item) = &menu.entries[0] else {
        panic!("expected Item");
    };
    assert_eq!(item.id, ItemId(1));
    assert!(!item.label.text.is_empty());
    assert!(item.enabled && !item.checked);
}

#[test]
fn probe_opens_once_and_closes_after_thirty_seconds_like_pick() {
    let mut s = script(TrialScenario::Probe);
    let now = Instant::now();
    let open = s.advance(&FoundationState::Usable, None, now);
    assert_eq!(open.acts, [Act::Open]);
    assert_eq!(open.wake_at, Some(now + Duration::from_secs(30)));
    let late = s.advance(
        &FoundationState::Usable,
        None,
        now + Duration::from_secs(30),
    );
    assert_eq!(late.acts, [Act::Close]);
}

fn walk<'a>(entries: &'a [MenuEntry], out: &mut Vec<&'a MenuEntry>) {
    for entry in entries {
        out.push(entry);
        if let MenuEntry::Submenu(sub) = entry {
            walk(&sub.entries, out);
        }
    }
}

#[test]
fn the_probe_description_has_every_kind_of_the_vocabulary_with_distinct_ids() {
    let PartDescription::Menu(menu) =
        description(TrialScenario::Probe, ScreenPoint { x: 0, y: 0 }, 0)
    else {
        panic!("expected Menu");
    };
    let mut all = Vec::new();
    walk(&menu.entries, &mut all);
    let items: Vec<&MenuItemDescription> = all
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item(i) => Some(i),
            _ => None,
        })
        .collect();
    let subs: Vec<&SubmenuDescription> = all
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Submenu(s) => Some(s),
            _ => None,
        })
        .collect();
    assert!(items.iter().any(|i| i.enabled && !i.checked), "plain item");
    assert!(items.iter().any(|i| i.checked), "checked item");
    assert!(items.iter().any(|i| !i.enabled), "disabled item");
    assert!(
        subs.iter().any(|s| s.entries.is_empty() && !s.enabled),
        "disabled heading with no children"
    );
    assert!(
        subs.iter().any(|s| s.enabled && !s.entries.is_empty()),
        "submenu with children"
    );
    assert!(all.iter().any(|e| matches!(e, MenuEntry::Separator)));
    let has_key = items.iter().any(|i| i.label.access_key.is_some())
        || subs.iter().any(|s| s.label.access_key.is_some());
    assert!(has_key, "access key");
    let mut ids: Vec<u32> = items.iter().map(|i| i.id.0).collect();
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "ids are distinct");
}

#[test]
fn each_outcome_is_recorded_once_at_info() {
    for (outcome, kind) in [
        (Outcome::Selected(ItemId(1)), "selected"),
        (Outcome::Dismissed, "dismissed"),
        (
            Outcome::Failed {
                detail: "x".to_owned(),
            },
            "failed",
        ),
        (
            Outcome::Unavailable(UnavailableReason::RuntimeMissing),
            "unavailable",
        ),
        (Outcome::Stopped, "stopped"),
    ] {
        let ((), events) = capture(|| record_outcome(&outcome));
        assert_eq!(events.len(), 1, "{outcome:?}");
        assert_eq!(events[0].level, Level::INFO, "{outcome:?}");
        assert_eq!(
            events[0].field_str("event"),
            Some("reactor_trial_outcome"),
            "{outcome:?}"
        );
        assert_eq!(events[0].field_str("outcome"), Some(kind), "{outcome:?}");
    }
}

#[test]
fn only_a_selection_hands_the_held_foreground_back() {
    assert!(releases_foreground(&Outcome::Selected(ItemId(1))));
    for outcome in [
        Outcome::Dismissed,
        Outcome::Failed {
            detail: "x".to_string(),
        },
        Outcome::Unavailable(UnavailableReason::RuntimeMissing),
        Outcome::Stopped,
    ] {
        assert!(!releases_foreground(&outcome), "{outcome:?}");
    }
}

#[test]
fn selected_records_the_id_and_unavailable_records_the_reason() {
    let ((), events) = capture(|| record_outcome(&Outcome::Selected(ItemId(1))));
    assert_eq!(events[0].field("id"), Some("1"));
    let ((), events) =
        capture(|| record_outcome(&Outcome::Unavailable(UnavailableReason::RuntimeMissing)));
    assert_eq!(events[0].field("reason"), Some("RuntimeMissing"));
}

#[test]
fn info_shows_once_usable_and_again_after_the_gap() {
    let mut s = InfoScript::default();
    let now = Instant::now();
    assert_eq!(s.advance(&FoundationState::Starting, now), []);
    assert_eq!(
        s.advance(&FoundationState::Usable, now),
        [Show::VersionInfo]
    );
    assert_eq!(s.wake_at(), Some(now + INFO_SECOND_AFTER));
    assert_eq!(
        s.advance(
            &FoundationState::Usable,
            now + INFO_SECOND_AFTER - Duration::from_millis(1)
        ),
        []
    );
    assert!(!s.finished());
    assert_eq!(
        s.advance(&FoundationState::Usable, now + INFO_SECOND_AFTER),
        [Show::VersionInfo]
    );
    assert!(s.finished());
    assert_eq!(
        s.advance(&FoundationState::Usable, now + INFO_SECOND_AFTER * 5),
        []
    );
}

#[test]
fn readme_shows_version_info_then_readme_and_only_readme_after_the_gap() {
    let mut s = InfoScript {
        kind: InfoKind::Readme,
        ..InfoScript::default()
    };
    let now = Instant::now();
    assert_eq!(s.advance(&FoundationState::Starting, now), []);
    assert_eq!(
        s.advance(&FoundationState::Usable, now),
        [Show::VersionInfo, Show::Readme]
    );
    assert_eq!(
        s.advance(
            &FoundationState::Usable,
            now + INFO_SECOND_AFTER - Duration::from_millis(1)
        ),
        []
    );
    assert_eq!(
        s.advance(&FoundationState::Usable, now + INFO_SECOND_AFTER),
        [Show::Readme]
    );
    assert!(s.finished());
}

#[test]
fn info_finishes_without_showing_when_the_foundation_is_unavailable_or_stopped() {
    for kind in [InfoKind::Info, InfoKind::Readme] {
        for state in [
            FoundationState::Unavailable(UnavailableReason::RuntimeMissing),
            FoundationState::Stopped,
        ] {
            let mut s = InfoScript {
                kind,
                ..InfoScript::default()
            };
            let (shown, events) = capture(|| s.advance(&state, Instant::now()));
            assert_eq!(shown, [], "{state:?}");
            assert!(s.finished(), "{state:?}");
            assert_eq!(events.len(), 1, "{state:?}");
            assert_eq!(
                events[0].field_str("outcome"),
                Some("info_skipped"),
                "{state:?}"
            );
        }
    }
}

#[test]
fn info_stops_before_the_second_call_when_the_foundation_stops() {
    let mut s = InfoScript::default();
    let now = Instant::now();
    assert_eq!(
        s.advance(&FoundationState::Usable, now),
        [Show::VersionInfo]
    );
    assert_eq!(
        s.advance(&FoundationState::Stopped, now + INFO_SECOND_AFTER),
        []
    );
    assert!(s.finished());
}

#[test]
fn without_a_trial_nothing_is_added() {
    let mut world = World::new();
    install(&mut world, None);
    assert!(world.get_non_send::<TrialRun>().is_none());
}

#[test]
fn the_info_trial_adds_only_its_own_run() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(
        &mut world,
        Some(TrialSpec {
            scenario: TrialScenario::Info,
            point: ScreenPoint { x: 0, y: 0 },
        }),
    );
    assert_eq!(
        world.get_non_send::<InfoRun>().unwrap().0.kind,
        InfoKind::Info
    );
    assert!(world.get_non_send::<TrialRun>().is_none());
}

#[test]
fn the_readme_trial_adds_the_info_run_with_the_readme() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(
        &mut world,
        Some(TrialSpec {
            scenario: TrialScenario::Readme,
            point: ScreenPoint { x: 0, y: 0 },
        }),
    );
    assert_eq!(
        world.get_non_send::<InfoRun>().unwrap().0.kind,
        InfoKind::Readme
    );
    assert!(world.get_non_send::<TrialRun>().is_none());
}

#[test]
fn settings_shows_the_settings_window_once_usable_and_again_after_the_gap() {
    let mut s = InfoScript {
        kind: InfoKind::Settings,
        ..InfoScript::default()
    };
    let now = Instant::now();
    assert_eq!(s.advance(&FoundationState::Starting, now), []);
    assert_eq!(s.advance(&FoundationState::Usable, now), [Show::Settings]);
    assert_eq!(
        s.advance(
            &FoundationState::Usable,
            now + INFO_SECOND_AFTER - Duration::from_millis(1)
        ),
        []
    );
    assert_eq!(
        s.advance(&FoundationState::Usable, now + INFO_SECOND_AFTER),
        [Show::Settings]
    );
    assert!(s.finished());
}

#[test]
fn settings_only_records_when_the_foundation_is_unavailable_or_stopped() {
    for state in [
        FoundationState::Unavailable(UnavailableReason::RuntimeMissing),
        FoundationState::Stopped,
    ] {
        let mut s = InfoScript {
            kind: InfoKind::Settings,
            ..InfoScript::default()
        };
        let (shown, events) = capture(|| s.advance(&state, Instant::now()));
        assert_eq!(shown, [], "{state:?}");
        assert!(s.finished(), "{state:?}");
        assert_eq!(events.len(), 1, "{state:?}");
        assert_eq!(
            events[0].field_str("outcome"),
            Some("settings_skipped"),
            "{state:?}"
        );
    }
}

#[test]
fn the_settings_trial_adds_the_info_run_with_the_settings_window() {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(
        &mut world,
        Some(TrialSpec {
            scenario: TrialScenario::Settings,
            point: ScreenPoint { x: 0, y: 0 },
        }),
    );
    assert_eq!(
        world.get_non_send::<InfoRun>().unwrap().0.kind,
        InfoKind::Settings
    );
    assert!(world.get_non_send::<TrialRun>().is_none());
}

fn tooltip_text(scenario: TrialScenario, round: usize) -> String {
    match description(scenario, ScreenPoint { x: -100, y: 50 }, round) {
        PartDescription::Tooltip(tip) => tip.text,
        PartDescription::Menu(_) => panic!("expected Tooltip"),
    }
}

#[test]
fn tooltip_shows_each_of_the_four_texts_for_seventy_seconds_in_order() {
    let mut s = script(TrialScenario::Tooltip);
    let state = FoundationState::Usable;
    let mut now = Instant::now();
    let mut texts = Vec::new();
    let mut step = s.advance(&state, None, now);
    while !s.finished() {
        assert_eq!(step.acts, [Act::Open]);
        texts.push(tooltip_text(TrialScenario::Tooltip, s.rounds));
        assert!(s.on_opened(now));
        let early = s.advance(&state, None, now + Duration::from_secs(69));
        assert_eq!(early.acts, []);
        now += Duration::from_secs(70);
        assert_eq!(s.advance(&state, None, now).acts, [Act::Close]);
        step = s.advance(&state, Some(&Outcome::Dismissed), now);
    }
    assert_eq!(texts.len(), 4);
    assert_eq!(texts[0].lines().count(), 1);
    assert_eq!(texts[1].lines().count(), 3);
    assert!(texts[2].len() >= 200 && !texts[2].contains(char::is_whitespace));
    assert!(texts[3].lines().count() >= 200);
}

#[test]
fn tooltip_cycle_rests_five_seconds_then_shows_the_short_text_twenty_times_with_a_rest_between() {
    let mut s = script(TrialScenario::TooltipCycle);
    let state = FoundationState::Usable;
    let mut now = Instant::now();
    let starting = s.advance(&FoundationState::Starting, None, now);
    assert_eq!(starting, Step::default());
    now += Duration::from_secs(1);
    let lead = now + Duration::from_secs(5);
    let rest = s.advance(&state, None, now);
    assert_eq!((rest.acts, rest.wake_at), (vec![], Some(lead)));
    let early = s.advance(&state, None, lead - Duration::from_millis(1));
    assert_eq!((early.acts, early.wake_at), (vec![], Some(lead)));
    now = lead;
    let mut step = s.advance(&state, None, now);
    let mut opens = 0;
    loop {
        assert_eq!(step.acts, [Act::Open]);
        assert_eq!(
            tooltip_text(TrialScenario::TooltipCycle, s.rounds),
            tooltip_text(TrialScenario::Tooltip, 0)
        );
        opens += 1;
        s.on_opened(now);
        now += Duration::from_secs(2);
        assert_eq!(s.advance(&state, None, now).acts, [Act::Close]);
        let rest = s.advance(&state, Some(&Outcome::Dismissed), now);
        assert_eq!(rest.acts, []);
        if s.finished() {
            break;
        }
        let next = now + Duration::from_secs(2);
        assert_eq!(rest.wake_at, Some(next));
        let early = s.advance(&state, None, next - Duration::from_millis(1));
        assert_eq!((early.acts, early.wake_at), (vec![], Some(next)));
        now = next;
        step = s.advance(&state, None, now);
    }
    assert_eq!(opens, 20);
}

#[test]
fn tooltip_cycle_opens_at_once_when_the_foundation_is_unavailable() {
    let mut s = script(TrialScenario::TooltipCycle);
    let state = FoundationState::Unavailable(UnavailableReason::RuntimeMissing);
    assert_eq!(s.advance(&state, None, Instant::now()).acts, [Act::Open]);
}

#[test]
fn a_request_is_recorded_once_at_info_with_its_round() {
    let ((), events) = capture(|| record_requested(3));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, Level::INFO);
    assert_eq!(
        events[0].field_str("event"),
        Some("reactor_trial_requested")
    );
    assert_eq!(events[0].field("round"), Some("3"));
}

#[test]
fn an_opening_is_told_once_per_round() {
    let mut s = script(TrialScenario::Tooltip);
    let now = Instant::now();
    assert!(!s.on_opened(now));
    s.advance(&FoundationState::Usable, None, now);
    assert!(s.on_opened(now));
    assert!(!s.on_opened(now));
}

#[test]
fn the_tooltip_avoids_a_square_around_the_point() {
    let at = ScreenPoint { x: -100, y: 50 };
    let PartDescription::Tooltip(tip) = description(TrialScenario::Tooltip, at, 0) else {
        panic!("expected Tooltip");
    };
    assert_eq!(
        tip.avoid,
        ScreenRect {
            left: -116,
            top: 34,
            right: -84,
            bottom: 66
        }
    );
}
