//! バルーン位置初期化（[`reset_balloon_positions`]）のテスト。
//!
//! 窓の一式は起動の準備（`prepare_ghost_windows_with_work_area`）が解いた配置を本番と同じ
//! `spawn_ghost_windows` で組み、材料は準備が運んだ [`DefaultPlacementBasis`] を置く。標準の位置は
//! 準備が解いた位置そのもの（同じ窓寸・作業領域・DPI）なので、ドラッグでずらした後に初期化すると
//! そこへ戻ることを確かめる。記憶は実物のアクター（`spawn_sylphya`）と偽の保存先に置いて読み戻す
//! （`reset_pos_tests.rs` と同じやり方）。初期化は記憶のずらしの鍵を消す（次の起動は
//! キーワードから標準を導き直す）。

use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use areka_sylphya::{
    Axis, PersistKey, PersistScope, ScopeRoots, SylphyaInit, SylphyaParts, load_scope,
    spawn_sylphya,
};
use bevy_ecs::prelude::*;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::{DPI, Point, WindowPos};

use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::switch_assets::{SwapBuilt, SwitchBuildRequest, build_swap};
use areka_placement::follow::{AnchorSource, Anchored, BalloonFollow, MonitorSnapshot, OffsetBase};
use areka_placement::layout_basis::note_settled_dpi;
use areka_placement::persist::{
    PersistWiring, apply_restored_placements, balloon_offset_entries, char_pos_entries,
    persist_entries,
};
use areka_placement::prepare_ghost_windows_with_work_area;
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement};
use areka_placement::spawn::{BalloonKeywordBase, GhostWindows};
use areka_placement::sticky_group_ledger::StickyGroupLedger;
use areka_placement::test_support::{
    CountingBackend, KEYWORD_BALLOON_DESCRIPT, WA, give_fake_handles, synth_declared_dpi_ghost,
};
use areka_placement::waiting_balloon_ops::apply_waiting_ops;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

/// ドラッグでずらしたバルーンのずらし（標準のずらしと必ず違う値）。
const DRAGGED: PointPx = PointPx { x: 777, y: -333 };

/// 起動の準備の配置で組んだ窓・材料・記憶の送り口を持つ World。
struct Rig {
    world: World,
    windows: GhostWindows,
    placements: Vec<ScopePlacement>,
    /// 偽の置き場の口（アクターへ渡した口の clone・書きの回数を数える）。
    io: CountingBackend,
    roots: ScopeRoots,
    parts: SylphyaParts,
}

impl Rig {
    /// `ghost`・`balloon` の起動の準備（作業領域 `WA`・DPI 96）で窓を組み、`basis` を材料に置く
    /// （`None` なら準備が運んだ材料）。
    fn new(ghost: &Path, balloon: &Path, basis: Option<DefaultPlacementBasis>) -> Self {
        let prepared = prepare_ghost_windows_with_work_area(ghost, balloon, WA, Some(96))
            .expect("起動の配置の準備は成功する");
        let io = CountingBackend::new();
        let roots = ScopeRoots {
            ghost: Some(PathBuf::from("/g")),
            ..ScopeRoots::default()
        };
        let parts = spawn_sylphya(SylphyaInit::new(roots.clone(), io.backend()));
        let mut world = World::new();
        world.insert_resource(MonitorSnapshot {
            work_areas: vec![WA],
        });
        let windows = areka_placement::test_support::spawn_first_seat_windows(
            &mut world,
            &prepared.placements,
            &prepared.titles,
        );
        give_fake_handles(&mut world, &windows);
        // `WindowHandle` の付与の hook が偽 HWND の DPI を遅延で書くので、流してから置く。
        world.flush();
        for scope in windows.scopes() {
            for e in [windows.char_window(scope), windows.balloon_window(scope)] {
                world.entity_mut(e.unwrap()).insert(DPI::from_dpi(96, 96));
            }
        }
        areka_placement::seat::put_in_seat_map(
            &mut world,
            areka_placement::seat::GhostSeatId::FIRST,
            PersistWiring {
                publisher: parts.publisher.clone(),
            },
        );
        world.put_first_seat_state(basis.unwrap_or(prepared.default_basis));
        Rig {
            world,
            windows,
            placements: prepared.placements,
            io,
            roots,
            parts,
        }
    }

