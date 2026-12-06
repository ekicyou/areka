//! `mem_diag` の決定論テスト（時刻は注入し、実時間を待たない）。

use std::cell::Cell;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::*;

use super::*;
use crate::ecs::test_support::capture_under_filter;

#[derive(Component)]
struct Plain;

#[derive(Component)]
struct Generic<A, B>(A, B);

fn mem_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains("[mem]")).collect()
}

fn field_names(line: &str) -> Vec<&str> {
    let body = &line[line.find("[mem]").expect("[mem] が無い")..];
    body.split_whitespace()
        .skip(1)
        .map(|kv| kv.split_once('=').expect("欄は名前=値").0)
        .collect()
}

fn field_value<'a>(line: &'a str, name: &str) -> &'a str {
    line.split_whitespace()
        .find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("欄 {name} が無い: {line}"))
}

#[test]
fn guard_off_reads_no_clock_and_emits_no_line() {
    let world = World::new();
    let mut diag = MemDiag::default();
    let t0 = Instant::now();
    let clock_read = Cell::new(false);
    let out = capture_under_filter("info", || {
        emit_if_enabled(&mut diag, &world, || {
            clock_read.set(true);
            t0 + Duration::from_millis(MEM_DIAG_WINDOW_MS * 2)
        });
        tracing::info!("control line");
    });
    assert!(out.contains("control line"), "捕まえが働いていない: {out}");
    assert!(!clock_read.get(), "消えているときは時刻を取らない");
    assert!(mem_lines(&out).is_empty(), "{out}");
}

#[test]
fn guard_on_emits_one_line_after_sixty_seconds_with_all_fields() {
    let mut world = World::new();
    let e = world.spawn(Generic(1u8, 2u16)).id();
    world.entity_mut(e).remove::<Generic<u8, u16>>();
    let mut diag = MemDiag::default();
    let t0 = Instant::now();
    let out = capture_under_filter("wintf::mem=debug", || {
        emit_if_enabled(&mut diag, &world, || t0);
        emit_if_enabled(&mut diag, &world, || {
            t0 + Duration::from_millis(MEM_DIAG_WINDOW_MS - 1)
        });
        emit_if_enabled(&mut diag, &world, || {
            t0 + Duration::from_millis(MEM_DIAG_WINDOW_MS)
        });
    });
    let lines = mem_lines(&out);
    assert_eq!(lines.len(), 1, "{out}");
    let line = lines[0];
    assert!(
        line.contains("DEBUG") && line.contains(MEM_TARGET),
        "{line}"
    );
    assert_eq!(
        field_names(line),
        [
            "kind",
            "t_ms",
            "entities",
            "archetypes",
            "removed_total",
            "removed_kinds",
            "removed_max",
            "removed_max_id",
            "removed_max_component",
        ]
    );
    assert_eq!(field_value(line, "kind"), "window");
    assert_eq!(field_value(line, "t_ms"), "60000");
    assert_eq!(field_value(line, "removed_total"), "1");
    assert_eq!(field_value(line, "removed_kinds"), "1");
    assert_eq!(field_value(line, "removed_max"), "1");
    let name = field_value(line, "removed_max_component");
    assert!(
        !name.contains(['<', '>', ',']),
        "部品の名前の <>, は _ に替える: {name}"
    );
    #[cfg(feature = "mem-names")]
    assert!(name.contains("Generic"), "{name}");
}

#[test]
fn adding_then_removing_a_component_raises_removed_total() {
    let mut world = World::new();
    let before = MemCounts::read(&world).removed_total;
    let e = world.spawn(Plain).id();
    world.entity_mut(e).remove::<Plain>();
    let after = MemCounts::read(&world);
    assert_eq!(after.removed_total, before + 1);
    let plain = world.component_id::<Plain>().expect("Plain は登録済み");
    assert_eq!(after.removed_max_id, plain.index().to_string());
    #[cfg(feature = "mem-names")]
    assert!(after.removed_max_component.contains("Plain"));
}

#[test]
fn mem_target_and_window_length_are_fixed() {
    assert_eq!(MEM_TARGET, "wintf::mem");
    assert_eq!(MEM_DIAG_WINDOW_MS, 60_000);
}
