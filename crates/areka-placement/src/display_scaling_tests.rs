use std::path::PathBuf;

use areka_ghost::sylphya_wiring::profile_areka_root;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistScope, ScopeRoots, save_scope};
use log_capture_kit::{ExpectField, capture};

use super::*;
use crate::persist::load_restored_state;
use crate::seat::GhostSeatNames;
use crate::source::GhostTitles;
use crate::source::tests::{unique_temp_dir, write_minimal_ghost_descript};
use crate::test_support::{ensure_first_seat, kv};

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の内の％")
}

/// scope 1 にだけ連動の強制があるシェル。
fn forced_on_kero() -> BalloonSyncScale {
    read_balloon_syncscale(&kv(&[]), &kv(&[("kero.balloon.syncscale", "true")]))
}

fn scaling(balloon_sync: bool, forced: BalloonSyncScale) -> DisplayScaling {
    DisplayScaling {
        shell: zoom(200),
        balloon_sync,
        forced,
    }
}

fn source(ghost_kv: &[(&str, &str)], shell_kv: &[(&str, &str)]) -> DescriptSource {
    DescriptSource {
        ghost_kv: kv(ghost_kv),
        shell_kv: kv(shell_kv),
        shell_dir: PathBuf::new(),
        titles: GhostTitles::from_scope_titles([]),
    }
}

#[test]
fn default_is_full_zoom_with_balloon_sync_and_no_forced_scope() {
    let d = DisplayScaling::default();
    assert_eq!(d.shell, DisplayZoom::FULL);
    assert!(d.balloon_sync);
    assert_eq!(d.forced, BalloonSyncScale::default());
}

#[test]
fn sync_on_without_forced_gives_balloon_the_shell_zoom() {
    let s = scaling(true, BalloonSyncScale::default());
    for scope in [0, 1, 2] {
        assert_eq!(
            s.zooms(scope),
            ScopeZooms {
                shell: zoom(200),
                balloon: zoom(200)
            }
        );
    }
}

#[test]
fn sync_on_with_forced_gives_every_balloon_the_shell_zoom() {
    let s = scaling(true, forced_on_kero());
    assert_eq!(s.zooms(0).balloon, zoom(200));
    assert_eq!(s.zooms(1).balloon, zoom(200));
}

#[test]
fn sync_off_without_forced_keeps_balloons_at_full() {
    let s = scaling(false, BalloonSyncScale::default());
    for scope in [0, 1, 2] {
        assert_eq!(
            s.zooms(scope),
            ScopeZooms {
                shell: zoom(200),
                balloon: DisplayZoom::FULL
            }
        );
    }
}

#[test]
fn sync_off_with_forced_zooms_only_the_forced_scope_balloon() {
    let s = scaling(false, forced_on_kero());
    assert_eq!(s.zooms(0).balloon, DisplayZoom::FULL);
    assert_eq!(s.zooms(1).balloon, zoom(200));
    assert_eq!(s.zooms(0).shell, zoom(200));
    assert_eq!(s.zooms(1).shell, zoom(200));
}

#[test]
fn parse_zoom_accepts_range_ends() {
    assert_eq!(parse_zoom("25"), Some(zoom(25)));
    assert_eq!(parse_zoom("400"), Some(zoom(400)));
    assert_eq!(parse_zoom("100"), Some(zoom(100)));
}

#[test]
fn parse_zoom_refuses_out_of_range() {
    assert_eq!(parse_zoom("24"), None);
    assert_eq!(parse_zoom("401"), None);
}

#[test]
fn parse_zoom_refuses_empty() {
    assert_eq!(parse_zoom(""), None);
}

#[test]
fn parse_zoom_refuses_leading_zero() {
    assert_eq!(parse_zoom("0100"), None);
    assert_eq!(parse_zoom("050"), None);
}

#[test]
fn parse_zoom_refuses_sign() {
    assert_eq!(parse_zoom("+100"), None);
    assert_eq!(parse_zoom("-100"), None);
}

#[test]
fn parse_zoom_refuses_percent_sign() {
    assert_eq!(parse_zoom("100%"), None);
}

#[test]
fn parse_zoom_refuses_fullwidth_digits() {
    assert_eq!(parse_zoom("１００"), None);
}

#[test]
fn parse_zoom_refuses_surrounding_whitespace() {
    assert_eq!(parse_zoom(" 100"), None);
    assert_eq!(parse_zoom("100 "), None);
}

#[test]
fn parse_zoom_refuses_word() {
    assert_eq!(parse_zoom("True"), None);
}

#[test]
fn parse_balloon_sync_accepts_lowercase_true_and_false() {
    assert_eq!(parse_balloon_sync("true"), Some(true));
    assert_eq!(parse_balloon_sync("false"), Some(false));
}

#[test]
fn parse_balloon_sync_refuses_other_forms() {
    for text in ["True", "TRUE", "", " true", "true ", "1", "ｔｒｕｅ", "100"] {
        assert_eq!(parse_balloon_sync(text), None, "{text:?}");
    }
}

