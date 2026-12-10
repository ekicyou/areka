//! 起動の並べ直しが、記憶に位置の無いスコープを resolver と同じ揃え方の規則で解き直す檻。
//!
//! 窓は本番と同じく resolver（`resolve_placement`）の出力で生やし、並べ直しの材料
//! （`DefaultPlacementBasis`）も起動の準備と同じ形で置く。並べ直しは resolver の決めを崩さず、
//! 出ている絵の幅が準備と違うときだけ、その幅で resolver の式を当て直す: 下端・上端と x の無い
//! Free は「前の窓の x − 自分の幅」（隙間 0）、X の既定位置のあるスコープは出ている大きさで既定位置を
//! 解き直す（基準点・遠い端からの距離を保つ）、左右の辺のスコープは動かさず横の連なりの基準にもしない。

use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use std::collections::BTreeMap;

use super::persist_test_support::spawn_shown;
use super::test_support::{PerTargetSizes, placement_basis, pos_of};
use super::*;

use areka_placement::chain_finalize::AdjacencyMark;
use areka_placement::config::build_placement_config_layered;
use areka_placement::follow::MonitorSnapshot;
use areka_placement::resolver::{RectPx, ScopeInput, SizePx, resolve_placement};
use bevy_ecs::change_detection::DetectChangesMut;
use log_capture_kit::{LineFormat, capture_lines};
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::{DPI, Point, RectI, WindowPos};

/// 主の画面の作業領域。
pub(super) const WA: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 2880,
    bottom: 1704,
};
/// 覚えた印を辺のスコープを飛ばした鎖の前の窓との組として読んだ記録の本文。
pub(super) const READ_ACROSS: &str = "左右の辺のスコープを飛ばした鎖の前の窓との組として読む";
/// 準備の幅（resolver が解いた幅）。
pub(super) const SPAWN: [(u32, u32); 3] = [(434, 687), (278, 357), (300, 400)];

/// shell の descript の値で resolver が解いた位置に窓を生やし、`shown` の絵が出たとして
/// 置き直しを 1 回回す（並べ直しはまだ回さない）。
pub(super) fn spawn_resolved(
    shell: &[(&str, &str)],
    shown: &PerTargetSizes,
    scopes: usize,
) -> World {
    spawn_resolved_scopes(shell, shown, &(0..scopes).collect::<Vec<_>>())
}

/// [`spawn_resolved`] の、スコープの番号を列で渡す形（中のスコープが無い World も生やせる）。
/// 準備の幅は番号ごとの [`SPAWN`]。
pub(super) fn spawn_resolved_scopes(
    shell: &[(&str, &str)],
    shown: &PerTargetSizes,
    scopes: &[usize],
) -> World {
    spawn_resolved_layers(shell, &[], shown, scopes)
}

/// [`spawn_resolved_scopes`] に SHIORI の層も渡す形（材料の `shiori_kv` にも置く）。
pub(super) fn spawn_resolved_layers(
    shell: &[(&str, &str)],
    shiori: &[(&str, &str)],
    shown: &PerTargetSizes,
    scopes: &[usize],
) -> World {
    let to_kv = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    };
    let shell_kv = to_kv(shell);
    let shiori_kv = to_kv(shiori);
    let cfg = build_placement_config_layered(&BTreeMap::new(), &shell_kv, &shiori_kv);
    let inputs: Vec<ScopeInput> = scopes
        .iter()
        .map(|&scope| {
            let (w, h) = SPAWN[scope];
            ScopeInput {
                scope,
                char_size: SizePx {
                    w: w as i32,
                    h: h as i32,
                },
                balloon_size: SizePx { w: 223, h: 158 },
            }
        })
        .collect();
    let placements = resolve_placement(
        &cfg,
        WA,
        &inputs,
        DPI {
            dpi_x: 96,
            dpi_y: 96,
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
        dpi: 96,
        is_primary: true,
    });
    let mut basis = placement_basis(shell_kv, scopes.iter().max().map_or(0, |last| last + 1));
    basis.shiori_kv = shiori_kv;
    world.put_first_seat_state(basis);
    spawn_shown(&mut world, &placements, shown);
    world
}

pub(super) fn sizes(shown: &[(u32, u32)]) -> PerTargetSizes {
    PerTargetSizes::new(shown.iter().enumerate().map(|(s, &wh)| (s, Some(wh))))
}

pub(super) fn x_of(world: &World, scope: usize) -> i32 {
    xy_of(world, scope).0
}

fn xy_of(world: &World, scope: usize) -> (i32, i32) {
    let gw = world.first_seat_windows().clone();
    let p = pos_of(world, gw.char_window(scope).expect("char 窓がある")).expect("位置がある");
    (p.x, p.y)
}

