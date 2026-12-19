//! 窓の組・吸着・バルーン位置初期化の指令が、台本から位置の線を通って取り出しの相で当たる檻。
//!
//! 受け口（`MoveCueSink`）へ台本と同じ cue を配り、同じ線を `run_move_drain_phase` で取り出す。
//! 1 本の線なので、同じ台本の `\![set,sticky-window,0,1]` の後の `\![move]` は届いた順に当たる。

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatStateForTest as _;
use bevy_ecs::world::World;
use dola::cue::test_support::carrier_cue as carrier;
use dola::cue::{CueSink, TalkCue};
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::{DPI, Point, WindowPos};

use crate::move_cue::MoveCueSink;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use areka_placement::follow::{BalloonFollow, MonitorSnapshot, OffsetBase};
use areka_placement::prepare_ghost_windows_with_work_area;
use areka_placement::resolver::PointPx;
use areka_placement::spawn::BalloonKeywordBase;
use areka_placement::sticky_group_ledger::{StickyGroupLedger, seed_sticky_descript};
use areka_placement::test_support::{WA, give_fake_handles, with_com_initialized};

use super::shared_test_support::wiring;
use super::test_support::{all_shown, pos_of, resnap_world};
use super::{RuntimeWiring, run_move_drain_phase, run_move_drain_with};

/// 位置の線の送り口を持つ受け口と、それを受ける headless な結線。
fn sink_and_wiring() -> (MoveCueSink, RuntimeWiring) {
    let (tx, wiring) = wiring();
    (
        MoveCueSink::new(tx, crate::frame::test_support::zero_clock()),
        wiring,
    )
}

/// スコープ 1 を基準スコープ 0 から動かす `\1\![move,-353,40,,0,base,base]`。
fn move_scope1() -> TalkCue {
    carrier("1", "move", &["-353", "40", "", "0", "base", "base"])
}

fn diff(after: Point, before: Point) -> Point {
    Point {
        x: after.x - before.x,
        y: after.y - before.y,
    }
}

/// 同じ台本の `\![set,sticky-window,0,1]` → `\![move]` は届いた順に当たり、組の相手が同じ量だけ
/// 連れ動く。順を逆にすると相手は動かない（届いた順で当たっていることの対照）。
#[test]
fn set_sticky_then_move_applies_in_arrival_order_and_partner_follows() {
    for sticky_first in [true, false] {
        let (mut world, gw) = resnap_world();
        seed_sticky_descript(&mut world, GhostSeatId::FIRST, None);
        let target = gw.char_window(1).unwrap();
        let partner = gw.char_window(0).unwrap();
        let (t0, p0) = (
            pos_of(&world, target).unwrap(),
            pos_of(&world, partner).unwrap(),
        );
        let (mut sink, wiring) = sink_and_wiring();
        let sticky = carrier("0", "set", &["sticky-window", "0", "1"]);
        if sticky_first {
            sink.emit(sticky);
            sink.emit(move_scope1());
        } else {
            sink.emit(move_scope1());
            sink.emit(sticky);
        }

        // 前提: 窓はどれも最初の面を表示済み（位置の指令を預からない）。
        run_move_drain_with(&wiring, &all_shown, GhostSeatId::FIRST, &mut world);

        let moved = diff(pos_of(&world, target).unwrap(), t0);
        let followed = diff(pos_of(&world, partner).unwrap(), p0);
        assert_ne!(moved, Point { x: 0, y: 0 }, "動かす窓が動いていない");
        if sticky_first {
            assert_eq!(followed, moved, "組の相手が同じ量だけ連れ動いていない");
        } else {
            assert_eq!(
                followed,
                Point { x: 0, y: 0 },
                "組を作る前の移動で相手が動いた"
            );
        }
        assert_eq!(
            world
                .first_seat_state::<StickyGroupLedger>()
                .unwrap()
                .partners_of(1),
            vec![0],
            "組が帳簿に入っていない"
        );
        drop(world);
        let _residue = drain_window_pos_commands();
    }
}