    fn char_window(&self, scope: usize) -> Entity {
        self.windows.char_window(scope).unwrap()
    }

    fn pos(&self, e: Entity) -> Point {
        self.world.get::<WindowPos>(e).unwrap().position.unwrap()
    }

    fn balloon_pos(&self, scope: usize) -> Point {
        self.pos(self.windows.balloon_window(scope).unwrap())
    }

    /// ドラッグの後と同じ形にする: バルーンをずらし、ずらしを部品へ、キーワードの素材を退役。
    fn drag_balloons(&mut self) {
        for scope in self.windows.scopes().collect::<Vec<_>>() {
            let c = self.char_window(scope);
            let b = self.windows.balloon_window(scope).unwrap();
            let char_pos = self.pos(c);
            self.world
                .entity_mut(c)
                .insert(BalloonFollow::new(b, OffsetBase::unpinned(DRAGGED)));
            self.world.entity_mut(c).remove::<BalloonKeywordBase>();
            self.world.get_mut::<WindowPos>(b).unwrap().position =
                Some(Point::new(char_pos.x + DRAGGED.x, char_pos.y + DRAGGED.y));
        }
    }

    fn load(&self) -> HashMap<PersistKey, String> {
        self.parts.publisher.barrier().expect("barrier が返る");
        load_scope(PersistScope::Ghost, &self.roots, &self.io.backend())
            .into_iter()
            .collect()
    }

    /// アクターが処理し終えた時点の書きの回数。
    fn commit_count(&self) -> usize {
        self.parts.publisher.barrier().expect("barrier が返る");
        self.io.commit_count()
    }

    fn finish(self) {
        let _residue = drain_window_pos_commands();
        self.parts.publisher.close();
        self.parts
            .handle
            .join()
            .expect("アクターのスレッドが panic せずに終わる");
    }
}

fn saved_offset(map: &HashMap<PersistKey, String>, scope: u32) -> Option<(String, String)> {
    let get = |axis| map.get(&PersistKey::BalloonOffset { scope, axis }).cloned();
    Some((get(Axis::X)?, get(Axis::Y)?))
}

/// 記憶に入れた [`DRAGGED`] のずらし（`saved_offset` の形）。
fn dragged_saved() -> Option<(String, String)> {
    Some((DRAGGED.x.to_string(), DRAGGED.y.to_string()))
}

fn events_named(events: &[CapturedEvent], name: &str) -> Vec<CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .cloned()
        .collect()
}

/// キーワードのバルーン（`windowposition.x,center`）で組む合成の検体（本文は `reseed_tests` と同じ共有の定数）。
fn keyword_fixture(root: &TempPath) -> (PathBuf, PathBuf) {
    let (ghost, balloon) = synth_declared_dpi_ghost(
        root.path(),
        &emo2_root(),
        &emo2_balloon_root(),
        "96",
        "96",
        None,
    );
    fs::write(balloon.join("descript.txt"), KEYWORD_BALLOON_DESCRIPT)
        .expect("キーワードのバルーンを書けるはず");
    (ghost, balloon)
}