/// ⑴ `defaultx` のスコープは起動の確定で出ている幅から基準点を保って置き直され、次のスコープは
/// その左に隙間 0 で付く。
#[test]
fn boot_finalize_keeps_a_defaultx_scope_in_place_and_chains_the_next_at_gap_zero() {
    let shown = sizes(&[SPAWN[0], (330, 357), SPAWN[2]]);
    let mut world = spawn_resolved(&[("kero.defaultx", "1500")], &shown, 3);

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(x_of(&world, 1), 1500 - 330 / 2, "基準点 1500 を保つ");
    assert_eq!(
        x_of(&world, 2),
        x_of(&world, 1) - 300,
        "次のスコープは隙間 0"
    );
}

/// ⑵ 左右の辺のスコープは辺に残る。
#[test]
fn boot_finalize_leaves_side_edge_scopes_on_their_edge() {
    for (word, edge_x) in [("right", WA.right - 278), ("left", WA.left)] {
        let shown = sizes(&SPAWN[..2]);
        let mut world = spawn_resolved(&[("kero.seriko.alignmenttodesktop", word)], &shown, 2);
        assert_eq!(
            x_of(&world, 1),
            edge_x,
            "前提: resolver は {word} の辺に置く"
        );

        finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

        assert_eq!(
            x_of(&world, 1),
            edge_x,
            "{word} の辺のスコープは辺から動かない"
        );
    }
}

/// ⑶ 出ている幅が採寸と違っても、X の既定位置の基準点・右端からの距離を保つ（下端と Free）。
#[test]
fn boot_finalize_resolves_default_positions_from_the_shown_size() {
    let shown = sizes(&[SPAWN[0], (330, 400)]);
    for (alignment, key, value, want_x) in [
        ("free", "kero.defaultx", "1500", 1500 - 330 / 2),
        ("free", "kero.defaultleft", "-100", WA.right - 100 - 330),
        ("bottom", "kero.defaultx", "1500", 1500 - 330 / 2),
        ("bottom", "kero.defaultleft", "-100", WA.right - 100 - 330),
    ] {
        let mut world = spawn_resolved(
            &[("kero.seriko.alignmenttodesktop", alignment), (key, value)],
            &shown,
            2,
        );

        finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

        assert_eq!(
            x_of(&world, 1),
            want_x,
            "{alignment} {key},{value} は出ている幅で解き直す"
        );
    }
}

/// ⑶ Free の `defaulty` も出ている高さで基準点（窓の下端）を保つ。
#[test]
fn boot_finalize_resolves_a_free_defaulty_from_the_shown_height() {
    let shown = sizes(&[SPAWN[0], (330, 400)]);
    let mut world = spawn_resolved(
        &[
            ("kero.seriko.alignmenttodesktop", "free"),
            ("kero.defaultx", "1500"),
            ("kero.defaulty", "1000"),
        ],
        &shown,
        2,
    );
    assert_eq!(xy_of(&world, 1).1, 1000 - 357, "前提: 採寸の高さで解いた");

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(xy_of(&world, 1), (1500 - 330 / 2, 1000 - 400));
}

/// ⑷ 辺のスコープの次のスコープは、resolver と同じく辺のスコープの前の窓を基準にする。
/// 本体の絵の幅が準備と違うので、scope 2 はその幅で解き直されて動く。
#[test]
fn boot_finalize_skips_side_edge_scopes_as_the_chain_base() {
    let shown = sizes(&[(500, 687), SPAWN[1], SPAWN[2]]);
    let mut world = spawn_resolved(&[("kero.seriko.alignmenttodesktop", "right")], &shown, 3);
    let x2_before = x_of(&world, 2);

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    let x0 = x_of(&world, 0);
    assert_eq!(x_of(&world, 1), WA.right - 278, "辺のスコープは辺のまま");
    assert_eq!(
        x_of(&world, 2),
        x0 - 300,
        "scope 2 の基準は本体（辺のスコープを飛ばす）"
    );
    assert_ne!(x_of(&world, 2), x2_before, "前提: 幅が変わったので動いた");
}

/// ⑷ は辺のスコープの次が記憶から戻したスコープでも同じ: 覚えた印は鎖の前の窓（辺のスコープを
/// 飛ばした本体）との組として読み、今の本体の幅でその隣へ付く。
#[test]
fn boot_finalize_skips_a_side_edge_scope_for_a_remembered_next_scope() {
    let shown = sizes(&[(500, 687), SPAWN[1], SPAWN[2]]);
    let mut world = spawn_resolved(&[("kero.seriko.alignmenttodesktop", "right")], &shown, 3);
    {
        let mut gw = world.first_seat_windows_mut();
        assert!(gw.clear_default_char_pos(2));
        gw.set_remembered_adjacency(2, Some(AdjacencyMark::Left));
    }
    let x2_before = x_of(&world, 2);

    let logs = capture_lines(LineFormat::LevelTargetFields, || {
        finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world)
    })
    .1;

    assert_eq!(x_of(&world, 1), WA.right - 278, "辺のスコープは辺のまま");
    assert_eq!(
        x_of(&world, 2),
        x_of(&world, 0) - 300,
        "記憶の印 left は本体との組として読み、本体の隣へ付く"
    );
    assert_eq!(
        logs.iter()
            .filter(|line| line.contains(READ_ACROSS))
            .count(),
        1,
        "辺のスコープを飛ばした組の記録が 1 行: {logs:?}"
    );
    assert_ne!(
        x_of(&world, 2),
        x2_before,
        "前提: 本体の幅が変わったので動いた"
    );
}

