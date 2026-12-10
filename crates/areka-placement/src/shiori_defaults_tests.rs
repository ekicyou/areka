//! SHIORI の既定位置の預かり・合流・最初に見せる前の置き直しの檻。

use std::collections::BTreeMap;
use std::path::PathBuf;

use bevy_ecs::prelude::*;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::{RectI, WindowPos};

use super::{PendingShioriDefaults, QueryKey, apply_pending, query_keys, replace, stash};
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::seat_windows::SeatWindowsForTest as _;
use crate::shared_test_support::placement_sized;
use crate::source::{DescriptSource, GhostTitles};
use crate::test_support::give_fake_handles;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 準備で置いた位置と大きさ（descript に既定位置の無い下端の鎖: scope0 が右端・scope1 がその左）。
const SCOPES: [(usize, PointPx, SizePx); 2] = [
    (
        0,
        PointPx {
            x: 1920 - 300,
            y: 1040 - 500,
        },
        SizePx { w: 300, h: 500 },
    ),
    (
        1,
        PointPx {
            x: 1920 - 300 - 200,
            y: 1040 - 400,
        },
        SizePx { w: 200, h: 400 },
    ),
];
/// `sakura.defaultx,500` で解いた位置: scope0 は基準点 500（左上 500−150）、scope1 はその左隣。
const MOVED: [PointPx; 2] = [
    PointPx {
        x: 350,
        y: 1040 - 500,
    },
    PointPx {
        x: 150,
        y: 1040 - 400,
    },
];

fn world() -> World {
    let mut world = World::new();
    let placements: Vec<ScopePlacement> = SCOPES
        .iter()
        .map(|&(scope, pos, size)| ScopePlacement {
            anchor: Anchor::Bottom,
            ..placement_sized(
                scope,
                pos,
                PointPx { x: -200, y: 30 },
                false,
                size,
                SizePx { w: 223, h: 158 },
            )
        })
        .collect();
    let gw = crate::test_support::spawn_first_seat_windows(
        &mut world,
        &placements,
        &GhostTitles::from_scope_titles(SCOPES.iter().map(|&(s, _, _)| (s, format!("s{s}")))),
    );
    give_fake_handles(&mut world, &gw);
    let rect = RectI {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
    world.put_first_seat_state(DefaultPlacementBasis {
        shiori_kv: BTreeMap::new(),
        source: DescriptSource {
            ghost_kv: Default::default(),
            shell_kv: Default::default(),
            shell_dir: PathBuf::new(),
            titles: GhostTitles::from_scope_titles(std::iter::empty()),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: Default::default(),
        },
    });
    world
}

fn char_pos(world: &World, scope: usize) -> PointPx {
    let e = world.first_seat_windows().char_window(scope).unwrap();
    let p = world.get::<WindowPos>(e).unwrap().position.unwrap();
    PointPx { x: p.x, y: p.y }
}

fn shiori_kv(world: &World) -> BTreeMap<String, String> {
    world
        .first_seat_state::<DefaultPlacementBasis>()
        .unwrap()
        .shiori_kv
        .clone()
}

fn sakura_x(value: &str) -> Vec<(String, String)> {
    vec![
        ("sakura.defaultx".to_owned(), value.to_owned()),
        ("kero.defaulty".to_owned(), String::new()),
    ]
}

fn merge_logs(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("shiori_default_positions"))
        .collect()
}

const NOT_SHOWN: &dyn Fn(usize) -> bool = &|_| false;

#[test]
fn stash_before_windows_merges_in_the_frame_the_windows_appear() {
    let mut w = world();
    let windows = w.remove_first_seat_windows().unwrap();
    stash(&mut w, SEAT, sakura_x("500"));
    assert!(
        !apply_pending(&mut w, SEAT, NOT_SHOWN),
        "窓が無い間は合流しない"
    );
    assert!(shiori_kv(&w).is_empty());
    assert!(
        w.first_seat_state::<PendingShioriDefaults>().is_some(),
        "預かりは残る"
    );

    w.insert_first_seat_windows(windows);
    let (merged, events) = capture(|| apply_pending(&mut w, SEAT, NOT_SHOWN));
    assert!(merged);
    assert_eq!(
        shiori_kv(&w),
        BTreeMap::from([("sakura.defaultx".to_owned(), "500".to_owned())]),
        "空の値は入らない"
    );
    assert!(w.first_seat_state::<PendingShioriDefaults>().is_none());
    for (scope, &want) in MOVED.iter().enumerate() {
        assert_eq!(char_pos(&w, scope), want, "scope {scope}");
        assert_eq!(w.first_seat_windows().default_char_pos(scope), Some(want));
    }
    let logs = merge_logs(&events);
    assert_eq!(logs.len(), 1, "{events:?}");
    assert_eq!(logs[0].level, tracing::Level::INFO);
    assert_eq!(logs[0].field("applied"), Some("1"));
    assert_eq!(logs[0].field("moved"), Some("2"));
    let _ = drain_window_pos_commands();
}

