//! 動いている席へ 1 スコープの窓を足す口・片付ける口の檻。
//!
//! 席は {0,1,3} の窓（下端・右から連なる）を持ち、主モニタの作業領域は `0..1920 × 0..1040`。
//! 足すスコープ 5 の窓は 300×400。

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_sylphya::{Axis, PersistKey};
use wintf::ecs::RectI;
use wintf::ecs::WindowPos;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use super::*;
use crate::balloon_lock::{apply_script_balloon_lock, hold_reason, seed_balloon_lock};
use crate::balloon_settled::{BalloonDirection, BalloonSettled};
use crate::follow::MonitorSnapshot;
use crate::persist::finalize_save_tests::{Store, window_pos};
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::reset_window_positions;
use crate::resolver::{RectPx, SizePx};
use crate::seat_windows::SeatStateForTest as _;
use crate::seat_windows::SeatWindowsForTest as _;
use crate::source::{DescriptSource, GhostTitles};
use crate::spawn::GhostWindows;
use crate::spawn::test_support::n_scope_placements;
use crate::test_support::give_fake_handles;
use log_capture_kit::capture;

const WORK: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const ADDED: SizePx = SizePx { w: 300, h: 400 };

struct Rig {
    world: World,
    store: Store,
}

impl Rig {
    fn new() -> Self {
        let store = Store::new();
        let mut world = World::new();
        let placements: Vec<_> = n_scope_placements(4)
            .into_iter()
            .filter(|p| p.scope != 2)
            .collect();
        crate::test_support::spawn_first_seat_windows(
            &mut world,
            &placements,
            &GhostTitles::from_scope_titles([]),
        );
        let rect = RectI {
            left: WORK.left,
            top: WORK.top,
            right: WORK.right,
            bottom: WORK.bottom,
        };
        world.spawn(Monitor {
            handle: 1,
            bounds: rect,
            work_area: rect,
            dpi: 96,
            is_primary: true,
        });
        world.insert_resource(MonitorSnapshot {
            work_areas: vec![WORK],
        });
        store.wire(&mut world);
        world.put_first_seat_state(DefaultPlacementBasis {
            shiori_kv: Default::default(),
            source: DescriptSource {
                ghost_kv: Default::default(),
                shell_kv: Default::default(),
                shell_dir: PathBuf::new(),
                titles: GhostTitles::from_scope_titles([(5, "五".to_string())]),
            },
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
        });
        seed_balloon_lock(&mut world, GhostSeatId::FIRST, &BTreeSet::new());
        Rig { world, store }
    }

    fn add(&mut self, restored: Vec<(PersistKey, String)>) -> Result<ScopeWindows, ScopeAddError> {
        add_scope_windows(&mut self.world, GhostSeatId::FIRST, added(restored))
    }

    fn gw(&self) -> &GhostWindows {
        self.world.first_seat_windows()
    }

    fn rect(&self, entity: Entity) -> WindowPos {
        *self.world.get::<WindowPos>(entity).unwrap()
    }

    fn char_pos(&self, scope: usize) -> PointPx {
        let p = self
            .rect(self.gw().char_window(scope).unwrap())
            .position
            .unwrap();
        PointPx { x: p.x, y: p.y }
    }

    fn load(&self) -> HashMap<PersistKey, String> {
        self.store.load()
    }

    fn finish(self) {
        let _residue = drain_window_pos_commands();
        self.store.finish();
    }
}

fn added(restored: Vec<(PersistKey, String)>) -> AddedScope {
    AddedScope {
        scope: 5,
        origin: ScopeOrigin::Named,
        sizes: ScopeInput {
            scope: 5,
            char_size: ADDED,
            balloon_size: SizePx { w: 223, h: 158 },
        },
        windowposition: Some((
            WindowPosition::new(Some(0), Some(30)),
            WindowPositionRaw::default(),
        )),
        restored,
    }
}

fn remembered(scope: u32, x: i32, y: i32) -> Vec<(PersistKey, String)> {
    vec![
        (
            PersistKey::WindowPos {
                scope,
                axis: Axis::X,
            },
            x.to_string(),
        ),
        (
            PersistKey::WindowPos {
                scope,
                axis: Axis::Y,
            },
            y.to_string(),
        ),
    ]
}

