//! 起動の確定で、記憶の無い既定のままの鎖の頭を出ている幅で主の作業領域の右端へ解き直す檻。
//!
//! 同梱の emo2（拡大率 200%・作業領域 0..2880）の形: 採寸の幅 868 で解いた本体は右端
//! `2880 − 868 = 2012` に置かれ、出ている幅 764 へ下端中央を保って置き直されると 2064 へ寄る。
//! 確定はその本体を `2880 − 764 = 2116` へ解き直し、相方を `2116 − 672 = 1444` に隙間 0 で付ける。

use std::collections::BTreeMap;

use areka_placement::config::build_placement_config_layered;
use areka_placement::follow::{MonitorSnapshot, move_window_to};
use areka_placement::resolver::{RectPx, ScopeInput, SizePx, resolve_placement};
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::{DPI, RectI};

use super::persist_test_support::spawn_shown;
use super::test_support::{PerTargetSizes, placement_basis, pos_of};
use super::*;

const WA: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 2880,
    bottom: 1704,
};

/// 採寸の大きさ（スコープ順・物理 px）。
const MEASURED: [(i32, i32); 2] = [(868, 1374), (672, 800)];

/// 出ている絵の大きさ（本体は採寸と幅の違う面）。
fn shown() -> PerTargetSizes {
    PerTargetSizes::new([(0, Some((764, 1094))), (1, Some((672, 800)))])
}

/// 記憶の無い emo2 の起動: 下端揃えだけの descript で解き、主のモニタを据え、絵が出て置き直す。
fn boot(shown: &PerTargetSizes) -> World {
    let shell_kv: BTreeMap<String, String> =
        [("seriko.alignmenttodesktop".to_owned(), "bottom".to_owned())].into();
    let cfg = build_placement_config_layered(&BTreeMap::new(), &shell_kv, &BTreeMap::new());
    let inputs: Vec<ScopeInput> = MEASURED
        .iter()
        .enumerate()
        .map(|(scope, &(w, h))| ScopeInput {
            scope,
            char_size: SizePx { w, h },
            balloon_size: SizePx { w: 223, h: 158 },
        })
        .collect();
    let placements = resolve_placement(
        &cfg,
        WA,
        &inputs,
        DPI {
            dpi_x: 192,
            dpi_y: 192,
        },
    );
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![WA],
    });
    let wa = RectI {
        left: WA.left,
        top: WA.top,
        right: WA.right,
        bottom: WA.bottom,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: wa,
        work_area: wa,
        dpi: 192,
        is_primary: true,
    });
    world.put_first_seat_state(placement_basis(shell_kv, 2));
    spawn_shown(&mut world, &placements, shown);
    world
}

fn x_of(world: &World, scope: usize) -> i32 {
    let gw = world.first_seat_windows().clone();
    pos_of(world, gw.char_window(scope).unwrap()).unwrap().x
}

#[test]
fn bundled_emo2_body_sits_on_the_right_edge_with_the_partner_beside_it() {
    let shown = shown();
    let mut world = boot(&shown);
    assert_eq!(
        x_of(&world, 0),
        2064,
        "前提: 採寸の右端 2012 から下端中央を保って出ている幅 764 へ置き直した位置"
    );

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(
        (x_of(&world, 0), x_of(&world, 1)),
        (2116, 1444),
        "本体は 2880 − 764・相方は 2116 − 672（右端に隙間 0・相方とも隙間 0）"
    );
}

#[test]
fn a_dragged_head_is_not_pulled_to_the_right_edge() {
    let shown = shown();
    let mut world = boot(&shown);
    let char0 = world.first_seat_windows().char_window(0).unwrap();
    let y0 = pos_of(&world, char0).unwrap().y;
    move_window_to(&mut world, char0, 1500, y0);

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(
        (x_of(&world, 0), x_of(&world, 1)),
        (1500, 1500 - 672),
        "動かされた本体はそのまま・相方はその左に隙間 0"
    );
}

/// 本体の絵だけが出ている間の大きさ（相方はまだ一度も表示していない）。
fn body_only(width: i32) -> PerTargetSizes {
    PerTargetSizes::new([(0, Some((width as u32, 1094))), (1, None)])
}

#[test]
fn the_body_settles_when_it_is_shown_and_stays_when_the_partner_appears() {
    let alone = body_only(764);
    let mut world = boot(&alone);

    finalize_chain_once_with(&alone, GhostSeatId::FIRST, &mut world);
    assert_eq!(x_of(&world, 0), 2116, "本体は出た巡に右端 2880 − 764 へ");

    finalize_chain_once_with(&shown(), GhostSeatId::FIRST, &mut world);
    assert_eq!(
        (x_of(&world, 0), x_of(&world, 1)),
        (2116, 1444),
        "相方が出ても本体は動かず、相方は本体の左に隙間 0"
    );
}

#[test]
fn a_body_that_changed_width_while_waiting_is_not_moved_by_the_partner() {
    let alone = body_only(764);
    let mut world = boot(&alone);
    finalize_chain_once_with(&alone, GhostSeatId::FIRST, &mut world);

    let narrower = PerTargetSizes::new([(0, Some((700, 1094))), (1, Some((672, 800)))]);
    resnap_with(&narrower, GhostSeatId::FIRST, &mut world);
    let before = x_of(&world, 0);
    finalize_chain_once_with(&narrower, GhostSeatId::FIRST, &mut world);

    assert_eq!(before, 2148, "前提: 下端中央を保って 2116 + 32");
    assert_eq!(
        (x_of(&world, 0), x_of(&world, 1)),
        (2148, 2148 - 672),
        "本体の解き直しは一度きり・相方は今の本体の左に隙間 0"
    );
}

#[test]
fn a_body_dragged_before_it_settles_is_left_alone() {
    let alone = body_only(764);
    let mut world = boot(&alone);
    let char0 = world.first_seat_windows().char_window(0).unwrap();
    let y0 = pos_of(&world, char0).unwrap().y;
    move_window_to(&mut world, char0, 1500, y0);

    finalize_chain_once_with(&alone, GhostSeatId::FIRST, &mut world);

    assert_eq!(x_of(&world, 0), 1500);
}