/// `\![reset,sticky-window]` は台本の組を解き、`\![set,alignmenttodesktop,…]` は吸着の手続きへ届く
/// （実行者のスコープの窓・記録は手続きの中）。
#[test]
fn reset_sticky_and_alignment_reach_their_procedures() {
    let (mut world, _gw) = resnap_world();
    seed_sticky_descript(&mut world, GhostSeatId::FIRST, None);
    let (mut sink, mut wiring) = sink_and_wiring();
    sink.emit(carrier("0", "set", &["sticky-window", "0", "1"]));
    sink.emit(carrier("0", "reset", &["sticky-window"]));
    sink.emit(carrier("1", "set", &["alignmenttodesktop", "top"]));

    let ((), events) = log_capture_kit::capture(|| {
        run_move_drain_phase(&mut wiring, GhostSeatId::FIRST, &mut world)
    });

    assert!(
        world
            .first_seat_state::<StickyGroupLedger>()
            .unwrap()
            .groups()
            .is_empty(),
        "台本の組が解けていない"
    );
    let alignment: Vec<_> = events
        .iter()
        .filter(|e| {
            e.field_str("event")
                .is_some_and(|ev| ev.starts_with("alignment_"))
        })
        .collect();
    assert!(
        !alignment.is_empty(),
        "吸着の手続きへ届いていない: {events:?}"
    );
    assert!(
        alignment.iter().all(|e| e.field("scope") == Some("1")),
        "実行者のスコープではない: {alignment:?}"
    );
    drop(world);
    let _residue = drain_window_pos_commands();
}

/// 台本の `\![execute,resetballoonpos]` で、ずらしたバルーンが標準の位置（起動の準備が解いた位置）へ戻る。
#[test]
fn execute_resetballoonpos_returns_the_balloon() {
    with_com_initialized(|| {
        let prepared =
            prepare_ghost_windows_with_work_area(&emo2_root(), &emo2_balloon_root(), WA, Some(96))
                .expect("起動の配置の準備は成功する");
        let mut world = World::new();
        world.insert_resource(MonitorSnapshot {
            work_areas: vec![WA],
        });
        let gw = areka_placement::test_support::spawn_first_seat_windows(
            &mut world,
            &prepared.placements,
            &prepared.titles,
        );
        give_fake_handles(&mut world, &gw);
        world.flush();
        for scope in gw.scopes() {
            for e in [gw.char_window(scope), gw.balloon_window(scope)] {
                world.entity_mut(e.unwrap()).insert(DPI::from_dpi(96, 96));
            }
        }
        world.put_first_seat_state(prepared.default_basis.clone());
        // ドラッグの後と同じ形に、スコープ 0 のバルーンをずらす。
        let (c, b) = (gw.char_window(0).unwrap(), gw.balloon_window(0).unwrap());
        let dragged = PointPx { x: 777, y: -333 };
        let char_pos = pos_of(&world, c).unwrap();
        world
            .entity_mut(c)
            .insert(BalloonFollow::new(b, OffsetBase::unpinned(dragged)));
        world.entity_mut(c).remove::<BalloonKeywordBase>();
        world.get_mut::<WindowPos>(b).unwrap().position =
            Some(Point::new(char_pos.x + dragged.x, char_pos.y + dragged.y));
        let standard = prepared
            .placements
            .iter()
            .find(|p| p.scope == 0)
            .unwrap()
            .balloon_pos;

        let (mut sink, mut wiring) = sink_and_wiring();
        sink.emit(carrier("0", "execute", &["resetballoonpos"]));
        run_move_drain_phase(&mut wiring, GhostSeatId::FIRST, &mut world);

        assert_eq!(
            pos_of(&world, b),
            Some(Point::new(standard.x, standard.y)),
            "バルーンが標準の位置へ戻っていない"
        );
        drop(world);
        let _residue = drain_window_pos_commands();
    });
}