/// 足した窓には、記憶で右の半分へ戻しても、戻す前の位置（左の半分）の側が控えられる。
#[test]
fn added_window_notes_the_side_of_the_standard_position() {
    let mut rig = Rig::new();
    rig.world
        .first_seat_state_mut::<DefaultPlacementBasis>()
        .unwrap()
        .source
        .shell_kv
        .insert("char5.balloon.alignment".into(), "none".into());

    let made = rig.add(remembered(5, 1500, 30)).expect("足せる");

    assert!(rig.char_pos(5).x > WORK.right / 2);
    assert_eq!(
        rig.world.get::<BalloonSettled>(made.char_window),
        Some(&BalloonSettled {
            direction: BalloonDirection::Right,
            by_auto: true,
        })
    );
}

/// 記憶が無ければ、直前に窓のある 3 の左隣に下端で置き、置いた位置を記憶へ書く。
/// ほかの窓の位置と大きさは変わらない。
#[test]
fn added_window_sits_left_of_three_and_is_written() {
    let mut rig = Rig::new();
    let others: Vec<WindowPos> = [0, 1, 3]
        .iter()
        .flat_map(|&s| [rig.gw().char_window(s), rig.gw().balloon_window(s)])
        .map(|e| rig.rect(e.unwrap()))
        .collect();
    let three = rig.char_pos(3);

    let made = rig.add(Vec::new()).expect("足せる");

    let want = PointPx {
        x: three.x - ADDED.w,
        y: WORK.bottom - ADDED.h,
    };
    assert_eq!(rig.char_pos(5), want);
    assert_eq!(rig.gw().char_window(5), Some(made.char_window));
    assert_eq!(rig.gw().origin(5), Some(ScopeOrigin::Named));
    assert_eq!(rig.gw().default_char_pos(5), Some(want));
    assert_eq!(
        rig.world
            .get::<wintf::ecs::Window>(made.char_window)
            .unwrap()
            .title,
        "五"
    );
    let after: Vec<WindowPos> = [0, 1, 3]
        .iter()
        .flat_map(|&s| [rig.gw().char_window(s), rig.gw().balloon_window(s)])
        .map(|e| rig.rect(e.unwrap()))
        .collect();
    assert_eq!(after, others, "ほかの窓の位置と大きさは変わらない");
    assert!(
        rig.world
            .first_seat_state::<DefaultPlacementBasis>()
            .unwrap()
            .balloon
            .windowpositions
            .contains_key(&5),
        "バルーンの windowposition が標準の位置の材料に入る"
    );
    let store = rig.load();
    assert_eq!(
        window_pos(&store, 5),
        Some(((want.x + ADDED.w / 2).to_string(), want.y.to_string()))
    );
    rig.finish();
}

/// 記憶に位置があれば起動と同じく戻す（x は記憶・下端の吸着で y は当て直す）。既定の位置を持たず、
/// 記憶へは書き直さない。
#[test]
fn added_window_restores_from_memory() {
    let mut rig = Rig::new();
    let at = PointPx { x: 100, y: 200 };

    rig.add(remembered(5, at.x + ADDED.w / 2, at.y))
        .expect("足せる");

    assert_eq!(
        rig.char_pos(5),
        PointPx {
            x: at.x,
            y: WORK.bottom - ADDED.h,
        }
    );
    assert_eq!(rig.gw().default_char_pos(5), None);
    assert_eq!(window_pos(&rig.load(), 5), None);
    rig.finish();
}

/// 片付けは 2 枚の窓を消し、材料と動かせない指定の帳簿からスコープを外し、記憶は残す。
#[test]
fn removal_keeps_memory() {
    let mut rig = Rig::new();
    let made = rig.add(Vec::new()).expect("足せる");
    apply_script_balloon_lock(&mut rig.world, GhostSeatId::FIRST, 5, true);
    let stored = window_pos(&rig.load(), 5);
    assert!(stored.is_some());

    assert!(remove_scope_windows(&mut rig.world, GhostSeatId::FIRST, 5));

    assert!(rig.world.get_entity(made.char_window).is_err());
    assert!(rig.world.get_entity(made.balloon_window).is_err());
    assert_eq!(rig.gw().scopes().collect::<Vec<_>>(), vec![0, 1, 3]);
    assert!(
        !rig.world
            .first_seat_state::<DefaultPlacementBasis>()
            .unwrap()
            .balloon
            .windowpositions
            .contains_key(&5)
    );
    assert_eq!(
        hold_reason(
            rig.world.first_seat_state::<BalloonLockLedger>().unwrap(),
            5
        ),
        None
    );
    assert_eq!(window_pos(&rig.load(), 5), stored, "記憶は消さない");
    assert!(!remove_scope_windows(&mut rig.world, GhostSeatId::FIRST, 5));
    rig.finish();
}