/// ドラッグでずらしたバルーンが標準の位置（起動の準備が解いた位置）へ戻り、
/// 部品のずらしの基準とキーワードの素材が標準どおりに入り、記憶のずらしの鍵が消え、
/// スコープごとに 1 行記録される。キャラクターの窓・`Anchored`・`AnchorSource`・組の帳簿は変わらない。
#[test]
fn dragged_balloons_return_to_standard_and_forget_the_offsets() {
    let kw_root = TempPath::new("placement-prepare");
    let (kw_ghost, kw_balloon) = keyword_fixture(&kw_root);
    for (ghost, balloon, expect_keyword) in [
        (emo2_root(), emo2_balloon_root(), false),
        (kw_ghost, kw_balloon, true),
    ] {
        let mut rig = Rig::new(&ghost, &balloon, None);
        // 吸着の向きを台本で変えた形・組を持つ形にしておく（初期化が触らないことを見る）。
        let c0 = rig.char_window(0);
        rig.world.entity_mut(c0).insert((
            Anchored(Anchor::Top),
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            },
        ));
        let mut ledger = StickyGroupLedger::default();
        ledger
            .try_add_script_group([0, 1].into_iter().collect())
            .unwrap();
        rig.world.put_first_seat_state(ledger.clone());
        rig.drag_balloons();
        for scope in rig.windows.scopes().collect::<Vec<_>>() {
            persist_entries(
                &rig.world,
                areka_placement::seat::GhostSeatId::FIRST,
                balloon_offset_entries(scope as u32, DRAGGED),
            );
        }

        let scopes: Vec<usize> = rig.windows.scopes().collect();
        let chars_before: Vec<(Point, Option<Anchored>, Option<AnchorSource>)> = scopes
            .iter()
            .map(|&s| {
                let c = rig.char_window(s);
                (
                    rig.pos(c),
                    rig.world.get::<Anchored>(c).copied(),
                    rig.world.get::<AnchorSource>(c).copied(),
                )
            })
            .collect();

        let (reset, events) = capture(|| {
            reset_balloon_positions(
                &mut rig.world,
                areka_placement::seat::GhostSeatId::FIRST,
                BalloonResetTrigger::Menu,
            )
        });
        assert!(reset, "{}: 戻したバルーンがある", ghost.display());
        assert!(events_named(&events, "balloon_pos_reset_skipped").is_empty());

        let store = rig.load();
        let logs = events_named(&events, "balloon_pos_reset");
        assert_eq!(logs.len(), scopes.len(), "スコープごとに 1 行: {events:?}");
        for (i, p) in rig.placements.iter().enumerate() {
            let case = format!("{} scope={}", ghost.display(), p.scope);
            let c = rig.char_window(p.scope);
            assert_eq!(
                rig.balloon_pos(p.scope),
                Point::new(p.balloon_pos.x, p.balloon_pos.y),
                "{case}: 標準の位置へ戻る"
            );
            assert_eq!(
                rig.world.get::<BalloonFollow>(c).unwrap().base(),
                p.balloon_offset_base,
                "{case}: 標準のずらしが部品に入る"
            );
            let keyword = rig
                .world
                .get::<BalloonKeywordBase>(c)
                .map(|k| (k.mode, k.adjust));
            assert_eq!(keyword, p.balloon_keyword_base, "{case}: キーワードの素材");
            // キャラクターの窓・向き・出どころは変わらない。
            assert_eq!(
                (
                    rig.pos(c),
                    rig.world.get::<Anchored>(c).copied(),
                    rig.world.get::<AnchorSource>(c).copied(),
                ),
                chars_before[i],
                "{case}: キャラクターの窓は触らない"
            );
            // 記憶のずらしの鍵は消える。
            let off = p.balloon_offset_base.offset;
            assert_eq!(
                saved_offset(&store, p.scope as u32),
                None,
                "{case}: 記憶にずらしが残らない: {store:?}"
            );
            // 記録の欄。
            let log = logs
                .iter()
                .find(|e| e.field("scope") == Some(p.scope.to_string().as_str()))
                .unwrap_or_else(|| panic!("{case}: 記録が無い: {events:?}"));
            assert_eq!(log.level, tracing::Level::INFO);
            for (key, want) in [
                ("to_x", p.balloon_pos.x),
                ("to_y", p.balloon_pos.y),
                ("offset_x", off.x),
                ("offset_y", off.y),
            ] {
                assert_eq!(
                    log.field(key),
                    Some(want.to_string().as_str()),
                    "{case} {key}"
                );
            }
            assert_eq!(log.field_str("trigger"), Some("menu"), "{case}");
        }
        if expect_keyword {
            assert!(
                rig.placements
                    .iter()
                    .any(|p| p.balloon_keyword_base.is_some()),
                "前提: キーワードの検体はキーワードの素材を持つ"
            );
        }
        assert_eq!(
            rig.world.first_seat_state::<StickyGroupLedger>(),
            Some(&ledger),
            "組の帳簿は変わらない"
        );
        rig.finish();
    }
}

