//! 並べ直し（[`reset_window_positions`]）の檻。
//!
//! 窓の一式は本番と同じ `spawn_ghost_windows` で組み、記憶は `persist_finalize_save_tests.rs` の
//! [`Store`]（実物のアクターと偽の保存先）に置いて `barrier` の後に読み戻す。主モニタは偽の
//! `Monitor` entity で置く。

use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::seat_windows::SeatWindowsForTest as _;
use std::collections::HashMap;
use std::path::PathBuf;

use areka_sylphya::PersistKey;
use bevy_ecs::prelude::*;
use wintf::ecs::RectI;
use wintf::ecs::WindowPos;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use super::{DefaultPlacementBasis, reset_window_positions};
use crate::config::build_placement_config;
use areka_emo_compose::ScaleRatio;

use crate::follow::{Anchored, BalloonFollow, MonitorSnapshot, apply_char_shift, shift_is_current};
use crate::persist::finalize_save_tests::{Store, window_pos};
use crate::prepare_ghost_windows_with_work_area;
use crate::reseed::BalloonPlacementInputs;
use crate::resolver::{
    Anchor, PointPx, RectPx, ScopeInput, ScopePlacement, SizePx, resolve_placement,
};
use crate::sample_test_support::{balloon_root, emo2_root};
use crate::shared_test_support::placement_sized;
use crate::source::{DescriptSource, GhostTitles};
use crate::spawn::GhostWindows;
use crate::test_support::{WA, give_fake_handles, with_com_initialized};
use log_capture_kit::{CapturedEvent, capture};

/// 主モニタの作業領域（物理 px）。
const WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1040);
/// バルーンのずらし（キャラ窓の左上から）。
const BALLOON_OFFSET: PointPx = PointPx { x: -200, y: 30 };
/// 2 スコープの「ずらした」今の位置と、今表示している大きさ。
const SCOPES: [(usize, PointPx, SizePx); 2] = [
    (0, PointPx { x: 111, y: 222 }, SizePx { w: 301, h: 501 }),
    (1, PointPx { x: 50, y: 60 }, SizePx { w: 201, h: 401 }),
];
/// 配置の規則（下端・右から隙間なく）を手で解いた位置: scope0 は右端から、scope1 はその左。
const EXPECTED: [PointPx; 2] = [
    PointPx {
        x: 1920 - 301,
        y: 1040 - 501,
    },
    PointPx {
        x: 1920 - 301 - 201,
        y: 1040 - 401,
    },
];

struct Rig {
    world: World,
    store: Store,
}

impl Rig {
    /// 2 スコープの窓の一式（ずらした位置）・主と副のモニタ・記憶の送り口・材料を持つ World。
    fn new() -> Self {
        Self::with_balloon(BALLOON_OFFSET, false)
    }