#[test]
fn unreadable_values_fall_back_to_defaults_with_one_warning_each() {
    let entries = vec![
        (PersistKey::DisplayZoom, "401".to_string()),
        (PersistKey::BalloonSync, "True".to_string()),
    ];
    let src = source(&[("name", "G")], &[]);

    let (got, events) = capture(|| display_scaling_from_entries(&entries, &src));

    assert_eq!(got, DisplayScaling::default());
    let warned: Vec<(&str, &str)> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| {
            assert_eq!(e.field_str("event"), Some("display_scaling_unusable"));
            assert_eq!(e.field_str("ghost"), Some("G"));
            (e.expect_field("key"), e.expect_field("value"))
        })
        .collect();
    assert_eq!(
        warned,
        vec![
            ("areka.scaling.shell", "\"401\""),
            ("areka.scaling.balloonsync", "\"True\""),
        ],
        "{events:?}"
    );
}

#[test]
fn readable_values_are_used_and_logged() {
    let entries = vec![
        (PersistKey::DisplayZoom, "150".to_string()),
        (PersistKey::BalloonSync, "false".to_string()),
    ];
    let src = source(&[("name", "G")], &[("char2.balloon.syncscale", "true")]);

    let (got, events) = capture(|| display_scaling_from_entries(&entries, &src));

    assert_eq!(got.shell, zoom(150));
    assert!(!got.balloon_sync);
    assert!(got.forced.is_synced(2));
    assert!(!got.forced.is_synced(0));
    assert!(
        events.iter().all(|e| e.level != tracing::Level::WARN),
        "{events:?}"
    );
    let loaded: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("display_scaling_loaded"))
        .collect();
    assert_eq!(loaded.len(), 1, "{events:?}");
    assert_eq!(loaded[0].level, tracing::Level::INFO);
    assert_eq!(loaded[0].field_str("ghost"), Some("G"));
    assert_eq!(loaded[0].expect_field("shell"), "150");
    assert_eq!(loaded[0].expect_field("balloon_sync"), "false");
}

#[test]
fn absent_values_are_defaults_without_warning() {
    let (got, events) = capture(|| display_scaling_from_entries(&[], &source(&[], &[])));
    assert_eq!(got, DisplayScaling::default());
    assert!(
        events.iter().all(|e| e.level != tracing::Level::WARN),
        "{events:?}"
    );
}

#[test]
fn the_planted_memory_is_read_into_the_setting() {
    let temp = unique_temp_dir("display-scaling-load");
    let root = temp.path().to_path_buf();
    write_minimal_ghost_descript(&root);
    let roots = ScopeRoots {
        ghost: Some(profile_areka_root(&root.join("ghost").join("master"))),
        ..ScopeRoots::default()
    };
    save_scope(
        PersistScope::Ghost,
        &roots,
        &fs_backend(),
        vec![
            (PersistKey::DisplayZoom, "250".to_string()),
            (PersistKey::BalloonSync, "false".to_string()),
        ],
    );

    let got = display_scaling_from_entries(&load_restored_state(&root), &source(&[], &[]));

    assert_eq!(got.shell, zoom(250));
    assert!(!got.balloon_sync);
}

#[test]
fn two_seats_hold_their_own_values() {
    let mut world = World::new();
    let names = |name: &str| GhostSeatNames {
        name: name.to_string(),
        sakura_name: String::new(),
    };
    let (a, a_entity) = GhostSeatIndex::allocate(&mut world, names("A"));
    let (b, b_entity) = GhostSeatIndex::allocate(&mut world, names("B"));
    world
        .entity_mut(a_entity)
        .insert(scaling(true, BalloonSyncScale::default()));
    world.entity_mut(b_entity).insert(DisplayScaling {
        shell: zoom(50),
        balloon_sync: false,
        forced: BalloonSyncScale::default(),
    });

    assert_eq!(seat_display_scaling(&world, a).shell, zoom(200));
    assert!(seat_display_scaling(&world, a).balloon_sync);
    assert_eq!(seat_display_scaling(&world, b).shell, zoom(50));
    assert!(!seat_display_scaling(&world, b).balloon_sync);
}

#[test]
fn test_seat_builder_puts_default_scaling_without_error() {
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);

    let (got, events) = capture(|| seat_display_scaling(&world, seat));

    assert_eq!(got, DisplayScaling::default());
    assert!(
        events.iter().all(|e| e.level != tracing::Level::ERROR),
        "{events:?}"
    );
}

#[test]
fn missing_component_logs_error_and_answers_default() {
    let mut world = World::new();
    let seat = ensure_first_seat(&mut world);
    let entity = world
        .resource::<GhostSeatIndex>()
        .entity(seat)
        .expect("席の entity");
    world.entity_mut(entity).insert(DisplayScaling {
        shell: zoom(300),
        balloon_sync: false,
        forced: BalloonSyncScale::default(),
    });
    world.entity_mut(entity).remove::<DisplayScaling>();

    let (got, events) = capture(|| seat_display_scaling(&world, seat));

    assert_eq!(got, DisplayScaling::default());
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(
        errors[0].field_str("event"),
        Some("display_scaling_missing")
    );
}

#[test]
fn standard_sizes_without_native_extent_log_error_and_stay() {
    let mut world = World::new();
    let char_window = world.spawn(()).id();
    let balloon_window = world.spawn(NativeExtent { w: 200, h: 100 }).id();

    let ((), events) = capture(|| write_standard_sizes(&mut world, char_window, balloon_window));

    assert_eq!(world.get::<StandardSizes>(char_window), None);
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(
        errors[0].field_str("event"),
        Some("standard_sizes_unwritten")
    );
}