/// 初期化は戻した全スコープのずらしの鍵を 1 回の commit で消し、ほかの表（窓の位置・
/// 隣り合いの印）は残す。次の起動の戻しは記憶のずらしを使わず、キーワードの標準（起動の準備の
/// ずらしの基準とキーワードの素材）になる。
#[test]
fn reset_forgets_offsets_in_one_commit_and_next_boot_uses_the_keyword_standard() {
    let root = TempPath::new("placement-prepare");
    let (ghost, balloon) = keyword_fixture(&root);
    let mut rig = Rig::new(&ghost, &balloon, None);
    let scopes: Vec<usize> = rig.windows.scopes().collect();
    assert_eq!(scopes.len(), 2, "前提: 2 スコープの検体");
    assert!(
        rig.placements
            .iter()
            .all(|p| p.balloon_keyword_base.is_some()),
        "前提: どのスコープもキーワードの素材を持つ"
    );
    rig.drag_balloons();
    for &scope in &scopes {
        let c = rig.pos(rig.char_window(scope));
        let mut entries = char_pos_entries(scope as u32, PointPx { x: c.x, y: c.y });
        entries.extend(balloon_offset_entries(scope as u32, DRAGGED));
        persist_entries(
            &rig.world,
            areka_placement::seat::GhostSeatId::FIRST,
            entries,
        );
    }
    let adjacent = PersistKey::WindowAdjacent { scope: 1 };
    persist_entries(
        &rig.world,
        areka_placement::seat::GhostSeatId::FIRST,
        vec![(adjacent, "left".to_owned())],
    );
    let seeded = rig.load();
    for &scope in &scopes {
        assert!(
            saved_offset(&seeded, scope as u32).is_some(),
            "前提: ずらしを覚えている"
        );
    }
    assert!(
        seeded.contains_key(&adjacent),
        "前提: 隣り合いの印を覚えている"
    );
    let before = rig.commit_count();

    assert!(reset_balloon_positions(
        &mut rig.world,
        areka_placement::seat::GhostSeatId::FIRST,
        BalloonResetTrigger::Menu
    ));

    assert_eq!(
        rig.commit_count() - before,
        1,
        "2 スコープでも commit は 1 回"
    );
    let store = rig.load();
    let kept: HashMap<PersistKey, String> = seeded
        .into_iter()
        .filter(|(k, _)| !matches!(k, PersistKey::BalloonOffset { .. }))
        .collect();
    assert!(!kept.is_empty(), "前提: ずらしのほかの表がある");
    assert_eq!(store, kept, "ずらしの鍵だけが消え、ほかの表は残る");

    let entries: Vec<(PersistKey, String)> = store.into_iter().collect();
    let snapshot = MonitorSnapshot {
        work_areas: vec![WA],
    };
    let restored = apply_restored_placements(rig.placements.clone(), &entries, &snapshot);
    for (r, p) in restored.iter().zip(&rig.placements) {
        assert_eq!(
            (r.balloon_offset_base, r.balloon_keyword_base),
            (p.balloon_offset_base, p.balloon_keyword_base),
            "scope={}: 次の起動はキーワードの標準",
            p.scope
        );
    }
    rig.finish();
}

/// 起動の準備が置く材料と、同じシェルへ切り替えたときの資産づくりから置く材料で、
/// 初期化したバルーンの位置が同じになる（どちらも起動の標準の位置）。
#[test]
fn boot_basis_and_switch_basis_give_the_same_positions() {
    let built = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: emo2_root(),
        folder: "master".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .unwrap_or_else(|e| panic!("同じシェルの資産づくりは成功する: {e:?}"));
    let SwapBuilt::Shell {
        source, balloon, ..
    } = built
    else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    let switch_basis = DefaultPlacementBasis {
        source,
        balloon,
        shiori_kv: Default::default(),
    };

    for basis in [None, Some(switch_basis)] {
        let mut rig = Rig::new(&emo2_root(), &emo2_balloon_root(), basis);
        rig.drag_balloons();
        assert!(reset_balloon_positions(
            &mut rig.world,
            areka_placement::seat::GhostSeatId::FIRST,
            BalloonResetTrigger::Script
        ));
        let got: Vec<Point> = rig.windows.scopes().map(|s| rig.balloon_pos(s)).collect();
        let want: Vec<Point> = rig
            .placements
            .iter()
            .map(|p| Point::new(p.balloon_pos.x, p.balloon_pos.y))
            .collect();
        assert_eq!(got, want, "標準の位置へ戻る");
        rig.finish();
    }
}

