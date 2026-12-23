use std::sync::mpsc::channel;

use super::*;
use crate::menu::plan::{self, PlanEntry};
use crate::menu::{Frame, ItemBody, MenuAction, MenuContext, MenuItem, captions};
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_placement::seat::GhostSeatId;
use areka_reactor::{RuntimeVersion, StartFailure};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use tracing::Level;

#[test]
fn starting_and_usable_open_the_window() {
    assert_eq!(
        decide(Some(&FoundationState::Starting)),
        ReactorWindowStep::Show
    );
    assert_eq!(
        decide(Some(&FoundationState::Usable)),
        ReactorWindowStep::Show
    );
}

#[test]
fn missing_or_old_runtime_opens_the_runtime_guide() {
    for reason in [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 5, 0, 0]),
        },
    ] {
        let state = FoundationState::Unavailable(reason.clone());
        assert_eq!(decide(Some(&state)), ReactorWindowStep::Guide(reason));
    }
}

#[test]
fn start_failure_and_ended_run_only_record() {
    for reason in [
        UnavailableReason::StartFailed(StartFailure::NotificationAreaMissing),
        UnavailableReason::EndedWhileRunning,
    ] {
        let state = FoundationState::Unavailable(reason.clone());
        assert_eq!(
            decide(Some(&state)),
            ReactorWindowStep::Skip(SkipReason::Unavailable(reason))
        );
    }
}

#[test]
fn stopped_and_missing_desk_only_record() {
    assert_eq!(
        decide(Some(&FoundationState::Stopped)),
        ReactorWindowStep::Skip(SkipReason::Stopped)
    );
    assert_eq!(
        decide(None),
        ReactorWindowStep::Skip(SkipReason::NoReactorDesk)
    );
}

#[test]
fn choosing_without_the_reactor_desk_warns_and_opens_nothing() {
    let mut world = World::new();
    let ((), events) = capture(|| show_version_info(&mut world));
    let requested: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("version_info_requested"))
        .collect();
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].level, Level::INFO);
    let skipped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("version_info_unavailable"))
        .collect();
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].level, Level::WARN);
    assert_eq!(skipped[0].field("reason"), Some("NoReactorDesk"));
}

fn ctx(scope: u32) -> MenuContext {
    MenuContext {
        seat: GhostSeatId::FIRST,
        scope,
    }
}

fn children_of(item: MenuItem) -> Vec<MenuItem> {
    match item.body {
        ItemBody::Submenu(children) => children,
        ItemBody::Action(_) => panic!("「情報」はサブメニュー"),
    }
}

fn action_of(item: MenuItem) -> MenuAction {
    match item.body {
        ItemBody::Action(action) => action,
        ItemBody::Submenu(_) => panic!("子は動作を持つ葉"),
    }
}

/// 見出し・子の（名前, リソース名, 有効）を上から並べる。
fn shape(item: MenuItem) -> Vec<(String, Option<&'static str>, bool)> {
    let head = (item.label.clone(), item.caption_resource, item.enabled);
    std::iter::once(head)
        .chain(
            children_of(item)
                .into_iter()
                .map(|c| (c.label, c.caption_resource, c.enabled)),
        )
        .collect()
}

fn world_with_readme_file() -> (World, TempPath) {
    let mut world = World::new();
    let dir = TempPath::new("menu-info-readme");
    let path = dir.child("readme.txt");
    std::fs::write(&path, "readme").expect("説明書を置く");
    let (_tx, requests) = channel::<areka_session::readme::ReadmeRequest>();
    areka_session::readme::wire_readme(&mut world, vec![path], requests);
    areka_session::readme::bind_pending_readme(&mut world, GhostSeatId::FIRST);
    (world, dir)
}

#[test]
fn info_lists_readme_then_version_info_and_its_heading_is_always_selectable() {
    let (world, _dir) = world_with_readme_file();
    assert_eq!(
        shape(info_item(&world, &ctx(0))),
        [
            ("情報".to_string(), Some("inforootbutton.caption"), true),
            ("説明書".to_string(), Some("readmebutton.caption"), true),
            (
                "バージョン情報".to_string(),
                Some("firststaffbutton.caption"),
                true
            ),
        ]
    );
}