#[test]
fn remembered_window_does_not_move() {
    let mut w = world();
    assert!(w.first_seat_windows_mut().clear_default_char_pos(1));
    stash(&mut w, SEAT, sakura_x("500"));
    let (merged, events) = capture(|| apply_pending(&mut w, SEAT, NOT_SHOWN));
    assert!(merged);
    assert_eq!(char_pos(&w, 0), MOVED[0]);
    assert_eq!(char_pos(&w, 1), SCOPES[1].1, "記憶から置いた窓は動かない");
    assert_eq!(w.first_seat_windows().default_char_pos(1), None);
    assert_eq!(merge_logs(&events)[0].field("moved"), Some("1"));
    let _ = drain_window_pos_commands();
}

#[test]
fn once_a_picture_is_shown_only_the_material_changes() {
    let mut w = world();
    stash(&mut w, SEAT, sakura_x("500"));
    let (merged, events) = capture(|| apply_pending(&mut w, SEAT, &|scope| scope == 1));
    assert!(merged);
    assert_eq!(
        shiori_kv(&w).get("sakura.defaultx").map(String::as_str),
        Some("500")
    );
    for &(scope, pos, _) in &SCOPES {
        assert_eq!(char_pos(&w, scope), pos, "scope {scope} は動かない");
        assert_eq!(w.first_seat_windows().default_char_pos(scope), Some(pos));
    }
    assert_eq!(merge_logs(&events)[0].field("moved"), Some("0"));
    let _ = drain_window_pos_commands();
}

#[test]
fn missing_monitor_puts_values_in_the_material_without_moving() {
    let mut w = world();
    let monitors: Vec<Entity> = w
        .query_filtered::<Entity, With<Monitor>>()
        .iter(&w)
        .collect();
    for m in monitors {
        w.despawn(m);
    }
    stash(&mut w, SEAT, sakura_x("500"));
    let (merged, events) = capture(|| apply_pending(&mut w, SEAT, NOT_SHOWN));
    assert!(merged);
    assert_eq!(
        shiori_kv(&w).get("sakura.defaultx").map(String::as_str),
        Some("500")
    );
    let skips: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("shiori_default_positions_skipped"))
        .collect();
    assert_eq!(skips.len(), 1, "{events:?}");
    assert_eq!(skips[0].level, tracing::Level::WARN);
    assert_eq!(skips[0].field_str("reason"), Some("no_primary_monitor"));
    for &(scope, pos, _) in &SCOPES {
        assert_eq!(char_pos(&w, scope), pos, "scope {scope} は動かない");
    }
    assert_eq!(merge_logs(&events)[0].field("moved"), Some("0"));
}

#[test]
fn unchanged_material_does_nothing() {
    let mut w = world();
    stash(&mut w, SEAT, Vec::new());
    let (merged, events) = capture(|| apply_pending(&mut w, SEAT, NOT_SHOWN));
    assert!(!merged);
    assert!(merge_logs(&events).is_empty());
    assert!(
        w.first_seat_state::<PendingShioriDefaults>().is_none(),
        "預かりは消費する"
    );
    assert_eq!(char_pos(&w, 0), SCOPES[0].1);
}

#[test]
fn replace_swaps_the_whole_material_without_moving() {
    let mut w = world();
    replace(
        &mut w,
        SEAT,
        BTreeMap::from([("kero.defaultx".to_owned(), "9".to_owned())]),
    );
    replace(
        &mut w,
        SEAT,
        BTreeMap::from([
            ("sakura.defaulty".to_owned(), "7".to_owned()),
            ("char2.defaulttop".to_owned(), String::new()),
        ]),
    );
    assert_eq!(
        shiori_kv(&w),
        BTreeMap::from([("sakura.defaulty".to_owned(), "7".to_owned())])
    );
    assert_eq!(char_pos(&w, 0), SCOPES[0].1);
}

#[test]
fn query_keys_cover_both_prefixes_for_scopes_zero_and_one() {
    let keys: Vec<String> = query_keys([0, 1, 3]).iter().map(QueryKey::key).collect();
    let words = ["defaultx", "defaulty", "defaultleft", "defaulttop"];
    let mut want = Vec::new();
    for prefix in ["sakura.", "char0.", "kero.", "char1.", "char3."] {
        want.extend(words.iter().map(|w| format!("{prefix}{w}")));
    }
    assert_eq!(keys, want);
    assert_eq!(query_keys([0])[0], QueryKey::Fixed("sakura.defaultx"));
    assert_eq!(query_keys([2])[0], QueryKey::Numbered(2, "defaultx"));
}