/// ⑸ 幅が本当に変わったときは、その幅で隙間 0 の位置へ当て直す。
#[test]
fn boot_finalize_corrects_a_real_width_change_at_gap_zero() {
    let shown = sizes(&[(500, 687), (300, 357)]);
    let mut world = spawn_resolved(&[], &shown, 2);
    let x1_before = x_of(&world, 1);

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    let x0 = x_of(&world, 0);
    assert_eq!(x_of(&world, 1), x0 - 300, "今の幅で x0 − w1");
    assert_ne!(x_of(&world, 1), x1_before, "前提: 幅が変わったので動いた");
}

/// 縦にだけ動かされた Free の `defaulty` の窓は、起動の確定で Y を保ち X だけを解き直す。
#[test]
fn boot_finalize_keeps_the_y_of_a_vertically_moved_free_defaulty_window() {
    let shown = sizes(&[SPAWN[0], (330, 400)]);
    let mut world = spawn_resolved(
        &[
            ("kero.seriko.alignmenttodesktop", "free"),
            ("kero.defaultx", "1500"),
            ("kero.defaulty", "1000"),
        ],
        &shown,
        2,
    );
    let window = world.first_seat_windows().char_window(1).expect("char 窓");
    {
        let mut wp = world.get_mut::<WindowPos>(window).expect("WindowPos");
        let wp = wp.bypass_change_detection();
        let x = wp.position.expect("位置").x;
        wp.position = Some(Point { x, y: 500 });
    }

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(xy_of(&world, 1), (1500 - 330 / 2, 500));
}

/// 確定の後に番号の大きいスコープが初めて出ても、それより前の既定位置で置いた窓は、幅が採寸と
/// 変わっていても解き直さない。
#[test]
fn first_show_does_not_resolve_default_positions_below_the_first_shown_scope() {
    let boot = PerTargetSizes::new([(0, Some(SPAWN[0])), (1, Some(SPAWN[1])), (2, None)]);
    let mut world = spawn_resolved(&[("kero.defaultleft", "-100")], &boot, 3);
    finalize_chain_once_with(&boot, GhostSeatId::FIRST, &mut world);
    assert_eq!(x_of(&world, 1), WA.right - 100 - 278, "前提: 採寸のまま");

    let shown = sizes(&[SPAWN[0], (330, 357), SPAWN[2]]);
    resnap_with(&shown, GhostSeatId::FIRST, &mut world);
    let x1 = x_of(&world, 1);
    assert_ne!(
        x1,
        WA.right - 100 - 330,
        "前提: 置き直しは右端からの距離を保たない"
    );

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(
        x_of(&world, 1),
        x1,
        "初めて出たスコープより前の窓は動かない"
    );
    assert_eq!(
        x_of(&world, 2),
        x1 - 300,
        "初めて出たスコープは前の窓の左隣"
    );
}

/// 出ている大きさが採寸のままの既定位置の窓は、起動の確定で動かず、解き直しの記録も出ない。
#[test]
fn boot_finalize_leaves_a_same_size_default_window_in_place() {
    let shown = sizes(&SPAWN[..2]);
    for (alignment, key, value) in [
        ("free", "kero.defaultleft", "100"),
        ("free", "kero.defaultleft", "-100"),
        ("bottom", "kero.defaultx", "1500"),
    ] {
        let mut world = spawn_resolved(
            &[("kero.seriko.alignmenttodesktop", alignment), (key, value)],
            &shown,
            2,
        );
        let before = xy_of(&world, 1);

        let logs = capture_lines(LineFormat::LevelTargetFields, || {
            finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world)
        })
        .1;

        assert_eq!(
            xy_of(&world, 1),
            before,
            "{alignment} {key},{value} は動かない"
        );
        assert!(
            !logs
                .iter()
                .any(|line| line.contains("出ている大きさで解き直した")),
            "{alignment} {key},{value} は解き直しの記録を出さない: {logs:?}"
        );
    }
}

/// 材料の SHIORI の層の `defaultx` が、起動の確定で「位置で置く」かの判定と、実表示の大きさからの
/// 解き直しに効く（シェルの descript に値が無くても）。
#[test]
fn boot_finalize_uses_the_shiori_layer_of_the_basis() {
    let shown = sizes(&[SPAWN[0], (330, 357), SPAWN[2]]);
    let mut world = spawn_resolved_layers(
        &[("kero.balloon.alignment", "none")],
        &[("kero.defaultx", "1500")],
        &shown,
        &[0, 1, 2],
    );

    finalize_chain_once_with(&shown, GhostSeatId::FIRST, &mut world);

    assert_eq!(
        x_of(&world, 1),
        1500 - 330 / 2,
        "SHIORI の基準点 1500 を保つ"
    );
    assert_eq!(
        x_of(&world, 2),
        x_of(&world, 1) - 300,
        "次のスコープは隙間 0"
    );
}
