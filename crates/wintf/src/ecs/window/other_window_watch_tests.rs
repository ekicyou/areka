//! 知らせの絞り込みと登録の差分を、実の窓も登録も使わずに確かめる。

use super::*;

const DESKTOP: WindowId = WindowId(1);
const WATCHED: WindowId = WindowId(10);
const OTHER: WindowId = WindowId(20);

const OBJID_CARET: i32 = -8;
const OBJID_CURSOR: i32 = -9;

const LISTED: [i32; 5] = [
    EVENT_OBJECT_SHOW,
    EVENT_OBJECT_HIDE,
    EVENT_OBJECT_NAMECHANGE,
    EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_UNCLOAKED,
];
const WATCHED_ONLY: [i32; 4] = [
    EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MINIMIZEEND,
];

fn plan(foreground: bool, any_window: bool, windows: &[WindowId]) -> WatchPlan {
    WatchPlan {
        foreground,
        any_window,
        windows: windows.to_vec(),
    }
}

/// 窓そのものの知らせ。
fn window_event(event: i32, hwnd: WindowId, is_top_level: bool, plan: &WatchPlan) -> bool {
    is_relevant(
        event as u32,
        hwnd,
        OBJID_WINDOW,
        CHILDID_SELF,
        is_top_level,
        DESKTOP,
        plan,
    )
}

fn reg(event_min: i32, event_max: i32, thread: u32) -> Registration {
    Registration {
        event_min: event_min as u32,
        event_max: event_max as u32,
        thread,
    }
}

fn on_thread(thread: u32) -> [Registration; 4] {
    [
        reg(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, thread),
        reg(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, thread),
        reg(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            thread,
        ),
        reg(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, thread),
    ]
}

#[test]
fn caret_pointer_and_child_parts_are_dropped() {
    let plan = plan(true, true, &[WATCHED]);
    for event in LISTED.into_iter().chain(WATCHED_ONLY) {
        assert!(window_event(event, WATCHED, true, &plan), "0x{event:X}");
        for (object, child) in [
            (OBJID_CARET, CHILDID_SELF),
            (OBJID_CURSOR, CHILDID_SELF),
            (OBJID_CLIENT, CHILDID_SELF),
            (OBJID_WINDOW, 1),
        ] {
            assert!(
                !is_relevant(event as u32, WATCHED, object, child, true, DESKTOP, &plan),
                "0x{event:X} object={object} child={child}"
            );
        }
    }
}

#[test]
fn foreground_change_passes_for_any_window() {
    assert!(window_event(
        EVENT_SYSTEM_FOREGROUND,
        OTHER,
        false,
        &plan(true, false, &[WATCHED])
    ));
}

#[test]
fn move_destroy_and_minimize_pass_only_for_watched_windows() {
    for any_window in [false, true] {
        let plan = plan(true, any_window, &[WATCHED]);
        for event in WATCHED_ONLY {
            assert!(window_event(event, WATCHED, true, &plan), "0x{event:X}");
            assert!(!window_event(event, OTHER, true, &plan), "0x{event:X}");
        }
    }
}

#[test]
fn window_list_events_pass_for_watched_windows_and_for_top_level_windows_while_listing() {
    let listing = plan(true, true, &[WATCHED]);
    let watching = plan(true, false, &[WATCHED]);
    for event in LISTED {
        assert!(window_event(event, OTHER, true, &listing), "0x{event:X}");
        assert!(!window_event(event, OTHER, false, &listing), "0x{event:X}");
        assert!(!window_event(event, OTHER, true, &watching), "0x{event:X}");
        assert!(window_event(event, WATCHED, true, &watching), "0x{event:X}");
        assert!(window_event(event, WATCHED, false, &listing), "0x{event:X}");
    }
}

#[test]
fn reorder_passes_only_as_the_client_of_the_desktop() {
    let plan = plan(true, true, &[WATCHED]);
    let reorder = |hwnd, object, child| {
        is_relevant(
            EVENT_OBJECT_REORDER as u32,
            hwnd,
            object,
            child,
            true,
            DESKTOP,
            &plan,
        )
    };
    assert!(reorder(DESKTOP, OBJID_CLIENT, CHILDID_SELF));
    assert!(reorder(DESKTOP, OBJID_CLIENT, 7));
    assert!(!reorder(DESKTOP, OBJID_WINDOW, CHILDID_SELF));
    assert!(!reorder(WATCHED, OBJID_CLIENT, CHILDID_SELF));
    assert!(!reorder(WATCHED, OBJID_WINDOW, CHILDID_SELF));
}

#[test]
fn events_outside_the_table_are_dropped() {
    const EVENT_OBJECT_FOCUS: i32 = 0x8005;
    assert!(!window_event(
        EVENT_OBJECT_FOCUS,
        WATCHED,
        true,
        &plan(true, true, &[WATCHED])
    ));
}

#[test]
fn empty_plan_needs_no_registration() {
    assert_eq!(registrations(&WatchPlan::default(), &[]), BTreeSet::new());
}

#[test]
fn each_part_of_the_plan_adds_its_own_registrations() {
    assert_eq!(
        registrations(&plan(true, false, &[]), &[]),
        BTreeSet::from([
            reg(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
            reg(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, 0),
        ])
    );
    assert_eq!(
        registrations(&plan(false, true, &[]), &[]),
        BTreeSet::from([
            reg(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, 0),
            reg(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, 0),
            reg(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, 0),
        ])
    );
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED]), &[5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn windows_on_one_thread_share_registrations() {
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED, OTHER]), &[5, 5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn a_vanished_window_is_skipped_and_never_widens_to_every_thread() {
    assert_eq!(
        registrations(&plan(false, false, &[WATCHED, OTHER]), &[0, 5]),
        BTreeSet::from(on_thread(5))
    );
}

#[test]
fn replacing_one_window_changes_only_its_registrations() {
    let before = registrations(&plan(true, true, &[WATCHED, OTHER]), &[5, 6]);
    let after = registrations(&plan(true, true, &[WATCHED, WindowId(30)]), &[5, 7]);
    let (added, removed) = changes(&before, &after);
    assert_eq!(BTreeSet::from_iter(added), BTreeSet::from(on_thread(7)));
    assert_eq!(BTreeSet::from_iter(removed), BTreeSet::from(on_thread(6)));
    assert_eq!(changes(&after, &after), (vec![], vec![]));
}

#[test]
fn replacing_one_window_on_a_shared_thread_keeps_that_thread() {
    let before = registrations(&plan(true, true, &[WATCHED, OTHER]), &[5, 5]);
    let after = registrations(&plan(true, true, &[WATCHED, WindowId(30)]), &[5, 7]);
    let (added, removed) = changes(&before, &after);
    assert_eq!(BTreeSet::from_iter(added), BTreeSet::from(on_thread(7)));
    assert_eq!(removed, vec![]);
}

#[test]
fn emptying_the_plan_removes_every_registration() {
    let before = registrations(&plan(true, true, &[WATCHED]), &[5]);
    assert_eq!(before.len(), 9);
    assert_eq!(
        changes(&before, &BTreeSet::new()),
        (vec![], before.iter().copied().collect())
    );
}