/// 位置の初期化は足した窓も並べる（3 の左隣に連なる）。
#[test]
fn reset_lines_up_the_added_window() {
    let mut rig = Rig::new();
    rig.add(Vec::new()).expect("足せる");
    let gw = rig.gw().clone();
    give_fake_handles(&mut rig.world, &gw);

    assert!(reset_window_positions(&mut rig.world, GhostSeatId::FIRST));

    let w = n_scope_placements(1)[0].char_size.w;
    assert_eq!(
        rig.char_pos(5),
        PointPx {
            x: WORK.right - 3 * w - ADDED.w,
            y: WORK.bottom - ADDED.h,
        }
    );
    rig.finish();
}

fn skipped_event(events: &[log_capture_kit::CapturedEvent], reason: &str) -> tracing::Level {
    events
        .iter()
        .find(|e| {
            e.field_str("event") == Some("scope_add_skipped")
                && e.field_str("reason") == Some(reason)
        })
        .unwrap_or_else(|| panic!("scope_add_skipped（{reason}）が無い"))
        .level
}

/// 材料が無ければ理由つきの Err と error を返し、窓を作らない。もうある窓は warn で断る。
#[test]
fn missing_materials_return_err_with_reason() {
    let mut rig = Rig::new();
    rig.world.remove_resource::<MonitorSnapshot>();
    let (result, events) = capture(|| rig.add(Vec::new()));
    assert_eq!(result.unwrap_err(), ScopeAddError::NoMonitorSnapshot);
    assert_eq!(
        skipped_event(&events, "no_monitor_snapshot"),
        tracing::Level::ERROR
    );
    assert_eq!(rig.gw().char_window(5), None);

    rig.world.insert_resource(MonitorSnapshot {
        work_areas: vec![WORK],
    });
    rig.add(Vec::new()).expect("足せる");
    let (result, events) = capture(|| rig.add(Vec::new()));
    assert_eq!(result.unwrap_err(), ScopeAddError::AlreadyOpen);
    assert_eq!(skipped_event(&events, "already_open"), tracing::Level::WARN);
    rig.finish();
}

/// 主モニタの DPI が 0 なら起動と同じく error を残して 96 相当で置く。
#[test]
fn zero_primary_dpi_falls_back_like_boot() {
    let mut rig = Rig::new();
    let mut monitors = rig.world.query::<&mut Monitor>();
    monitors.single_mut(&mut rig.world).unwrap().dpi = 0;
    let three = rig.char_pos(3);

    let (result, events) = capture(|| rig.add(Vec::new()));

    result.expect("足せる");
    let err = log_capture_kit::expect_one(&events, "primary モニタ DPI を取得できない");
    assert_eq!(err.level, tracing::Level::ERROR);
    assert_eq!(
        rig.char_pos(5),
        PointPx {
            x: three.x - ADDED.w,
            y: WORK.bottom - ADDED.h,
        }
    );
    rig.finish();
}

/// 位置の読めない席の窓は「1 つ前」から外し、warn を残す。
#[test]
fn seat_window_without_anchor_is_skipped_with_warn() {
    let mut rig = Rig::new();
    let three = rig.gw().char_window(3).unwrap();
    rig.world.entity_mut(three).remove::<Anchored>();

    let (result, events) = capture(|| rig.add(Vec::new()));

    result.expect("足せる");
    let skipped = events
        .iter()
        .find(|e| e.field_str("event") == Some("scope_add_neighbor_skipped"))
        .expect("外した窓の記録");
    assert_eq!(skipped.level, tracing::Level::WARN);
    assert_eq!(skipped.field_str("reason"), Some("no_anchored"));
    rig.finish();
}

/// descript で動かせないスコープを足すと、動かせない指定の帳簿に入る。
#[test]
fn added_dontmove_scope_is_locked() {
    let mut rig = Rig::new();
    rig.world
        .first_seat_state_mut::<DefaultPlacementBasis>()
        .unwrap()
        .source
        .shell_kv
        .insert("char5.balloon.dontmove".into(), "1".into());

    rig.add(Vec::new()).expect("足せる");

    let ledger = rig.world.first_seat_state::<BalloonLockLedger>().unwrap();
    assert_eq!(hold_reason(ledger, 5).map(|r| r.descript), Some(true));
    rig.finish();
}
