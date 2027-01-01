//! 「スタートメニューに登録」枠の決定論テスト。ショートカットは `target\` の下のフォルダにだけ書く。

use std::sync::mpsc;

use areka_placement::seat::GhostSeatId;
use areka_session::readonly::ReadOnlyRun;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::menu::{staged_menu, wire_menu};
use crate::start_menu::{LinkChange, LinkState, StartMenuLink};

fn ctx() -> MenuContext {
    MenuContext {
        seat: GhostSeatId::FIRST,
        scope: 0,
    }
}

/// `tmp` の下のプログラムのフォルダと、`exe` という相対パスの実行ファイル。
fn link_in(tmp: &TempPath, exe: &str) -> StartMenuLink {
    let (programs, exe) = (tmp.child("Programs"), tmp.child(exe));
    std::fs::create_dir_all(&programs).unwrap();
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"").unwrap();
    StartMenuLink { programs, exe }
}

fn world_with(link: &StartMenuLink) -> World {
    let mut world = World::new();
    world.insert_resource(link.clone());
    world
}

/// メニューを開いたときの（チェック・選べるか）。
fn shown(world: &World) -> (Option<bool>, bool) {
    let item = start_menu_item(world, &ctx());
    (item.checked, item.enabled)
}

fn choose(world: &mut World, item: &MenuItem) {
    let ItemBody::Action(action) = &item.body else {
        panic!("葉のはず");
    };
    action(world, &ctx());
}

/// 開いて選ぶ。
fn open_and_choose(world: &mut World) {
    let item = start_menu_item(world, &ctx());
    choose(world, &item);
}

/// 記録がちょうど 1 件で、水準と `event` が合うことを確かめて返す。
fn only<'a>(events: &'a [CapturedEvent], level: Level, event: &str) -> &'a CapturedEvent {
    let [one] = events else {
        panic!("1 件のはず: {events:?}");
    };
    assert_eq!((one.level, one.field_str("event")), (level, Some(event)));
    one
}

fn assert_path(event: &CapturedEvent, link: &StartMenuLink) {
    assert_eq!(
        event.field("path"),
        Some(link.path().display().to_string().as_str())
    );
}

fn assert_has_error(event: &CapturedEvent) {
    assert!(event.field("error").is_some_and(|e| !e.is_empty()));
}

#[test]
fn choosing_registers_and_unregisters_and_the_check_follows_the_link() {
    let tmp = TempPath::under_target("start-menu-item");
    let link = link_in(&tmp, "areka.exe");
    let mut world = world_with(&link);
    let item = start_menu_item(&world, &ctx());
    assert_eq!(
        (item.label.as_str(), item.caption_resource),
        ("スタートメニューに登録", None)
    );
    assert_eq!(shown(&world), (Some(false), true));

    open_and_choose(&mut world);
    assert_eq!(link.state().unwrap(), LinkState::Ours);
    assert_eq!(shown(&world), (Some(true), true));

    open_and_choose(&mut world);
    assert_eq!(link.state().unwrap(), LinkState::Absent);
    assert_eq!(shown(&world), (Some(false), true));
}

#[test]
fn a_link_to_another_areka_is_unchecked_until_chosen() {
    let tmp = TempPath::under_target("start-menu-item-moved");
    link_in(&tmp, r"old\areka.exe").choose(false).unwrap();
    let link = link_in(&tmp, "areka.exe");
    let mut world = world_with(&link);
    assert_eq!(shown(&world), (Some(false), true));

    open_and_choose(&mut world);
    assert_eq!(shown(&world), (Some(true), true));
}

#[test]
fn only_the_zip_edition_registers_the_frame() {
    let frames = |is_msix| {
        let mut world = World::new();
        world.init_resource::<bevy_ecs::schedule::Schedules>();
        wire_menu(&mut world, mpsc::channel().0);
        register(&mut world, is_msix);
        staged_menu(&world).registry.registered_frames()
    };
    assert!(frames(false).contains(&Frame::StartMenu));
    assert!(!frames(true).contains(&Frame::StartMenu));
}

#[test]
fn a_readonly_run_greys_the_item_but_keeps_the_check() {
    let tmp = TempPath::under_target("start-menu-item-readonly");
    let link = link_in(&tmp, "areka.exe");
    let mut world = world_with(&link);
    world.insert_resource(ReadOnlyRun);
    assert_eq!(shown(&world), (Some(false), false));

    link.choose(false).unwrap();
    assert_eq!(shown(&world), (Some(true), false));
}

#[test]
fn without_the_places_the_item_is_grey_unchecked_and_silent() {
    let (shown, events) = capture(|| shown(&World::new()));
    assert_eq!(shown, (Some(false), false));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn each_finished_choice_leaves_one_info() {
    let tmp = TempPath::under_target("start-menu-item-changed");
    let link = link_in(&tmp, "areka.exe");
    let mut world = world_with(&link);
    let unchecked = start_menu_item(&world, &ctx());
    link.choose(false).unwrap();
    let checked = start_menu_item(&world, &ctx());

    for (item, change) in [
        (&unchecked, LinkChange::AlreadyRegistered),
        (&checked, LinkChange::Removed),
        (&checked, LinkChange::AlreadyGone),
        (&unchecked, LinkChange::Registered),
    ] {
        let ((), events) = capture(|| choose(&mut world, item));
        let event = only(&events, Level::INFO, "start_menu_changed");
        assert_eq!(event.field("change"), Some(format!("{change:?}").as_str()));
        assert_path(event, &link);
    }
}

#[test]
fn a_refused_choice_leaves_one_error_named_by_the_shown_check() {
    let tmp = TempPath::under_target("start-menu-item-failed");
    let link = link_in(&tmp, "areka.exe");
    let mut world = world_with(&link);
    let unchecked = start_menu_item(&world, &ctx());
    link.choose(false).unwrap();
    let checked = start_menu_item(&world, &ctx());
    link.choose(true).unwrap();
    link_in(&tmp, "other.exe").choose(false).unwrap();
    let before = std::fs::read(link.path()).unwrap();

    for (item, operation) in [(&unchecked, "register"), (&checked, "unregister")] {
        let ((), events) = capture(|| choose(&mut world, item));
        let event = only(&events, Level::ERROR, "start_menu_failed");
        assert_eq!(event.field_str("operation"), Some(operation));
        assert_path(event, &link);
        assert_has_error(event);
    }
    assert_eq!(std::fs::read(link.path()).unwrap(), before);
}

#[test]
fn an_unreadable_link_warns_once_and_stays_selectable_without_a_check() {
    let tmp = TempPath::under_target("start-menu-item-unreadable");
    let link = link_in(&tmp, "areka.exe");
    std::fs::write(link.path(), b"not a shortcut").unwrap();
    let world = world_with(&link);

    let (shown, events) = capture(|| shown(&world));
    assert_eq!(shown, (Some(false), true));
    let event = only(&events, Level::WARN, "start_menu_unreadable");
    assert_path(event, &link);
    assert_has_error(event);
}

#[test]
fn unregistering_a_link_that_vanished_after_opening_does_not_recreate_it() {
    let tmp = TempPath::under_target("start-menu-item-vanished");
    let link = link_in(&tmp, "areka.exe");
    link.choose(false).unwrap();
    let mut world = world_with(&link);
    let item = start_menu_item(&world, &ctx());
    assert_eq!(item.checked, Some(true));
    std::fs::remove_file(link.path()).unwrap();

    choose(&mut world, &item);
    assert!(!link.path().exists());
}