#[test]
fn without_a_readme_only_the_readme_child_is_grey() {
    let world = World::new();
    let enabled: Vec<bool> = shape(info_item(&world, &ctx(0)))
        .into_iter()
        .map(|(_, _, enabled)| enabled)
        .collect();
    assert_eq!(enabled, [true, false, true]);
}

#[test]
fn scope_zero_and_one_give_the_same_contents() {
    let (with_readme, _dir) = world_with_readme_file();
    for world in [World::new(), with_readme] {
        assert_eq!(
            shape(info_item(&world, &ctx(0))),
            shape(info_item(&world, &ctx(1)))
        );
    }
}

#[test]
fn the_readme_child_routes_to_the_readme_opener() {
    let mut world = World::new();
    let action = action_of(children_of(info_item(&world, &ctx(0))).remove(0));
    let ((), events) = capture(|| action(&mut world, &ctx(0)));
    assert!(
        events.iter().any(|e| {
            e.field_str("event") == Some("readme_window_requested")
                && e.field_str("tag") == Some(readme::MENU_TAG)
        }),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| e.field_str("event") == Some("readme_open_no_wiring")),
        "{events:?}"
    );
}

#[test]
fn the_version_info_child_runs_show_version_info() {
    let mut world = World::new();
    let action = action_of(children_of(info_item(&world, &ctx(0))).remove(1));
    let ((), events) = capture(|| action(&mut world, &ctx(0)));
    assert!(
        events
            .iter()
            .any(|e| e.field_str("event") == Some("version_info_requested")),
        "{events:?}"
    );
}

/// 見出しと子の名前は、値なら値（`&` は素通し）・空と失敗なら既定名で決まる。
#[test]
fn captions_come_from_value_empty_or_failure_with_ampersand_passed_through() {
    let world = World::new();
    let reply = vec![
        (
            ResourceId::Fixed("inforootbutton.caption"),
            ResourceOutcome::Value("情報(&I)".to_string()),
        ),
        (
            ResourceId::Fixed("readmebutton.caption"),
            ResourceOutcome::Value(String::new()),
        ),
        (
            ResourceId::Fixed("firststaffbutton.caption"),
            ResourceOutcome::Failed("broken".to_string()),
        ),
    ];
    let interpreted = captions::interpret(Ok(reply), None, 0);
    let plan = plan::build(
        vec![(Frame::Info, info_item(&world, &ctx(0)))],
        &interpreted.captions,
    );
    assert_eq!(
        plan.entries,
        [PlanEntry::Submenu {
            icon: Some(icons::of_frame(Frame::Info)),
            label: "情報(&I)".to_string(),
            enabled: true,
            children: vec![
                PlanEntry::Item {
                    icon: Some(MenuIcon::Glyph(icons::README)),
                    id: 1,
                    label: "説明書".to_string(),
                    enabled: false,
                    checked: false,
                },
                PlanEntry::Item {
                    icon: Some(MenuIcon::Glyph(icons::VERSION_INFO)),
                    id: 2,
                    label: "バージョン情報".to_string(),
                    enabled: true,
                    checked: false,
                },
            ],
        }]
    );

    let reply = vec![
        (
            ResourceId::Fixed("readmebutton.caption"),
            ResourceOutcome::Value("取扱説明書(&R)".to_string()),
        ),
        (
            ResourceId::Fixed("firststaffbutton.caption"),
            ResourceOutcome::Value("版(&V)".to_string()),
        ),
    ];
    let interpreted = captions::interpret(Ok(reply), None, 0);
    let plan = plan::build(
        vec![(Frame::Info, info_item(&world, &ctx(0)))],
        &interpreted.captions,
    );
    let PlanEntry::Submenu {
        label, children, ..
    } = &plan.entries[0]
    else {
        panic!("「情報」はサブメニュー: {:?}", plan.entries);
    };
    assert_eq!(label, "情報");
    let labels: Vec<&str> = children
        .iter()
        .map(|c| match c {
            PlanEntry::Item { label, .. } => label.as_str(),
            other => panic!("子は葉: {other:?}"),
        })
        .collect();
    assert_eq!(labels, ["取扱説明書(&R)", "版(&V)"]);
}
