use std::path::{Path, PathBuf};

use areka_sylphya::persist::withhold::WithholdGuard;
use areka_sylphya::store::MemBackend;
use areka_sylphya::{
    AskerId, ScopeRoots, SylphyaInit, SylphyaParts, WriteFailed, WriteOutcome, spawn_sylphya,
};
use log_capture_kit::{CapturedEvent, ExpectField, capture};
use tracing::Level;

use super::*;
use crate::seat::{GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::put_seat_state;
use crate::test_support::ensure_first_seat;

const KEY: &str = "areka.window.raiseontalk";

fn read(value: Option<&str>) -> (bool, Vec<CapturedEvent>) {
    let entries: Vec<_> = value
        .map(|v| (PersistKey::RaiseOnTalk, v.to_string()))
        .into_iter()
        .collect();
    capture(|| raise_on_talk_from_entries(&entries, "G"))
}

fn at(events: &[CapturedEvent], level: Level) -> Vec<&CapturedEvent> {
    events.iter().filter(|e| e.level == level).collect()
}

fn store_at(ghost_root: &str) -> SylphyaParts {
    spawn_sylphya(SylphyaInit::new(
        ScopeRoots {
            ghost: Some(PathBuf::from(ghost_root)),
            ..ScopeRoots::default()
        },
        MemBackend::new(),
    ))
}

fn kvs_of(parts: &SylphyaParts) -> Kvs {
    parts.reader.kvs(AskerId::new("ghost/a"))
}

#[test]
fn absent_true_and_false_are_read_without_warning() {
    for (value, expected) in [(None, true), (Some("true"), true), (Some("false"), false)] {
        let (got, events) = read(value);
        assert_eq!(got, expected, "{value:?}");
        assert!(at(&events, Level::WARN).is_empty(), "{value:?}: {events:?}");
    }
}

#[test]
fn an_unreadable_value_is_on_with_one_warning() {
    for value in ["False", "0", "", "false "] {
        let (got, events) = read(Some(value));
        assert!(got, "{value:?}");
        let warns = at(&events, Level::WARN);
        assert_eq!(warns.len(), 1, "{value:?}: {events:?}");
        assert_eq!(warns[0].field_str("event"), Some("raise_on_talk_unusable"));
        assert_eq!(warns[0].field_str("ghost"), Some("G"));
        assert_eq!(warns[0].expect_field("value"), format!("{value:?}"));
    }
}

#[test]
fn a_seat_without_the_setting_is_on_with_one_error() {
    let mut world = World::new();
    let names = GhostSeatNames {
        name: "G".to_string(),
        sakura_name: String::new(),
    };
    let (seat, _) = GhostSeatIndex::allocate(&mut world, names);

    let (got, events) = capture(|| seat_raise_on_talk(&world, seat));

    assert!(got.is_on());
    let errors = at(&events, Level::ERROR);
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0].field_str("event"), Some("raise_on_talk_missing"));
    assert_eq!(errors[0].expect_field("seat"), seat.get().to_string());
    assert_eq!(errors[0].field_str("ghost"), Some("G"));
}

#[test]
fn the_test_seat_builder_puts_the_setting_without_error() {
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);

    let (got, events) = capture(|| seat_raise_on_talk(&world, seat));

    assert!(got.is_on());
    assert!(at(&events, Level::ERROR).is_empty(), "{events:?}");
}

#[test]
fn a_written_value_lands_in_the_ghost_layer_and_changes_only_that_seat() {
    let parts = store_at("/raise-on-talk-written");
    let kvs = kvs_of(&parts);
    let mut world = World::new();
    let [a, b] = ["A", "B"].map(|name| {
        let names = GhostSeatNames {
            name: name.to_string(),
            sakura_name: String::new(),
        };
        let (seat, _) = GhostSeatIndex::allocate(&mut world, names);
        put_seat_state(&mut world, seat, RaiseOnTalkSetting::new(true));
        seat
    });
    let setting = seat_raise_on_talk(&world, a);

    for on in [false, true, false] {
        assert_eq!(
            write_raise_on_talk(&kvs, &setting, on),
            WriteOutcome::Written
        );
        assert_eq!(
            kvs.get_in(PersistScope::Ghost, KEY),
            Some(on.to_string()),
            "ゴーストの層に書く"
        );
        assert_eq!(seat_raise_on_talk(&world, a).is_on(), on);
        assert!(seat_raise_on_talk(&world, b).is_on(), "別の席は変わらない");
    }
}

#[test]
fn a_failed_write_keeps_the_value() {
    let parts = store_at("/raise-on-talk-failed");
    let kvs = kvs_of(&parts);
    parts.publisher.close();
    parts.handle.join().expect("join");
    let setting = RaiseOnTalkSetting::new(true);

    assert_eq!(
        write_raise_on_talk(&kvs, &setting, false),
        WriteOutcome::Failed(WriteFailed::Stopped)
    );
    assert!(setting.is_on());
}

#[test]
fn a_withheld_write_keeps_the_value() {
    let root = "/raise-on-talk-withheld";
    let parts = store_at(root);
    let kvs = kvs_of(&parts);
    let _guard = WithholdGuard::under(Path::new(root));
    let setting = RaiseOnTalkSetting::new(false);

    assert_eq!(
        write_raise_on_talk(&kvs, &setting, true),
        WriteOutcome::Withheld
    );
    assert!(!setting.is_on());
}