/// 材料を 1 つ外す手。
type Strip = fn(&mut World);

/// 材料（`DefaultPlacementBasis`・`GhostWindows`）が無ければ `warn!` だけで何もしない
/// （バルーンは動かず、記憶のずらしも消さない）。
#[test]
fn missing_material_only_warns() {
    let cases: [(&str, Strip); 2] = [
        ("no_default_basis", |w| {
            w.take_first_seat_state::<DefaultPlacementBasis>();
        }),
        ("no_ghost_windows", |w| {
            w.remove_first_seat_windows();
        }),
    ];
    for (reason, strip) in cases {
        let mut rig = Rig::new(&emo2_root(), &emo2_balloon_root(), None);
        rig.drag_balloons();
        persist_entries(
            &rig.world,
            areka_placement::seat::GhostSeatId::FIRST,
            balloon_offset_entries(0, DRAGGED),
        );
        assert_eq!(
            saved_offset(&rig.load(), 0),
            dragged_saved(),
            "前提: ずらしを覚えている"
        );
        let before: Vec<Point> = rig.windows.scopes().map(|s| rig.balloon_pos(s)).collect();
        strip(&mut rig.world);
        let (reset, events) = capture(|| {
            reset_balloon_positions(
                &mut rig.world,
                areka_placement::seat::GhostSeatId::FIRST,
                BalloonResetTrigger::Shortcut,
            )
        });
        assert!(!reset, "{reason}: 何もしない");
        let skips = events_named(&events, "balloon_pos_reset_skipped");
        assert_eq!(skips.len(), 1, "{reason}: warn が 1 行: {events:?}");
        assert_eq!(skips[0].level, tracing::Level::WARN);
        assert_eq!(skips[0].field_str("reason"), Some(reason));
        assert_eq!(skips[0].field_str("trigger"), Some("shortcut"));
        assert!(events_named(&events, "balloon_pos_reset").is_empty());
        let after: Vec<Point> = rig.windows.scopes().map(|s| rig.balloon_pos(s)).collect();
        assert_eq!(after, before, "{reason}: バルーンは動かない");
        assert_eq!(
            saved_offset(&rig.load(), 0),
            dragged_saved(),
            "{reason}: 記憶のずらしは消さない"
        );
        rig.finish();
    }
}

/// 標準の位置を解けないスコープ（窓の部品が欠けた）は scope・reason つきの `warn!` で外し、
/// 残りのスコープは戻す。記憶のずらしの鍵も戻したスコープの分だけ消し、外したスコープの分は残す。
#[test]
fn unresolved_scope_is_skipped_with_scope_and_the_rest_reset() {
    let mut rig = Rig::new(&emo2_root(), &emo2_balloon_root(), None);
    rig.drag_balloons();
    let mut entries = balloon_offset_entries(0, DRAGGED);
    entries.extend(balloon_offset_entries(1, DRAGGED));
    persist_entries(
        &rig.world,
        areka_placement::seat::GhostSeatId::FIRST,
        entries,
    );
    let b0 = rig.windows.balloon_window(0).unwrap();
    rig.world.get_mut::<WindowPos>(b0).unwrap().size = None;
    let stuck = rig.balloon_pos(0);

    let (reset, events) = capture(|| {
        reset_balloon_positions(
            &mut rig.world,
            areka_placement::seat::GhostSeatId::FIRST,
            BalloonResetTrigger::Script,
        )
    });
    assert!(reset, "残りのスコープは戻す");
    let skips = events_named(&events, "balloon_pos_reset_skipped");
    assert_eq!(skips.len(), 1, "{events:?}");
    assert_eq!(skips[0].level, tracing::Level::WARN);
    assert_eq!(skips[0].field("scope"), Some("0"));
    assert_eq!(skips[0].field_str("reason"), Some("not_resolved"));
    assert_eq!(rig.balloon_pos(0), stuck, "外したスコープは動かない");
    // 残ったスコープ 1 だけで解くので位置は起動と違い得る。部品のずらしで付いたことを見る。
    let c1 = rig.char_window(1);
    let off = rig.world.get::<BalloonFollow>(c1).unwrap().offset();
    assert_ne!(off, DRAGGED, "スコープ 1 は標準のずらしへ入れ直される");
    let char1 = rig.pos(c1);
    assert_eq!(
        rig.balloon_pos(1),
        Point::new(char1.x + off.x, char1.y + off.y)
    );
    let logs = events_named(&events, "balloon_pos_reset");
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].field_str("trigger"), Some("script"));
    let store = rig.load();
    assert_eq!(
        saved_offset(&store, 0),
        dragged_saved(),
        "外したスコープのずらしは残る: {store:?}"
    );
    assert_eq!(
        saved_offset(&store, 1),
        None,
        "戻したスコープのずらしは消える: {store:?}"
    );
    rig.finish();
}