    /// バルーンのずらしと `windowposition.limit` の有無だけを変えた [`Rig::new`]。
    fn with_balloon(balloon_offset: PointPx, balloon_limit: bool) -> Self {
        let store = Store::new();
        let mut world = World::new();
        let placements: Vec<ScopePlacement> = SCOPES
            .iter()
            .map(|&(scope, char_pos, char_size)| ScopePlacement {
                anchor: Anchor::Bottom,
                ..placement_sized(
                    scope,
                    char_pos,
                    balloon_offset,
                    balloon_limit,
                    char_size,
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
        // 副モニタを先に置く（先頭を選んでしまう誤りを噛ませる）。
        world.spawn(monitor(2, (-1280, 0, 0, 984), false));
        world.spawn(monitor(1, WORK, true));
        store.wire(&mut world);
        world.put_first_seat_state(DefaultPlacementBasis {
            shiori_kv: Default::default(),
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
        Rig { world, store }
    }

    fn gw(&self) -> &GhostWindows {
        self.world.first_seat_windows()
    }

    fn pos(&self, entity: Entity) -> PointPx {
        let p = self
            .world
            .get::<WindowPos>(entity)
            .unwrap()
            .position
            .unwrap();
        PointPx { x: p.x, y: p.y }
    }

    fn char_pos(&self, scope: usize) -> PointPx {
        self.pos(self.gw().char_window(scope).unwrap())
    }

    fn balloon_pos(&self, scope: usize) -> PointPx {
        self.pos(self.gw().balloon_window(scope).unwrap())
    }

    fn load(&self) -> HashMap<PersistKey, String> {
        self.store.load()
    }

    fn finish(self) {
        let _residue = drain_window_pos_commands();
        self.store.finish();
    }
}

fn monitor(handle: isize, work: (i32, i32, i32, i32), is_primary: bool) -> Monitor {
    let (left, top, right, bottom) = work;
    let rect = RectI {
        left,
        top,
        right,
        bottom,
    };
    Monitor {
        handle,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary,
    }
}

fn reset_events(events: &[CapturedEvent], name: &str) -> Vec<CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .cloned()
        .collect()
}

/// ずらした 2 スコープの窓が配置の規則の位置へ戻り、既定の位置が記され
/// （記憶から戻したスコープ 1 も）、記憶へ両スコープの位置が届き、バルーンが付いて動き、
/// `Anchored` とバルーンのずらしは変わらない。スコープごとに前後の位置が記録される。
#[test]
fn shifted_windows_return_to_default_and_are_persisted() {
    let mut rig = Rig::new();
    // スコープ 1 は記憶から戻した窓（既定の位置が無い）。
    assert!(rig.world.first_seat_windows_mut().clear_default_char_pos(1));
    let chars: Vec<Entity> = (0..2).map(|s| rig.gw().char_window(s).unwrap()).collect();
    let anchored_before: Vec<Anchored> = chars
        .iter()
        .map(|&e| *rig.world.get::<Anchored>(e).unwrap())
        .collect();
    let follow_before: Vec<BalloonFollow> = chars
        .iter()
        .map(|&e| *rig.world.get::<BalloonFollow>(e).unwrap())
        .collect();

    let (moved, events) =
        capture(|| reset_window_positions(&mut rig.world, crate::seat::GhostSeatId::FIRST));
    assert!(moved, "並べ直した窓がある");

    for scope in 0..2 {
        assert_eq!(rig.char_pos(scope), EXPECTED[scope], "scope {scope} の位置");
        assert_eq!(
            rig.gw().default_char_pos(scope),
            Some(EXPECTED[scope]),
            "scope {scope} の既定の位置が記される"
        );
        assert_eq!(
            rig.balloon_pos(scope),
            PointPx {
                x: EXPECTED[scope].x + BALLOON_OFFSET.x,
                y: EXPECTED[scope].y + BALLOON_OFFSET.y,
            },
            "scope {scope} のバルーンが今のずらしで付いて動く"
        );
        assert_eq!(
            *rig.world.get::<Anchored>(chars[scope]).unwrap(),
            anchored_before[scope]
        );
        assert_eq!(
            *rig.world.get::<BalloonFollow>(chars[scope]).unwrap(),
            follow_before[scope]
        );

        let logs: Vec<CapturedEvent> = reset_events(&events, "reset_window_pos")
            .into_iter()
            .filter(|e| e.field("scope") == Some(scope.to_string().as_str()))
            .collect();
        assert_eq!(logs.len(), 1, "scope {scope} の記録が 1 行: {events:?}");
        let (_, from, _) = SCOPES[scope];
        for (key, want) in [
            ("from_x", from.x),
            ("from_y", from.y),
            ("to_x", EXPECTED[scope].x),
            ("to_y", EXPECTED[scope].y),
        ] {
            assert_eq!(logs[0].field(key), Some(want.to_string().as_str()), "{key}");
        }
    }

    let store = rig.load();
    for scope in 0..2 {
        let w = SCOPES[scope].2.w;
        assert_eq!(
            window_pos(&store, scope as u32),
            Some((
                (EXPECTED[scope].x + w / 2).to_string(),
                EXPECTED[scope].y.to_string()
            )),
            "scope {scope} の位置が記憶へ届く: {store:?}"
        );
    }
    assert_eq!(
        store
            .get(&PersistKey::WindowAdjacent { scope: 1 })
            .map(String::as_str),
        Some("left"),
        "並べ直した位置と一緒に、鎖の規則の隣り合いの印が届く: {store:?}"
    );
    rig.finish();
}

/// 面の `move` のずれを当てていた窓を並べ直すと、並べた位置が新しい元の位置になる。
/// 記憶はずれを引かずに並べた位置を書き、
/// ずれはその上へ当て直り、ずれが 0 に戻れば並べた位置へ戻る（並べた位置 − 前に当てた分へ行かない）。
#[test]
fn reset_rebases_the_pattern_shift() {
    let mut rig = Rig::new();
    rig.world.insert_resource(MonitorSnapshot {
        work_areas: vec![RectPx {
            left: WORK.0,
            top: WORK.1,
            right: WORK.2,
            bottom: WORK.3,
        }],
    });
    let char1 = rig.gw().char_window(1).unwrap();
    assert!(apply_char_shift(
        &mut rig.world,
        char1,
        (10, 0),
        ScaleRatio::ONE
    ));
    assert_eq!(rig.char_pos(1).x, SCOPES[1].1.x + 10);

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));
    assert_eq!(rig.char_pos(1), EXPECTED[1]);
    let store = rig.load();
    assert_eq!(
        window_pos(&store, 1).map(|(x, _)| x),
        Some((EXPECTED[1].x + SCOPES[1].2.w / 2).to_string()),
        "記憶は並べた位置（ずれを引かない）"
    );

    // 毎フレームの相: 記録が外れたので今のずれを並べた位置の上へ当て直す。
    assert!(!shift_is_current(
        &rig.world,
        char1,
        (10, 0),
        ScaleRatio::ONE
    ));
    assert!(apply_char_shift(
        &mut rig.world,
        char1,
        (10, 0),
        ScaleRatio::ONE
    ));
    assert_eq!(rig.char_pos(1).x, EXPECTED[1].x + 10);
    assert!(apply_char_shift(
        &mut rig.world,
        char1,
        (0, 0),
        ScaleRatio::ONE
    ));
    assert_eq!(rig.char_pos(1), EXPECTED[1], "ずれ 0 で並べた位置へ戻る");
    rig.finish();
}

/// 材料を 1 つ外す手。
type Strip = fn(&mut World);

/// 材料（`DefaultPlacementBasis`・主モニタ・`GhostWindows`）が無ければ `warn!` だけで何もしない。
#[test]
fn missing_material_only_warns() {
    let cases: [(&str, Strip); 3] = [
        ("no_default_basis", |w| {
            w.take_first_seat_state::<DefaultPlacementBasis>();
        }),
        ("no_primary_monitor", |w| {
            let ms: Vec<Entity> = w
                .query_filtered::<Entity, With<Monitor>>()
                .iter(w)
                .collect();
            for m in ms {
                w.despawn(m);
            }
        }),
        ("no_ghost_windows", |w| {
            w.remove_first_seat_windows();
        }),
    ];
    for (reason, strip) in cases {
        let mut rig = Rig::new();
        let chars: Vec<Entity> = (0..2).map(|s| rig.gw().char_window(s).unwrap()).collect();
        strip(&mut rig.world);
        let (moved, events) =
            capture(|| reset_window_positions(&mut rig.world, crate::seat::GhostSeatId::FIRST));
        assert!(!moved, "{reason}: 何もしない");
        let skips = reset_events(&events, "reset_window_pos_skipped");
        assert_eq!(skips.len(), 1, "{reason}: warn が 1 行: {events:?}");
        assert_eq!(skips[0].level, tracing::Level::WARN);
        assert_eq!(skips[0].field_str("reason"), Some(reason));
        assert!(reset_events(&events, "reset_window_pos").is_empty());
        for (scope, &e) in chars.iter().enumerate() {
            assert_eq!(
                rig.pos(e),
                SCOPES[scope].1,
                "{reason}: scope {scope} は動かない"
            );
        }
        assert_eq!(window_pos(&rig.load(), 0), None, "{reason}: 記憶へ書かない");
        rig.finish();
    }
}

/// 大きさの揃わないスコープは `warn!` で外し、残りで解く（外したスコープは動かさない）。
#[test]
fn scope_without_size_is_left_out_and_rest_is_solved() {
    let mut rig = Rig::new();
    let balloon0 = rig.gw().balloon_window(0).unwrap();
    rig.world.get_mut::<WindowPos>(balloon0).unwrap().size = None;
    let seat_entity = rig
        .world
        .resource::<crate::seat::GhostSeatIndex>()
        .entity(crate::seat::GhostSeatId::FIRST)
        .unwrap();
    rig.world
        .get_mut::<crate::seat::GhostSeatNames>(seat_entity)
        .unwrap()
        .name = "emo2".to_owned();

    let (moved, events) =
        capture(|| reset_window_positions(&mut rig.world, crate::seat::GhostSeatId::FIRST));
    assert!(moved);
    let skips = reset_events(&events, "reset_window_pos_skipped");
    assert_eq!(skips.len(), 1, "{events:?}");
    assert_eq!(skips[0].level, tracing::Level::WARN);
    assert_eq!(skips[0].field("scope"), Some("0"));
    assert_eq!(skips[0].field_str("reason"), Some("no_window_size"));
    assert_eq!(
        skips[0].field("seat"),
        Some(crate::seat::GhostSeatId::FIRST.to_string().as_str())
    );
    assert_eq!(skips[0].field_str("ghost"), Some("emo2"));
    assert_eq!(rig.char_pos(0), SCOPES[0].1, "外したスコープは動かない");
    // 残ったスコープ 1 だけで解くので右端から並ぶ。
    assert_eq!(
        rig.char_pos(1),
        PointPx {
            x: 1920 - 201,
            y: 1040 - 401
        }
    );
    rig.finish();
}

/// 起動の準備の結果は並べ直しの材料（descript の値）を運ぶ:
/// 運んだ値から並べ直しと同じく設定を組み、準備と同じ窓の大きさ・作業領域・DPI で解き直すと、
/// キャラクターの窓の位置（並べ直しが書くもの）は準備が解いた配置と同じになる。
#[test]
fn boot_prepare_carries_the_default_placement_basis() {
    with_com_initialized(|| {
        let p = prepare_ghost_windows_with_work_area(&emo2_root(), &balloon_root(), WA, Some(96))
            .expect("emo2 fixture の配置準備は成功する");
        let inputs: Vec<ScopeInput> = p
            .placements
            .iter()
            .map(|s| ScopeInput {
                scope: s.scope,
                char_size: s.char_size,
                balloon_size: s.balloon_size,
            })
            .collect();
        let src = &p.default_basis.source;
        let cfg = build_placement_config(&src.ghost_kv, &src.shell_kv);
        let char_pos = |placements: Vec<ScopePlacement>| -> Vec<_> {
            placements
                .iter()
                .map(|s| (s.scope, s.char_pos, s.anchor))
                .collect()
        };
        assert_eq!(
            char_pos(resolve_placement(
                &cfg,
                WA,
                &inputs,
                wintf::ecs::DPI::from_dpi(96, 96)
            )),
            char_pos(p.placements.clone()),
            "運んだ値で解き直すとキャラクターの窓の位置は準備の配置と同じ"
        );
        assert_eq!(cfg.zorder_raw, p.zorder_raw, "同じ読取の値");
    });
}

/// 組 {0,1} があっても、並べ直しは各窓を
/// それぞれの既定の位置へ置き（相手の動いた量で相手をずらさない）、組は解かない。
#[test]
fn grouped_windows_each_return_to_their_own_default_and_the_group_stays() {
    use crate::sticky_group_ledger::{StickyGroupLedger, apply_set_sticky, seed_sticky_descript};
    let mut rig = Rig::new();
    seed_sticky_descript(&mut rig.world, GhostSeatId::FIRST, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        GhostSeatId::FIRST,
        &["0".to_string(), "1".to_string()]
    ));

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    for (scope, want) in EXPECTED.iter().enumerate() {
        assert_eq!(rig.char_pos(scope), *want, "scope {scope} の位置");
    }
    assert_eq!(
        rig.world
            .first_seat_state::<StickyGroupLedger>()
            .unwrap()
            .partners_of(0),
        vec![1],
        "組は解かない"
    );
    rig.finish();
}

/// 並べ直しで既定の位置へ戻した窓からは台本の印 `ScriptPlaced` を外す（起動の確定の前に
/// 並べ直しても、戻した窓を台本の置いた窓と見ない）。戻した窓は記憶へ届く。
#[test]
fn reset_clears_script_placed_mark_and_persists() {
    use crate::chain_finalize::ScriptPlaced;
    let mut rig = Rig::new();
    let char0 = rig.gw().char_window(0).unwrap();
    rig.world.entity_mut(char0).insert(ScriptPlaced);

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    assert!(
        rig.world.get::<ScriptPlaced>(char0).is_none(),
        "戻した窓の印は外れる"
    );
    let store = rig.load();
    let w = SCOPES[0].2.w;
    assert_eq!(
        window_pos(&store, 0),
        Some((
            (EXPECTED[0].x + w / 2).to_string(),
            EXPECTED[0].y.to_string()
        )),
        "戻した窓の位置が記憶へ届く: {store:?}"
    );
    rig.finish();
}

/// 拡大率の後の詰め直しの武装中に並べ直すと、戻した窓は「武装の後に台本が置いた窓」として
/// 記録に積まれる（印は今までどおり外れる）。
#[test]
fn reset_while_armed_records_each_returned_window_as_script_moved() {
    use crate::chain_finalize::ScriptPlaced;
    use crate::chain_realign::ChainRealignPending;
    let mut rig = Rig::new();
    rig.world.put_first_seat_state(ChainRealignPending {
        before: Vec::new(),
        script_moved: Vec::new(),
    });
    let chars: Vec<Entity> = rig
        .gw()
        .scopes()
        .filter_map(|s| rig.gw().char_window(s))
        .collect();

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    let pending = rig.world.first_seat_state::<ChainRealignPending>().unwrap();
    assert_eq!(pending.script_moved, chars);
    assert!(
        chars
            .iter()
            .all(|&c| rig.world.get::<ScriptPlaced>(c).is_none())
    );
    rig.finish();
}

/// 並べ直したあとも、本体のバルーンは押し込みの位置（作業領域の右端の内側）のまま。判定し直したか
/// どうかはここでは見ない（系の檻が見る）。
#[test]
fn reset_keeps_the_balloon_at_the_push_position_after_relayout() {
    use wintf::ecs::Visual;
    let mut rig = Rig::with_balloon(PointPx { x: 301, y: 30 }, true);
    rig.world.insert_resource(MonitorSnapshot {
        work_areas: vec![RectPx {
            left: WORK.0,
            top: WORK.1,
            right: WORK.2,
            bottom: WORK.3,
        }],
    });
    for scope in 0..2 {
        let char_window = rig.gw().char_window(scope).unwrap();
        rig.world.spawn((Visual::default(), ChildOf(char_window)));
    }

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    assert_eq!(rig.char_pos(1), EXPECTED[1], "相方は元の位置へ戻る");
    assert_eq!(
        rig.balloon_pos(0),
        PointPx {
            x: 1920 - 223,
            y: EXPECTED[0].y + 30
        },
        "本体のバルーンは押し込みの位置"
    );
    rig.finish();
}

/// 材料の SHIORI の層の `defaultx` が、シェルの値（無い）より上の層として並べ直しの位置に効く。
#[test]
fn shiori_layer_of_the_basis_decides_the_realign_position() {
    let mut rig = Rig::new();
    rig.world
        .first_seat_state_mut::<DefaultPlacementBasis>()
        .unwrap()
        .shiori_kv
        .insert("sakura.defaultx".to_owned(), "1000".to_owned());

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    assert_eq!(rig.char_pos(0).x, 1000 - 301 / 2, "SHIORI の基準点を保つ");
    assert_eq!(rig.char_pos(0).y, EXPECTED[0].y, "Y は今のまま");
    rig.finish();
}

/// 150% の席で、元の大きさを 150% で描いた窓を並べ直すと、その大きさの標準の位置（下端・右から隙間なく）へ置き、
/// バルーンは 150% の大きさから決めたずらし（本体の左に接する）のまま付いて動く。
#[test]
fn reset_at_seat_zoom_150_places_windows_drawn_at_that_zoom_on_the_standard_positions() {
    use crate::display_scaling::{DisplayScaling, ScopeZooms};
    use areka_emo_present::DisplayZoom;
    use wintf::ecs::SizeI;

    let zoom = DisplayZoom::new(150).unwrap();
    let scaling = crate::scope_scaling(
        96,
        crate::AuthorDpi::DEFAULT,
        ScopeZooms {
            shell: zoom,
            balloon: zoom,
        },
    );
    let scaled = |k: ScaleRatio, size: SizePx| {
        let (w, h) = k.scaled_extent(size.w as u32, size.h as u32);
        SizePx {
            w: w as i32,
            h: h as i32,
        }
    };
    let balloon = scaled(scaling.balloon, SizePx { w: 223, h: 158 });
    let chars = SCOPES.map(|(_, _, native)| scaled(scaling.shell, native));
    assert_ne!(chars[0], SCOPES[0].2, "前提: 窓は元の大きさと違う");
    let offset = PointPx {
        x: -balloon.w,
        y: 0,
    };

    let mut rig = Rig::with_balloon(offset, false);
    rig.world.put_first_seat_state(DisplayScaling {
        shell: zoom,
        ..Default::default()
    });
    let gw = rig.gw().clone();
    for (scope, char_size) in chars.iter().enumerate() {
        for (window, size) in [
            (gw.char_window(scope).unwrap(), *char_size),
            (gw.balloon_window(scope).unwrap(), balloon),
        ] {
            rig.world.get_mut::<WindowPos>(window).unwrap().size = Some(SizeI {
                width: size.w,
                height: size.h,
            });
        }
    }

    assert!(reset_window_positions(
        &mut rig.world,
        crate::seat::GhostSeatId::FIRST
    ));

    let expected = [
        PointPx {
            x: WORK.2 - chars[0].w,
            y: WORK.3 - chars[0].h,
        },
        PointPx {
            x: WORK.2 - chars[0].w - chars[1].w,
            y: WORK.3 - chars[1].h,
        },
    ];
    for (scope, expected) in expected.iter().enumerate() {
        assert_eq!(rig.char_pos(scope), *expected, "scope {scope} の位置");
        assert_eq!(
            rig.balloon_pos(scope),
            PointPx {
                x: expected.x + offset.x,
                y: expected.y + offset.y,
            },
            "scope {scope} のバルーン"
        );
    }
    rig.finish();
}