/// 初期化は、ずらしの縦横と、測ったときの表示倍率の 3 つの鍵を一緒に消す。
#[test]
fn reset_forgets_the_offset_and_its_zoom_together() {
    let mut rig = Rig::new(&emo2_root(), &emo2_balloon_root(), None);
    rig.drag_balloons();
    let mut entries = balloon_offset_entries(0, DRAGGED);
    entries.push((
        PersistKey::BalloonOffsetZoom { scope: 0 },
        "150".to_string(),
    ));
    persist_entries(
        &rig.world,
        areka_placement::seat::GhostSeatId::FIRST,
        entries,
    );
    assert_eq!(
        rig.load().get(&PersistKey::BalloonOffsetZoom { scope: 0 }),
        Some(&"150".to_string()),
        "前提: 表示倍率の鍵が記憶に在る"
    );

    assert!(reset_balloon_positions(
        &mut rig.world,
        areka_placement::seat::GhostSeatId::FIRST,
        BalloonResetTrigger::Menu,
    ));

    let store = rig.load();
    assert_eq!(saved_offset(&store, 0), None, "{store:?}");
    assert_eq!(
        store.get(&PersistKey::BalloonOffsetZoom { scope: 0 }),
        None,
        "{store:?}"
    );
    rig.finish();
}

/// 拡大率の処理を待つ間の初期化は、ずらしの鍵だけをその場で 1 回の commit で消す。待ちの間に離した位置の
/// 記憶は、待ちの終わりに据え直しても残る。
#[test]
fn reset_during_the_wait_forgets_at_once_and_keeps_what_is_saved_later() {
    const RELEASED: PointPx = PointPx { x: -290, y: 12 };
    let mut rig = Rig::new(&emo2_root(), &emo2_balloon_root(), None);
    let c = rig.char_window(0);
    note_settled_dpi(&mut rig.world, c);
    rig.world.entity_mut(c).insert(DPI::from_dpi(144, 144));
    rig.drag_balloons();
    let seat = areka_placement::seat::GhostSeatId::FIRST;
    for scope in [0, 1] {
        persist_entries(&rig.world, seat, balloon_offset_entries(scope, DRAGGED));
    }
    let before = rig.commit_count();
    let at = rig.balloon_pos(0);

    assert!(reset_balloon_positions(
        &mut rig.world,
        seat,
        BalloonResetTrigger::Shortcut
    ));
    assert_eq!(rig.commit_count() - before, 1);
    assert_eq!(rig.balloon_pos(0), at, "待ちの間は動かない");
    let store = rig.load();
    assert_eq!(
        (saved_offset(&store, 0), saved_offset(&store, 1)),
        (None, None)
    );

    persist_entries(&rig.world, seat, balloon_offset_entries(0, RELEASED));
    let before = rig.commit_count();
    note_settled_dpi(&mut rig.world, c);
    apply_waiting_ops(&mut rig.world, seat);

    assert_ne!(rig.balloon_pos(0), at, "待ちの終わりに据え直す");
    assert_eq!(rig.commit_count(), before, "当てるときは記憶に触らない");
    assert_eq!(
        saved_offset(&rig.load(), 0),
        Some((RELEASED.x.to_string(), RELEASED.y.to_string()))
    );
    rig.finish();
}
